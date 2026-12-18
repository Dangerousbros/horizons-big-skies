package horizons.wilds.client.mixin;

import com.llamalad7.mixinextras.sugar.Local;
import horizons.wilds.client.render.WorldDrawn;
import net.minecraft.client.renderer.GameRenderer;
import net.minecraft.client.renderer.state.level.CameraRenderState;
import org.joml.Matrix4f;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * Wilds' draw hook, the Java side of Horizon's {@code world_drawn} (render.rs): right after the world has been drawn
 * (terrain, water, entities, particles, sky, clouds and weather: the whole frame graph of {@code LevelRenderer.render}),
 * before the hand and the HUD. The main target then holds the world's colour and depth, as Horizon's hook gives them.
 *
 * <p>A vanilla class: Sodium replaces the chunk renderer inside {@code LevelRenderer}, not this call, so the hook is
 * the same with or without Sodium.
 *
 * <p>Depends on: {@code GameRenderer.renderLevel()}, its call to {@code LevelRenderer.render}, and its local
 * {@code Matrix4f projectionMatrix} (the level's projection with the view bob, as the world was drawn with).
 */
@Mixin(GameRenderer.class)
abstract class GameRendererMixin {
	@Inject(method = "renderLevel", at = @At(value = "INVOKE",
			target = "Lnet/minecraft/client/renderer/LevelRenderer;render(Lcom/mojang/blaze3d/resource/GraphicsResourceAllocator;ZLnet/minecraft/client/renderer/state/level/CameraRenderState;Lcom/mojang/renderpearl/api/buffers/GpuBufferSlice;Z)V",
			shift = At.Shift.AFTER))
	private void wilds$worldDrawn(CallbackInfo ci, @Local CameraRenderState camera, @Local Matrix4f projection) {
		WorldDrawn.frame(camera, projection);
	}
}
