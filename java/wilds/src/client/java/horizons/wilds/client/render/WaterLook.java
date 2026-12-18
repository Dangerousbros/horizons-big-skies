package horizons.wilds.client.render;

import com.mojang.blaze3d.pipeline.RenderPipeline;
import com.mojang.blaze3d.systems.RenderSystem;
import com.mojang.renderpearl.api.commands.RenderPass;
import com.mojang.renderpearl.api.pipeline.BindGroupLayout;
import com.mojang.renderpearl.api.pipeline.ColorTargetState;
import com.mojang.renderpearl.api.pipeline.PrimitiveTopology;
import com.mojang.renderpearl.api.pipeline.UniformType;
import java.util.Optional;
import net.minecraft.resources.Identifier;

/**
 * The water's look: every water pixel the moving surface doesn't draw, over the game's own, in one pass over the
 * picture (render.rs's "Wilds water look" pipeline, data/look.wgsl): running water, still water past the moving
 * surface, the face of a fall and the mist at its foot, and from under the water its surface's underside and the
 * light on the bed. One full-screen triangle; it reads the copy of the picture and the world's depth.
 *
 * <p>How it draws on 26.4 (Q5, docs/java-port.md): after {@code LevelRenderer.render}, into the main colour, with a
 * pipeline of the mod's own ({@code wilds:core/water_look}), compiled on first use.
 */
public final class WaterLook {
	/** The bindings every water pass has: common.glsl's and water.glsl's. */
	static BindGroupLayout layout() {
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
				.build();
	}

	public static final RenderPipeline PIPELINE = RenderPipeline.builder()
			.withLocation(Identifier.fromNamespaceAndPath("wilds", "pipeline/water_look"))
			.withVertexShader(Identifier.fromNamespaceAndPath("wilds", "core/water_look"))
			.withFragmentShader(Identifier.fromNamespaceAndPath("wilds", "core/water_look"))
			.withBindGroupLayout(layout())
			.withPrimitiveTopology(PrimitiveTopology.TRIANGLES)
			.withCull(false)
			// (the colour only, as render.rs's `ColorWrites::COLOR`)
			.withColorTargetState(new ColorTargetState(Optional.empty(), ColorTargetState.WRITE_COLOR))
			.build();

	private static volatile boolean on = true;

	private WaterLook() {
	}

	/**
	 * Whether the look's own pass is drawn (for the gametests: the slag's shows the game's own lava with it off, as
	 * without a far map the look takes a lava top, 8/9 up its block, for the game's water).
	 */
	public static boolean on() {
		return on;
	}

	public static void setOn(boolean value) {
		on = value;
	}

	static void draw(RenderPass pass, Render.Bindings bindings) {
		pass.setPipeline(RenderSystem.getCompiledPipeline(PIPELINE, pass.activeSubpass()));
		bindings.bind(pass);
		pass.draw(3, 1, 0, 0);
	}
}
