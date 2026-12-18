package horizons.wilds.client.render;

import com.mojang.blaze3d.pipeline.RenderPipeline;
import com.mojang.blaze3d.systems.RenderSystem;
import com.mojang.renderpearl.api.commands.RenderPass;
import com.mojang.renderpearl.api.pipeline.ColorTargetState;
import com.mojang.renderpearl.api.pipeline.CompareOp;
import com.mojang.renderpearl.api.pipeline.DepthStencilState;
import com.mojang.renderpearl.api.pipeline.PrimitiveTopology;
import java.util.Optional;
import net.minecraft.resources.Identifier;

/**
 * The still water moving: the sea, lakes and ponds near drawn again over the game's own water as a surface of their
 * own (render.rs's "Wilds sea" pipeline, data/sea.wgsl and mesh.wgsl): a grid of half-block cells over the whole
 * map, made in the vertex shader from the vertex's index (no vertex buffer), each corner raised and moved by the
 * waves. Drawn after {@link WaterLook}, over a depth of the passes' own (reversed, as the world's: cleared to 0,
 * nearer is greater), so its waves sort among themselves.
 *
 * <p>(Named {@code SeaMesh}, not {@code Sea}: {@code Render.Sea} is render.rs's {@code Sea}, what moves the water.)
 */
public final class SeaMesh {
	public static final RenderPipeline PIPELINE = RenderPipeline.builder()
			.withLocation(Identifier.fromNamespaceAndPath("wilds", "pipeline/water_sea"))
			.withVertexShader(Identifier.fromNamespaceAndPath("wilds", "core/water_sea"))
			.withFragmentShader(Identifier.fromNamespaceAndPath("wilds", "core/water_sea"))
			.withBindGroupLayout(WaterLook.layout())
			.withPrimitiveTopology(PrimitiveTopology.TRIANGLES)
			.withCull(false)
			.withDepthStencilState(new DepthStencilState(CompareOp.GREATER_THAN_OR_EQUAL, true))
			.withColorTargetState(new ColorTargetState(Optional.empty(), ColorTargetState.WRITE_COLOR))
			.build();

	private static volatile boolean on = true;

	private SeaMesh() {
	}

	/** Whether the moving surface is drawn (for the gametest: the look alone, without it). */
	public static boolean on() {
		return on;
	}

	public static void setOn(boolean value) {
		on = value;
	}

	/** Draws the grid of {@code cells} by {@code cells} half-block cells (two triangles each). */
	static void draw(RenderPass pass, Render.Bindings bindings, int cells) {
		pass.setPipeline(RenderSystem.getCompiledPipeline(PIPELINE, pass.activeSubpass()));
		bindings.bind(pass);
		pass.draw(cells * cells * 6, 1, 0, 0);
	}
}
