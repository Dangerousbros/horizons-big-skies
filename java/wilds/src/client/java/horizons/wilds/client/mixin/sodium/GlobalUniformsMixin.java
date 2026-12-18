package horizons.wilds.client.mixin.sodium;

import com.llamalad7.mixinextras.sugar.Share;
import com.llamalad7.mixinextras.sugar.ref.LocalIntRef;
import horizons.wilds.client.WildsUniforms;
import java.nio.ByteBuffer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/**
 * Sodium's terrain uniform block (a record written into a 256-byte slot of a ring buffer; Sodium's fields fill 200
 * bytes of it). Wilds writes its three vec4s into bytes 208 to 255, matching the members ShaderPatcher adds to
 * {@code u_Globals}.
 *
 * <p>The storage reuses last frame's slot when the record is equal to last frame's (camera and fog unchanged); the
 * wind's clock is not in the record, so while the wind is on the record never counts as equal.
 *
 * <p>Depends on: the record {@code UniformBufferManager$GlobalUniforms}, its {@code write(ByteBuffer)} and
 * {@code equals(Object)}, and {@code UniformBufferManager.GLOBAL_UNIFORM_SIZE} being at least 256.
 */
@Mixin(targets = "net.caffeinemc.mods.sodium.client.render.chunk.UniformBufferManager$GlobalUniforms")
abstract class GlobalUniformsMixin {
	@Inject(method = "write", at = @At("HEAD"))
	private void wilds$start(ByteBuffer buffer, CallbackInfo ci, @Share("start") LocalIntRef start) {
		start.set(buffer.position());
	}

	@Inject(method = "write", at = @At("RETURN"))
	private void wilds$write(ByteBuffer buffer, CallbackInfo ci, @Share("start") LocalIntRef start) {
		WildsUniforms.write(buffer, start.get());
	}

	@Inject(method = "equals", at = @At("HEAD"), cancellable = true)
	private void wilds$neverStale(Object other, CallbackInfoReturnable<Boolean> cir) {
		if (WildsUniforms.live()) {
			cir.setReturnValue(false);
		}
	}
}
