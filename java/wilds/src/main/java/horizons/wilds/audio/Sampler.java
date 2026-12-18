package horizons.wilds.audio;

/**
 * Playing the recorded sounds ({@link Bank}): beds looped without a seam, and one-shots placed round the listener. A
 * port of sampler.rs onto the game's sound engine ({@link Audio.Voices}).
 *
 * <ul>
 *   <li>A <b>bed</b> runs on a read head through its file. Near the end a second head starts at a random point in the
 *   file's first third, and the two cross over the file's {@code fade} seconds with equal-power gains, so a minute of
 *   recording never repeats the same way. A wide bed (wind, rain, insects, birds) runs two heads apart, one an ear, so
 *   it surrounds the listener. A bed from somewhere (a river, a fall, a geyser) is one head through {@link #ears}, and
 *   the further off (the lower its level) the duller, the air taking the treble.</li>
 *   <li>A <b>one-shot</b> is played through once from a fixed pool of voices (the quietest is stolen when all are busy),
 *   each at its own pitch, gain, direction and distance.</li>
 * </ul>
 *
 * <p><b>On the sound engine.</b> The Rust read the files itself, a sample at a time (4-point Hermite at a fractional
 * step). Here each read head is a voice of the engine's: a sound instance started at a point in its file (the engine
 * reads, resamples and pitches it), whose gain, pitch, place, air and echo the head sets once a tick. A head's
 * crossing over is two voices, the outgoing and the incoming, their gains set each tick on the same equal-power curve
 * (cos and sin of the crossing's quarter turn) over the same {@code fade} of file time. Where a voice is in its file
 * is read back from the engine ({@link Audio.Voices#heard}), so the crossing starts at the file's end however the
 * game's ticks fall. What the tick can't do: the gains step 20 times a second rather than ramping over a 64-frame
 * block (the engine's mixer smooths each step), and a one-shot's softened attack (a few milliseconds) is not applied
 * ({@link Fire#attack}).
 *
 * <p>Nothing here touches the game: the client plays the voices.
 */
public final class Sampler {
	private Sampler() {
	}

	/** A small fast generator of its own (the synth's is private to it). {@code u32} as an {@code int}, wrapping. */
	public static final class Dice {
		public int state;

		public Dice(int seed) {
			this.state = seed;
		}

		public int next() {
			state ^= state << 13;
			state ^= state >>> 17;
			state ^= state << 5;
			return state;
		}

		public float unit() {
			return (float) (next() >>> 8) / 16_777_216.0f;
		}

		public float range(float a, float b) {
			return a + (b - a) * unit();
		}
	}

	/**
	 * The sample at fractional position {@code at} (4-point, 3rd-order Hermite). The engine reads the files on Java;
	 * this is kept for the headless checks, which stand in for it.
	 */
	public static float hermite(short[] pcm, double at) {
		int i = (int) at;
		float t = (float) (at - i);
		int n = pcm.length;
		float xm = s(pcm, Math.max(i - 1, 0), n), x0 = s(pcm, i, n), x1 = s(pcm, i + 1, n), x2 = s(pcm, i + 2, n);
		float c1 = 0.5f * (x1 - xm);
		float c2 = xm - 2.5f * x0 + 2.0f * x1 - 0.5f * x2;
		float c3 = 0.5f * (x2 - xm) + 1.5f * (x0 - x1);
		return ((c3 * t + c2) * t + c1) * t + x0;
	}

	private static float s(short[] pcm, int k, int n) {
		return pcm[Math.min(k, n - 1)] * (1.0f / 32_768.0f);
	}

	/**
	 * One read head looping a bed, with the crossfade to the next pass: its voice, where it is in the file (s), and
	 * while crossing over the incoming voice, where that is, and how far through the crossing (0 to 1).
	 */
	static final class Head {
		boolean on;
		double at;
		long voice = Audio.NONE;
		boolean crossing;
		double b;
		float u;
		long next = Audio.NONE;
		/** The gains for the voice and the incoming one, as the tick leaves them. */
		float gain;
		float nextGain;

		/** Advances {@code step} seconds of the file (the tick's time times the pitch). */
		void sample(Bank.Clip clip, double step, Dice dice, Audio.Voices out) {
			double len = clip.seconds;
			if (clip.frames < 16) {
				return;
			}
			double fade = Math.clamp(clip.fade, 16.0 / clip.rate, len / 3.0);
			// (a voice gone (stopped with the rest, or dropped): the incoming one goes on, or start afresh)
			if (on && !out.playing(voice)) {
				if (crossing && out.playing(next)) {
					voice = next;
					at = b;
				} else {
					out.stop(next);
					on = false;
				}
				crossing = false;
				next = Audio.NONE;
			}
			if (!on) {
				at = dice.unit() * len / 3.0;
				voice = out.start(clip, at);
				crossing = false;
				next = Audio.NONE;
				on = voice != Audio.NONE;
				gain = 1.0f;
				nextGain = 0.0f;
				if (!on) {
					return;
				}
			}
			// (where the engine has it, when it says)
			double heard = out.heard(voice);
			if (!Double.isNaN(heard)) {
				at = heard;
			}
			if (crossing) {
				double h = out.heard(next);
				if (!Double.isNaN(h)) {
					b = h;
				}
			}
			at += step;
			// (the crossing begins early enough to be over a frame or so before the file's end, however the tick falls)
			double margin = step + 3.0 / clip.rate;
			if (crossing) {
				b += step;
				u += (float) (step / fade);
				if (u >= 1.0f) {
					out.stop(voice);
					voice = next;
					at = b;
					next = Audio.NONE;
					crossing = false;
				}
			} else if (at >= len - fade - margin) {
				b = dice.unit() * len / 3.0;
				next = out.start(clip, b);
				if (next != Audio.NONE) {
					crossing = true;
					u = 0.0f;
				}
			}
			// (a pitch high enough to outrun the crossing, or no voice for it: start over)
			if (!crossing && at >= len - step) {
				out.stop(voice);
				at = dice.unit() * len / 3.0;
				voice = out.start(clip, at);
				on = voice != Audio.NONE;
			}
			if (crossing) {
				float angle = u * (float) (Math.PI / 2);
				gain = (float) Math.cos(angle);
				nextGain = (float) Math.sin(angle);
			} else {
				gain = 1.0f;
				nextGain = 0.0f;
			}
		}

		/** Lets its voices go. */
		void release(Audio.Voices out) {
			if (on) {
				out.stop(voice);
				out.stop(next);
			}
			on = false;
			crossing = false;
			voice = Audio.NONE;
			next = Audio.NONE;
		}

		void set(Audio.Voices out, float g, float pitch, float pan, float air, float send) {
			if (!on) {
				return;
			}
			out.set(voice, g * gain, pitch, pan, air, send);
			if (crossing) {
				out.set(next, g * nextGain, pitch, pan, air, send);
			}
		}
	}

	/**
	 * A looped bed: its heads, the gains it last played at, and how long it has been silent (after a while it lets go,
	 * and starts afresh when it's heard).
	 */
	public static final class Bed {
		final Head[] heads = {new Head(), new Head()};
		final float[] gain = new float[2];
		float silent;

		/**
		 * One tick of {@code dt} seconds: the bed's heads go on (starting, crossing over and letting go of voices on
		 * {@code out}) and their voices play at {@code play}. (The Rust's {@code add} mixed a block of frames into the
		 * buffers; the engine mixes here.)
		 */
		public void add(Bank.Clip clip, float dt, Play play, Dice dice, Audio.Voices out) {
			boolean quiet = Math.max(play.l(), play.r()) < 1e-4f && Math.max(gain[0], gain[1]) < 1e-4f;
			if (quiet || clip.frames == 0) {
				silent += dt;
				gain[0] = 0.0f;
				gain[1] = 0.0f;
				for (Head h : heads) {
					h.set(out, 0.0f, play.pitch(), 0.0f, play.air(), play.send());
				}
				if (silent > 2.0f) {
					for (Head h : heads) {
						h.release(out);
					}
				}
				return;
			}
			silent = 0.0f;
			// (the engine holds a pitch to 0.5 to 2: the file runs at the pitch it really plays at)
			float pitch = Math.clamp(play.pitch(), 0.5f, 2.0f);
			double step = (double) dt * pitch;
			heads[0].sample(clip, step, dice, out);
			if (play.wide()) {
				heads[1].sample(clip, step, dice, out);
				heads[0].set(out, play.l(), pitch, -1.0f, play.air(), play.send());
				heads[1].set(out, play.r(), pitch, 1.0f, play.air(), play.send());
			} else {
				heads[1].release(out);
				heads[0].set(out, (float) Math.hypot(play.l(), play.r()), pitch, pan(play.l(), play.r()), play.air(), play.send());
			}
			gain[0] = play.l();
			gain[1] = play.r();
		}

		/** The voices this bed has playing (for the tests). */
		public int voices() {
			int n = 0;
			for (Head h : heads) {
				if (h.on) {
					n += h.crossing ? 2 : 1;
				}
			}
			return n;
		}

		/** Lets every voice go (the soundscape turned off). */
		public void release(Audio.Voices out) {
			for (Head h : heads) {
				h.release(out);
			}
		}
	}

	/**
	 * What a bed plays at this tick: the gain each ear gets, whether it is wide (a head an ear), the cutoff of the air
	 * (Hz; 0 for none), the part sent to the echo, and the pitch (1 as recorded).
	 */
	public record Play(float l, float r, boolean wide, float air, float send, float pitch) {
		public Play withGains(float l, float r) {
			return new Play(l, r, wide, air, send, pitch);
		}

		public Play withWide(boolean wide) {
			return new Play(l, r, wide, air, send, pitch);
		}

		public Play withAir(float air) {
			return new Play(l, r, wide, air, send, pitch);
		}

		public Play withSend(float send) {
			return new Play(l, r, wide, air, send, pitch);
		}

		public Play withPitch(float pitch) {
			return new Play(l, r, wide, air, send, pitch);
		}
	}

	/**
	 * Where a one-shot is: a direction in the world (x, z), heard through the listener's turning head, or a pan the
	 * reading gave (-1 left .. 1 right), already the head's.
	 */
	public sealed interface Place permits Place.World, Place.Pan, Place.Within {
		record World(float x, float z) implements Place {
		}

		record Pan(float pan) implements Place {
		}

		/**
		 * A direction in the world heard no more than {@code width} of the way to one side (1 as {@code World}): far off
		 * in a cave, a drip never in one ear alone.
		 */
		record Within(float x, float z, float width) implements Place {
		}
	}

	static final class Shot {
		int clip;
		double at;
		float pitch;
		float gain;
		Place place;
		float air;
		float send;
		long voice = Audio.NONE;
	}

	public static final int SHOTS = 32;

	/**
	 * A one-shot to play: which clip, its pitch, gain, place, the air's cutoff (Hz; 0 for none), its echo send, and
	 * its attack softened over this long (s; 0 as recorded: a drip far off, not a click in the ear). The attack is not
	 * applied on Java: the engine plays a clip from its first sample and a gain set once a tick can't shape a few
	 * milliseconds (the air's low-pass still dulls the click).
	 */
	public record Fire(int clip, float pitch, float gain, Place place, float air, float send, float attack) {
	}

	/** The one-shots playing. */
	public static final class Shots {
		final Shot[] voices = new Shot[SHOTS];
		/** Voices given way (stolen) since the last tick, to stop. */
		private final long[] stolen = new long[SHOTS];
		private int nStolen;

		public void fire(Bank.Clip[] clips, Fire f) {
			if (f.clip() < 0 || f.clip() >= clips.length) {
				return;
			}
			Bank.Clip clip = clips[f.clip()];
			if (clip.frames == 0 || f.gain() < 1e-4f) {
				return;
			}
			Shot shot = new Shot();
			shot.clip = f.clip();
			shot.pitch = Math.clamp(f.pitch(), 0.5f, 2.0f);
			shot.gain = f.gain();
			shot.place = f.place();
			shot.air = f.air();
			shot.send = f.send();
			int slot = -1;
			for (int i = 0; i < SHOTS; i++) {
				if (voices[i] == null) {
					slot = i;
					break;
				}
			}
			if (slot < 0) {
				// (all busy: the quietest gives way)
				slot = 0;
				for (int i = 1; i < SHOTS; i++) {
					if (Float.compare(voices[i].gain, voices[slot].gain) < 0) {
						slot = i;
					}
				}
				if (voices[slot].voice != Audio.NONE && nStolen < SHOTS) {
					stolen[nStolen++] = voices[slot].voice;
				}
			}
			voices[slot] = shot;
		}

		/** How many are playing (for the tests). */
		public int playing() {
			int n = 0;
			for (Shot s : voices) {
				if (s != null) {
					n++;
				}
			}
			return n;
		}

		/**
		 * One tick of {@code dt} seconds: new shots start, each is heard from its side as the listener now faces (the
		 * right-hand side being {@code right}), and those played through are over.
		 */
		public void add(Bank.Clip[] clips, float[] right, float open, float dt, Audio.Voices out) {
			for (int i = 0; i < nStolen; i++) {
				out.stop(stolen[i]);
			}
			nStolen = 0;
			for (int k = 0; k < SHOTS; k++) {
				Shot v = voices[k];
				if (v == null) {
					continue;
				}
				Bank.Clip clip = clips[v.clip];
				if (v.voice == Audio.NONE) {
					v.voice = out.start(clip, 0.0);
					if (v.voice == Audio.NONE) {
						voices[k] = null;
						continue;
					}
				} else if (!out.playing(v.voice)) {
					voices[k] = null;
					continue;
				}
				float[] lr = switch (v.place) {
					case Place.World w -> ears(new float[]{w.x(), w.z()}, right);
					case Place.Pan p -> ears(new float[]{p.pan(), 0.0f}, new float[]{1.0f, 0.0f});
					case Place.Within w -> {
						float side = Math.clamp(w.x() * right[0] + w.z() * right[1], -1.0f, 1.0f) * Math.clamp(w.width(), 0.0f, 1.0f);
						yield ears(new float[]{side, 0.0f}, new float[]{1.0f, 0.0f});
					}
				};
				float g = v.gain * (0.35f + 0.65f * open);
				out.set(v.voice, g * (float) Math.hypot(lr[0], lr[1]), v.pitch, pan(lr[0], lr[1]), v.air, v.send);
				v.at += (double) dt * v.pitch;
				if (v.at >= clip.seconds) {
					voices[k] = null;
				}
			}
		}

		/** Lets every voice go. */
		public void release(Audio.Voices out) {
			for (int k = 0; k < SHOTS; k++) {
				if (voices[k] != null) {
					out.stop(voices[k].voice);
					voices[k] = null;
				}
			}
			nStolen = 0;
		}
	}

	/**
	 * How much of a sound from {@code dir} each ear gets, the listener's right-hand side being {@code right} (the
	 * synth's own): {l, r}.
	 */
	public static float[] ears(float[] dir, float[] right) {
		float pan = Math.clamp(dir[0] * right[0] + dir[1] * right[1], -1.0f, 1.0f) * 0.85f;
		float angle = (pan + 1.0f) * (float) Math.PI * 0.25f;
		return new float[]{(float) Math.cos(angle), (float) Math.sin(angle)};
	}

	/**
	 * Where a voice heard {@code l} and {@code r} in each ear is, for the engine: -1 the left ear only .. 1 the right
	 * only ({@link #ears} turned back: {@code ears}' own pan, held to 0.85, comes back as it was).
	 */
	public static float pan(float l, float r) {
		if (l <= 0.0f && r <= 0.0f) {
			return 0.0f;
		}
		float angle = (float) Math.atan2(Math.max(r, 0.0f), Math.max(l, 0.0f));
		return angle * 4.0f / (float) Math.PI - 1.0f;
	}

	/**
	 * The air between: a sound {@code level} of its loudness up close (its distance's share) loses its treble, from
	 * 18 kHz near to 1.5 kHz far.
	 */
	public static float air(float level) {
		return 1500.0f * (float) Math.pow(12.0f, (float) Math.sqrt(Math.clamp(level, 0.0f, 1.0f)));
	}

	/** The reference frequency of the engine's low-pass (OpenAL EFX: its high-frequency gain is at 5 kHz). */
	public static final float HF_REFERENCE = 5000.0f;

	/**
	 * The air's low-pass as the engine's filter takes it: the gain at {@link #HF_REFERENCE} of the Rust's one-pole
	 * low-pass at {@code cutoff} Hz (1 for none).
	 */
	public static float gainHf(float cutoff) {
		if (cutoff <= 0.0f) {
			return 1.0f;
		}
		float x = HF_REFERENCE / cutoff;
		return (float) (1.0 / Math.sqrt(1.0 + x * x));
	}
}
