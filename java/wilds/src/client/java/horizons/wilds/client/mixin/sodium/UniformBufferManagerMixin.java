package horizons.wilds.client.mixin.sodium;

import horizons.wilds.Wind;
import horizons.wilds.client.WildsUniforms;
import net.caffeinemc.mods.sodium.client.render.chunk.ChunkRenderMatrices;
import net.caffeinemc.mods.sodium.client.render.chunk.UniformBufferManager;
import net.caffeinemc.mods.sodium.client.render.viewport.CameraTransform;
import net.caffeinemc.mods.sodium.client.util.FogParameters;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * Sodium fills its terrain uniform block once a frame here. Wilds advances the wind's clock and notes the camera
 * Sodium is drawing from (the shader needs world positions for the gusts).
 *
 * <p>Depends on: {@code UniformBufferManager.update(ChunkRenderMatrices, FogParameters, CameraTransform)}.
 */
@Mixin(UniformBufferManager.class)
abstract class UniformBufferManagerMixin {
	@Inject(method = "update", at = @At("HEAD"))
	private void wilds$frame(ChunkRenderMatrices matrices, FogParameters fog, CameraTransform camera, CallbackInfo ci) {
		long now = System.nanoTime();
		Wind.frame(now);
		WildsUniforms.camera(camera.x, camera.y, camera.z);
	}
}
