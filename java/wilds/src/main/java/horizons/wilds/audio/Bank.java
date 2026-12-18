package horizons.wilds.audio;

import java.util.ArrayList;
import java.util.List;

/**
 * The recorded sounds (assets/wilds/sounds, cut and credited by the Rust's tools/sounds.py, NOTICE.md there, NOTICE-sounds.md in the jar). A port
 * of bank.rs.
 *
 * <p>On Horizon the mod decoded every file into memory itself, off the audio thread, and the sampled layers stayed
 * silent until that was done. On Java the game's sound engine decodes them: each file is a sound event
 * {@code wilds:<name>} (assets/wilds/sounds.json), loaded the first time it plays, on the game's own loader thread,
 * and kept (as the Rust kept all of them: some 2,050 seconds of beds, about 180 MB as 16-bit mono, if every bed is
 * heard in one session). So this bank holds only the table: names, kinds, fades and lengths. {@link #ready()} is
 * never empty and {@link #warm()} has nothing to do; nothing waits for it either way.
 */
public final class Bank {
	/** One file. (The Rust's {@code pcm} and {@code rate} are the engine's on Java; the length is kept.) */
	public static final class Clip {
		public final String name;
		/** The sound event's id, {@code wilds:<name>}. */
		public final String sound;
		/** Its index in the bank (the Rust's {@code u16} ids). */
		public final int id;
		/** The file's rate (Hz) and length (frames, seconds). */
		public final float rate;
		public final int frames;
		public final double seconds;
		/**
		 * A one-shot (played through once), else a bed (looped by crossfading its ends over {@code fade} seconds).
		 * (The tests check it; the mix knows which is which by name.)
		 */
		public final boolean shot;
		public final float fade;

		public Clip(String name, int id, float rate, int frames, boolean shot, float fade) {
			this.name = name;
			this.sound = "wilds:" + name;
			this.id = id;
			this.rate = rate;
			this.frames = frames;
			this.seconds = (double) frames / rate;
			this.shot = shot;
			this.fade = fade;
		}

		@Override
		public String toString() {
			return name;
		}
	}

	public final Clip[] clips;

	public Bank(Clip[] clips) {
		this.clips = clips;
	}

	/** The clip called {@code name}, or null (the Rust's None). */
	public Integer find(String name) {
		for (int i = 0; i < clips.length; i++) {
			if (clips[i].name.equals(name)) {
				return i;
			}
		}
		return null;
	}

	/** The clips {@code name}, or {@code name_1}, {@code name_2}, ... (one sound's takes), in order. */
	public int[] takes(String name) {
		List<Integer> found = new ArrayList<>();
		for (int i = 0; i < clips.length; i++) {
			String n = clips[i].name;
			if (n.startsWith(name)) {
				String rest = n.substring(name.length());
				if (rest.isEmpty() || rest.startsWith("_")) {
					found.add(i);
				}
			}
		}
		return found.stream().mapToInt(Integer::intValue).toArray();
	}

	private static final Bank BANK = load();

	/** The bank (always there on Java: the engine loads each file as it is first played). */
	public static Bank ready() {
		return BANK;
	}

	/** Nothing to do on Java (the Rust started decoding here); kept for the soundscape's calls. */
	public static void warm() {
	}

	/** The bank. */
	public static Bank get() {
		return BANK;
	}

	private static Bank load() {
		BankFiles.File[] files = BankFiles.FILES;
		Clip[] clips = new Clip[files.length];
		for (int i = 0; i < files.length; i++) {
			BankFiles.File f = files[i];
			clips[i] = new Clip(f.name(), i, f.rate(), f.frames(), f.shot(), f.fade());
		}
		return new Bank(clips);
	}
}
