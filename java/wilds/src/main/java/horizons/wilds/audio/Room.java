package horizons.wilds.audio;

import horizons.wilds.env.Cave;
import horizons.wilds.env.Habitat.Ground;
import horizons.wilds.scan.Scan.Class;

/**
 * The space round the listener, for the echo ({@link Synth.Reverb}): how big, how open to the sky, how hard its walls.
 * A port of room.rs; this class is its {@code Room} struct, the module's functions its statics.
 *
 * <p>James (the caves' playtest): "a general reverb ... corresponding to the size of the cavern". Rays from the head in
 * every direction through the blocks loaded, each to the first thing it meets: the further they go, the bigger the
 * space; the more that never meet anything, the more open (out on the land most go up into the sky and are lost); and
 * what they meet, rock and ice ringing, earth, moss, sand, snow and leaves soaking it up. Worked out twice a second
 * (lib.rs {@code State::sense}, on the game's thread, as on Horizon), a couple of thousand block lookups.
 */
public final class Room {
	/**
	 * The mean free path (blocks): how far a sound goes, wall to wall. A tunnel 2 or 3, a cave's hall 10, a great cavern
	 * 25 and more.
	 */
	public final float size;
	/** The share of rays that met nothing (0 a closed room, about 0.5 out on open land: the sky). */
	public final float open;
	/** What the walls are: 1 all rock and ice (ringing), 0 all earth, moss, snow, leaves (soaking it up). */
	public final float hard;

	public Room(float size, float open, float hard) {
		this.size = size;
		this.open = open;
		this.hard = hard;
	}

	/** Out on the land (the Rust's {@code Default}). */
	public static final Room DEFAULT = new Room(8.0f, 0.6f, 0.5f);

	@Override
	public String toString() {
		return String.format(java.util.Locale.ROOT, "Room{size %.2f, open %.3f, hard %.3f}", size, open, hard);
	}

	/** How far a ray looks (blocks): past it, the space is open. */
	public static final float REACH = 48.0f;
	/** Rays, spread evenly over the sphere. */
	static final int RAYS = 40;
	/** The step along a ray (blocks): fine enough not to pass through a wall one block thick diagonally. */
	static final float STEP = 0.5f;

	/** The blocks loaded: the class at x y z ({@code Scan.Class}), or {@link #NOT_LOADED} where nothing is loaded. */
	@FunctionalInterface
	public interface Blocks {
		int classAt(int x, int y, int z);
	}

	/** {@link Blocks}' nothing loaded here (the Rust's {@code None}: the ray goes free). */
	public static final int NOT_LOADED = -1;

	private static final float[][] DIRECTIONS = directions();

	static float[][] directions() {
		// (a Fibonacci sphere: even, no pole crowded)
		float golden = (float) Math.PI * (3.0f - (float) Math.sqrt(5.0f));
		float[][] d = new float[RAYS][];
		for (int i = 0; i < RAYS; i++) {
			float y = 1.0f - 2.0f * (i + 0.5f) / RAYS;
			float r = (float) Math.sqrt(1.0f - y * y);
			float a = golden * i;
			d[i] = new float[]{r * (float) Math.cos(a), y, r * (float) Math.sin(a)};
		}
		return d;
	}

	/** What a class does to sound: NaN lets it through (air, plants, flowers; the Rust's {@code None}), else how hard it is (1 rings, 0 soaks). */
	static float wall(int c) {
		switch (c) {
			case Class.AIR, Class.PLANT, Class.FLOWER:
				return Float.NaN;
			// (water's surface rings; lava's too)
			case Class.WATER, Class.FLOWING, Class.LAVA:
				return 0.9f;
			default:
				break;
		}
		if (Class.isLeaves(c)) {
			return 0.0f;
		}
		if (c == Class.LOG) {
			return 0.5f;
		}
		if (c == Class.SOLID) {
			return 1.0f;
		}
		if (c >= Class.GROUND) {
			return switch (Ground.fromIndex(c - Class.GROUND)) {
				case STONE, GRAVEL -> 0.85f;
				case SAND, RED_SAND -> 0.35f;
				case SNOW -> 0.1f;
				default -> 0.2f;
			};
		}
		return 1.0f;
	}

	/**
	 * The room round {@code eye}, by {@code blocks} (the blocks loaded) and {@code land} (the land's top over a column,
	 * the scan's {@code sky_top + 1}; {@link Cave#UNKNOWN} where not known). A ray that meets nothing within
	 * {@link #REACH} is out under the sky if it ends over the land's top; else (a great cavern's far wall past its
	 * reach) a wall at the reach.
	 */
	public static Room measure(Blocks blocks, Cave.Top land, double[] eye) {
		int walls = 0, sky = 0;
		float path = 0.0f, hard = 0.0f;
		for (float[] d : DIRECTIONS) {
			float t = STEP;
			float met = Float.NaN;
			boolean hit = false;
			while (t < REACH) {
				int c = blocks.classAt((int) Math.floor(eye[0] + (double) (d[0] * t)), (int) Math.floor(eye[1] + (double) (d[1] * t)),
						(int) Math.floor(eye[2] + (double) (d[2] * t)));
				if (c == NOT_LOADED) {
					break;
				}
				float h = wall(c);
				if (!Float.isNaN(h)) {
					met = h;
					hit = true;
					break;
				}
				t += STEP;
			}
			if (hit) {
				walls++;
				path += t;
				hard += met;
			} else {
				float u = Math.min(t, REACH);
				double px = eye[0] + (double) (d[0] * u), py = eye[1] + (double) (d[1] * u), pz = eye[2] + (double) (d[2] * u);
				float top = land.top((int) Math.floor(px), (int) Math.floor(pz));
				if (Float.isNaN(top) || (float) py >= top) {
					sky++;
				} else {
					// (a wall past the reach: rock, as a cave's is)
					walls++;
					path += REACH;
					hard += 1.0f;
				}
			}
		}
		// (the mean free path, wall to wall: twice a ray's way from a point inside, for a room seen from its middle; the
		// sky's rays count as the reach)
		float free = (path + sky * REACH) / RAYS;
		return new Room(Math.min(2.0f * free, 2.0f * REACH), (float) sky / RAYS, walls == 0 ? 0.5f : hard / walls);
	}
}
