package horizons.wilds.client.mixin.sodium;

import com.llamalad7.mixinextras.injector.ModifyExpressionValue;
import horizons.wilds.client.PlantKinds;
import net.caffeinemc.mods.sodium.client.render.chunk.compile.pipeline.BlockRenderer;
import net.caffeinemc.mods.sodium.client.render.model.AbstractBlockRenderContext;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

/**
 * Sodium's chunk mesher. When it writes a block's quad, the quad's material bits (one byte per vertex, of which
 * Sodium uses bits 0-2) get Wilds' plant kind and stiffness in bits 3-7. The vertices themselves are not moved here:
 * the motion is all in the vertex shader, so the mesh is built once and never rebuilt for the wind.
 *
 * <p>Depends on: {@code BlockRenderer.bufferQuad(MutableQuadViewImpl, float[], Material)} calling
 * {@code Material.bits()}, and {@code AbstractBlockRenderContext.state}.
 */
@Mixin(BlockRenderer.class)
abstract class BlockRendererMixin extends AbstractBlockRenderContext {
	@ModifyExpressionValue(method = "bufferQuad", at = @At(value = "INVOKE",
			target = "Lnet/caffeinemc/mods/sodium/client/render/chunk/terrain/material/Material;bits()I"))
	private int wilds$tagPlants(int bits) {
		return bits | PlantKinds.bits(this.state);
	}
}
