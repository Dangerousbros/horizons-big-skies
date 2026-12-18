package horizons.bigskies.client.mixin;

import com.mojang.blaze3d.resource.GraphicsResourceAllocator;
import com.mojang.renderpearl.api.buffers.GpuBufferSlice;
import horizons.bigskies.client.render.SkyPass;
import net.minecraft.client.renderer.LevelRenderer;
import net.minecraft.client.renderer.state.level.CameraRenderState;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * The sky's pass, once the level's frame graph has run: the world (terrain, entities, water, particles) is in the main
 * target with its depth, and the hand and the HUD are not drawn yet. Horizon's {@code native_world_drawn} hook
 * (skies/native/post.rs {@code draw}). Priority 900, so the sky is drawn before another mod's pass at this point
 * (Wilds' water and motes go over it).
 */
@Mixin(value = LevelRenderer.class, priority = 900)
abstract class LevelRendererMixin {
	@Inject(method = "render", at = @At(value = "INVOKE",
			target = "Lcom/mojang/blaze3d/framegraph/FrameGraphBuilder;execute(Lcom/mojang/blaze3d/resource/GraphicsResourceAllocator;Lcom/mojang/blaze3d/framegraph/FrameGraphBuilder$Inspector;)V",
			shift = At.Shift.AFTER))
	private void bigSkies$afterLevel(GraphicsResourceAllocator allocator, boolean renderOutline, CameraRenderState camera,
			GpuBufferSlice fog, boolean consistentDepth, CallbackInfo ci) {
		SkyPass.afterLevel(camera);
	}
}
