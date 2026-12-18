package horizons.wilds.client.render;

import com.mojang.blaze3d.pipeline.RenderPipeline;
import com.mojang.blaze3d.systems.RenderSystem;
import com.mojang.renderpearl.api.GpuFormat;
import com.mojang.renderpearl.api.buffers.GpuBuffer;
import com.mojang.renderpearl.api.commands.CommandEncoder;
import com.mojang.renderpearl.api.commands.RenderPass;
import com.mojang.renderpearl.api.device.GpuDevice;
import com.mojang.renderpearl.api.pipeline.BindGroupLayout;
import com.mojang.renderpearl.api.pipeline.ColorTargetState;
import com.mojang.renderpearl.api.pipeline.CompareOp;
import com.mojang.renderpearl.api.pipeline.DepthStencilState;
import com.mojang.renderpearl.api.pipeline.PrimitiveTopology;
import com.mojang.renderpearl.api.pipeline.RenderPassLayout;
import com.mojang.renderpearl.api.pipeline.UniformType;
import com.mojang.renderpearl.api.textures.FilterMode;
import com.mojang.renderpearl.api.textures.GpuSampler;
import com.mojang.renderpearl.api.textures.GpuTexture;
import com.mojang.renderpearl.api.textures.GpuTextureView;
import horizons.wilds.Wilds;
import horizons.wilds.env.Habitat;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;
import java.util.List;
import java.util.Optional;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.texture.TextureAtlas;
import net.minecraft.client.renderer.texture.TextureAtlasSprite;
import net.minecraft.data.AtlasIds;
import net.minecraft.resources.Identifier;
import org.joml.Vector4f;

/**
 * The undergrowth: every plant two crossed quads of the game's own block textures (the player's resource packs
 * included), bending in the wind, lit by the ground it stands on (render.rs's "Wilds undergrowth" pipeline and its
 * "Wilds undergrowth light" compute pass, data/flora.wgsl and data/light.wgsl; the {@code Plant} instances, their
 * upload and their part of {@code Gpu::draw}).
 *
 * <p>How it draws on 26.4:
 * <ul>
 *   <li>render.rs's instance buffer is an {@code RGBA32_FLOAT} texture, {@link #PER_ROW} plants a row, five texels a
 *   plant: {@code at}; the tint and its sway; the ground and the texture's height in texels; {@code more}; and the
 *   sprite's corners in the block atlas. The atlas stands in for render.rs's block texture array (Horizon's sprites
 *   were layers of one; Java's are places in one texture), so the plant's species finds its sprite here.</li>
 *   <li>The light on each plant's ground (light.wgsl) was a compute pass writing a storage buffer kept between frames.
 *   26.4's pipelines have no compute: here it is a pass drawing into a texture of a texel a plant (the same rows), the
 *   reading before read from the other of two such textures, swapped each frame. Both are cleared when the plants
 *   change, as render.rs cleared its buffer.</li>
 *   <li>The plants: twelve corners a plant read by {@code texelFetch} from the vertex's index (no vertex buffer),
 *   drawn opaque (cut where the texture is clear), depth-tested and written against the passes' own depth, so the
 *   plants sort among themselves, and kept off what the world shows nearer by its depth, read in the shader.</li>
 * </ul>
 */
public final class FloraPass {
	/** Plants a row of the plants' texture (five texels each) and of the light's (one each). */
	public static final int PER_ROW = 64;
	/** Texels a plant in the plants' texture. */
	public static final int TEXELS = 5;

	static BindGroupLayout layout() {
		return BindGroupLayout.builder()
				.withUniform("WildsGlobals", UniformType.UNIFORM_BUFFER)
				.withUniform("SceneSampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.withUniform("SceneDepthSampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.withUniform("PlantsSampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.withUniform("LightSampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.withUniform("AtlasSampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.build();
	}

	static BindGroupLayout lightLayout() {
		return BindGroupLayout.builder()
				.withUniform("WildsGlobals", UniformType.UNIFORM_BUFFER)
				.withUniform("SceneSampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.withUniform("SceneDepthSampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.withUniform("PlantsSampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.withUniform("LightBeforeSampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.build();
	}

	public static final RenderPipeline PIPELINE = RenderPipeline.builder()
			.withLocation(Identifier.fromNamespaceAndPath("wilds", "pipeline/flora"))
			.withVertexShader(Identifier.fromNamespaceAndPath("wilds", "core/flora"))
			.withFragmentShader(Identifier.fromNamespaceAndPath("wilds", "core/flora"))
			.withBindGroupLayout(layout())
			.withPrimitiveTopology(PrimitiveTopology.TRIANGLES)
			.withCull(false)
			// (reversed, as the world's is: nearer is greater; written, so the plants sort among themselves)
			.withDepthStencilState(new DepthStencilState(CompareOp.GREATER_THAN_OR_EQUAL, true))
			// (opaque, cut where the texture is clear; the colour only, as render.rs's `ColorWrites::COLOR`)
			.withColorTargetState(new ColorTargetState(Optional.empty(), ColorTargetState.WRITE_COLOR))
			.build();

	/** The light's own target: a texel a plant, four floats each. */
	static final RenderPassLayout LIGHT_TARGET = RenderPassLayout.simple("Wilds undergrowth light", GpuFormat.RGBA32_FLOAT, new GpuFormat[0]);

	public static final RenderPipeline LIGHT_PIPELINE = RenderPipeline.builder()
			.withLocation(Identifier.fromNamespaceAndPath("wilds", "pipeline/flora_light"))
			.withVertexShader(Identifier.fromNamespaceAndPath("wilds", "core/flora_light"))
			.withFragmentShader(Identifier.fromNamespaceAndPath("wilds", "core/flora_light"))
			.withBindGroupLayout(lightLayout())
			.withPrimitiveTopology(PrimitiveTopology.TRIANGLES)
			.withCull(false)
			.withColorTargetState(new ColorTargetState(Optional.empty(), ColorTargetState.WRITE_ALL))
			.build();

	private static volatile boolean on = true;
	private static GpuTexture plantsTexture;
	private static GpuTextureView plantsView;
	private static final GpuTexture[] lights = new GpuTexture[2];
	private static final GpuTextureView[] lightViews = new GpuTextureView[2];
	/** The light texture written this frame (the other holds the last frame's). */
	private static int current;
	private static int rows;
	private static ByteBuffer data;
	/** The plants' version as last uploaded, and how many of them are drawn. */
	private static long version = -1;
	private static int count;
	/** The atlas uploaded with, its view and sampler for this frame. */
	private static GpuTextureView atlasView;
	private static GpuSampler atlasSampler;
	private static volatile int drawn;
	private static volatile long framesDrawn;

	private FloraPass() {
	}

	/** Whether the undergrowth is drawn (for the gametest: the picture with it and without). */
	public static boolean on() {
		return on;
	}

	public static void setOn(boolean value) {
		on = value;
	}

	/** Plants drawn in the last frame drawn, and the frames they were drawn in. */
	public static int drawn() {
		return drawn;
	}

	public static long framesDrawn() {
		return framesDrawn;
	}

	/**
	 * The undergrowth of {@code frame} uploaded when it has changed (render.rs: "the latest undergrowth"), and the block
	 * atlas found. Outside any render pass. The plants to draw this frame (0: none, or none drawn).
	 */
	static int upload(CommandEncoder encoder, Render.Frame frame) {
		drawn = 0;
		if (!on) {
			return 0;
		}
		TextureAtlas atlas;
		try {
			atlas = Minecraft.getInstance().getAtlasManager().getAtlasOrThrow(AtlasIds.BLOCKS);
		} catch (RuntimeException e) {
			// (no block textures yet: none drawn, as render.rs drew none without its sprites)
			return 0;
		}
		atlasView = atlas.getTexture().textureView();
		atlasSampler = atlas.getTexture().sampler();
		if (version != frame.plantsVersion) {
			write(encoder, frame.plants, atlas);
			version = frame.plantsVersion;
		}
		return count;
	}

	private static void write(CommandEncoder encoder, List<Wilds.Plant> plants, TextureAtlas atlas) {
		// each species' sprite in the atlas (render.rs's layers: a species without one is left out)
		float[][] rects = new float[Habitat.SPECIES.length][];
		TextureAtlasSprite missing = atlas.missingSprite();
		for (int s = 0; s < rects.length; s++) {
			TextureAtlasSprite sprite = atlas.getSprite(Identifier.withDefaultNamespace(Habitat.SPECIES[s].texture()));
			if (sprite != null && sprite != missing) {
				rects[s] = new float[] {sprite.getU0(), sprite.getV0(), sprite.getU1(), sprite.getV1(), sprite.contents().height()};
			}
		}
		int n = Math.min(plants.size(), Wilds.MAX_PLANTS);
		count = 0;
		if (n == 0) {
			return;
		}
		int need = (n + PER_ROW - 1) / PER_ROW;
		GpuDevice device = RenderSystem.getDevice();
		if (plantsTexture == null || rows < need) {
			if (plantsTexture != null) {
				plantsView.close();
				plantsTexture.close();
				for (int k = 0; k < 2; k++) {
					lightViews[k].close();
					lights[k].close();
				}
			}
			rows = Math.max(Integer.highestOneBit(need - 1) << 1, 4);
			int h = rows;
			plantsTexture = device.createTexture(() -> "Wilds undergrowth " + h, GpuTexture.USAGE_COPY_DST | GpuTexture.USAGE_TEXTURE_BINDING,
					GpuFormat.RGBA32_FLOAT, PER_ROW * TEXELS, h, 1, 1);
			plantsView = device.createTextureView(plantsTexture);
			for (int k = 0; k < 2; k++) {
				int which = k;
				lights[k] = device.createTexture(() -> "Wilds undergrowth light " + which,
						GpuTexture.USAGE_RENDER_ATTACHMENT | GpuTexture.USAGE_TEXTURE_BINDING | GpuTexture.USAGE_COPY_DST,
						GpuFormat.RGBA32_FLOAT, PER_ROW, h, 1, 1);
				lightViews[k] = device.createTextureView(lights[k]);
			}
			data = ByteBuffer.allocateDirect(PER_ROW * TEXELS * 16 * h).order(ByteOrder.nativeOrder());
		}
		data.clear();
		FloatBuffer f = data.asFloatBuffer();
		for (int i = 0; i < n; i++) {
			Wilds.Plant p = plants.get(i);
			float[] rect = rects[Math.clamp((int) p.more()[0], 0, rects.length - 1)];
			if (rect == null) {
				continue;
			}
			int t = p.tint(), g = p.ground();
			f.put(p.at());
			f.put(unorm(t)).put(unorm(t >>> 8)).put(unorm(t >>> 16)).put(unorm(t >>> 24));
			f.put(unorm(g)).put(unorm(g >>> 8)).put(unorm(g >>> 16)).put(rect[4]);
			f.put(p.more());
			f.put(rect[0]).put(rect[1]).put(rect[2]).put(rect[3]);
			count++;
		}
		int used = (count + PER_ROW - 1) / PER_ROW;
		for (int i = count; i < used * PER_ROW; i++) {
			f.put(new float[TEXELS * 4]);
		}
		if (count > 0) {
			data.limit(used * PER_ROW * TEXELS * 16);
			encoder.writeToTexture(plantsTexture, data, 0, 0, 0, 0, PER_ROW * TEXELS, used);
		}
		// (other plants now: their light is read afresh)
		for (GpuTexture l : lights) {
			encoder.clearColorTexture(l, new Vector4f(0.0f));
		}
	}

	/** A byte of a packed [u8; 4] as render.rs's {@code Unorm8x4} read it, 0 to 1. */
	private static float unorm(int v) {
		return (v & 255) / 255.0f;
	}

	/**
	 * The light on every plant's ground, read off the picture before anything is drawn over it (render.rs's compute
	 * pass, light.wgsl): into this frame's light texture from the last frame's.
	 */
	static void light(CommandEncoder encoder, GpuBuffer globals, GpuTextureView scene, GpuTextureView sceneDepth, int n) {
		current ^= 1;
		GpuTextureView before = lightViews[current ^ 1];
		try (RenderPass pass = encoder.createRenderPass(() -> "Wilds undergrowth light", LIGHT_TARGET, lightViews[current], Optional.empty())) {
			pass.setPipeline(RenderSystem.getCompiledPipeline(LIGHT_PIPELINE, pass.activeSubpass()));
			pass.setUniform("WildsGlobals", globals);
			pass.setUniform("SceneSampler", scene, RenderSystem.getSamplerCache().getClampToEdge(FilterMode.LINEAR));
			pass.setUniform("SceneDepthSampler", sceneDepth, RenderSystem.getSamplerCache().getClampToEdge(FilterMode.NEAREST));
			pass.setUniform("PlantsSampler", plantsView, RenderSystem.getSamplerCache().getClampToEdge(FilterMode.NEAREST));
			pass.setUniform("LightBeforeSampler", before, RenderSystem.getSamplerCache().getClampToEdge(FilterMode.NEAREST));
			// (the whole texture: a texel past the plants keeps what it had)
			pass.draw(3, 1, 0, 0);
		}
	}

	/** Draws the {@code n} plants uploaded, in a pass with the passes' own depth attached. */
	static void draw(RenderPass pass, GpuBuffer globals, GpuTextureView scene, GpuTextureView sceneDepth, int n) {
		pass.setPipeline(RenderSystem.getCompiledPipeline(PIPELINE, pass.activeSubpass()));
		pass.setUniform("WildsGlobals", globals);
		pass.setUniform("SceneSampler", scene, RenderSystem.getSamplerCache().getClampToEdge(FilterMode.LINEAR));
		pass.setUniform("SceneDepthSampler", sceneDepth, RenderSystem.getSamplerCache().getClampToEdge(FilterMode.NEAREST));
		pass.setUniform("PlantsSampler", plantsView, RenderSystem.getSamplerCache().getClampToEdge(FilterMode.NEAREST));
		pass.setUniform("LightSampler", lightViews[current], RenderSystem.getSamplerCache().getClampToEdge(FilterMode.NEAREST));
		pass.setUniform("AtlasSampler", atlasView, atlasSampler);
		pass.draw(n * 12, 1, 0, 0);
		drawn = n;
		framesDrawn++;
	}
}
