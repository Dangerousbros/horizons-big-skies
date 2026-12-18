package horizons.wilds.motes;

import horizons.wilds.WindMath;
import horizons.wilds.env.Cave;
import horizons.wilds.env.Env;
import horizons.wilds.env.Habitat;
import horizons.wilds.scan.Scan;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * The small things in the air: pollen in the daylight, seed fluff on the wind, fireflies, butterflies, gnats over
 * water, mist lying on a pond at daybreak, glints on snow, blown sand, dust in a cave (and over the arid country), snow
 * blown off the ice in a wind, steam rising off a hot spring in plumes; and on the water, foam: flecks and streaks
 * drifting down a stream at its current (Ranges' map, or the game's own running water), eddies turning behind a rock,
 * at a bend and where streams meet, white water on a rapid and at the foot of a fall, surf washing up a shore wave by
 * wave, and out on the sea the swell rolling in and whitecaps in a wind. A few hundred to a couple of thousand of them
 * live around the camera; each kind is as many as the place and the hour call for ({@link Env}), and each moves in its
 * own way. They are simulated here and drawn as one batch of sprites (the client's {@code MotesPass}).
 *
 * <p>Nothing here touches the game: the ground is an interface ({@link Terrain}). Ports Horizon Wilds
 * {@code mod/api/src/motes.rs}. Its {@code u32} seeds are Java {@code int}s, read unsigned where the Rust reads them
 * as numbers.
 */
public final class Motes {
	public enum Kind {
		POLLEN,
		FLUFF,
		FIREFLY,
		BUTTERFLY,
		GNAT,
		MIST,
		GLINT,
		SAND,
		DUST,
		SPINDRIFT,
		/** A puff of a spring's steam, rising in one of its columns, curling and thinning, carried by the wind. */
		STEAM,
		/** Flecks and streaks of foam on a stream, drifting at its current: the more, the rougher it runs. */
		FOAM,
		/** White water at the foot of a fall: spreading over its pool, and spray rising off it. */
		WHITE_WATER,
		/** Foam along a shore where the waves break, washing up and drawing back with each wave. */
		SURF,
		/** An eddy turning on a stream: behind a rock, at a bend, where streams meet. */
		EDDY,
		/** Churned white water on a rapid, riding the current. */
		RAPIDS,
		/** The swell on the open sea: a long, faint crest rolling in toward the shore. */
		SWELL,
		/** A whitecap on the open sea in a wind: a patch of foam that breaks and fades. */
		WHITECAP,
		/** The low haze lying over a hot spring's pools: hugging the water, drifting slowly, thinning as it rises. */
		HAZE,
		/**
		 * A puff of a volcano's smoke: rising slowly off its crater, dark grey, drifting downwind and thinning as it
		 * goes; seen from far off.
		 */
		SMOKE,
		/** An ember rising from a crater's lava: a small glowing speck, gone within a few blocks. */
		EMBER;

		static final Kind[] ALL = values();
	}

	static final int KINDS = 21;

	/** The cells of the sprite sheet ({@link Sprites}): motes.rs {@code sprite}. */
	public static final class Sprite {
		private Sprite() {
		}

		public static final float SOLID = 0.0f;
		public static final float SOFT = 1.0f;
		public static final float FLUFF = 2.0f;
		public static final float WINGS_OPEN = 3.0f;
		public static final float WINGS_HALF = 4.0f;
		public static final float WINGS_SHUT = 5.0f;
		public static final float SPARKLE = 6.0f;
		public static final float MIST = 7.0f;
		public static final float FOAM = 8.0f;
		public static final float STREAK = 9.0f;
		public static final float PLUME = 10.0f;
		public static final float SWIRL = 11.0f;
	}

	/** How a mote is lit ({@link Drawn#glow}, motes.fsh): motes.rs {@code light}. */
	public static final class Light {
		private Light() {
		}

		/** By the picture behind it: it shines in a sunbeam and vanishes in the dark. */
		public static final float SCENE = 0.0f;
		/** Its own light, added to the picture (a firefly, a glint). */
		public static final float OWN = 1.0f;
		/** Vapour lit by the sun and the sky: bright on the sun's side, silvered against the sun, soft at night. */
		public static final float VAPOUR = 2.0f;
		/** Foam: white in the light falling on the water, which its picture (dark water) understates. */
		public static final float FOAM = 3.0f;
		/**
		 * A falling leaf ({@link Leaves}): by the day's light, shaded where the picture behind it is in shadow, so it
		 * stays a leaf against the sky and in a wood's shade alike.
		 */
		public static final float LEAF = 4.0f;
	}

	/**
	 * A column of the land, as the motes need it: {@code groundTop} the y of the highest block that holds the sky off
	 * (the ground, a roof, or water); {@code ground} the class of that block ({@link Scan.Class}); {@code flowing} its
	 * water is the game's running water (not a source): it flows, whichever way its neighbours say.
	 */
	public record Column(int groundTop, int ground, boolean water, boolean flowing) {
	}

	/** The land as the motes see it. */
	public interface Terrain {
		/** Null where the land isn't known yet. */
		Column column(int x, int z);

		/**
		 * How a stream's water runs at x z (Ranges' map): its current (blocks a second, x and z) and how rough it runs
		 * (0 to 1); null off a stream, or without the map.
		 */
		default float[] flow(double x, double z) {
			return null;
		}

		/** The y of the top block under a column's water (its bed), where it is known. */
		default Integer bed(int x, int z) {
			return null;
		}

		/** The biome's tint of the water at x z (0 to 1, as the game tints it), where it is known. */
		default float[] waterTint(int x, int z) {
			return null;
		}

		/** How light the bed under a column's water is (0 mud to 1 sand), where it is known. */
		default Float bedLight(int x, int z) {
			return null;
		}

		/**
		 * Water under something at x z, where its top isn't water: under a lily pad, or under an overhang with air
		 * between (the water map takes it for water where it reaches open water at the same level).
		 */
		default Covered covered(int x, int z) {
			return null;
		}

		/**
		 * Whether the biome at x y z is a cave's (an underground biome: lush or dripstone caves, the
		 * deep dark, Ranges' deep and upper caves): water there is a cave's pool however much sky a shaft lets in over
		 * it (Java, RC4). False where not known.
		 */
		default boolean caveBiome(int x, int y, int z) {
			return false;
		}
	}

	/**
	 * Water under something ({@link Terrain#covered}): its top block, its bed (as {@link Terrain#bed}, null where not
	 * known), how light the bed is, whether it runs.
	 */
	public record Covered(int top, Integer bed, float bedLight, boolean flowing) {
	}

	/**
	 * Ranges' current, kept by the world's column it was read at, from every lattice of it heard ({@code Senses::flow}).
	 *
	 * <p>Each lattice Ranges hands over is laid round the place last asked about (by this mod or by Big Skies), so its
	 * points fall on different columns as the player moves; read point by point (the point nearest), the current at a
	 * spot of a river changed with every step, and with it the river's look. What a column's current is doesn't
	 * change, so every point heard is kept under its own column, with the lattice it came in (the first to reach it: a
	 * point heard again keeps its first lattice). A column is read from the points round it of one lattice only, the
	 * first heard of those round it, blended by nearness: so the lattices heard after it, their points falling between,
	 * never change it, and a spot of a river reads the same whichever way the player came and however far they have
	 * gone. A river once heard keeps its current when the player has gone on (the lattice reaches only forty blocks).
	 */
	public static final class Currents {
		/** How far round a column points are looked for (blocks): the lattice's spacing, corner to corner, and a little. */
		static final int REACH = 3;
		/** Kept so many at most; past it, those furthest from the newest lattice go. */
		static final int MOST = 400_000;

		/** A point heard: its current (null off a stream), and the lattice it came in. */
		private record Point(float[] flow, int lattice) {
		}

		/** Each point heard, by its column ({@code x} in the high half, {@code z} in the low). */
		private final Map<Long, Point> points = new HashMap<>();
		/** The lattices heard. */
		private int heard;

		private static long key(int x, int z) {
			return ((long) x << 32) | (z & 0xFFFFFFFFL);
		}

		/** A lattice of points {@code step} blocks apart, {@code n} a side, its north-west point at {@code corner} (row by row). */
		public void hear(int[] corner, int step, int n, List<float[]> pts) {
			heard++;
			for (int k = 0; k < Math.min(pts.size(), n * n); k++) {
				int ax = corner[0] + (k % n) * step, az = corner[1] + (k / n) * step;
				points.putIfAbsent(key(ax, az), new Point(pts.get(k), heard));
			}
			if (points.size() > MOST) {
				int mx = corner[0] + step * n / 2, mz = corner[1] + step * n / 2;
				int[] d = new int[points.size()];
				int i = 0;
				for (long p : points.keySet()) {
					d[i++] = far(p, mx, mz);
				}
				Arrays.sort(d);
				int limit = d[MOST * 3 / 4];
				points.keySet().removeIf(p -> far(p, mx, mz) >= limit);
			}
		}

		private static int far(long p, int mx, int mz) {
			int x = (int) (p >> 32), z = (int) p;
			return Math.max(Math.abs(x - mx), Math.abs(z - mz));
		}

		/**
		 * A copy of the points within {@code radius} blocks of x z (and {@link #REACH} more), for a thread that reads
		 * them while this goes on hearing (lib.rs hands the water's thread its own {@code Arc} of the currents).
		 */
		public Currents near(int x, int z, int radius) {
			Currents c = new Currents();
			int r = radius + REACH;
			points.forEach((k, p) -> {
				if (far(k, x, z) <= r) {
					c.points.put(k, p);
				}
			});
			c.heard = heard;
			return c;
		}

		/** Forgets every point heard (another level, another world: its currents are not this one's). */
		public void clear() {
			points.clear();
			heard = 0;
		}

		/** How many points are kept. */
		public int size() {
			return points.size();
		}

		/**
		 * The current at x z (as {@link Terrain#flow}): the points round it of the first lattice heard there, blended
		 * (its own point counting most); null where nothing was heard round it, or where those points say more of it
		 * is off a stream than on one.
		 */
		public float[] at(double x, double z) {
			return at(x, z, null);
		}

		/**
		 * As {@link #at(double, double)}, where {@code wet} says whether a column holds water (the game's blocks): a point
		 * off a stream votes against the current only where there is water there, a pond or a lake beside it. Its dry
		 * bank says nothing of the water in it (Java, RC3: a stream narrower than the lattice, its points round it mostly
		 * on its banks, was outvoted and drawn as still water). Null: every point votes.
		 */
		public float[] at(double x, double z, java.util.function.BiPredicate<Integer, Integer> wet) {
			int cx = (int) Math.floor(x), cz = (int) Math.floor(z);
			int first = Integer.MAX_VALUE;
			for (int dz = -REACH; dz <= REACH; dz++) {
				for (int dx = -REACH; dx <= REACH; dx++) {
					Point p = points.get(key(cx + dx, cz + dz));
					if (p != null) {
						first = Math.min(first, p.lattice);
					}
				}
			}
			if (first == Integer.MAX_VALUE) {
				return null;
			}
			float[] sum = new float[3];
			float on = 0.0f, off = 0.0f;
			for (int dz = -REACH; dz <= REACH; dz++) {
				for (int dx = -REACH; dx <= REACH; dx++) {
					Point p = points.get(key(cx + dx, cz + dz));
					if (p == null || p.lattice != first) {
						continue;
					}
					float w = 1.0f / (0.5f + (float) (dx * dx + dz * dz));
					if (p.flow != null) {
						for (int i = 0; i < 3; i++) {
							sum[i] += p.flow[i] * w;
						}
						on += w;
					} else if (wet == null || wet.test(cx + dx, cz + dz)) {
						off += w;
					}
				}
			}
			if (!(on > 0.0f && on >= off)) {
				return null;
			}
			return new float[] {sum[0] / on, sum[1] / on, sum[2] / on};
		}
	}

	/**
	 * Whether {@code x z}, on water running {@code cx cz}, is in the slack water by a bank: land within a block and a
	 * half across the current.
	 */
	static boolean byBank(Terrain terrain, double x, double z, float cx, float cz) {
		float speed = hypot(cx, cz);
		if (speed < 0.05f) {
			return false;
		}
		double px = -cz / speed, pz = cx / speed;
		for (double r : new double[] {1.5, -1.5}) {
			Column c = terrain.column((int) Math.floor(x + px * r), (int) Math.floor(z + pz * r));
			if (c == null || !c.water()) {
				return true;
			}
		}
		return false;
	}

	/**
	 * How the water runs at x z, as the foam rides it: Ranges' current, read round the point and blended (its lattice
	 * is four blocks apart and gives the point nearest, so a stream narrower than that would have its current only here
	 * and there across it); where the map says nothing, the game's own running water, from its neighbours. Null where
	 * it doesn't run.
	 */
	public static float[] current(Terrain terrain, double x, double z) {
		float[] sum = new float[3];
		float weight = 0.0f;
		double[][] round = {{0.0, 0.0, 2.0}, {1.6, 0.0, 1.0}, {-1.6, 0.0, 1.0}, {0.0, 1.6, 1.0}, {0.0, -1.6, 1.0}};
		for (double[] r : round) {
			float[] f = terrain.flow(x + r[0], z + r[1]);
			if (f != null) {
				float w = (float) r[2];
				for (int i = 0; i < 3; i++) {
					sum[i] += f[i] * w;
				}
				weight += w;
			}
		}
		if (weight > 0.0f) {
			return new float[] {sum[0] / weight, sum[1] / weight, sum[2] / weight};
		}
		return engineFlow(terrain, (int) Math.floor(x), (int) Math.floor(z));
	}

	private static final int[][] EIGHT = {{1, 0}, {-1, 0}, {0, 1}, {0, -1}, {1, 1}, {1, -1}, {-1, 1}, {-1, -1}};

	/**
	 * The game's running water at block column x z: it runs away from still (source) water beside it, toward running
	 * water and lower water beside it, and off an edge where the ground drops away (a fall). Null for still water.
	 */
	static float[] engineFlow(Terrain terrain, int x, int z) {
		Column here = terrain.column(x, z);
		if (here == null || !(here.water() && here.flowing())) {
			return null;
		}
		float vx = 0.0f, vz = 0.0f;
		float drop = 0.0f;
		for (int[] d : EIGHT) {
			Column n = terrain.column(x + d[0], z + d[1]);
			if (n == null) {
				continue;
			}
			float len = (float) Math.sqrt(d[0] * d[0] + d[1] * d[1]);
			float push;
			if (n.water()) {
				push = 1.5f * (here.groundTop() - n.groundTop()) + (n.flowing() ? 0.3f : -0.6f);
			} else if (n.groundTop() < here.groundTop()) {
				drop = Math.max(drop, 1.0f);
				push = 1.0f;
			} else {
				push = 0.0f;
			}
			vx += d[0] / len * push;
			vz += d[1] / len * push;
		}
		float speed = hypot(vx, vz);
		return speed > 0.05f ? new float[] {vx / speed * 1.1f, vz / speed * 1.1f, 0.45f + 0.4f * drop} : null;
	}

	/** A mote in the air (or on the water). */
	public static final class Mote {
		Kind kind;
		double[] pos;
		float[] vel;
		/**
		 * Where it belongs: a gnat's swarm, a firefly's or a butterfly's height, a surf line's place on the water, the
		 * foot of a steam column.
		 */
		double[] home;
		float age;
		float life;
		float size;
		int seed;
		/**
		 * Two numbers of the kind's own: for surf the way inland (x, z); for an eddy its turn rate and its turn so far;
		 * for steam its spin rate and its column's strength; for the swell the way it rolls (x, z).
		 */
		float[] more;
		/** How far in a cave it is ({@link Cave#cave}), for what is lit as the water is: below 0 until it is looked at. */
		float dark;
		/**
		 * How far in out of the wind it is ({@link Cave#cave} where it starts: 0 under the open sky, 1 in a cave, under
		 * the land), for what the wind carries; below 0 until it is looked at. The wind it rides is the open's share.
		 */
		float sheltered;

		Mote(Kind kind, double[] pos, float[] vel, double[] home, float life, float size, int seed, float[] more) {
			this.kind = kind;
			this.pos = pos.clone();
			this.vel = vel.clone();
			this.home = home.clone();
			this.life = life;
			this.size = size;
			this.seed = seed;
			this.more = more.clone();
			this.dark = -1.0f;
			this.sheltered = -1.0f;
		}

		Mote copy() {
			Mote m = new Mote(kind, pos, vel, home, life, size, seed, more);
			m.age = age;
			m.dark = dark;
			m.sheltered = sheltered;
			return m;
		}

		/** The seed as the Rust's {@code u32} read as a number. */
		float seedUnit() {
			return (float) (seed & 0xFFFFFFFFL) * (1.0f / 4_294_967_296.0f);
		}

		public Kind kind() {
			return kind;
		}

		public double[] pos() {
			return pos;
		}

		public double[] home() {
			return home;
		}

		public float[] vel() {
			return vel;
		}

		public int seed() {
			return seed;
		}

		public float[] more() {
			return more;
		}

		public float age() {
			return age;
		}

		public float life() {
			return life;
		}
	}

	/** A mote as it is drawn this frame. */
	public static final class Drawn {
		public double[] pos;
		/** Its width in blocks. */
		public float size;
		public float sprite;
		/** Its colour and how solid it is, each 0 to 1. */
		public float[] color;
		/** How it is lit ({@link Light}). */
		public float glow;
		/** A turn about the view, in radians; for one lying flat, the way it points (radians from east toward south). */
		public float spin;
		/**
		 * 0: it faces the camera. Above 0: it lies flat on the water, this many times longer (along {@code spin}) than
		 * wide. Below 0: it faces the camera, as wide across as its negative says (a leaf turned edge on is narrow).
		 */
		public float flat;

		public Drawn(double[] pos, float size, float sprite, float[] color, float glow, float spin, float flat) {
			this.pos = pos;
			this.size = size;
			this.sprite = sprite;
			this.color = color;
			this.glow = glow;
			this.spin = spin;
			this.flat = flat;
		}

		public Drawn copy() {
			return new Drawn(pos.clone(), size, sprite, color.clone(), glow, spin, flat);
		}

		@Override
		public String toString() {
			return "Drawn" + Arrays.toString(pos) + " size " + size + " sprite " + sprite + " colour " + Arrays.toString(color)
					+ " glow " + glow + " spin " + spin + " flat " + flat;
		}
	}

	/** How high over a water block's top foam lies (its surface is 1/9 under the top: a hair above it). */
	static final double ON_WATER = -0.09;

	/** motes.rs {@code Rng}: a 64-bit xorshift; {@code next} its high half (a {@code u32}, here an {@code int}). */
	static final class Rng {
		long s;

		Rng(long s) {
			this.s = s;
		}

		int next() {
			s ^= s << 13;
			s ^= s >>> 7;
			s ^= s << 17;
			return (int) (s >>> 32);
		}

		/** 0 to 1. */
		float unit() {
			return (float) (next() >>> 8) / 16_777_216.0f;
		}

		float range(float a, float b) {
			return a + (b - a) * unit();
		}
	}

	/** 0 to 1 from two integers and a salt. */
	static float hashed(long x, long z, long salt) {
		long h = x * 0x9E3779B97F4A7C15L ^ z * 0xC2B2AE3D27D4EB4FL ^ salt;
		h ^= h >>> 31;
		h *= 0xBF58476D1CE4E5B9L;
		h ^= h >>> 29;
		return (float) (h & 0xFFFFFF) / 16_777_216.0f;
	}

	static float smooth(float a, float b, float x) {
		return Env.smoothstep(a, b, x);
	}

	/** How far off a volcano's smoke is seen (it is drawn so far, fading out from {@code SMOKE_FADE}). */
	public static final float SMOKE_RADIUS = 320.0f;
	static final float SMOKE_FADE = 220.0f;

	/** How far from the camera motes live, and where they start to fade. */
	public static final float RADIUS = 28.0f;
	static final float FADE_FROM = 21.0f;

	/** The seconds a wave takes to come in, break, wash up and draw back. */
	public static final float WAVE = 7.5f;

	/** How many of a kind there are at full activity, and how far out they spawn. */
	public static float[] budget(Kind kind) {
		return switch (kind) {
			case POLLEN -> new float[] {420.0f, 22.0f};
			case FLUFF -> new float[] {26.0f, 24.0f};
			case FIREFLY -> new float[] {120.0f, 26.0f};
			case BUTTERFLY -> new float[] {9.0f, 20.0f};
			case GNAT -> new float[] {72.0f, 20.0f};
			case MIST -> new float[] {30.0f, 26.0f};
			case GLINT -> new float[] {80.0f, 20.0f};
			case SAND -> new float[] {240.0f, 18.0f};
			case DUST -> new float[] {130.0f, 9.0f};
			case SPINDRIFT -> new float[] {280.0f, 18.0f};
			case STEAM -> new float[] {150.0f, 24.0f};
			case HAZE -> new float[] {340.0f, 28.0f};
			case SMOKE -> new float[] {120.0f, 28.0f};
			case EMBER -> new float[] {45.0f, 28.0f};
			case FOAM -> new float[] {260.0f, 24.0f};
			case WHITE_WATER -> new float[] {220.0f, 24.0f};
			case SURF -> new float[] {380.0f, 24.0f};
			case EDDY -> new float[] {16.0f, 24.0f};
			case RAPIDS -> new float[] {110.0f, 24.0f};
			case SWELL -> new float[] {46.0f, 26.0f};
			case WHITECAP -> new float[] {90.0f, 26.0f};
		};
	}

	public static float activity(Kind kind, Env env) {
		// (with the waves drawn, the foam on the water and the surf are theirs; the spray off a fall is still the motes')
		if (env.waves && (onWater(kind) || kind == Kind.SURF)) {
			return 0.0f;
		}
		// (what lives on the land's top, out of sight and out of the wind over a cave's roof: none deep in one; by a
		// skylight or a cave's mouth, some)
		float surface = 1.0f - env.under;
		return switch (kind) {
			case POLLEN, FLUFF, FIREFLY, BUTTERFLY, GNAT, MIST, GLINT, SAND, SPINDRIFT -> surface * activityOpen(kind, env);
			default -> activityOpen(kind, env);
		};
	}

	private static float b(boolean v) {
		return v ? 1.0f : 0.0f;
	}

	static float activityOpen(Kind kind, Env env) {
		return switch (kind) {
			case POLLEN -> env.pollen();
			case FLUFF -> env.fluff();
			case FIREFLY -> env.fireflies();
			case BUTTERFLY -> env.butterflies();
			case GNAT -> env.gnats();
			case MIST -> env.mist();
			case GLINT -> env.glint();
			case SAND -> env.sand();
			case DUST -> env.dust();
			case SPINDRIFT -> env.spindrift();
			case STEAM -> Math.max(env.steam() * env.steamDensity() * b(env.ventSize > 0.0f && env.ventColumn), grateSteam(env));
			case HAZE -> env.steam() * env.steamDensity() * b(env.ventSize > 0.0f);
			// (a dormant volcano: a faint wisp, no embers)
			case SMOKE -> b(env.volcanoSize > 0.0f) * (env.volcanoActive ? 1.0f : 0.12f);
			case EMBER -> b(env.volcanoSize > 0.0f && env.volcanoActive);
			case FOAM, EDDY, RAPIDS -> env.foam;
			case WHITE_WATER -> env.white * b(env.fallWidth > 0.0f);
			case SURF -> env.breakers;
			case SWELL -> env.sea * (0.45f + 0.55f * Math.min(env.windSpeed, 1.0f));
			case WHITECAP -> env.sea * Env.smoothstep(0.3f, 0.85f, env.windSpeed);
		};
	}

	/**
	 * Steam off a copper cave's vents ({@code Env.grates}): the more of the nearest within reach, a plume each, the
	 * thicker the stiller and the colder the air (never under half: a cave's air is damp and still), and the whole of
	 * the steam's share while one bursts ({@code Env.ventBursting}, James 1.0: "more dramatic"). Never more than the
	 * steam's budget (150 wisps), however many vents burst.
	 */
	static float grateSteam(Env env) {
		if (env.grateCount == 0) {
			return 0.0f;
		}
		float breath = Math.min(0.5f * env.grateCount, 1.0f) * Math.max(env.steamDensity(), 0.6f);
		return Math.min(breath * (0.55f + 0.45f * env.ventBursting) + 0.6f * env.ventBursting, 1.0f);
	}

	/** A column of a spring's steam: its foot on the water, and how strongly it steams. */
	record SteamColumn(double[] foot, float strength) {
	}

	/**
	 * One of the columns of hot water the vent's rising steam comes off ({@code k}, one of a score, the same every
	 * time): a column of the vent's own pool (env.vent: its middle and the top of its pool), found by trying a few
	 * places in the pool's middle round it in turn, each a block in from its rim; the foot of the steam on the water
	 * there, and how strongly it steams (the most near the middle). Null if there is no such water (a steam vent in the
	 * rock, a fissure, a point off its pool).
	 */
	static SteamColumn steamColumn(Env env, Terrain terrain, int k) {
		long vx = (long) Math.floor(env.vent[0]), vz = (long) Math.floor(env.vent[2]);
		float pool = 0.5f * Math.min(env.ventSize, 24.0f);
		float reach = 0.6f * pool + 1.0f;
		for (long t = 0; t < 16; t++) {
			long salt = (k & 0xFFFFFFFFL) * 16 + t;
			float a = hashed(vx, vz, 0xA9 ^ salt) * TAU, d = reach * (float) Math.sqrt(hashed(vx, vz, 0xD1 ^ salt));
			double x = env.vent[0] + cos(a) * d, z = env.vent[2] + sin(a) * d;
			// (the vent's own pool, at its height: not a terrace below it; and a block in from its rim)
			HotWater hot = hotWater(env, terrain, x, z);
			if (hot == null || !(hot.hot >= 1.0f)) {
				continue;
			}
			if (!inside(env, terrain, x, z, hot.surface)) {
				continue;
			}
			float near = 1.0f / (1.0f + sq(d / (pool + 1.5f)) * 0.6f);
			float strength = (0.55f + 0.45f * hashed(vx, vz, 0x57EA ^ salt)) * (0.6f + 0.4f * near);
			return new SteamColumn(new double[] {x, hot.surface + 0.05, z}, strength);
		}
		return null;
	}

	/** Whether the four columns round x z are a spring's water at {@code surface}'s height. */
	private static boolean inside(Env env, Terrain terrain, double x, double z, double surface) {
		double[][] four = {{1.0, 0.0}, {-1.0, 0.0}, {0.0, 1.0}, {0.0, -1.0}};
		for (double[] d : four) {
			HotWater h = hotWater(env, terrain, x + d[0], z + d[1]);
			if (h == null || !(Math.abs(h.surface - surface) < 0.5)) {
				return false;
			}
		}
		return true;
	}

	/** A hot spring's water at a column: its surface, and how hot its pool reads. */
	record HotWater(double surface, float hot) {
	}

	/**
	 * A hot spring's water at (x, z), if any: the surface there, and how hot its pool reads, 1 at the vent's own pool's
	 * height and less down each terrace step. Its pools are a field round the vent out to thirty blocks or so (its
	 * great pool, its terraces, pools Ranges tells no vent of), at the vent's height or stepping down from it a dozen
	 * blocks; never a river or the sea far under it, nor anything further off.
	 */
	static HotWater hotWater(Env env, Terrain terrain, double x, double z) {
		double reach = Math.max(0.5f * Math.min(env.ventSize, 24.0f) + 6.0f, 30.0f);
		if (Math.hypot(x - env.vent[0], z - env.vent[2]) > reach) {
			return null;
		}
		Column col = terrain.column((int) Math.floor(x), (int) Math.floor(z));
		if (col == null || !col.water()) {
			return null;
		}
		double surface = col.groundTop() + 1.0 + ON_WATER;
		float down = (float) (env.vent[1] - surface);
		if (!(down >= -1.5f && down < 12.0f)) {
			return null;
		}
		return new HotWater(surface, down < 1.0f ? 1.0f : 1.0f / (1.0f + (down - 0.5f) / 2.0f));
	}

	/**
	 * What the air carries when the wind in plants is on: how much of the air's speed it takes, how fast it catches up
	 * with it (a second's fraction), and how much of a gust's lift. Null for what moves its own way.
	 */
	static float[] carried(Kind kind) {
		return switch (kind) {
			case POLLEN -> new float[] {0.85f, 1.5f, 1.0f};
			// (dust hangs in still corners: a cave has no wind, an open plain's dust goes with it)
			case DUST -> new float[] {0.35f, 1.0f, 0.5f};
			case FLUFF -> new float[] {0.9f, 1.2f, 1.2f};
			case SAND -> new float[] {0.75f, 3.0f, 0.4f};
			case SPINDRIFT -> new float[] {0.85f, 3.5f, 0.5f};
			default -> null;
		};
	}

	/** Whether the kind lies on the water and fades out when it drifts off it. */
	static boolean onWater(Kind kind) {
		return kind == Kind.FOAM || kind == Kind.EDDY || kind == Kind.RAPIDS || kind == Kind.SWELL || kind == Kind.WHITECAP;
	}

	/**
	 * A wave's moment at a place on a shore, 0 to 1 (0 as it breaks): the same along a stretch of shore, so a wave
	 * comes in along it together, a little apart from the next stretch.
	 */
	static float wavePhase(float time, double x, double z) {
		float stretch = hashed((long) Math.floor(x / 7.0), (long) Math.floor(z / 7.0), 0x5EA);
		return fract(time / WAVE + 0.15f * stretch);
	}

	/** How far up the shore a wave has washed at {@code phase}: it runs up fast, then draws back slowly. */
	public static float wash(float phase) {
		return phase < 0.3f ? sin(phase / 0.3f * HALF_PI) : 1.0f - Env.smoothstep(0.3f, 0.95f, phase);
	}

	final List<Mote> list = new ArrayList<>(2048);
	private final Rng rng = new Rng(0x2545_F491_4F6C_DD1DL);
	private float time;
	/** Spawns owed to each kind, in fractions. */
	private final float[] owed = new float[KINDS];

	public Motes() {
	}

	public int len() {
		return list.size();
	}

	public boolean isEmpty() {
		return list.isEmpty();
	}

	public void clear() {
		list.clear();
		Arrays.fill(owed, 0.0f);
	}

	/** The motes alive (for the checks: read only). */
	public List<Mote> list() {
		return list;
	}

	/** How many of a kind are alive. */
	public int count(Kind kind) {
		int n = 0;
		for (Mote m : list) {
			if (m.kind == kind) {
				n++;
			}
		}
		return n;
	}

	/**
	 * A step of {@code dt} seconds round the camera at {@code eye}, looking along {@code look} (a unit vector).
	 * {@code amount} is the player's setting (1 the default, 0 none).
	 */
	public void step(float dt, double[] eye, float[] look, Env env, float amount, Terrain terrain) {
		dt = Math.clamp(dt, 0.0f, 0.1f);
		time += dt;
		float time = this.time;
		float[] wind = {env.wind[0] * env.windSpeed, env.wind[1] * env.windSpeed};
		float gust = 0.6f + 0.8f * env.gust;
		WindMath.Air air = env.air;
		Cave.Top top = (x, z) -> {
			Column c = terrain.column(x, z);
			return c == null ? Cave.UNKNOWN : c.groundTop() + 1.0f;
		};
		// move and age them
		int kept = 0;
		for (int index = 0; index < list.size(); index++) {
			Mote m = list.get(index);
			if (move(m, dt, time, wind, gust, air, env, eye, terrain, top)) {
				list.set(kept++, m);
			}
		}
		list.subList(kept, list.size()).clear();

		// bring each kind up to what the place and the hour call for, over a few seconds
		int[] counts = new int[KINDS];
		for (Mote m : list) {
			counts[m.kind.ordinal()]++;
		}
		for (Kind kind : Kind.ALL) {
			int k = kind.ordinal();
			float[] budget = budget(kind);
			float full = budget[0], reach = budget[1];
			float want = full * Math.clamp(activity(kind, env), 0.0f, 1.0f) * Math.clamp(amount, 0.0f, 3.0f);
			float have = counts[k];
			if (want <= have) {
				owed[k] = 0.0f;
				continue;
			}
			// (sand, glints and the water's foam come and go fast; the rest take their time)
			float rate = switch (kind) {
				case SAND, GLINT -> want * 1.5f;
				case FOAM, RAPIDS, SURF, WHITECAP, STEAM, HAZE -> want * 0.6f;
				// (a volcano's smoke comes off it steadily, about as fast as its puffs die, so the plume has puffs of
				// every age, from the crater up, not a cloud of them all born at once; its embers come and go fast)
				case SMOKE -> want / 32.0f;
				case EMBER -> want * 1.5f;
				default -> Math.max(want * 0.25f, 4.0f);
			};
			owed[k] = Math.min(owed[k] + rate * dt, want - have);
			int tries = 0;
			while (owed[k] >= 1.0f && tries < 64) {
				tries++;
				if (spawn(kind, eye, look, reach, env, terrain)) {
					owed[k] -= 1.0f;
				}
			}
			if (tries >= 64) {
				// (nowhere to put them just now)
				owed[k] = 0.0f;
			}
		}
	}

	/** One mote's step (the body of motes.rs's {@code retain_mut}): whether it is kept. */
	private static boolean move(Mote m, float dt, float time, float[] windAll, float gust, WindMath.Air air, Env env, double[] eye,
			Terrain terrain, Cave.Top top) {
		m.age += dt;
		// (what is lit as the water is, in a cave lit by the light there: looked at once, where it starts)
		if (m.dark < 0.0f) {
			m.dark = litAsWater(m.kind) ? Cave.cave(top, m.pos) : 0.0f;
		}
		// (no wind in a cave: what the wind carries hangs there, or drifts its own way)
		if (m.sheltered < 0.0f) {
			m.sheltered = litAsWater(m.kind) ? m.dark : Cave.cave(top, m.pos);
		}
		float open = 1.0f - m.sheltered;
		float[] wind = {windAll[0] * open, windAll[1] * open};
		float s = m.seedUnit() * 100.0f;
		float[] v3 = m.vel;
		// (with the wind in plants on, what the air carries rides the gusts where it is, as the leaves do)
		boolean ridden = false;
		float[] carried = carried(m.kind);
		if (air != null && carried != null) {
			float[] v = air.velocityAt(m.pos[0], m.pos[1], m.pos[2]);
			v = new float[] {v[0] * open, v[1] * open, v[2] * open};
			float carry = carried[0], rate = carried[1], settle = carried[2];
			boolean nearGround = m.kind == Kind.SAND || m.kind == Kind.SPINDRIFT;
			float wander = 0.18f * (1.0f - air.strength());
			float bob = switch (m.kind) {
				case POLLEN -> -0.02f + 0.07f * sin(time * 0.45f + s * 1.7f);
				case DUST -> -0.02f + 0.05f * sin(time * 0.45f + s * 1.7f);
				case FLUFF -> 0.12f * sin(time * 0.8f + s) - 0.05f;
				case SAND -> 0.25f * sin(time * 3.0f + s) - 0.1f;
				default -> 0.35f * sin(time * 4.0f + s) - 0.15f;
			};
			float lift = (nearGround ? Math.min(v[1], 0.8f) : v[1]) * settle;
			float[] target = {
					v[0] * carry + wander * sin(time * 0.7f + s),
					bob + lift,
					v[2] * carry + wander * cos(time * 0.6f + s * 2.3f),
			};
			toward(v3, target, dt * rate);
			ridden = true;
		}
		if (!ridden) {
			switch (m.kind) {
				case POLLEN, DUST -> {
					float drift = m.kind == Kind.POLLEN ? 2.2f : 0.25f;
					float[] target = {
							wind[0] * drift * gust + 0.18f * sin(time * 0.7f + s),
							-0.02f + 0.07f * sin(time * 0.45f + s * 1.7f),
							wind[1] * drift * gust + 0.18f * cos(time * 0.6f + s * 2.3f),
					};
					toward(v3, target, dt * 1.5f);
				}
				case FLUFF -> {
					float[] target = {
							wind[0] * 3.0f * gust,
							0.12f * sin(time * 0.8f + s) - 0.05f + 0.25f * env.gust * Math.max(sin(time * 0.31f + s), 0.0f),
							wind[1] * 3.0f * gust,
					};
					toward(v3, target, dt * 1.2f);
				}
				case FIREFLY -> {
					// a slow wander, kept near the height it started at
					float[] target = {
							0.45f * sin(time * 0.37f + s) + 0.25f * sin(time * 0.83f + s * 3.1f),
							0.3f * sin(time * 0.51f + s * 1.3f) + ((float) (m.home[1] - m.pos[1])) * 0.6f,
							0.45f * cos(time * 0.41f + s * 2.2f) + 0.25f * cos(time * 0.77f + s * 0.7f),
					};
					toward(v3, target, dt * 2.0f);
				}
				case BUTTERFLY -> {
					// a heading that keeps changing, a bobbing height, and now and then a dart
					float heading = s + time * 0.6f + 1.8f * sin(time * 0.23f + s) + 0.9f * sin(time * 1.1f + s * 2.0f);
					float speed = 1.1f + 0.6f * sin(time * 0.9f + s);
					float bob = 0.9f * sin(time * 5.0f + s) + ((float) (m.home[1] - m.pos[1])) * 1.5f;
					float[] target = {cos(heading) * speed + wind[0], bob, sin(heading) * speed + wind[1]};
					toward(v3, target, dt * 4.0f);
				}
				case GNAT -> {
					// each circles its swarm's centre on its own little orbit
					float a = time * (2.1f + fract(s * 0.37f)) + s, bb = time * (1.7f + fract(s * 0.61f)) + s * 2.0f, c = time * 2.9f + s * 3.0f;
					float r = 0.25f + 0.35f * fract(s * 0.13f);
					m.pos = new double[] {
							m.home[0] + (cos(a) * r + wind[0] * 0.2f),
							m.home[1] + (sin(c) * r * 0.6f),
							m.home[2] + (sin(bb) * r + wind[1] * 0.2f),
					};
					m.vel = new float[3];
				}
				case MIST -> {
					float[] target = {wind[0] * 0.8f + 0.05f * sin(time * 0.1f + s), 0.01f * sin(time * 0.2f + s), wind[1] * 0.8f};
					toward(v3, target, dt * 0.5f);
				}
				case GLINT -> {
				}
				case SPINDRIFT -> {
					// skimming the snow fast, lifted in the gusts
					float[] target = {wind[0] * 11.0f * gust, 0.35f * sin(time * 4.0f + s) + 0.5f * env.gust - 0.15f, wind[1] * 11.0f * gust};
					toward(v3, target, dt * 3.5f);
				}
				case STEAM -> {
					// rising off the water in its column, slowing as it cools; curling as it goes (the turbulence swirls
					// with height and time), and the higher it gets the more the wind takes it
					float t = m.age / m.life;
					float h = Math.max((float) (m.pos[1] - m.home[1]), 0.0f);
					float strength = m.more[1];
					float rise = (0.75f + 0.75f * strength) * (1.0f - 0.6f * t);
					float[] curl = {
							0.32f * sin(h * 1.3f + time * 0.9f + s) + 0.14f * sin(time * 0.37f + s * 2.0f),
							0.32f * cos(h * 1.1f - time * 0.7f + s * 2.0f) + 0.14f * cos(time * 0.29f + s * 3.0f),
					};
					float carriedBy = (0.35f + 0.3f * Math.min(h, 7.0f)) * gust;
					float[] target = {wind[0] * carriedBy + curl[0], rise, wind[1] * carriedBy + curl[1]};
					toward(v3, target, dt * 1.6f);
				}
				case SMOKE -> {
					// rising slowly off the crater, slowing as it cools; the higher the more the wind takes it, so the
					// plume leans downwind and spreads; a slow roll in it
					float t = m.age / m.life;
					float h = Math.max((float) (m.pos[1] - m.home[1]), 0.0f);
					float rise = 2.2f * (1.0f - 0.6f * t) + 0.3f;
					float carriedBy = (0.6f + 0.22f * Math.min(h, 45.0f)) * gust;
					float[] roll = {0.25f * sin(h * 0.3f + time * 0.2f + s * 9.0f), 0.25f * cos(h * 0.27f - time * 0.17f + s * 7.0f)};
					float[] target = {wind[0] * carriedBy + roll[0], rise, wind[1] * carriedBy + roll[1]};
					toward(v3, target, dt * 0.8f);
				}
				case EMBER -> {
					// tossed up off the lava, flickering in the heat's turbulence, slowing as it cools
					float[] jig = {0.9f * sin(time * 7.0f + s * 40.0f), 0.9f * cos(time * 6.1f + s * 31.0f)};
					float[] target = {wind[0] * 0.6f + jig[0], 0.6f, wind[1] * 0.6f + jig[1]};
					toward(v3, target, dt * 1.2f);
				}
				case HAZE -> {
					// drifting slowly over the water on the air, lifting a little as it goes and thinning
					float h = Math.max((float) (m.pos[1] - m.home[1]), 0.0f);
					float rise = 0.12f * (1.0f - smooth(1.2f, 2.2f, h)) + 0.04f;
					float[] target = {
							wind[0] * 0.3f * gust + 0.1f * sin(time * 0.23f + s * 9.0f),
							rise,
							wind[1] * 0.3f * gust + 0.1f * cos(time * 0.19f + s * 7.0f),
					};
					toward(v3, target, dt * 0.8f);
				}
				case SAND -> {
					float[] target = {wind[0] * 9.0f * gust, 0.25f * sin(time * 3.0f + s), wind[1] * 9.0f * gust};
					toward(v3, target, dt * 3.0f);
				}
				case FOAM, RAPIDS -> {
					// carried at the current where it is, turning a little in the eddies, slower in the slack water by
					// a bank; on still water it slows
					float[] cur = current(terrain, m.pos[0], m.pos[2]);
					if (cur != null) {
						float cx = cur[0], cz = cur[1], rough = cur[2];
						float eddy = (0.12f + 0.3f * rough) * (m.kind == Kind.RAPIDS ? 1.6f : 1.0f);
						float slack = byBank(terrain, m.pos[0], m.pos[2], cx, cz) ? 0.55f : 1.0f;
						cx *= slack;
						cz *= slack;
						float[] target = {cx + eddy * sin(time * 1.3f + s), 0.0f, cz + eddy * cos(time * 1.1f + s * 1.7f)};
						float k = Math.min(dt * 2.5f, 1.0f);
						m.vel[0] += (target[0] - m.vel[0]) * k;
						m.vel[2] += (target[2] - m.vel[2]) * k;
					} else {
						float k = 1.0f - Math.min(dt * 0.6f, 1.0f);
						m.vel[0] *= k;
						m.vel[2] *= k;
					}
				}
				case EDDY -> {
					// turning where it is, and drifting off downstream slowly
					m.more[1] += m.more[0] * dt;
					float[] cur = current(terrain, m.pos[0], m.pos[2]);
					if (cur != null) {
						float k = Math.min(dt * 1.0f, 1.0f);
						m.vel[0] += (cur[0] * 0.3f - m.vel[0]) * k;
						m.vel[2] += (cur[1] * 0.3f - m.vel[2]) * k;
					}
				}
				case WHITE_WATER -> {
					if (m.home[1] > m.pos[1]) {
						// (spray: rising, thinning, carried off by the wind)
						float[] target = {wind[0] * 1.2f, 0.5f, wind[1] * 1.2f};
						toward(v3, target, dt * 1.5f);
					} else {
						// (spreading from the plunge, slowing as it goes)
						m.vel[0] *= 1.0f - Math.min(dt * 0.5f, 1.0f);
						m.vel[2] *= 1.0f - Math.min(dt * 0.5f, 1.0f);
					}
				}
				case SURF -> {
					// up the shore and back with the waves, from its place on the water
					float reach = 1.2f + 1.6f * ((m.seed >>> 8) & 255) / 255.0f;
					float w = wash(wavePhase(time, m.home[0], m.home[2])) * reach;
					m.pos[0] = m.home[0] + m.more[0] * w;
					m.pos[2] = m.home[2] + m.more[1] * w;
					m.vel = new float[3];
				}
				case SWELL -> {
					float speed = 1.4f + 0.8f * env.windSpeed;
					m.vel = new float[] {m.more[0] * speed, 0.0f, m.more[1] * speed};
				}
				case WHITECAP -> m.vel = new float[] {wind[0] * 0.6f, 0.0f, wind[1] * 0.6f};
			}
		}
		// (what keeps to the water fades out when it drifts onto land or off what is known)
		if (onWater(m.kind) || m.kind == Kind.WHITE_WATER && m.home[1] <= m.pos[1]) {
			Column at = terrain.column((int) Math.floor(m.pos[0]), (int) Math.floor(m.pos[2]));
			if (at == null || !at.water()) {
				m.age = Math.max(m.age, m.life - 0.3f);
			}
		}
		for (int i = 0; i < 3; i++) {
			m.pos[i] += m.vel[i] * dt;
		}
		float dx = (float) (m.pos[0] - eye[0]), dy = (float) (m.pos[1] - eye[1]), dz = (float) (m.pos[2] - eye[2]);
		float keep = m.kind == Kind.SMOKE ? SMOKE_RADIUS + 16.0f : RADIUS + 4.0f;
		return m.age < m.life && dx * dx + dy * dy + dz * dz < keep * keep;
	}

	/** Each of {@code vel}'s three moved toward {@code target} by {@code rate} (at most all the way). */
	private static void toward(float[] vel, float[] target, float rate) {
		float k = Math.min(rate, 1.0f);
		for (int i = 0; i < 3; i++) {
			vel[i] += (target[i] - vel[i]) * k;
		}
	}

	private static boolean within(double[] pos, double[] eye, float radius) {
		float x = (float) (pos[0] - eye[0]), y = (float) (pos[1] - eye[1]), z = (float) (pos[2] - eye[2]);
		return x * x + y * y + z * z <= radius * radius;
	}

	private boolean push(Kind kind, double[] pos, float[] vel, double[] home, float life, float size, int seed, float[] more) {
		list.add(new Mote(kind, pos, vel, home, life, size, seed, more));
		return true;
	}

	private boolean spawn(Kind kind, double[] eye, float[] look, float reach, Env env, Terrain terrain) {
		Rng rng = this.rng;
		// somewhere round the camera, more often ahead of it than behind
		float angle = rng.unit() * TAU;
		float r = reach * (float) Math.sqrt(rng.unit());
		float ox = cos(angle) * r, oz = sin(angle) * r;
		if (ox * look[0] + oz * look[2] < 0.0f && rng.unit() < 0.6f) {
			ox = -ox;
			oz = -oz;
		}
		double x = eye[0] + ox, z = eye[2] + oz;
		float[] none = new float[2];
		if (kind == Kind.DUST) {
			// anywhere in the still air round the camera
			double y = eye[1] + rng.range(-3.0f, 4.0f);
			float life = rng.range(8.0f, 16.0f), size = rng.range(0.025f, 0.045f);
			int seed = rng.next();
			double[] p = {x, y, z};
			return push(kind, p, new float[3], p, life, size, seed, none);
		}
		if (kind == Kind.WHITE_WATER) {
			// round the foot of the fall nearest (env.fallAt), on its pool
			float rr = 0.5f * Math.min(env.fallWidth, 16.0f) + 1.5f;
			float a = rng.unit() * TAU, d = rr * (float) Math.sqrt(rng.unit());
			double wx = env.fallAt[0] + cos(a) * d, wz = env.fallAt[2] + sin(a) * d;
			Column col = terrain.column((int) Math.floor(wx), (int) Math.floor(wz));
			if (col == null || !col.water()) {
				return false;
			}
			double surface = col.groundTop() + 1.0 + ON_WATER;
			if (!within(new double[] {wx, surface, wz}, eye, RADIUS)) {
				return false;
			}
			int seed = rng.next();
			// (spray and mist the more of it the harder the fall: rising from the plunge, higher and in bigger soft
			// clouds off a tall one)
			boolean spray = rng.unit() < 0.4f + 0.3f * Math.min(env.white, 1.0f);
			float pushBy = rng.range(0.8f, 2.2f) * (0.5f + env.white);
			float[] vel;
			double y;
			float life, size;
			if (spray) {
				float up = 0.8f + 2.4f * Math.min(env.white, 1.0f);
				vel = new float[] {cos(a) * 0.3f, 0.6f, sin(a) * 0.3f};
				y = surface + rng.range(0.1f, up);
				life = rng.range(2.5f, 5.0f);
				size = rng.range(1.2f, 2.0f + 1.8f * Math.min(env.white, 1.0f));
			} else {
				vel = new float[] {cos(a) * pushBy, 0.0f, sin(a) * pushBy};
				y = surface;
				life = rng.range(1.5f, 4.0f);
				size = rng.range(0.35f, 0.8f);
			}
			// (spray's home is far over it, a fleck's under it: so each keeps its own way of moving)
			double[] home = {wx, spray ? 1.0e9 : y - 1.0, wz};
			return push(kind, new double[] {wx, y, wz}, vel, home, life, size, seed, none);
		}
		if (kind == Kind.SMOKE) {
			// off the crater's lava, over its middle, a little above it; the puffs as big as the crater is wide, so a
			// great crater's plume is a broad column, not a string of puffs
			float spread = 0.25f * Math.clamp(env.volcanoSize, 2.0f, 60.0f);
			float scale = Math.clamp((float) Math.sqrt(env.volcanoSize / 9.0f), 1.0f, 2.6f);
			float a = rng.unit() * TAU, d = spread * (float) Math.sqrt(rng.unit());
			double[] foot = {env.volcano[0] + cos(a) * d, env.volcano[1], env.volcano[2] + sin(a) * d};
			double[] pos = {foot[0], foot[1] + rng.range(0.3f, 2.0f), foot[2]};
			if (!within(pos, eye, SMOKE_RADIUS)) {
				return false;
			}
			float life = rng.range(30.0f, 46.0f), size = rng.range(2.5f, 4.0f) * scale;
			int seed = rng.next();
			float spin = rng.range(-0.08f, 0.08f), shade = rng.unit();
			return push(kind, pos, new float[] {0.0f, 1.0f, 0.0f}, foot, life, size, seed, new float[] {spin, shade});
		}
		if (kind == Kind.EMBER) {
			// from a column of the crater's lava (none off its rim), near enough to be seen
			float spread = 0.5f * Math.clamp(env.volcanoSize, 2.0f, 30.0f) + 0.5f;
			for (int t = 0; t < 4; t++) {
				float a = rng.unit() * TAU, d = spread * (float) Math.sqrt(rng.unit());
				double ex = env.volcano[0] + cos(a) * d, ez = env.volcano[2] + sin(a) * d;
				Column col = terrain.column((int) Math.floor(ex), (int) Math.floor(ez));
				if (col == null) {
					continue;
				}
				if (col.ground() != Scan.Class.LAVA || Math.abs(col.groundTop() + 0.9 - env.volcano[1]) > 2.5) {
					continue;
				}
				double[] pos = {ex, col.groundTop() + 1.0, ez};
				if (!within(pos, eye, RADIUS)) {
					return false;
				}
				float life = rng.range(1.0f, 2.4f), size = rng.range(0.06f, 0.1f);
				int seed = rng.next();
				float[] vel = {rng.range(-0.4f, 0.4f), rng.range(1.4f, 2.6f), rng.range(-0.4f, 0.4f)};
				return push(kind, pos, vel, pos, life, size, seed, new float[] {0.0f, 0.0f});
			}
			return false;
		}
		if (kind == Kind.HAZE) {
			// a sheet of haze low over any of the spring's pools, wherever on their water (it covers them): a few places
			// tried round the vent; thickest on the vent's own pool, lighter on each terrace down
			for (int t = 0; t < 6; t++) {
				float hr = Math.max(0.5f * Math.min(env.ventSize, 24.0f) + 6.0f, 30.0f);
				float a = rng.unit() * TAU, d = hr * (float) Math.sqrt(rng.unit());
				double hx = env.vent[0] + cos(a) * d, hz = env.vent[2] + sin(a) * d;
				HotWater w = hotWater(env, terrain, hx, hz);
				if (w == null) {
					continue;
				}
				// (a block in from the pool's rim, so the sheet lies over its water and not over the stone round it)
				if (!inside(env, terrain, hx, hz, w.surface)) {
					continue;
				}
				// (and the further from the vent the lighter: its own pool the thickest)
				float hot = w.hot * (0.45f + 0.55f / (1.0f + sq(d / (0.5f * Math.min(env.ventSize, 24.0f) + 3.0f)) * 0.25f));
				if (rng.unit() > 0.25f + 0.75f * hot) {
					return false;
				}
				double[] pos = {hx, w.surface + rng.range(0.3f, 0.9f), hz};
				if (!within(pos, eye, RADIUS)) {
					return false;
				}
				float life = rng.range(7.0f, 12.0f);
				float size = rng.range(1.8f, 2.8f);
				int seed = rng.next();
				float spin = rng.range(-0.12f, 0.12f);
				return push(kind, pos, new float[3], new double[] {hx, w.surface, hz}, life, size, seed, new float[] {spin, hot});
			}
			return false;
		}
		boolean offGrate = false;
		if (kind == Kind.STEAM && grateSteam(env) > 0.0f) {
			float pool = env.steam() * env.steamDensity() * b(env.ventSize > 0.0f && env.ventColumn);
			offGrate = rng.unit() * (pool + grateSteam(env)) < grateSteam(env);
		}
		if (offGrate) {
			// a wisp breathing up through one of the nearest grates (its open top), rising and curling as a spring's
			// steam does; a bursting vent's the more often, jetting up hard and high, bigger
			int n = env.grateCount;
			float[] bursts = new float[n];
			float total = 0.0f;
			for (int i = 0; i < n; i++) {
				bursts[i] = Env.ventBurst(env.grates[i], env.clock);
				total += 0.3f + 2.5f * bursts[i];
			}
			float pick = rng.unit() * total;
			int k = 0;
			while (k + 1 < n && pick > 0.3f + 2.5f * bursts[k]) {
				pick -= 0.3f + 2.5f * bursts[k];
				k++;
			}
			double[] g = env.grates[k];
			float burst = bursts[k];
			double[] foot = {g[0] + 0.5, g[1] + 1.0, g[2] + 0.5};
			float j = rng.unit() * TAU, jd = rng.range(0.0f, 0.4f);
			double[] pos = {foot[0] + cos(j) * jd, foot[1] + rng.range(0.0f, 0.2f), foot[2] + sin(j) * jd};
			if (!within(pos, eye, RADIUS)) {
				return false;
			}
			// (a taller, denser plume than a breath: some five blocks high, and a burst's twice that)
			float strength = rng.range(0.6f, 0.95f) + 0.75f * burst;
			float life = rng.range(3.5f, 6.0f) * (1.0f + 0.35f * burst);
			float size = rng.range(0.6f, 0.95f) * (1.0f + 0.6f * burst);
			int seed = rng.next();
			float spin = rng.range(-0.35f, 0.35f);
			return push(kind, pos, new float[] {0.0f, 1.0f + 2.6f * burst, 0.0f}, foot, life, size, seed, new float[] {spin, strength});
		}
		if (kind == Kind.STEAM) {
			// rising from one of the vent's own pool's columns of water (the same few every time, each as strong as it
			// is: its column of steam), found on the water in the pool's middle round Ranges' point; never off the
			// rock, so none where no such water is found (the other pools lie under the haze alone)
			SteamColumn column = steamColumn(env, terrain, Integer.remainderUnsigned(rng.next(), 20));
			if (column == null) {
				return false;
			}
			double[] foot = column.foot;
			float strength = column.strength;
			if (rng.unit() > strength) {
				return false;
			}
			float j = rng.unit() * TAU, jd = rng.range(0.0f, 0.45f + 0.25f * strength);
			double[] pos = {foot[0] + cos(j) * jd, foot[1] + rng.range(0.0f, 0.3f), foot[2] + sin(j) * jd};
			if (!within(pos, eye, RADIUS)) {
				return false;
			}
			float dense = env.steamDensity();
			float life = rng.range(4.0f, 7.5f) * (0.7f + 0.6f * dense);
			float size = rng.range(0.8f, 1.4f) * (0.7f + 0.5f * strength);
			int seed = rng.next();
			float spin = rng.range(-0.35f, 0.35f);
			return push(kind, pos, new float[] {0.0f, 0.6f, 0.0f}, foot, life, size, seed, new float[] {spin, strength});
		}
		Column col = terrain.column((int) Math.floor(x), (int) Math.floor(z));
		if (col == null) {
			return false;
		}
		double top = col.groundTop() + 1.0;
		boolean sandy = col.ground() == Scan.Class.GROUND + Habitat.Ground.SAND.ordinal()
				|| col.ground() == Scan.Class.GROUND + Habitat.Ground.RED_SAND.ordinal();
		boolean snowy = col.ground() == Scan.Class.GROUND + Habitat.Ground.SNOW.ordinal();
		double y;
		float life, size;
		switch (kind) {
			case POLLEN -> {
				y = top + (0.3f + 9.0f * rng.unit() * rng.unit());
				life = rng.range(7.0f, 15.0f);
				size = rng.range(0.03f, 0.055f);
			}
			case FLUFF -> {
				y = top + rng.range(0.5f, 6.0f);
				life = rng.range(9.0f, 18.0f);
				size = rng.range(0.1f, 0.15f);
			}
			case FIREFLY -> {
				y = top + rng.range(0.4f, 2.6f);
				life = rng.range(9.0f, 22.0f);
				size = rng.range(0.07f, 0.1f);
			}
			case BUTTERFLY -> {
				if (col.water()) {
					return false;
				}
				y = top + rng.range(0.6f, 2.2f);
				life = rng.range(14.0f, 30.0f);
				size = rng.range(0.24f, 0.32f);
			}
			case GNAT -> {
				if (!(col.water() || env.habitat.wet > 0.9f)) {
					return false;
				}
				y = top + rng.range(0.8f, 1.9f);
				life = rng.range(12.0f, 24.0f);
				size = 0.03f;
			}
			case MIST -> {
				if (!(col.water() || env.wetness > 0.3f || env.habitat.wet > 0.9f)) {
					return false;
				}
				y = top + rng.range(0.2f, 0.9f);
				life = rng.range(10.0f, 20.0f);
				size = rng.range(2.4f, 4.6f);
			}
			case GLINT -> {
				if (!snowy) {
					return false;
				}
				y = top + 0.02;
				life = rng.range(0.25f, 0.7f);
				size = rng.range(0.1f, 0.16f);
			}
			case SPINDRIFT -> {
				if (!(snowy || env.ice > 0.4f && !col.water())) {
					return false;
				}
				y = top + rng.range(0.05f, 1.1f);
				life = rng.range(0.8f, 2.0f);
				size = rng.range(0.035f, 0.06f);
			}
			case SAND -> {
				if (!sandy) {
					return false;
				}
				y = top + rng.range(0.05f, 0.7f);
				life = rng.range(0.8f, 1.8f);
				size = rng.range(0.03f, 0.05f);
			}
			// (on the water's surface; the rest is worked out below)
			case FOAM, SURF, EDDY, RAPIDS, SWELL, WHITECAP -> {
				if (!col.water()) {
					return false;
				}
				y = top + ON_WATER;
				life = 0.0f;
				size = 0.0f;
			}
			default -> {
				return false;
			}
		}
		// (not far above or below the camera: a cliff's top or a valley's floor is out of sight)
		if (Math.abs(y - eye[1]) > 16.0) {
			return false;
		}
		int seed = rng.next();
		double[] at = {x, y, z};
		switch (kind) {
			case FOAM -> {
				// on a stream's water, the more the rougher it runs
				// (gathering in the slack water along the banks; out in the stream only where it runs rough)
				float[] cur = current(terrain, x, z);
				if (cur == null) {
					return false;
				}
				float cx = cur[0], cz = cur[1], rough = cur[2];
				float speed = Math.max(hypot(cx, cz), 1e-3f);
				double ux = cx / speed, uz = cz / speed;
				boolean behind = !water(terrain, x, z, -ux * 1.5, -uz * 1.5) || !water(terrain, x, z, -ux * 3.0, -uz * 3.0);
				float keep = behind || byBank(terrain, x, z, cx, cz) ? 0.9f : 0.3f + 0.7f * rough;
				if (rng.unit() > keep) {
					return false;
				}
				life = rng.range(4.0f, 9.0f);
				size = rng.range(0.6f, 1.0f) * (1.0f + 0.4f * rough);
				return push(kind, at, new float[] {cx, 0.0f, cz}, at, life, size, seed, none);
			}
			case RAPIDS -> {
				// churned white water where it runs rough
				// (the roughness is the surface's fall downstream and the current's speed: white water only on a steep
				// or fast stretch, the more the steeper and faster)
				float[] cur = current(terrain, x, z);
				if (cur == null) {
					return false;
				}
				float rough = cur[2];
				if (rough < 0.55f || rng.unit() > (rough - 0.5f) * 2.0f) {
					return false;
				}
				life = rng.range(0.8f, 2.0f);
				size = rng.range(0.25f, 0.55f) * (0.7f + 0.6f * rough);
				return push(kind, at, new float[] {cur[0], 0.0f, cur[1]}, at, life, size, seed, none);
			}
			case EDDY -> {
				// where the current breaks: behind something standing in it (no water just upstream), beside a bank on
				// fast water, or where it turns (a bend, two streams meeting)
				float[] cur = current(terrain, x, z);
				if (cur == null) {
					return false;
				}
				float cx = cur[0], cz = cur[1], rough = cur[2];
				float speed = hypot(cx, cz);
				if (speed < 0.35f) {
					return false;
				}
				double ux = cx / speed, uz = cz / speed;
				// (just behind it: a short wake, not a blanket)
				boolean wake = !water(terrain, x, z, -ux * 1.2, -uz * 1.2) || !water(terrain, x, z, -ux * 2.0, -uz * 2.0);
				boolean shear = rough > 0.5f && (!water(terrain, x, z, -uz * 1.3, ux * 1.3) || !water(terrain, x, z, uz * 1.3, -ux * 1.3));
				float[] ahead = current(terrain, x + ux * 3.0, z + uz * 3.0);
				boolean turn = false;
				if (ahead != null) {
					float sa = Math.max(hypot(ahead[0], ahead[1]), 1e-3f);
					turn = (ahead[0] * cx + ahead[1] * cz) / (sa * speed) < 0.9f;
				}
				if (!(wake || turn || shear) || rng.unit() > 0.6f + 0.4f * rough) {
					return false;
				}
				float sense = rng.unit() < 0.5f ? -1.0f : 1.0f;
				life = rng.range(2.5f, 5.0f);
				size = rng.range(0.6f, 1.1f) * (0.8f + 0.4f * Math.min(speed, 2.0f));
				float[] more = {sense * (1.3f + 1.6f * rough), rng.unit() * TAU};
				return push(kind, at, new float[] {cx * 0.3f, 0.0f, cz * 0.3f}, at, life, size, seed, more);
			}
			case SURF -> {
				// where the water meets the shore: the land the nearest of eight ways, up to three blocks off
				int bx = (int) Math.floor(x), bz = (int) Math.floor(z);
				int[] shore = null;
				look:
				for (int rr = 1; rr <= 3; rr++) {
					for (int[] d : EIGHT) {
						Column c = terrain.column(bx + d[0] * rr, bz + d[1] * rr);
						if (c != null && !c.water() && c.groundTop() >= col.groundTop()) {
							shore = d;
							break look;
						}
					}
				}
				if (shore == null) {
					return false;
				}
				float len = (float) Math.sqrt(shore[0] * shore[0] + shore[1] * shore[1]);
				float[] inland = {shore[0] / len, shore[1] / len};
				// (a little further out than where it was found, so its wash ends on the beach)
				double back = rng.range(0.0f, 1.5f);
				double hx = x - inland[0] * back * 0.5, hz = z - inland[1] * back * 0.5;
				life = rng.range(2.0f, 4.0f) * WAVE;
				size = rng.range(0.55f, 1.0f);
				double[] home = {hx, y, hz};
				return push(kind, home, new float[3], home, life, size, seed, inland);
			}
			case SWELL, WHITECAP -> {
				// the open sea: still water (no current), no shore within a few blocks
				if (current(terrain, x, z) != null || !(water(terrain, x, z, 3.0, 0.0) && water(terrain, x, z, -3.0, 0.0)
						&& water(terrain, x, z, 0.0, 3.0) && water(terrain, x, z, 0.0, -3.0))) {
					return false;
				}
				if (kind == Kind.SWELL) {
					float[] way = env.seaWay;
					float len = hypot(way[0], way[1]);
					// (rolling in from the sea: against the way to it; with no sea known, with the wind)
					float[] roll = len > 0.1f ? new float[] {-way[0] / len, -way[1] / len} : env.wind.clone();
					life = rng.range(6.0f, 11.0f);
					size = rng.range(1.1f, 1.8f);
					return push(kind, at, new float[3], at, life, size, seed, roll);
				}
				life = rng.range(1.4f, 3.0f);
				size = rng.range(0.5f, 1.2f) * (0.7f + 0.6f * env.windSpeed);
				return push(kind, at, new float[3], at, life, size, seed, none);
			}
			default -> {
				Mote mote = new Mote(kind, at, new float[3], at, life, size, seed, none);
				if (kind == Kind.GNAT) {
					// a swarm at a time
					for (int i = 0; i < 18; i++) {
						Mote g = mote.copy();
						g.seed = rng.next();
						g.life = life + rng.range(-2.0f, 2.0f);
						list.add(g);
					}
				} else {
					list.add(mote);
				}
				return true;
			}
		}
	}

	/** Whether the column {@code dx dz} off x z is water. */
	private static boolean water(Terrain terrain, double x, double z, double dx, double dz) {
		Column c = terrain.column((int) Math.floor(x + dx), (int) Math.floor(z + dz));
		return c != null && c.water();
	}

	private static final float[] WHITE = {0.97f, 0.98f, 0.98f};
	private static final float[][] WINGS = {
			{1.0f, 0.62f, 0.12f},
			{1.0f, 0.93f, 0.35f},
			{0.98f, 0.98f, 0.95f},
			{0.45f, 0.68f, 1.0f},
			{0.95f, 0.45f, 0.3f},
			{0.75f, 0.55f, 0.95f},
	};

	/** The motes as sprites, into {@code out} (cleared first). {@code eye} is the camera. */
	public void draw(double[] eye, Env env, List<Drawn> out) {
		out.clear();
		float time = this.time;
		float dense = env.steamDensity();
		// (each mote's drawn, lit as the water is, in a cave if it is: `inCave`)
		int from = 0;
		float dark = 0.0f;
		for (Mote m : list) {
			inCave(out, from, dark);
			from = out.size();
			dark = m.dark;
			float s = m.seedUnit();
			float dx = (float) (m.pos[0] - eye[0]), dy = (float) (m.pos[1] - eye[1]), dz = (float) (m.pos[2] - eye[2]);
			float dist = (float) Math.sqrt(dx * dx + dy * dy + dz * dz);
			float far = m.kind == Kind.SMOKE
					? 1.0f - Math.clamp((dist - SMOKE_FADE) / (SMOKE_RADIUS - SMOKE_FADE), 0.0f, 1.0f)
					: 1.0f - Math.clamp((dist - FADE_FROM) / (RADIUS - FADE_FROM), 0.0f, 1.0f);
			float t = m.age / m.life;
			// in over the first tenth of its life, out over the last quarter
			// (and gone before it reaches the camera: a speck at your eye would fill the view; a puff of smoke, wide as
			// it is, sooner)
			float near = m.kind == Kind.SMOKE ? Env.smoothstep(2.0f, 9.0f, dist) : Env.smoothstep(0.35f, 1.4f, dist);
			// (a volcano's smoke, long-lived as it is, shows within a second, so its plume rises out of the crater)
			float fadeIn = m.kind == Kind.SMOKE ? Math.min(m.age / 0.8f, 1.0f) : Math.min(t / 0.1f, 1.0f);
			float envelope = fadeIn * Math.min((1.0f - t) / 0.25f, 1.0f) * far * near;
			if (envelope <= 0.003f) {
				continue;
			}
			Plain plain = (color, alpha, sprite) -> new Drawn(m.pos.clone(), m.size, sprite,
					new float[] {color[0], color[1], color[2], alpha * envelope}, Light.SCENE, 0.0f, 0.0f);
			FoamOf foam = (alpha, sprite, spin, flat) -> {
				Drawn d = plain.of(WHITE, alpha, sprite);
				d.glow = Light.FOAM;
				d.spin = spin;
				d.flat = flat;
				return d;
			};
			switch (m.kind) {
				case POLLEN -> {
					// (each catches the light now and then as it turns)
					float twinkle = 0.55f + 0.45f * sin(time * (1.5f + s * 2.0f) + s * 40.0f);
					out.add(plain.of(new float[] {1.0f, 0.95f, 0.72f}, 0.6f * twinkle, Sprite.SOLID));
				}
				case DUST -> out.add(plain.of(new float[] {0.92f, 0.9f, 0.84f}, 0.4f, Sprite.SOLID));
				case SAND -> out.add(plain.of(new float[] {0.87f, 0.77f, 0.56f}, 0.55f, Sprite.SOLID));
				case FLUFF -> {
					Drawn d = plain.of(new float[] {1.0f, 1.0f, 0.97f}, 0.85f, Sprite.FLUFF);
					d.spin = time * (0.4f + s) + s * 6.0f;
					out.add(d);
				}
				case FIREFLY -> {
					// long dark, then a slow pulse: each on its own clock
					float period = 2.4f + 3.0f * s;
					float phase = fract((time + s * 31.0f) / period);
					float pulse = Math.max(1.0f - (phase / 0.38f), 0.0f);
					float lit = (float) Math.pow(pulse * (1.0f - pulse) * 4.0f, 0.8f) * envelope;
					if (lit > 0.01f) {
						float[] color = {0.78f, 1.0f, 0.3f};
						out.add(new Drawn(m.pos.clone(), m.size * 6.0f, Sprite.SOFT, new float[] {color[0], color[1], color[2], 0.3f * lit}, Light.OWN, 0.0f, 0.0f));
						out.add(new Drawn(m.pos.clone(), m.size, Sprite.SOLID, new float[] {0.93f, 1.0f, 0.6f, lit}, Light.OWN, 0.0f, 0.0f));
					} else {
						// (the insect itself, barely seen)
						out.add(plain.of(new float[] {0.12f, 0.12f, 0.08f}, 0.5f, Sprite.SOLID));
					}
				}
				case BUTTERFLY -> {
					float[] color = WINGS[Integer.remainderUnsigned(m.seed, 6)];
					float flap = sin(time * 17.0f + s * 9.0f);
					float frame = flap > 0.35f ? Sprite.WINGS_OPEN : flap > -0.35f ? Sprite.WINGS_HALF : Sprite.WINGS_SHUT;
					// turned the way it flies, as far as a flat picture can be
					float spin = m.vel[0] * m.vel[0] + m.vel[2] * m.vel[2] > 0.01f ? 0.25f * sin(time * 2.0f + s) : 0.0f;
					Drawn d = plain.of(color, 1.0f, frame);
					d.spin = spin;
					out.add(d);
				}
				case GNAT -> out.add(plain.of(new float[] {0.1f, 0.1f, 0.08f}, 0.75f, Sprite.SOLID));
				case MIST -> {
					float breathe = 0.8f + 0.2f * sin(time * 0.2f + s * 20.0f);
					Drawn d = plain.of(new float[] {0.86f, 0.9f, 0.94f}, 0.075f * breathe * Math.max((float) Math.sqrt(env.mist()), 0.3f), Sprite.MIST);
					d.spin = s * 6.0f;
					out.add(d);
				}
				case SPINDRIFT -> out.add(plain.of(new float[] {0.96f, 0.98f, 1.0f}, 0.7f, Sprite.SOLID));
				case STEAM -> {
					// a wisp that spreads as it rises and thins out, turning slowly; quick to show at the water, the
					// thicker the colder and stiller the air
					float strength = m.more[1];
					float born = Math.min(m.age / 0.6f, 1.0f);
					float alpha = 0.8f * (0.45f + 0.55f * dense) * (0.55f + 0.45f * strength) * (float) Math.pow(1.0f - t, 1.3f) * born
							/ Math.max(envelope, 1e-3f) * far;
					Drawn d = plain.of(new float[] {1.0f, 1.0f, 1.0f}, Math.min(alpha, 0.5f), Sprite.PLUME);
					d.size = m.size * (1.0f + 2.8f * (float) Math.sqrt(t));
					d.spin = s * 6.0f + m.more[0] * m.age;
					d.glow = Light.VAPOUR;
					out.add(d);
				}
				case SMOKE -> {
					// a dark grey puff, spreading as it rises and thinning out: thin enough that the plume is a plume,
					// not a wall, however many lie behind each other
					float grey = 0.42f + 0.14f * m.more[1];
					// (as strong for most of its life, so the plume reads all the way up, not only at its foot)
					float alpha = 0.13f * (1.0f - smooth(0.55f, 1.0f, t)) * (env.volcanoActive ? 1.0f : 0.6f);
					Drawn d = plain.of(new float[] {grey, grey * 0.97f, grey * 0.94f}, alpha, Sprite.PLUME);
					d.size = m.size * (1.0f + 4.0f * (float) Math.sqrt(t));
					d.spin = s * 6.0f + m.more[0] * m.age;
					d.glow = Light.VAPOUR;
					out.add(d);
				}
				case EMBER -> {
					// a glowing speck, flickering, cooling from yellow-orange to dull red as it rises, with a faint glow
					// round it
					float flicker = 0.7f + 0.3f * sin(time * 23.0f + s * 50.0f);
					float hot = Math.max(1.0f - t, 0.0f);
					float[] color = {1.0f, 0.3f + 0.4f * hot, 0.08f + 0.12f * hot};
					float a = flicker * (float) Math.sqrt(hot) * envelope;
					out.add(new Drawn(m.pos.clone(), m.size * 5.0f, Sprite.SOFT, new float[] {color[0], color[1], color[2], 0.3f * a}, Light.OWN, 0.0f, 0.0f));
					out.add(new Drawn(m.pos.clone(), m.size, Sprite.SOLID, new float[] {color[0], color[1], color[2], a}, Light.OWN, 0.0f, 0.0f));
				}
				case HAZE -> {
					// a broad soft sheet hugging the water, spreading and thinning as it lifts; the thicker the colder
					// and stiller the air, and on the hotter pools
					float hot = m.more[1];
					float h = Math.max((float) (m.pos[1] - m.home[1]), 0.0f);
					float thin = 1.0f - smooth(0.6f, 2.4f, h);
					float alpha = 0.3f * (0.5f + 0.5f * dense) * (0.3f + 0.7f * hot) * thin;
					Drawn d = plain.of(new float[] {1.0f, 1.0f, 1.0f}, alpha, Sprite.MIST);
					d.size = m.size * (1.0f + 0.3f * t);
					d.spin = s * 6.0f + m.more[0] * m.age;
					d.glow = Light.VAPOUR;
					out.add(d);
				}
				case GLINT -> {
					float flash = sin(t * PI);
					out.add(new Drawn(m.pos.clone(), m.size, Sprite.SPARKLE, new float[] {1.0f, 1.0f, 1.0f, flash * far}, Light.OWN, s * 1.5f, 0.0f));
				}
				case FOAM -> {
					// a small soft fleck, a short line of bubbles, or a faint thin streak drawn out the way it drifts
					// (the longer the faster): each its own size and strength, so none line up as scratches
					float speed = hypot(m.vel[0], m.vel[2]);
					float heading = (float) Math.atan2(m.vel[2], m.vel[0]);
					float a = ((m.seed >>> 8) & 255) / 255.0f, bb = ((m.seed >>> 16) & 255) / 255.0f;
					float strength = 0.4f + 0.4f * a;
					switch (Integer.remainderUnsigned(m.seed, 5)) {
						case 0, 1 -> {
							Drawn d = foam.of(strength + 0.15f, Sprite.FOAM, heading + s * 3.0f, 1.0f + 0.6f * bb);
							d.size = m.size * (0.3f + 0.25f * bb);
							out.add(d);
						}
						case 2 -> {
							float c = cos(heading), dd = sin(heading);
							for (int k = 0; k < 3; k++) {
								float step = m.size * (0.22f + 0.1f * bb) * (k - 1.0f);
								Drawn d = foam.of(strength, Sprite.FOAM, s * 5.0f + k, 1.0f);
								d.pos = new double[] {m.pos[0] + c * step, m.pos[1], m.pos[2] + dd * step};
								d.size = m.size * (0.1f + 0.06f * fract((k + 1) * 7.3f * a));
								out.add(d);
							}
						}
						default -> {
							float along = (2.5f + 4.0f * bb) * (0.7f + 0.5f * Math.min(speed, 2.0f));
							Drawn d = foam.of(strength, Sprite.STREAK, heading + (bb - 0.5f) * 0.25f, along);
							d.size = m.size * (0.14f + 0.1f * a);
							out.add(d);
						}
					}
				}
				case RAPIDS -> {
					float heading = (float) Math.atan2(m.vel[2], m.vel[0]);
					float a = ((m.seed >>> 8) & 255) / 255.0f;
					Drawn d = foam.of(0.5f + 0.3f * s, Sprite.FOAM, heading + (a - 0.5f) * 0.5f, 1.8f + 1.6f * a);
					d.size = m.size * (1.0f + 0.4f * t);
					out.add(d);
					if ((m.seed & 1) == 0) {
						Drawn e = foam.of(0.55f, Sprite.STREAK, heading, 5.0f + 4.0f * a);
						e.size = m.size * 0.3f;
						out.add(e);
					}
				}
				case EDDY -> {
					// the swirl itself, and three flecks riding round it so its turning shows
					float turn = m.more[1];
					out.add(foam.of(0.45f, Sprite.SWIRL, turn, 1.0f));
					for (int k = 0; k < 3; k++) {
						float a = turn + k * 2.094f + s;
						float r = m.size * (0.22f + 0.08f * k);
						Drawn d = foam.of(0.6f, Sprite.STREAK, a + HALF_PI * signum(m.more[0]), 2.6f);
						d.pos = new double[] {m.pos[0] + cos(a) * r, m.pos[1], m.pos[2] + sin(a) * r};
						d.size = m.size * 0.14f;
						out.add(d);
					}
				}
				case WHITE_WATER -> {
					if (m.home[1] > m.pos[1]) {
						// (spray and mist: soft, see-through, swelling as it rises and thins)
						Drawn d = plain.of(new float[] {1.0f, 1.0f, 1.0f}, 0.3f * (1.0f - 0.7f * t), Sprite.PLUME);
						d.size = m.size * (1.0f + 1.3f * t);
						d.spin = s * 6.0f;
						d.glow = Light.VAPOUR;
						out.add(d);
					} else {
						// (white water driven out from the plunge: broken streaks along the way it goes, not round flecks)
						float spin = (float) Math.atan2(m.vel[2], m.vel[0]);
						Drawn d = foam.of(0.7f, Sprite.STREAK, spin, 3.2f);
						d.size = m.size * 0.55f;
						out.add(d);
					}
				}
				case SURF -> {
					// a line along the shore: bright as the wave breaks on it, spreading and thinning to lace as it
					// washes up, and fading as it draws back
					float phase = wavePhase(time, m.home[0], m.home[2]);
					float breaking = Env.smoothstep(0.0f, 0.06f, phase) * (1.0f - Env.smoothstep(0.2f, 0.85f, phase));
					float along = (float) Math.atan2(m.more[1], m.more[0]) + HALF_PI;
					float alpha = (0.15f + 0.85f * breaking) * envelope;
					if (alpha < 0.02f) {
						continue;
					}
					boolean fleck = Integer.remainderUnsigned(m.seed, 4) == 0;
					Drawn d = foam.of(1.0f, fleck ? Sprite.FOAM : Sprite.STREAK, along, fleck ? 1.6f : 4.5f);
					// (the lace left as it draws back: broken up, the line no longer whole)
					if (phase > 0.4f && Integer.remainderUnsigned(m.seed, 3) == 1) {
						d.sprite = Sprite.FOAM;
						d.flat = 1.6f;
					}
					d.color[3] = alpha;
					d.size = m.size * (1.0f + 0.6f * phase);
					out.add(d);
				}
				case SWELL -> {
					// a long faint crest across the way it rolls, a little lighter than the water
					float across = (float) Math.atan2(m.more[1], m.more[0]) + HALF_PI;
					float rise = sin(t * PI);
					Drawn d = plain.of(new float[] {0.9f, 0.95f, 1.0f}, 0.22f * rise, Sprite.STREAK);
					d.spin = across;
					d.flat = 9.0f;
					out.add(d);
				}
				case WHITECAP -> {
					// it breaks white and fades to lace
					float bell = (float) Math.pow(sin(t * PI), 0.6f);
					Drawn d = foam.of(0.9f * bell, Sprite.FOAM, s * 6.0f, 1.4f);
					d.size = m.size * (0.8f + 0.6f * t);
					out.add(d);
				}
			}
		}
		inCave(out, from, dark);
	}

	@FunctionalInterface
	private interface Plain {
		Drawn of(float[] color, float alpha, float sprite);
	}

	@FunctionalInterface
	private interface FoamOf {
		Drawn of(float alpha, float sprite, float spin, float flat);
	}

	/** Whether a kind is lit as the water is (foam, spray, mist, steam): in a cave by the light there, not the sky's. */
	static boolean litAsWater(Kind kind) {
		return switch (kind) {
			case MIST, SPINDRIFT, STEAM, FOAM, WHITE_WATER, SURF, EDDY, RAPIDS, SWELL, WHITECAP, HAZE -> true;
			default -> false;
		};
	}

	/**
	 * A mote's drawn ({@code out} from {@code from} on), {@code dark} in a cave ({@link Cave#cave}): what of it is lit by
	 * the sky's light (as foam, as vapour) told so, by the fraction of its light ({@link Light}), up to 0.4 of one,
	 * which motes.fsh reads back.
	 */
	static void inCave(List<Drawn> out, int from, float dark) {
		if (dark <= 0.0f) {
			return;
		}
		for (int i = from; i < out.size(); i++) {
			Drawn d = out.get(i);
			if (d.glow == Light.FOAM || d.glow == Light.VAPOUR) {
				d.glow += 0.4f * Math.min(dark, 1.0f);
			}
		}
	}

	// ---- f32 maths as the Rust has it

	static final float TAU = (float) (2.0 * Math.PI);
	static final float PI = (float) Math.PI;
	static final float HALF_PI = (float) (Math.PI / 2.0);

	static float sin(float x) {
		return (float) Math.sin(x);
	}

	static float cos(float x) {
		return (float) Math.cos(x);
	}

	static float hypot(float a, float b) {
		return (float) Math.hypot(a, b);
	}

	static float sq(float x) {
		return x * x;
	}

	/** Rust's {@code f32::fract}: the part after the point, with the number's sign. */
	static float fract(float x) {
		return x - (float) (x < 0.0f ? Math.ceil(x) : Math.floor(x));
	}

	/** Rust's {@code f32::signum}: 1 for +0, -1 for -0. */
	static float signum(float x) {
		return Float.isNaN(x) ? x : Math.copySign(1.0f, x);
	}
}
