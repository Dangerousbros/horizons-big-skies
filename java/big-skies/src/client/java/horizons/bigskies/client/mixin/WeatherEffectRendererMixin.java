package horizons.bigskies.client.mixin;

import horizons.bigskies.client.render.SkyPass;
import net.minecraft.client.renderer.WeatherEffectRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * Vanilla's rain and snow are not drawn while the sky's pass draws its own (glue.rs turned Horizon's weather drawing
 * off): the pass draws the rain close by, stopping at each column's roof, and the shafts in the distance. Vanilla's
 * weather itself still runs (its sound, its splashes, the snow it lays), kept in step with the sky overhead.
 */
@Mixin(WeatherEffectRenderer.class)
abstract class WeatherEffectRendererMixin {
	@Inject(method = "render", at = @At("HEAD"), cancellable = true)
	private void bigSkies$skip(CallbackInfo ci) {
		if (SkyPass.live()) {
			ci.cancel();
		}
	}
}
