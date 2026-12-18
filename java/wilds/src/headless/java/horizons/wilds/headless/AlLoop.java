package horizons.wilds.headless;

import horizons.wilds.audio.Audio;
import horizons.wilds.audio.Bank;
import horizons.wilds.audio.Panning;
import horizons.wilds.client.audio.Echo;
import java.nio.ByteBuffer;
import java.nio.FloatBuffer;
import java.nio.IntBuffer;
import java.nio.ShortBuffer;
import java.util.HashMap;
import java.util.Map;
import org.lwjgl.openal.AL;
import org.lwjgl.openal.AL10;
import org.lwjgl.openal.AL11;
import org.lwjgl.openal.ALC;
import org.lwjgl.openal.ALC10;
import org.lwjgl.openal.ALCCapabilities;
import org.lwjgl.openal.SOFTHRTF;
import org.lwjgl.openal.SOFTLoopback;
import org.lwjgl.openal.SOFTOutputLimiter;
import org.lwjgl.system.MemoryUtil;

/**
 * Wilds' voices on OpenAL Soft itself, rendered offline: a loopback device (stereo, 48 kHz, float), its context made
 * with the attributes the game's sound engine asks for ({@code Library.createAttributes}: HRTF off as the game's
 * "Directional Audio" off, the output limiter on), each voice a source as the game's engine sets one up for Wilds
 * ({@code Voice}: relative to the listener, no distance attenuation, placed a quarter turn either side by its pan) with
 * Wilds' own air and echo on it ({@link Echo}, the EFX reverb). Nothing is heard: the samples come back to the check.
 *
 * <p>So the checks can hear what the player hears, where {@link MixSim} hears what the soundscape means: OpenAL's own
 * panning, its EFX filters and reverb, its mixing.
 */
final class AlLoop implements Audio.Voices, AutoCloseable {
	static final int RATE = 48_000;

	private final long device;
	private final long context;
	private final Map<String, Integer> buffers = new HashMap<>();
	private final Map<Long, Integer> sources = new HashMap<>();
	private long ids;
	/** The checks' only: every voice dry (nothing sent to the echo), to tell the echo's share from the rest. */
	boolean dry;
	private FloatBuffer scratch = MemoryUtil.memAllocFloat(2 * 4800);

	private AlLoop(long device, long context) {
		this.device = device;
		this.context = context;
	}

	/** A loopback device with the game's context, or null if this OpenAL has no loopback. */
	static AlLoop open() {
		long device = SOFTLoopback.alcLoopbackOpenDeviceSOFT((ByteBuffer) null);
		if (device == 0) {
			return null;
		}
		ALCCapabilities caps = ALC.createCapabilities(device);
		IntBuffer attr = MemoryUtil.memAllocInt(16);
		attr.put(SOFTLoopback.ALC_FORMAT_CHANNELS_SOFT).put(SOFTLoopback.ALC_STEREO_SOFT)
				.put(SOFTLoopback.ALC_FORMAT_TYPE_SOFT).put(SOFTLoopback.ALC_FLOAT_SOFT)
				.put(ALC10.ALC_FREQUENCY).put(RATE)
				.put(SOFTHRTF.ALC_HRTF_SOFT).put(ALC10.ALC_FALSE).put(SOFTHRTF.ALC_HRTF_ID_SOFT).put(0)
				.put(SOFTOutputLimiter.ALC_OUTPUT_LIMITER_SOFT).put(ALC10.ALC_TRUE)
				.put(0).flip();
		long context = ALC10.alcCreateContext(device, attr);
		MemoryUtil.memFree(attr);
		if (context == 0) {
			ALC10.alcCloseDevice(device);
			return null;
		}
		ALC10.alcMakeContextCurrent(context);
		AL.createCapabilities(caps);
		return new AlLoop(device, context);
	}

	@Override
	public long start(Bank.Clip clip, double at) {
		int buffer = buffers.computeIfAbsent(clip.name, name -> {
			short[] pcm = MixSim.Pcm.of(name);
			ShortBuffer b = MemoryUtil.memAllocShort(pcm.length);
			b.put(pcm).flip();
			int id = AL10.alGenBuffers();
			AL10.alBufferData(id, AL10.AL_FORMAT_MONO16, b, Math.round(clip.rate));
			MemoryUtil.memFree(b);
			return id;
		});
		int s = AL10.alGenSources();
		AL10.alSourcei(s, AL10.AL_BUFFER, buffer);
		AL10.alSourcei(s, AL10.AL_LOOPING, AL10.AL_FALSE);
		AL10.alSourcei(s, AL10.AL_SOURCE_RELATIVE, AL10.AL_TRUE);
		// (the game's Channel.disableAttenuation: AL_DISTANCE_MODEL, AL_NONE)
		AL10.alSourcei(s, 0xD000, AL10.AL_NONE);
		AL10.alSourcef(s, AL10.AL_GAIN, 0.0f);
		AL10.alSource3f(s, AL10.AL_POSITION, 0.0f, 0.0f, -1.0f);
		AL10.alSourcef(s, AL11.AL_SEC_OFFSET, (float) Math.max(at, 0.0));
		AL10.alSourcePlay(s);
		sources.put(++ids, s);
		return ids;
	}

	@Override
	public void set(long voice, float gain, float pitch, float pan, float air, float send) {
		Integer s = sources.get(voice);
		if (s == null) {
			return;
		}
		// (as Voice.set)
		Panning.Placed at = Panning.engine(pan);
		AL10.alSourcef(s, AL10.AL_GAIN, Math.clamp(gain * at.gain(), 0.0f, 1.0f));
		AL10.alSourcef(s, AL10.AL_PITCH, Math.clamp(pitch, 0.5f, 2.0f));
		double angle = at.angle();
		AL10.alSource3f(s, AL10.AL_POSITION, (float) Math.sin(angle), 0.0f, (float) -Math.cos(angle));
		Echo.apply(s, air, dry ? 0.0f : send / at.gain());
	}

	@Override
	public void stop(long voice) {
		Integer s = sources.remove(voice);
		if (s != null) {
			AL10.alSourceStop(s);
			AL10.alDeleteSources(s);
		}
	}

	@Override
	public boolean playing(long voice) {
		Integer s = sources.get(voice);
		return s != null && AL10.alGetSourcei(s, AL10.AL_SOURCE_STATE) != AL10.AL_STOPPED;
	}

	@Override
	public double heard(long voice) {
		Integer s = sources.get(voice);
		return s == null ? Double.NaN : AL10.alGetSourcef(s, AL11.AL_SEC_OFFSET);
	}

	@Override
	public void room(float scale, float ring, float dark, float pre) {
		Echo.setRoom(scale, ring, dark, pre);
		Echo.ready();
	}

	@Override
	public void stopAll() {
		for (long v : sources.keySet().toArray(new Long[0])) {
			stop(v);
		}
	}

	/** Renders {@code frames} frames into {@code out} (left and right by turns) from frame {@code at}. */
	void render(float[] out, int at, int frames) {
		if (scratch.capacity() < 2 * frames) {
			MemoryUtil.memFree(scratch);
			scratch = MemoryUtil.memAllocFloat(2 * frames);
		}
		scratch.clear().limit(2 * frames);
		SOFTLoopback.alcRenderSamplesSOFT(device, scratch, frames);
		scratch.get(0, out, 2 * at, 2 * frames);
	}

	@Override
	public void close() {
		stopAll();
		for (int b : buffers.values()) {
			AL10.alDeleteBuffers(b);
		}
		ALC10.alcMakeContextCurrent(0);
		ALC10.alcDestroyContext(context);
		ALC10.alcCloseDevice(device);
		MemoryUtil.memFree(scratch);
	}
}
