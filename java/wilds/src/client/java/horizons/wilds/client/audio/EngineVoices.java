package horizons.wilds.client.audio;

import horizons.wilds.audio.Audio;
import horizons.wilds.audio.Bank;
import horizons.wilds.client.mixin.audio.SoundEngineAccessor;
import horizons.wilds.client.mixin.audio.SoundManagerAccessor;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import net.minecraft.client.Minecraft;
import net.minecraft.client.sounds.ChannelAccess;
import net.minecraft.client.sounds.SoundEngine;
import net.minecraft.client.sounds.SoundManager;
import org.lwjgl.openal.AL10;
import org.lwjgl.openal.AL11;

/**
 * Wilds' voices ({@link Audio.Voices}) on the game's sound engine. Called on the game's thread, once a tick:
 *
 * <ol>
 *   <li>the soundscape starts, sets and stops voices ({@link #start}, {@link #set}, {@link #stop});</li>
 *   <li>{@link #flush} then plays the new ones with what was set (so a one-shot's first moment is never at gain 0),
 *   and for every voice sends the engine's sound thread its air and echo ({@link Echo}) and reads back where it is in
 *   its file ({@link #heard}).</li>
 * </ol>
 *
 * <p>The beds are static sounds (the whole file decoded into an OpenAL buffer, cached by the engine), not streams: the
 * engine has at most 8 streaming channels for everything (music and records too), fewer than Wilds' beds need at
 * once, a bed's two heads and their crossings counted; it can't start a stream part way through; and its streams can't
 * be read from a custom source in 26.4 ({@code SoundInstance.getStream} is gone). Static sounds have some 247
 * channels, start anywhere ({@link Seek}) and report where they are.
 */
public final class EngineVoices implements Audio.Voices {
	private final Map<Long, Voice> voices = new HashMap<>();
	private final List<Voice> fresh = new ArrayList<>();
	private long ids;

	private static SoundManager sounds() {
		return Minecraft.getInstance().getSoundManager();
	}

	@Override
	public long start(Bank.Clip clip, double at) {
		long id = ++ids;
		Voice v = new Voice(id, clip, Math.clamp(at, 0.0, Math.max(clip.seconds - 0.05, 0.0)));
		voices.put(id, v);
		fresh.add(v);
		return id;
	}

	@Override
	public void set(long voice, float gain, float pitch, float pan, float air, float send) {
		Voice v = voices.get(voice);
		if (v != null) {
			v.set(gain, pitch, pan, air, send);
		}
	}

	@Override
	public void stop(long voice) {
		Voice v = voices.remove(voice);
		if (v != null) {
			v.stopped = true;
			if (v.started) {
				sounds().stop(v);
			}
			fresh.remove(v);
		}
	}

	@Override
	public boolean playing(long voice) {
		Voice v = voices.get(voice);
		if (v == null || v.dead || v.stopped || v.ended) {
			return false;
		}
		return !v.started || sounds().isActive(v);
	}

	@Override
	public double heard(long voice) {
		Voice v = voices.get(voice);
		return v == null ? Double.NaN : v.heard;
	}

	@Override
	public void room(float scale, float ring, float dark, float pre) {
		Echo.setRoom(scale, ring, dark, pre);
	}

	@Override
	public void stopAll() {
		for (Voice v : voices.values()) {
			v.stopped = true;
			if (v.started) {
				sounds().stop(v);
			}
		}
		voices.clear();
		fresh.clear();
	}

	/** How many voices are playing (for {@code /wilds sound status}). */
	public int count() {
		return voices.size();
	}

	/** After the tick's mix: the new voices play, and every voice's air, echo and place in its file go to and fro. */
	public void flush() {
		SoundManager sm = sounds();
		SoundEngine engine = ((SoundManagerAccessor) sm).wilds$soundEngine();
		Map<?, ChannelAccess.ChannelHandle> channels = ((SoundEngineAccessor) engine).wilds$instanceToChannel();
		for (Voice v : fresh) {
			v.started = true;
			switch (sm.play(v)) {
				case NOT_STARTED -> v.dead = true;
				default -> {
					v.handle = channels.get(v);
					if (v.handle == null) {
						v.dead = true;
					} else if (v.at > 0.0f) {
						float at = v.at;
						v.handle.execute(channel -> Seek.arm(channel, ((Seek.Source) channel).wilds$source(), at));
					}
				}
			}
		}
		fresh.clear();
		for (Iterator<Voice> it = voices.values().iterator(); it.hasNext(); ) {
			Voice v = it.next();
			if (v.dead || v.ended) {
				it.remove();
				continue;
			}
			if (v.handle == null) {
				continue;
			}
			float air = v.air, send = v.send;
			v.handle.execute(channel -> {
				int source = ((Seek.Source) channel).wilds$source();
				int state = AL10.alGetSourcei(source, AL10.AL_SOURCE_STATE);
				if (state == AL10.AL_PLAYING || state == AL10.AL_PAUSED) {
					v.heard = AL10.alGetSourcef(source, AL11.AL_SEC_OFFSET);
				} else if (state == AL10.AL_STOPPED) {
					v.ended = true;
				}
				Echo.apply(source, air, send);
			});
		}
	}
}
