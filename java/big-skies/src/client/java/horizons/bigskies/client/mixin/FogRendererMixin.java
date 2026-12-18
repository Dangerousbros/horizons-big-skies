package horizons.bigskies.client.mixin;

import horizons.bigskies.client.render.SkyPass;
import net.minecraft.client.Camera;
import net.minecraft.client.DeltaTracker;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.renderer.fog.FogData;
import net.minecraft.client.renderer.fog.FogRenderer;
import net.minecraft.world.effect.MobEffects;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.level.material.FogType;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/**
 * Vanilla's fog is not laid over the world while the sky's pass draws (glue.rs turns Horizon's fog off, and Horizon's
 * {@code clear_distance_fog} then clears both the air fog and the render-distance fog): the pass draws the haze, the
 * rain's murk and the valley fog itself, and melts the world's far edge into the land and sky beyond it (skies.wgsl,
 * {@code fade}), so vanilla's would make two. Under water or lava, in powder snow, blind or in the darkness, and under
 * a boss's world fog, vanilla's fog stays, as on Horizon.
 */
@Mixin(FogRenderer.class)
abstract class FogRendererMixin {
	@Inject(method = "setupFog", at = @At("RETURN"))
	private void bigSkies$fog(Camera camera, int renderDistanceInChunks, DeltaTracker deltaTracker, float darkenWorldAmount,
			ClientLevel level, boolean shouldCreateBossFog, CallbackInfoReturnable<FogData> cir) {
		// the frame's fog colour, for the pass (post.rs capture)
		SkyPass.fogColor.set(cir.getReturnValue().color);
		if (!SkyPass.live() || camera.getFogType() != FogType.NONE) {
			return;
		}
		if (camera.entity() instanceof LivingEntity e && (e.hasEffect(MobEffects.BLINDNESS) || e.hasEffect(MobEffects.DARKNESS))) {
			return;
		}
		if (shouldCreateBossFog) {
			return;
		}
		FogData fog = cir.getReturnValue();
		fog.renderDistanceStart = 1.0e9f;
		fog.renderDistanceEnd = 2.0e9f;
		fog.environmentalStart = 1.0e9f;
		fog.environmentalEnd = 2.0e9f;
	}
}
