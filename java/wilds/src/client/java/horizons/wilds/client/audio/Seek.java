package horizons.wilds.client.audio;

import com.mojang.blaze3d.audio.Channel;
import java.util.Map;
import java.util.WeakHashMap;
import org.lwjgl.openal.AL10;
import org.lwjgl.openal.AL11;

/**
 * A voice started part way through its file (sampler.rs: a bed's read heads start at a random point in the file's
 * first third). The game's engine can't do this, so it is done on the engine's own channel, on the sound thread:
 *
 * <ul>
 *   <li>A Wilds voice's channel is armed with its starting point ({@link #arm}) as soon as the engine has made it. A
 *   static sound's buffer is decoded on the game's loader thread, and attached and played on the sound thread when it
 *   is ready: if that has happened already (the file was decoded before), the point is set now (OpenAL's
 *   {@code AL_SEC_OFFSET} moves a playing source), a millisecond or so after it started, while it is still silent
 *   (every voice starts at gain 0 on its way in: an incoming head's crossing starts at sin 0).</li>
 *   <li>Otherwise it is kept, and set by {@code ChannelMixin} just before the channel plays, so the voice starts
 *   there.</li>
 * </ul>
 *
 * <p>Only the sound thread touches this (the engine's executor runs every channel action), so it needs no lock.
 */
public final class Seek {
	private Seek() {
	}

	/** The OpenAL source of a channel (ChannelMixin). */
	public interface Source {
		int wilds$source();
	}

	private static final Map<Channel, Float> PENDING = new WeakHashMap<>();

	/** On the sound thread: start {@code channel} (its OpenAL {@code source}) at {@code seconds} into its file. */
	public static void arm(Channel channel, int source, float seconds) {
		if (AL10.alGetSourcei(source, AL10.AL_BUFFER) != 0) {
			set(source, seconds);
		} else {
			PENDING.put(channel, seconds);
		}
	}

	/** ChannelMixin, on the sound thread: the channel is about to play. */
	public static void beforePlay(Channel channel, int source) {
		if (PENDING.isEmpty()) {
			return;
		}
		Float seconds = PENDING.remove(channel);
		if (seconds != null) {
			set(source, seconds);
		}
	}

	private static void set(int source, float seconds) {
		if (seconds > 0.0f) {
			AL10.alSourcef(source, AL11.AL_SEC_OFFSET, seconds);
			// (a point past the buffer's end is refused: it plays from the start)
			AL10.alGetError();
		}
	}
}
