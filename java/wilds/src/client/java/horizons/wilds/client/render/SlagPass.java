package horizons.wilds.client.render;

import com.mojang.blaze3d.buffers.Std140Builder;
import com.mojang.blaze3d.pipeline.RenderPipeline;
import com.mojang.blaze3d.systems.RenderSystem;
import com.mojang.renderpearl.api.GpuFormat;
import com.mojang.renderpearl.api.buffers.GpuBuffer;
import com.mojang.renderpearl.api.buffers.GpuBufferSlice;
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
import horizons.wilds.slag.Slag;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.Optional;
import net.minecraft.client.renderer.MappableRingBuffer;
import net.minecraft.resources.Identifier;

/**
 * The slag: the copper caves' lava drawn as molten metal, and the air over it shimmering, in one pass over the picture
 * (render.rs's "Wilds slag" pipeline, data/slag.wgsl; its {@code SlagUniform}, its map's upload and its part of
 * {@code Gpu::draw}). One full-screen triangle; it reads the copy of the picture, the world's depth and the slag's map
 * ({@link Slag.SlagMap}, an {@code RGBA32_FLOAT} texture of {@link Slag#SIDE} columns a side, uploaded again when its
 * version changes).
 *
 * <p>As in render.rs: after the water's passes (so the water's look never takes the slag for water), before the
 * motes; depth-tested (not written) against the passes' own depth at the far plane, so where the moving sea was drawn
 * nearer it is kept off; blended (the 1.0.1 fix, dddb89b): the slag itself covers, the shimmer over it lays the
 * picture's wavering copy in by how hot the air is, so what the passes before it drew stays under it. Only the
 * colour is written, as render.rs's {@code ColorWrites::COLOR}.
 */
public final class SlagPass {
	/** std140 size of slag.fsh's WildsSlag: two vec4s (render.rs {@code SlagUniform}). */
	static final int UNIFORM_SIZE = 2 * 16;

	static BindGroupLayout layout() {
		return BindGroupLayout.builder()
				.withUniform("WildsGlobals", UniformType.UNIFORM_BUFFER)
				.withUniform("SceneSampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.withUniform("SceneDepthSampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.withUniform("SlagMapSampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.withUniform("WildsSlag", UniformType.UNIFORM_BUFFER)
				.build();
	}

	public static final RenderPipeline PIPELINE = RenderPipeline.builder()
			.withLocation(Identifier.fromNamespaceAndPath("wilds", "pipeline/slag"))
			.withVertexShader(Identifier.fromNamespaceAndPath("wilds", "core/slag"))
			.withFragmentShader(Identifier.fromNamespaceAndPath("wilds", "core/slag"))
			.withBindGroupLayout(layout())
			.withPrimitiveTopology(PrimitiveTopology.TRIANGLES)
			.withCull(false)
			// (reversed, as the world's is: nearer is greater; tested, not written)
			.withDepthStencilState(new DepthStencilState(CompareOp.GREATER_THAN_OR_EQUAL, false))
			// (render.rs's `BlendState::ALPHA_BLENDING`, the colour only)
			.withColorTargetState(new ColorTargetState(Optional.of(BlendFunction.TRANSLUCENT), ColorTargetState.WRITE_COLOR))
			.build();

	private static volatile boolean on = true;
	private static MappableRingBuffer uniform;
	private static GpuTexture texture;
	private static GpuTextureView view;
	/** The map's version as last uploaded (render.rs {@code Gpu::slag_map}'s), and whether one was. */
	private static long version = -1;
	private static boolean uploaded;
	private static volatile long framesDrawn;

	private SlagPass() {
	}

	/** Whether the slag is drawn (for the gametest: the picture with it and without). */
	public static boolean on() {
		return on;
	}

	public static void setOn(boolean value) {
		on = value;
	}

	/** Frames the slag was drawn in (for the gametest). */
	public static long framesDrawn() {
		return framesDrawn;
	}

	/**
	 * The slag of {@code frame} to draw, if any: its map with slag in it, the water's look on, in the overworld
	 * (render.rs {@code frame.slag.filter(|m| frame_look && m.count > 0)}); uploaded when its version has changed.
	 * Outside any render pass. Null: nothing to draw.
	 */
	static Slag.SlagMap upload(CommandEncoder encoder, Render.Frame frame) {
		Slag.SlagMap map = frame.slag;
		if (!on || map == null || map.count <= 0 || !(frame.look && frame.overworld)) {
			return null;
		}
		if (!uploaded || version != frame.slagVersion) {
			GpuDevice device = RenderSystem.getDevice();
			int side = Slag.SIDE;
			if (texture == null) {
				texture = device.createTexture(() -> "Wilds slag", GpuTexture.USAGE_COPY_DST | GpuTexture.USAGE_TEXTURE_BINDING,
						GpuFormat.RGBA32_FLOAT, side, side, 1, 1);
				view = device.createTextureView(texture);
			}
			ByteBuffer data = ByteBuffer.allocateDirect(side * side * 16).order(ByteOrder.nativeOrder());
			data.asFloatBuffer().put(map.cells, 0, side * side * 4);
			encoder.writeToTexture(texture, data, 0, 0, 0, 0, side, side);
			version = frame.slagVersion;
			uploaded = true;
		}
		return map;
	}

	/** The uniform written for this frame (render.rs {@code SlagUniform}): the map's corner from the camera, its side, the time; its corner wrapped, the camera's y. */
	static GpuBuffer writeUniform(Slag.SlagMap map, View view, float seconds) {
		if (uniform == null) {
			uniform = new MappableRingBuffer(() -> "Wilds slag", GpuBuffer.USAGE_UNIFORM | GpuBuffer.USAGE_MAP_WRITE, UNIFORM_SIZE);
		}
		GpuBuffer buffer = uniform.currentBuffer();
		try (GpuBufferSlice.MappedView mapped = buffer.map(false, true)) {
			Std140Builder.intoBuffer(mapped.data())
					.putVec4((float) (map.origin[0] - view.x()), (float) (map.origin[1] - view.z()), Slag.SIDE, seconds)
					.putVec4(Math.floorMod(map.origin[0], 1024), Math.floorMod(map.origin[1], 1024), (float) view.y(), 0.0f);
		}
		return buffer;
	}

	/** Draws the slag, in a pass with the passes' own depth attached. */
	static void draw(RenderPass pass, GpuBuffer globals, GpuTextureView scene, GpuTextureView sceneDepth, GpuBuffer slagUniform) {
		pass.setPipeline(RenderSystem.getCompiledPipeline(PIPELINE, pass.activeSubpass()));
		pass.setUniform("WildsGlobals", globals);
		pass.setUniform("SceneSampler", scene, RenderSystem.getSamplerCache().getClampToEdge(FilterMode.LINEAR));
		pass.setUniform("SceneDepthSampler", sceneDepth, RenderSystem.getSamplerCache().getClampToEdge(FilterMode.NEAREST));
		pass.setUniform("SlagMapSampler", view, RenderSystem.getSamplerCache().getClampToEdge(FilterMode.NEAREST));
		pass.setUniform("WildsSlag", slagUniform);
		pass.draw(3, 1, 0, 0);
		framesDrawn++;
	}

	/** After the frame: the uniform's ring moved on. */
	static void rotate() {
		if (uniform != null) {
			uniform.rotate();
		}
	}
}
