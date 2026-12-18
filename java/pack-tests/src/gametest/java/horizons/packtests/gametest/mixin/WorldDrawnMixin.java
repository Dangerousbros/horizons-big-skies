package horizons.packtests.gametest.mixin;

import horizons.packtests.gametest.Frames;
import horizons.wilds.client.render.WorldDrawn;
import net.minecraft.client.renderer.state.level.CameraRenderState;
import org.joml.Matrix4f;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Wilds' passes over the world, timed whole (its frame step and its passes) and placed in their frame. */
@Mixin(value = WorldDrawn.class, remap = false)
abstract class WorldDrawnMixin {
	@Inject(method = "frame", at = @At("HEAD"))
	private static void packTests$head(CameraRenderState camera, Matrix4f projection, CallbackInfo ci) {
		Frames.wildsHead(WorldDrawn.frames());
	}

	@Inject(method = "frame", at = @At("RETURN"))
	private static void packTests$return(CameraRenderState camera, Matrix4f projection, CallbackInfo ci) {
		Frames.wildsReturn(WorldDrawn.frames());
	}
}
