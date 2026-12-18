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
import com.mojang.renderpearl.api.pipeline.ColorTargetState;
import com.mojang.renderpearl.api.pipeline.PrimitiveTopology;
import com.mojang.renderpearl.api.pipeline.RenderPassLayout;
import com.mojang.renderpearl.api.pipeline.UniformType;
import com.mojang.renderpearl.api.textures.FilterMode;
import com.mojang.renderpearl.api.textures.GpuTexture;
import com.mojang.renderpearl.api.textures.GpuTextureView;
import horizons.wilds.client.Compat;
import java.util.Optional;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.MappableRingBuffer;
import net.minecraft.client.renderer.RenderPassLayouts;
import net.minecraft.resources.Identifier;
import org.joml.Vector3f;

/**
 * Wilds' water beside Distant Horizons' far water (James, RC3 and RC4: "Can we simulate the look of our water on the lod
 * water?"). DH draws its far land into the picture past the game's own chunks, its water in a translucent pass of its
 * own. Just before that pass its depth (the land's alone) is copied ({@link #beforeWater}); after it DH's depth holds
 * its water too, so a pixel whose depth came nearer is DH's water. Over those the water's look is drawn as over the
 * game's still water past the map (water_look.fsh's {@code still_water}, compiled with {@code WILDS_FAR}): the same
 * colour, deepening with the water's depth (DH's land under it), the sky mirrored, the night's dark, the wind's waves'
 * light. So the near water runs on into the far water with no seam, and the far water fades to DH's own as drawn (and
 * hazed by Big Skies) over the far half of DH's reach.
 *
 * <p>Where DH draws its water without a pass of its own (its transparency off), the near water instead fades over the
 * last stretch of the game's render distance to the picture as drawn ({@code dh_fade}, common.glsl; RC3). Without DH
 * (or with its rendering off) nothing changes.
 */
public final class DistantWater {
	private static final boolean DH = FabricLoader.getInstance().isModLoaded("distanthorizons");
	private static volatile boolean broken;
	/** For the checks: the far water and the fade left out (the look as it was before RC3), DH or not. */
	public static volatile boolean off;
	/** For the checks: the far water's look left out, the near water's fade (RC3) kept. */
	public static volatile boolean farOff;

	/** DH's frame, from its render events (the render thread). */
	private static volatile Object depthTarget;
	private static volatile boolean zeroToOne, reversed;
	private static volatile float projA, projB, reach;
	/** Render's frames: this one's, when DH last drew, when the opaque copy was made, and the far water last drawn. */
	private static long frame, drawnAt = -1, copiedAt = -1, farAt = -10;
	/** For the checks: frames the far water was drawn; DH's events seen (its water's pass, its frame); and how they
	 * lined up with Render's frames last time. */
	public static volatile long farFrames, waterEvents, frameEvents;
	public static volatile String lastSeen = "nothing yet";

	/** DH's land's depth, copied before its water (a distance-ready R32F of DH's own depth, at its size). */
	private static GpuTexture opaque;
	private static GpuTextureView opaqueView;
	private static GpuTexture wrapped;
	private static GpuTextureView wrappedView;
	private static MappableRingBuffer dhUniform;

	private static final RenderPassLayout COPY_TARGET = RenderPassLayout.simple("Wilds DH land", GpuFormat.R32_FLOAT);

	private static final RenderPipeline COPY = RenderPipeline.builder()
			.withLocation(Identifier.fromNamespaceAndPath("wilds", "pipeline/dh_land"))
			.withVertexShader(Identifier.fromNamespaceAndPath("wilds", "core/flora_light"))
			.withFragmentShader(Identifier.fromNamespaceAndPath("wilds", "core/dh_land"))
			.withBindGroupLayout(BindGroupLayout.builder().withUniform("DhDepthSampler", UniformType.COMBINED_IMAGE_SAMPLER).build())
			.withPrimitiveTopology(PrimitiveTopology.TRIANGLES)
			.withCull(false)
			.withColorTargetState(new ColorTargetState(Optional.empty(), ColorTargetState.WRITE_ALL))
			.build();

	static final RenderPipeline FAR = RenderPipeline.builder()
			.withLocation(Identifier.fromNamespaceAndPath("wilds", "pipeline/water_far"))
			.withVertexShader(Identifier.fromNamespaceAndPath("wilds", "core/water_look"))
			.withFragmentShader(Identifier.fromNamespaceAndPath("wilds", "core/water_look"))
			.withShaderDefine("WILDS_FAR")
			.withBindGroupLayout(farLayout())
			.withPrimitiveTopology(PrimitiveTopology.TRIANGLES)
			.withCull(false)
			.withColorTargetState(new ColorTargetState(Optional.empty(), ColorTargetState.WRITE_COLOR))
			.build();

	private static BindGroupLayout farLayout() {
		return BindGroupLayout.builder()
				.withUniform("WildsGlobals", UniformType.UNIFORM_BUFFER)
				.withUniform("SceneSampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.withUniform("SceneDepthSampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.withUniform("WaterASampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.withUniform("WaterBSampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.withUniform("WildsWater", UniformType.UNIFORM_BUFFER)
				.withUniform("WaterCSampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.withUniform("WaterFarSampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.withUniform("WaterDSampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.withUniform("WildsDh", UniformType.UNIFORM_BUFFER)
				.withUniform("DhDepthSampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.withUniform("DhLandSampler", UniformType.COMBINED_IMAGE_SAMPLER)
				.build();
	}

	private DistantWater() {
	}

	/** At start: DH's render events bound, when DH is installed. */
	public static void init() {
		if (!DH) {
			return;
		}
		try {
			horizons.wilds.client.dh.DhWater.init();
			Compat.LOG.info("[Wilds] Distant Horizons found: its far water takes the water's look");
		} catch (RuntimeException | LinkageError e) {
			broken("Distant Horizons' events unbound: " + e);
		}
	}

	/** Something of DH's could not be read: the far water left as DH draws it, the near water fading into it (RC3). */
	public static void broken(String why) {
		if (!broken) {
			broken = true;
			Compat.LOG.warn("[Wilds] {}: DH's far water keeps its own look", why);
		}
	}

	/**
	 * The game's render distance in blocks while DH draws past it and Wilds' far water isn't drawn over DH's, else 0
	 * (WildsGlobals' {@code eye.w}: the near water's fade into DH's, {@code dh_fade}).
	 */
	public static float fadeTo(Minecraft mc) {
		if (!DH || off) {
			return 0.0f;
		}
		// (the far water drawn in the frames just gone: the near water runs on into it, unfaded)
		if (frame - farAt <= 2) {
			return 0.0f;
		}
		try {
			if (!horizons.wilds.client.dh.DhWater.draws()) {
				return 0.0f;
			}
		} catch (RuntimeException | LinkageError e) {
			broken("Distant Horizons' settings unread: " + e);
			return 0.0f;
		}
		return mc.options.getEffectiveRenderDistance() * 16.0f;
	}

	/** DH's event, on the render thread, before each of its passes: its depth so far, copied (the last before its water's). */
	public static void beforeWater(Object depth) {
		waterEvents++;
		if (broken || off || farOff) {
			return;
		}
		GpuTextureView view = view(depth);
		if (view == null) {
			return;
		}
		GpuDevice device = RenderSystem.getDevice();
		int w = view.getWidth(0), h = view.getHeight(0);
		if (opaque == null || opaque.getWidth(0) != w || opaque.getHeight(0) != h) {
			if (opaque != null) {
				opaqueView.close();
				opaque.close();
			}
			opaque = device.createTexture(() -> "Wilds DH land", GpuTexture.USAGE_RENDER_ATTACHMENT | GpuTexture.USAGE_TEXTURE_BINDING,
					GpuFormat.R32_FLOAT, w, h, 1, 1);
			opaqueView = device.createTextureView(opaque);
		}
		CommandEncoder encoder = device.createCommandEncoder();
		try (RenderPass pass = encoder.createRenderPass(() -> "Wilds DH land", COPY_TARGET, opaqueView, Optional.empty())) {
			pass.setPipeline(RenderSystem.getCompiledPipeline(COPY, pass.activeSubpass()));
			pass.setUniform("DhDepthSampler", view, RenderSystem.getSamplerCache().getClampToEdge(FilterMode.NEAREST));
			pass.draw(3, 1, 0, 0);
		}
		copiedAt = frame;
	}

	/** DH's event, on the render thread, before it lays its picture over the game's: its depth now, and how it runs. */
	public static void drawn(Object depth, boolean depthZeroToOne, boolean depthReversed, float a, float b, float reachBlocks) {
		depthTarget = depth;
		zeroToOne = depthZeroToOne;
		reversed = depthReversed;
		projA = a;
		projB = b;
		reach = reachBlocks;
		drawnAt = frame;
		frameEvents++;
	}

	/** A view of DH's depth target (made again when DH makes a new one), or null if it is of an unknown kind. */
	private static GpuTextureView view(Object t) {
		if (t instanceof GpuTextureView v) {
			return v;
		}
		if (!(t instanceof GpuTexture tex) || tex.isClosed()) {
			return null;
		}
		if (t != wrapped || wrappedView == null) {
			if (wrappedView != null) {
				wrappedView.close();
			}
			wrappedView = RenderSystem.getDevice().createTextureView(tex);
			wrapped = tex;
		}
		return wrappedView;
	}

	/**
	 * Render's water, after the look's pass: DH's far water drawn with the look, if DH drew it this frame in a pass of
	 * its own.
	 */
	static void draw(CommandEncoder encoder, com.mojang.blaze3d.pipeline.RenderTarget main, View view, Render.Bindings bindings, boolean look) {
		lastSeen = "frame " + frame + ", DH's frame at " + drawnAt + ", its land copied at " + copiedAt + ", look " + look + ", broken " + broken;
		try {
			if (look && !broken && !off && !farOff && drawnAt == frame && copiedAt == frame) {
				GpuTextureView dh = view(depthTarget);
				if (dh != null) {
					if (dhUniform == null) {
						dhUniform = new MappableRingBuffer(() -> "Wilds DH", GpuBuffer.USAGE_UNIFORM | GpuBuffer.USAGE_MAP_WRITE, 2 * 16);
					}
					// the view's forward way (camera-relative world): DH's depth is a distance along it
					Vector3f forward = view.invViewProj().transformProject(new Vector3f(0.0f, 0.0f, 0.5f), new Vector3f())
							.sub(view.invViewProj().transformProject(new Vector3f(0.0f, 0.0f, 0.9f), new Vector3f())).normalize();
					try (GpuBufferSlice.MappedView v = dhUniform.currentBuffer().map(false, true)) {
						Std140Builder.intoBuffer(v.data())
								.putVec4(reversed ? 1.0f : 0.0f, zeroToOne ? 1.0f : 0.0f, projA, projB)
								.putVec4(forward.x, forward.y, forward.z, reach);
					}
					try (RenderPass pass = encoder.createRenderPass(() -> "Wilds far water", RenderPassLayouts.COLOR_ONLY,
							main.getColorTextureView(), Optional.empty())) {
						pass.setPipeline(RenderSystem.getCompiledPipeline(FAR, pass.activeSubpass()));
						bindings.bind(pass);
						pass.setUniform("WildsDh", dhUniform.currentBuffer());
						pass.setUniform("DhDepthSampler", dh, RenderSystem.getSamplerCache().getClampToEdge(FilterMode.NEAREST));
						pass.setUniform("DhLandSampler", opaqueView, RenderSystem.getSamplerCache().getClampToEdge(FilterMode.NEAREST));
						pass.draw(3, 1, 0, 0);
					}
					dhUniform.rotate();
					farAt = frame;
					farFrames++;
				}
			}
		} catch (RuntimeException e) {
			broken("Wilds' far water not drawn: " + e);
		}
	}

	/** Render's frame over (DH's events for the next come after this). */
	static void endFrame() {
		frame++;
	}
}
