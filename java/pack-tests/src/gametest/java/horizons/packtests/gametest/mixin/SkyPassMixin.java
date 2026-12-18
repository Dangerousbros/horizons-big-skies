package horizons.packtests.gametest.mixin;

import horizons.bigskies.client.render.SkyPass;
import horizons.packtests.gametest.Frames;
import net.minecraft.client.renderer.state.level.CameraRenderState;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Big Skies' sky pass, timed and placed in its frame (its behaviour untouched). */
@Mixin(value = SkyPass.class, remap = false)
abstract class SkyPassMixin {
	@Inject(method = "afterLevel", at = @At("HEAD"))
	private static void packTests$head(CameraRenderState camera, CallbackInfo ci) {
		Frames.skyHead(SkyPass.ran);
	}

	@Inject(method = "afterLevel", at = @At("RETURN"))
	private static void packTests$return(CameraRenderState camera, CallbackInfo ci) {
		Frames.skyReturn(SkyPass.ran);
	}
}
