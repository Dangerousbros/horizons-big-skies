package horizons.wilds.client.audio;

import horizons.wilds.audio.Bank;
import horizons.wilds.audio.Panning;
import net.minecraft.client.resources.sounds.AbstractSoundInstance;
import net.minecraft.client.resources.sounds.SoundInstance;
import net.minecraft.client.resources.sounds.TickableSoundInstance;
import net.minecraft.client.sounds.ChannelAccess;
import net.minecraft.resources.Identifier;
import net.minecraft.sounds.SoundSource;

/**
 * One of Wilds' voices as the game's sound engine plays it: a sound instance in the Ambient category, placed relative
 * to the listener (a direction, at no distance: {@link Attenuation#NONE}), whose gain, pitch and place the soundscape
 * sets each tick and the engine reads each tick. It may start silent (a head on its way in starts at gain 0).
 */
final class Voice extends AbstractSoundInstance implements TickableSoundInstance {
	final long id;
	final Bank.Clip clip;
	/** Where in the file it starts (s). */
	final float at;
	/** Its air (Hz, 0 none) and echo send, for the sound thread. */
	volatile float air;
	volatile float send;
	/** Where the engine has it in the file (s), NaN until it plays; and whether its source has stopped (its end). */
	volatile double heard = Double.NaN;
	volatile boolean ended;
	boolean started;
	boolean stopped;
	boolean dead;
	ChannelAccess.ChannelHandle handle;

	Voice(long id, Bank.Clip clip, double at) {
		super(Identifier.parse(clip.sound), SoundSource.AMBIENT, SoundInstance.createUnseededRandom());
		this.id = id;
		this.clip = clip;
		this.at = (float) at;
		this.volume = 0.0f;
		this.pitch = 1.0f;
		this.looping = false;
		this.delay = 0;
		this.relative = true;
		this.attenuation = Attenuation.NONE;
		place(0.0);
	}

	void set(float gain, float pitch, float pan, float air, float send) {
		// (placed where OpenAL's panning gives each ear what the Rust's gave it, its gain made up to the same power)
		Panning.Placed at = Panning.engine(pan);
		this.volume = Math.clamp(gain * at.gain(), 0.0f, 1.0f);
		this.pitch = pitch;
		this.air = air;
		// (the echo is heard from all round: the send leaves the panning's make-up out, the source's gain carrying it)
		this.send = send / at.gain();
		place(at.angle());
	}

	/** Heard from {@code angle} radians right of straight ahead, relative to the listener's head (OpenAL's: +x right, -z ahead). */
	private void place(double angle) {
		this.x = Math.sin(angle);
		this.y = 0.0;
		this.z = -Math.cos(angle);
	}

	@Override
	public boolean canStartSilent() {
		return true;
	}

	@Override
	public boolean isStopped() {
		return stopped;
	}

	@Override
	public void tick() {
	}
}
