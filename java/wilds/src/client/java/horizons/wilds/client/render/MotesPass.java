package horizons.wilds.client.render;

import com.mojang.blaze3d.pipeline.RenderPipeline;
import com.mojang.blaze3d.systems.RenderSystem;
import com.mojang.renderpearl.api.GpuFormat;
import com.mojang.renderpearl.api.commands.CommandEncoder;
import com.mojang.renderpearl.api.commands.RenderPass;
import com.mojang.renderpearl.api.device.GpuDevice;
import com.mojang.renderpearl.api.pipeline.BindGroupLayout;
import com.mojang.renderpearl.api.pipeline.BlendFunction;
import com.mojang.renderpearl.api.pipeline.ColorTargetState;
import com.mojang.renderpearl.api.pipeline.CompareOp;
import com.mojang.renderpearl.api.pipeline.DepthStencilState;
import com.mojang.renderpearl.api.pipeline.PrimitiveTopology;
import com.mojang.renderpearl.api.pipeline.UniformType;
import com.mojang.renderpearl.api.textures.FilterMode;
import com.mojang.renderpearl.api.textures.GpuTexture;
import com.mojang.renderpearl.api.textures.GpuTextureView;
import com.mojang.renderpearl.api.buffers.GpuBuffer;
import horizons.wilds.client.motes.SpriteSheet;
import horizons.wilds.motes.Motes;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;
import java.util.List;
import java.util.Optional;
import net.minecraft.resources.Identifier;

/**
 * The motes: every one a quad facing the camera (foam lying flat on the water), from the sprite sheet
 * ({@link SpriteSheet}), over the world's picture after the water's passes (render.rs's "Wilds motes" pipeline,
 * data/motes.wgsl, its {@code Mote} instances and their upload). Each is faded where it meets the world by the world's
 * depth, read in the shader, and lit by the picture behind it, the day's light or its own (motes.fsh).
 *
 * <p>How it draws on 26.4: render.rs's instance buffer (three vec4s a mote: {@code at}, {@code color}, {@code more}) is
 * an {@code RGBA32_FLOAT} texture here, {@link #PER_ROW} motes a row, read by {@code texelFetch} from the vertex's
 * index (six corners a mote, no vertex buffer), as the sea's grid is. Blended premultiplied, depth-tested (not
 * written) against the passes' own depth (the moving sea's, when it was drawn; else cleared), as render.rs's one
 * pass had it.
 */
public final class MotesPass {
	/** Motes a row of the texture, three texels each. */
	public static final int PER_ROW = 64;
	/** The most drawn at once (a texture of 256 rows). */
	public static final int MOST = PER_ROW * 256;

	static BindGroupLayout layout() {
		return BindGroupLayout.builder()
				.withUniform("WildsGlobals", UniformType.UNIFORM_BUFFER)
				.withUniform("SceneSampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.withUniform("SceneDepthSampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.withUniform("MotesSampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.withUniform("SheetSampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.build();
	}

	public static final RenderPipeline PIPELINE = RenderPipeline.builder()
			.withLocation(Identifier.fromNamespaceAndPath("wilds", "pipeline/motes"))
			.withVertexShader(Identifier.fromNamespaceAndPath("wilds", "core/motes"))
			.withFragmentShader(Identifier.fromNamespaceAndPath("wilds", "core/motes"))
			.withBindGroupLayout(layout())
			.withPrimitiveTopology(PrimitiveTopology.TRIANGLES)
			.withCull(false)
			// (reversed, as the world's is: nearer is greater; tested, not written)
			.withDepthStencilState(new DepthStencilState(CompareOp.GREATER_THAN_OR_EQUAL, false))
			// (premultiplied: what glows is added, what doesn't covers; the picture's alpha kept)
			.withColorTargetState(new ColorTargetState(Optional.of(BlendFunction.TRANSLUCENT_PREMULTIPLIED_ALPHA), ColorTargetState.WRITE_COLOR))
			.build();

	private static volatile boolean on = true;
	private static GpuTexture texture;
	private static GpuTextureView view;
	private static int rows;
	private static ByteBuffer data;
	/** The sheet's view, made (uploaded) before the pass opens. */
	private static GpuTextureView sheet;
	/** Motes uploaded for this frame, and the most drawn in a frame since {@link #resetCounts}. */
	private static volatile int count, most;
	private static volatile long framesDrawn;

	private MotesPass() {
	}

	/** Whether the motes are drawn (for the gametest: the picture with them and without). */
	public static boolean on() {
		return on;
	}

	public static void setOn(boolean value) {
		on = value;
	}

	/** Motes drawn in the last frame drawn. */
	public static int count() {
		return count;
	}

	/** The most motes drawn in a frame, and the frames they were drawn in, since {@link #resetCounts}. */
	public static int most() {
		return most;
	}

	public static long framesDrawn() {
		return framesDrawn;
	}

	public static void resetCounts() {
		most = 0;
		framesDrawn = 0;
	}

	/**
	 * The motes of this frame written to the texture, each from the camera ({@code camX..camZ}): render.rs's
	 * {@code Mote} ({@code at}: from the camera and its width; {@code color}; {@code more}: its cell, its light, its turn,
	 * its lying). Outside any render pass. The count written.
	 */
	static int upload(CommandEncoder encoder, List<Motes.Drawn> motes, double camX, double camY, double camZ) {
		int n = Math.min(motes.size(), MOST);
		count = n;
		if (n == 0) {
			return 0;
		}
		sheet = SpriteSheet.view();
		int need = (n + PER_ROW - 1) / PER_ROW;
		GpuDevice device = RenderSystem.getDevice();
		if (texture == null || rows < need) {
			if (texture != null) {
				view.close();
				texture.close();
			}
			rows = Math.max(Integer.highestOneBit(need - 1) << 1, 4);
			int h = rows;
			texture = device.createTexture(() -> "Wilds motes " + h, GpuTexture.USAGE_COPY_DST | GpuTexture.USAGE_TEXTURE_BINDING,
					GpuFormat.RGBA32_FLOAT, PER_ROW * 3, h, 1, 1);
			view = device.createTextureView(texture);
			data = ByteBuffer.allocateDirect(PER_ROW * 3 * 16 * h).order(ByteOrder.nativeOrder());
		}
		data.clear();
		FloatBuffer f = data.asFloatBuffer();
		for (int i = 0; i < need * PER_ROW; i++) {
			if (i >= n) {
				f.put(new float[12]);
				continue;
			}
			Motes.Drawn m = motes.get(i);
			f.put((float) (m.pos[0] - camX)).put((float) (m.pos[1] - camY)).put((float) (m.pos[2] - camZ)).put(m.size);
			f.put(m.color[0]).put(m.color[1]).put(m.color[2]).put(m.color[3]);
			f.put(m.sprite).put(m.glow).put(m.spin).put(m.flat);
		}
		data.limit(need * PER_ROW * 3 * 16);
		encoder.writeToTexture(texture, data, 0, 0, 0, 0, PER_ROW * 3, need);
		return n;
	}

	/** Draws the {@code n} motes uploaded, in a pass with the passes' own depth attached. */
	static void draw(RenderPass pass, GpuBuffer globals, GpuTextureView scene, GpuTextureView sceneDepth, int n) {
		pass.setPipeline(RenderSystem.getCompiledPipeline(PIPELINE, pass.activeSubpass()));
		pass.setUniform("WildsGlobals", globals);
		pass.setUniform("SceneSampler", scene, RenderSystem.getSamplerCache().getClampToEdge(FilterMode.LINEAR));
		pass.setUniform("SceneDepthSampler", sceneDepth, RenderSystem.getSamplerCache().getClampToEdge(FilterMode.NEAREST));
		pass.setUniform("MotesSampler", view, RenderSystem.getSamplerCache().getClampToEdge(FilterMode.NEAREST));
		pass.setUniform("SheetSampler", sheet, RenderSystem.getSamplerCache().getClampToEdge(FilterMode.LINEAR));
		pass.draw(n * 6, 1, 0, 0);
		most = Math.max(most, n);
		framesDrawn++;
	}
}
