package horizons.wilds.env;

import static horizons.wilds.env.Env.smoothstep;

import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

/**
 * Flying, and the place's biome held steady: what the tick makes of the player's way through the world before the
 * soundscape hears it (lib.rs {@code tick}). Ports Horizon Wilds {@code mod/api/src/flight.rs}; this class is its
 * {@code Flight} struct.
 *
 * <ul>
 *   <li><b>Flying</b> is real flight only: an elytra's glide, or creative (or spectator) flight. Walking, sprinting,
 *   jumping, falling down a slope or a cliff, swimming, climbing and riding (a minecart, a boat, a horse) never are
 *   (James, 2026-12-03). On Horizon the mod API gave a client mod neither the player's abilities nor its pose, so:
 *   an elytra is the player's eyes at a glider's height ({@link Cues#lowEyes}); creative flight is a heuristic: in
 *   the air (over {@link #AIRBORNE} blocks above the ground) without gravity's pull, the vertical speed steady and slow
 *   (a jump or a fall gains 0.08 blocks a tick every tick, and a fall soon passes 0.5), for {@link #FLOAT_FOR} seconds;
 *   not while riding or on a ladder or vine ({@link Cues#held}). (On Java the client could say so directly; the
 *   heuristic is kept so the port behaves as the original.) In flight, it comes on above {@link #ON_HEIGHT} blocks
 *   over the ground or {@link #ON_SPEED} blocks a second and goes off only below {@link #OFF_HEIGHT} and
 *   {@link #OFF_SPEED} (so it never flickers at the edge), easing over {@link #FADE} seconds either way.</li>
 *   <li><b>The biome</b> heard is a vote of the land round about (the player's column twice, eight points on a ring),
 *   and a new winner must hold {@link #HOLD} seconds before the place's sound turns to it; its amounts (birds,
 *   insects...) then glide over {@link #GLIDE} seconds. Crossing a small patch of another biome changes nothing.</li>
 * </ul>
 *
 * <p>Nothing here touches the game.
 */
public final class Flight {
	/** The game's ticks a second. */
	private static final float TPS = 20.0f;
	/** Flying comes on over this many blocks above the ground, or this fast (blocks a second)... */
	public static final float ON_HEIGHT = 28.0f;
	public static final float ON_SPEED = 10.0f;
	/** ...and goes off only below both of these. */
	public static final float OFF_HEIGHT = 20.0f;
	public static final float OFF_SPEED = 7.0f;
	/** Seconds to ease in or out of flying. */
	public static final float FADE = 3.0f;
	/** The height over the ground (blocks) at which the place below is gone, flying. */
	public static final float FAR_ABOVE = 96.0f;
	/** The speed (blocks a second) of the loudest rush. */
	public static final float FULL_SPEED = 40.0f;
	/** A move this far in one tick is a teleport, not a speed. */
	private static final double TELEPORT = 32.0;
	/** Blocks over the ground to be in the air, for flight (a horse's rider sits lower, a boat's or a cart's at 0). */
	public static final float AIRBORNE = 2.0f;
	/** Seconds in the air without gravity's pull before it is creative flight. */
	public static final float FLOAT_FOR = 1.5f;
	/** The steadiest a falling or jumping body's vertical speed is, blocks a tick per tick (gravity is 0.08). */
	private static final float STEADY = 0.03f;
	/** The fastest creative flight climbs or sinks, blocks a tick (0.375; a fall passes this within half a second). */
	private static final float SLOW_VERTICAL = 0.5f;
	/** Ticks of a glider's pose before it counts (a swimmer's pose surfacing doesn't). */
	private static final int GLIDE_TICKS = 4;

	/**
	 * What the tick knows of the player besides where they are: the eyes at a glider's height over the feet (under 0.8
	 * blocks: an elytra, swimming or crawling); riding something or on a ladder, a vine or scaffolding: never flight.
	 */
	public record Cues(boolean lowEyes, boolean held) {
		public static final Cues NONE = new Cues(false, false);
	}

	private boolean on;
	/** Ticks in the air without gravity's pull (creative flight), and in a glider's pose. */
	private int floating;
	private int gliding;
	/** The vertical speed last tick, blocks a tick. */
	private float lastDy;
	/** 0 on foot to 1 flying, eased. */
	public float flight;
	/** Blocks a second, smoothed over about half a second. */
	public float speed;
	/** Blocks over the ground (the last known when the ground under the player isn't read yet). */
	public float height;
	private double[] last;

	/** In real flight: an elytra or creative flight (the class's head), else never flying however high or fast. */
	public boolean inFlight() {
		return gliding >= GLIDE_TICKS || floating >= (int) (FLOAT_FOR * TPS);
	}

	/** In the air and not yet known to fly: the tick may look for something ridden. */
	public boolean floating() {
		return floating > 0 && !inFlight();
	}

	/**
	 * One tick: where the feet are, the top of the ground (or a roof, or the treetops) under them if known (else
	 * null), and the cues. Says whether the player was teleported.
	 */
	public boolean tick(double[] feet, Integer ground, Cues cues) {
		Double moved = null;
		if (last != null) {
			double ax = feet[0] - last[0], ay = feet[1] - last[1], az = feet[2] - last[2];
			moved = Math.sqrt(ax * ax + ay * ay + az * az);
		}
		boolean teleported = moved != null && moved > TELEPORT;
		float dy = last == null ? 0.0f : (float) (feet[1] - last[1]);
		last = feet.clone();
		if (moved != null && !teleported) {
			speed += ((float) (double) moved * TPS - speed) * 0.1f;
		} else {
			speed = 0.0f;
		}
		if (ground != null) {
			height = Math.max((float) feet[1] - (float) (ground + 1), 0.0f);
		} else if (teleported) {
			// (not read yet: what it was, followed up or down)
			height = 0.0f;
		} else {
			height = Math.max(height + dy, 0.0f);
		}
		// real flight: a glider's pose in the air, or creative flight (no gravity's pull)
		boolean airborne = height > AIRBORNE && !cues.held() && !teleported;
		gliding = airborne && cues.lowEyes() ? gliding + 1 : 0;
		boolean steady = Math.abs(dy - lastDy) <= STEADY && Math.abs(dy) <= SLOW_VERTICAL;
		if (!airborne || teleported) {
			floating = 0;
		} else if (steady) {
			floating++;
		} else {
			// (a stray tick of a turn or a start: lose a little; a fall loses it all within a few ticks)
			floating = Math.max(Math.min(floating, (int) (FLOAT_FOR * TPS) + 10) - 4, 0);
		}
		lastDy = teleported ? 0.0f : dy;
		if (!inFlight()) {
			on = false;
		} else if (height > ON_HEIGHT || speed > ON_SPEED) {
			on = true;
		} else if (height < OFF_HEIGHT && speed < OFF_SPEED) {
			on = false;
		}
		float step = 1.0f / (FADE * TPS);
		flight = on ? Math.min(flight + step, 1.0f) : Math.max(flight - step, 0.0f);
		return teleported;
	}

	/** How high over the ground, for the soundscape: 0 near it, 1 far above. */
	public float aloft() {
		return smoothstep(OFF_HEIGHT + 4.0f, FAR_ABOVE, height);
	}

	/** How fast through the air, for the soundscape: 0 still, 1 at {@link #FULL_SPEED}. */
	public float airspeed() {
		return Math.clamp(speed / FULL_SPEED, 0.0f, 1.0f);
	}

	/** Seconds a new biome must win the vote before it is heard. */
	public static final float HOLD = 4.0f;
	/** Seconds over which the place's amounts glide to the new biome's. */
	public static final float GLIDE = 3.0f;

	/** One biome's vote, and its weight ({@code (String, f32)} in Rust). */
	public record Vote(String name, float weight) {
	}

	/** The biome heard, by vote. */
	public static final class Biomes {
		/** The biome heard now (null before the first vote). */
		public String current;
		/** The winner of the vote that isn't heard yet, and since when (seconds of votes). */
		private String waiting;
		private float waitingFor;

		/**
		 * A vote, {@code every} seconds after the last: the biomes round about, each with its weight. The biome to
		 * hear, once it changes (null while it stays). {@code atOnce}: a teleport, a new world: no hold.
		 */
		public String vote(List<Vote> samples, float every, boolean atOnce) {
			List<String> names = new ArrayList<>();
			List<float[]> weights = new ArrayList<>();
			for (Vote v : samples) {
				int i = names.indexOf(v.name());
				if (i >= 0) {
					weights.get(i)[0] += v.weight();
				} else {
					names.add(v.name());
					weights.add(new float[] {v.weight()});
				}
			}
			// (the first of the best: ties keep the player's own column, which is first)
			String winner = null;
			float best = 0.0f;
			for (int i = 0; i < names.size(); i++) {
				float w = weights.get(i)[0];
				if (winner == null || !(best >= w)) {
					winner = names.get(i);
					best = w;
				}
			}
			if (winner == null) {
				return null;
			}
			if (Objects.equals(current, winner)) {
				waiting = null;
				return null;
			}
			if (atOnce || current == null) {
				waiting = null;
				current = winner;
				return winner;
			}
			float held = winner.equals(waiting) ? waitingFor + every : every;
			if (held >= HOLD) {
				waiting = null;
				current = winner;
				return winner;
			}
			waiting = winner;
			waitingFor = held;
			return null;
		}
	}

	/**
	 * The place's amounts a tick's step toward {@code to}'s ({@link #GLIDE} seconds); its kind (which birds, which
	 * insects) at once, the soundscape crossfading its casts itself.
	 */
	public static void glide(Habitat h, Habitat to) {
		float k = 1.0f - (float) Math.exp(-1.0f / (GLIDE * TPS));
		h.kind = to.kind;
		h.temp += (to.temp - h.temp) * k;
		h.wet += (to.wet - h.wet) * k;
		h.birds += (to.birds - h.birds) * k;
		h.crickets += (to.crickets - h.crickets) * k;
		h.cicadas += (to.cicadas - h.cicadas) * k;
		h.frogs += (to.frogs - h.frogs) * k;
		h.owls += (to.owls - h.owls) * k;
		h.pollen += (to.pollen - h.pollen) * k;
		h.fireflies += (to.fireflies - h.fireflies) * k;
		h.butterflies += (to.butterflies - h.butterflies) * k;
		h.heat += (to.heat - h.heat) * k;
	}

	/** The ring the biome vote reads, blocks from the player: wider the higher (the land heard from up there is wider). */
	public static float ring(float height) {
		return 24.0f + Math.min(height * 0.5f, 72.0f);
	}
}
