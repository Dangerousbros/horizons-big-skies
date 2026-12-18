package horizons.wilds.audio;

/**
 * The soundscape's way out. A port of audio.rs.
 *
 * <p>On Horizon this was an output stream of the mod's own on the default sound device, filled sample by sample by the
 * synth on a thread of its own, because Horizon's mixer played recorded events one at a time. On Java the way out is
 * the game's own sound engine (docs/java-port.md, Q2): each bed's read head and each one-shot is a <em>voice</em>, a
 * sound instance of the game's whose gain, pitch, place, air (low-pass) and echo send the soundscape sets every tick
 * ({@link Sampler}). The voices are played by the client ({@code horizons.wilds.client.audio.EngineVoices}, through
 * {@link Voices}); this class, which needs no game classes, is the bridge's logic, so the headless checks can run the
 * whole mix against a stand-in engine.
 *
 * <ul>
 *   <li><b>Volume:</b> the voices are in the game's Ambient category, so the engine itself applies the player's Master
 *   and Ambient sliders (the Rust read them in lib.rs and scaled its stream). A voice's gain is before them, 0 to 1:
 *   the engine clamps each voice to 1, so a mix that wants more than full scale from one voice must spread it.</li>
 *   <li><b>Pausing:</b> the engine pauses every voice with the game, and the client doesn't tick the mix while paused.</li>
 *   <li><b>Silence:</b> with Master or Ambient at nothing for four seconds (the Rust's stream let go after four), every
 *   voice is let go, and the beds start afresh when they are heard again.</li>
 *   <li><b>Leaving a world:</b> {@link #stop()} lets every voice go (the engine stops them all too).</li>
 * </ul>
 */
public final class Audio {
	/** No voice (a voice the engine couldn't start, or none yet). */
	public static final long NONE = -1;
	/** Seconds of silence (Master or Ambient at nothing) before every voice is let go. */
	public static final float LET_GO = 4.0f;

	/**
	 * What plays the soundscape's voices: the game's sound engine on the client, a stand-in in the tests. Called on the
	 * game's own thread, once a tick, by the mix ({@link Sampler}'s beds and shots). A voice is one playing of a clip,
	 * from a point in it to its end (a bed loops by starting new voices: {@link Sampler.Bed}).
	 */
	public interface Voices {
		/**
		 * A new voice playing {@code clip} from {@code at} seconds into it, silent until {@link #set}; it starts sounding
		 * when the tick's mix is done, with what was set by then. {@link #NONE} if it can't play (no channel free).
		 */
		long start(Bank.Clip clip, double at);

		/**
		 * How the voice plays from now on: its gain (0 to 1, before the game's Master and Ambient), its pitch (1 as
		 * recorded; the engine holds it to 0.5 to 2), where it is heard ({@code pan}, -1 the left ear only, 0 ahead,
		 * 1 the right ear only: {@link Sampler#pan}), the air's low-pass cutoff (Hz, 0 for none: {@link Sampler#air})
		 * and the share of it sent to the echo (0 to 1).
		 */
		void set(long voice, float gain, float pitch, float pan, float air, float send);

		/** Stops a voice (nothing if it has ended). */
		void stop(long voice);

		/** Whether a voice is still playing (false once it has played to its end, been stopped or been dropped). */
		boolean playing(long voice);

		/** Where a voice is in its clip as heard (s), or NaN when not known (yet). */
		double heard(long voice);

		/**
		 * The echo's room (room.rs and synth.rs {@code Reverb} decide it): its size ({@code scale}, 1 an ordinary
		 * room), how long it rings (s to fall 60 dB), how dark its tail (0 bright to 1 dark) and its first reflection's
		 * wait (s).
		 */
		void room(float scale, float ring, float dark, float pre);

		/** Lets every voice go. */
		void stopAll();
	}

	/** The soundscape (synth.rs on Java): what plays, worked out once a tick. */
	public interface Mix {
		void play(float dt, Voices voices);
	}

	private final Voices voices;
	private Mix mix;
	private float quiet;
	private boolean letGo;

	private Audio(Voices voices) {
		this.voices = voices;
	}

	/** The way out, on {@code voices}. */
	public static Audio start(Voices voices) {
		return new Audio(voices);
	}

	/** The soundscape to play from now on (null for none: every voice let go). */
	public void set(Mix mix) {
		if (mix == null && this.mix != null) {
			voices.stopAll();
		}
		this.mix = mix;
	}

	public Voices voices() {
		return voices;
	}

	/**
	 * One tick of the game (not while paused): {@code level} is the game's Master times Ambient volume (0 to 1), the
	 * engine's own business except for letting go when there is nothing to hear.
	 */
	public void tick(float dt, float level) {
		if (level > 0.0f) {
			quiet = 0.0f;
			letGo = false;
		} else {
			quiet += dt;
		}
		if (quiet > LET_GO) {
			if (!letGo) {
				voices.stopAll();
				letGo = true;
			}
			return;
		}
		if (mix != null) {
			mix.play(dt, voices);
		}
	}

	/** Leaving the world (or the mod turned off): every voice let go. */
	public void stop() {
		voices.stopAll();
	}
}
