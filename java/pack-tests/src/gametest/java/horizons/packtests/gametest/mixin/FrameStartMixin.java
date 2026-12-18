package horizons.packtests.gametest.mixin;

import horizons.packtests.gametest.Frames;
import net.minecraft.client.renderer.GameRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** The test's clock: each frame's start. */
@Mixin(GameRenderer.class)
abstract class FrameStartMixin {
	@Inject(method = "render", at = @At("HEAD"))
	private void packTests$frameStart(CallbackInfo ci) {
		Frames.frameStart();
	}
}
