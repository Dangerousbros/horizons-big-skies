package horizons.wilds.client.audio;

import horizons.wilds.audio.Audio;
import horizons.wilds.audio.Bank;
import horizons.wilds.audio.Sampler;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.sounds.SoundSource;

/**
 * The soundscape's way out on the client (audio.rs's {@code Audio}, started as lib.rs started it): the bridge
 * ({@link Audio}) on the game's sound engine ({@link EngineVoices}), ticked at the end of each client tick while a
 * world is open and the game isn't paused, let go when the player leaves the world. The soundscape (synth.rs,
 * {@code Wilds}' synth) gives its mix with {@link #set}; the game's
 * Master and Ambient volumes are applied here, as lib.rs applied them ({@code game_volume}).
 */
public final class ClientAudio {
	private static final float TICK = 0.05f;
	private static final EngineVoices VOICES = new EngineVoices();
	private static final Audio AUDIO = Audio.start(VOICES);
	private static boolean inWorld;

	private ClientAudio() {
	}

	public static void init() {
		ClientTickEvents.END_CLIENT_TICK.register(ClientAudio::tick);
		ClientPlayConnectionEvents.DISCONNECT.register((handler, client) -> leave());
	}

	public static Audio audio() {
		return AUDIO;
	}

	public static EngineVoices voices() {
		return VOICES;
	}

	/** The soundscape to play (null for none): the one playing lets its voices go. */
	public static void set(Audio.Mix mix) {
		AUDIO.set(null);
		AUDIO.set(mix);
	}

	private static void tick(Minecraft client) {
		if (client.level == null) {
			if (inWorld) {
				leave();
			}
			return;
		}
		inWorld = true;
		if (client.isPaused()) {
			return;
		}
		AUDIO.tick(TICK, client.options.getFinalSoundSourceVolume(SoundSource.AMBIENT));
		VOICES.flush();
	}

	private static void leave() {
		inWorld = false;
		AUDIO.stop();
	}

	/**
	 * {@code /wilds sound play <name>}: one recording on its own, to hear the bridge (a bed looped with its crossings,
	 * wide; a one-shot fired every few seconds round about). {@code /wilds sound stop} gives the soundscape back.
	 */
	public static final class Trial implements Audio.Mix {
		private final Bank.Clip clip;
		private final Sampler.Bed bed = new Sampler.Bed();
		private final Sampler.Shots shots = new Sampler.Shots();
		private final Sampler.Dice dice = new Sampler.Dice(0x2545_F491);
		private float wait;

		public Trial(Bank.Clip clip) {
			this.clip = clip;
		}

		@Override
		public void play(float dt, Audio.Voices voices) {
			Bank bank = Bank.ready();
			Minecraft mc = Minecraft.getInstance();
			float yaw = mc.player == null ? 0.0f : mc.player.getYRot();
			// (the listener's right-hand side in the world's x, z)
			double a = Math.toRadians(yaw);
			float[] right = {(float) -Math.cos(a), (float) -Math.sin(a)};
			if (clip.shot) {
				wait -= dt;
				if (wait <= 0.0f) {
					wait = dice.range(2.0f, 5.0f);
					float angle = dice.unit() * (float) (Math.PI * 2);
					shots.fire(bank.clips, new Sampler.Fire(clip.id, dice.range(0.93f, 1.07f), 0.8f,
							new Sampler.Place.World((float) Math.cos(angle), (float) Math.sin(angle)), Sampler.air(0.6f), 0.3f, 0.0f));
				}
				shots.add(bank.clips, right, 1.0f, dt, voices);
			} else {
				bed.add(clip, dt, new Sampler.Play(0.7f, 0.7f, true, 0.0f, 0.15f, 1.0f), dice, voices);
			}
		}
	}
}
