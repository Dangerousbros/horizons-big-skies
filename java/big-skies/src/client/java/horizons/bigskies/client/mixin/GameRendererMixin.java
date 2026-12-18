package horizons.bigskies.client.mixin;

import horizons.bigskies.client.SkiesGlue;
import horizons.bigskies.client.render.SkyPass;
import net.minecraft.client.renderer.GameRenderer;
import org.joml.Matrix4f;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.ModifyArg;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(GameRenderer.class)
abstract class GameRendererMixin {
	/** Each frame, before the level is drawn: the sky's frame (lib.rs {@code frame}: the parameters carried on). */
	@Inject(method = "renderLevel", at = @At("HEAD"))
	private void bigSkies$frame(CallbackInfo ci) {
		SkiesGlue glue = SkiesGlue.get();
		if (glue != null) {
			glue.frame();
		}
	}

	/** The level's projection as the world is drawn with it (the view bob, the hurt tilt and nausea included). */
	@ModifyArg(method = "renderLevel", at = @At(value = "INVOKE",
			target = "Lnet/minecraft/client/renderer/ProjectionMatrixBuffer;getBuffer(Lorg/joml/Matrix4f;)Lcom/mojang/renderpearl/api/buffers/GpuBufferSlice;"))
	private Matrix4f bigSkies$projection(Matrix4f projection) {
		Matrix4f bob = SkyPass.testBob;
		if (bob != null) {
			projection = new Matrix4f(projection).mul(bob);
		}
		SkyPass.captureProjection(projection);
		return projection;
	}
}
