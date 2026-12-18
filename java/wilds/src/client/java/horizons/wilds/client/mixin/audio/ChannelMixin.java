package horizons.wilds.client.mixin.audio;

import com.mojang.blaze3d.audio.Channel;
import horizons.wilds.client.audio.Seek;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * The game's sound channel: its OpenAL source for Wilds' echo and air ({@link Seek.Source}), and a voice's starting
 * point in its file applied just before it plays ({@link Seek}). The engine has no way to start a sound part way
 * through, and a bed's read heads start at a random point in the file's first third (sampler.rs).
 */
@Mixin(Channel.class)
public abstract class ChannelMixin implements Seek.Source {
	@Shadow
	@Final
	private int source;

	@Override
	public int wilds$source() {
		return source;
	}

	@Inject(method = "play", at = @At("HEAD"))
	private void wilds$seekBeforePlay(CallbackInfo ci) {
		Seek.beforePlay((Channel) (Object) this, source);
	}
}
