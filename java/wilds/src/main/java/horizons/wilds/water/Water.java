package horizons.wilds.water;

import horizons.wilds.beach.Beach;
import horizons.wilds.env.Cave;
import horizons.wilds.env.Env;
import horizons.wilds.env.Habitat.Ground;
import horizons.wilds.motes.Motes;
import horizons.wilds.motes.Motes.Terrain;
import horizons.wilds.scan.Scan;
import horizons.wilds.scan.Scan.Class;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.function.Function;

/**
 * The water round the player as the waves need it (water.rs; render and data/water.wgsl draw from it): a map of
 * {@link #SIDE} by {@link #SIDE} columns, read straight from the client's loaded chunks ({@link Read}, column by column,
 * so it never waits on the undergrowth's scan) and made again when those chunks change or the player has gone a way,
 * each column saying:
 *
 * <ul>
 *   <li>where its water's surface is (a column of land: the surface of the water nearest it), and how far it is from
 *   the shore (blocks, signed: out on the water above 0, up the land below 0);</li>
 *   <li>how deep its water is (a column of land: how far its top stands above that water), so the waves feel the
 *   bottom as it shallows, steepen and break, and the swash knows a beach it can run up from a bank it can't;</li>
 *   <li>how far the wind has blown over open water to reach it (the fetch: a pond's waves stay small);</li>
 *   <li>how far open water reaches from it (still water and the shore by it: the swell comes in only off wide
 *   water);</li>
 *   <li>how its water runs (a stream's current and roughness, Ranges' or the game's own), and what it is: still water
 *   (the sea, a lake), running water, a soft shore (sand, gravel, mud: the swash runs up it) or a hard one.</li>
 * </ul>
 *
 * Nothing here changes a block: it is what the picture is drawn from.
 *
 * <p>Rust's {@code None} is null here (a {@code [f32; 4]} entry a {@code float[]}), but for the per-column work arrays
 * of {@code WaterMap::build}, which keep the Rust's NaN. The maps' entries are flat ({@code a[k * 4 + i]}), as the
 * shaders take them. Rust's {@code f32::min} and {@code max} pass over a NaN where Java's {@code Math} keeps it: see
 * {@link #min} and {@link #max}.
 */
public final class Water {
	/** Columns across the map. */
	public static final int SIDE = 128;

	/** What a column is (water.rs {@code kind}): the fourth entry of {@link WaterMap#b}. */
	public static final class Kind {
		/** Unknown, or land away from the water. */
		public static final float NONE = 0.0f;
		public static final float STILL = 1.0f;
		/**
		 * A column nothing was read of (its chunk not loaded), taken for the open sea at the level most of the map's
		 * water stands at: still water to the shaders, but drawn only where the game's own water is found at that
		 * level.
		 */
		public static final float GUESSED = 1.25f;
		public static final float RUNNING = 2.0f;
		/** Land at the water's edge the swash runs up (sand, gravel, mud, low enough), and land it can't. */
		public static final float SOFT = 3.0f;
		public static final float HARD = 4.0f;

		private Kind() {
		}
	}

	/** How far the shore distance is worked out, either side of the edge, in blocks. */
	public static final float SHORE_REACH = 32.0f;
	/** The longest fetch the map measures (past its edge the water is taken as open). */
	public static final float FETCH_MAX = 96.0f;

	/**
	 * The map: column (i, j) is block {@code origin + (i, j)}, row by row (z then x). Each of {@code a} to {@code d} is
	 * {@code SIDE * SIDE * 4} floats, four to a column, as the shaders take them (one RGBA32F texture each).
	 */
	public static final class WaterMap {
		public int[] origin = new int[2];
		/** Surface y (the top of the water), shore distance, depth (land: its height over the water), fetch. */
		public float[] a = new float[SIDE * SIDE * 4];
		/**
		 * Current x and z (blocks a second), roughness (0 to 1), kind. For still water and the land by it instead: how
		 * far open water reaches (the longest run of water from it, in blocks, up to {@code FETCH_MAX}); how freely
		 * its waves may move (0 at a wall: rock, a bank too high for the swash, a column nothing is known of; 1 a few
		 * blocks off one, and on a beach); and how hard its shore is (1 rock, 0 a beach), blended over a few blocks.
		 */
		public float[] b = new float[SIDE * SIDE * 4];
		/**
		 * The water's tint (the biome's, 0 to 1) and how light its bed is (0 mud to 1 sand); on land, the nearest
		 * water's.
		 */
		public float[] c = new float[SIDE * SIDE * 4];
		/**
		 * Falls (the game's falling water: a column of it standing a block and a half or more over water a block or
		 * more lower beside it): how churned the water is where one lands, 0 to 1, spreading out over its pool and
		 * fading; whether the column is a fall's (1: its top is the lip the water pours over; 0.5 the water just above,
		 * running to it); and how far the fall here or the one landing here drops, in blocks. 0 elsewhere. Its fourth:
		 * how far in under the land the water is ({@code cave::pack}).
		 */
		public float[] d = new float[SIDE * SIDE * 4];
		/**
		 * The falls on it, a group of falling columns side by side each: where the water lands, how far it drops and
		 * how wide it is (for the spray and the mist at its foot).
		 */
		public List<MapFall> falls = new ArrayList<>();
		/** Whether any water is on it. */
		public boolean wet;
		/**
		 * Whether any of its land's ground is known ({@code cave::pack_ground}): the look tones the water deep in a
		 * cave under it by that, though the map has no water of its own.
		 */
		public boolean caved;
		/**
		 * The tint of its water on average, and the level of its still water most of it lies at (for the water past
		 * the map), if it has any (null: none).
		 */
		public float[] tint = PLAIN_TINT.clone();
		public Float sea;
		/** What the sea has left on its beaches (beach.rs). */
		public List<Beach.Find> finds = new ArrayList<>();

		/** The map round block {@code centre}, the wind blowing {@code wind} (x, z). */
		public static WaterMap build(Terrain terrain, int[] centre, float[] wind) {
			return Water.build(terrain, centre, wind);
		}

		/**
		 * How many columns the map holds of still water, running water, soft and hard shore, land away from the water,
		 * unread columns taken for the open sea, and unknown (nothing read, no sea to take it for).
		 */
		public Columns columns() {
			int still = 0, running = 0, soft = 0, hard = 0, land = 0, guessed = 0, unknown = 0;
			for (int k = 0; k < SIDE * SIDE; k++) {
				float kind = b[k * 4 + 3];
				if (kind == Kind.GUESSED) {
					guessed++;
				} else if (kind == Kind.STILL) {
					still++;
				} else if (kind == Kind.RUNNING) {
					running++;
				} else if (kind == Kind.SOFT) {
					soft++;
				} else if (kind == Kind.HARD) {
					hard++;
				} else if (a[k * 4] > -1000.0f) {
					land++;
				} else {
					unknown++;
				}
			}
			return new Columns(still, running, soft, hard, land, guessed, unknown);
		}

		/** What the map holds at column x z, in words (null off the map), as {@link #columns} counts it. */
		public String describe(int x, int z) {
			float[][] at = at(x, z);
			if (at == null) {
				return null;
			}
			float kind = at[1][3];
			if (kind == Kind.GUESSED) {
				return "nothing read, taken for open sea";
			} else if (kind == Kind.STILL) {
				return "still water";
			} else if (kind == Kind.RUNNING) {
				return "running water";
			} else if (kind == Kind.SOFT) {
				return "soft shore";
			} else if (kind == Kind.HARD) {
				return "hard shore";
			} else if (at[0][0] > -1000.0f) {
				return "land near water";
			}
			return "far from water or unread";
		}

		/** Column x z's entries {@code {a, b}}, if it is on the map (else null). */
		public float[][] at(int x, int z) {
			int i = x - origin[0], j = z - origin[1];
			if (i < 0 || i >= SIDE || j < 0 || j >= SIDE) {
				return null;
			}
			int k = (j * SIDE + i) * 4;
			return new float[][] {Arrays.copyOfRange(a, k, k + 4), Arrays.copyOfRange(b, k, k + 4)};
		}

		/** Column x z's tint and bed ({@code c}), if it is on the map (else null). */
		public float[] tintAt(int x, int z) {
			int i = x - origin[0], j = z - origin[1];
			if (i < 0 || i >= SIDE || j < 0 || j >= SIDE) {
				return null;
			}
			int k = (j * SIDE + i) * 4;
			return Arrays.copyOfRange(c, k, k + 4);
		}

		/** Field by field the same (Rust's derived {@code PartialEq}). */
		public boolean sameAs(WaterMap o) {
			return Arrays.equals(origin, o.origin) && Arrays.equals(a, o.a) && Arrays.equals(b, o.b) && Arrays.equals(c, o.c)
					&& Arrays.equals(d, o.d) && falls.equals(o.falls) && wet == o.wet && caved == o.caved && Arrays.equals(tint, o.tint)
					&& java.util.Objects.equals(sea, o.sea) && finds.equals(o.finds);
		}
	}

	/**
	 * A fall on the water map ({@link WaterMap#falls}): the middle of where its water lands (x, the level it lands at,
	 * z), how far it drops and how many columns wide it is.
	 */
	public record MapFall(float[] foot, float drop, float width) {
		@Override
		public boolean equals(Object o) {
			return o instanceof MapFall f && Arrays.equals(foot, f.foot) && drop == f.drop && width == f.width;
		}

		@Override
		public int hashCode() {
			return Arrays.hashCode(foot) * 31 + Float.hashCode(drop) * 7 + Float.hashCode(width);
		}
	}

	/** Vanilla's water tint ({@code 0x3F76E4}), where no biome's is known. */
	public static final float[] PLAIN_TINT = {0x3F / 255.0f, 0x76 / 255.0f, 0xE4 / 255.0f};

	/** How light a bed of {@code ground} (a class) is, 0 dark mud to 1 pale sand. */
	public static float bedLightOf(int ground) {
		int g = (ground - Class.GROUND) & 0xFF;
		if (ground < Class.GROUND) {
			return 0.4f;
		} else if (g == Ground.SAND.ordinal() || g == Ground.SNOW.ordinal()) {
			return 0.95f;
		} else if (g == Ground.RED_SAND.ordinal()) {
			return 0.75f;
		} else if (g == Ground.GRAVEL.ordinal()) {
			return 0.55f;
		} else if (g == Ground.MUD.ordinal()) {
			return 0.12f;
		} else if (g == Ground.DIRT.ordinal() || g == Ground.PODZOL.ordinal() || g == Ground.GRASS.ordinal()) {
			return 0.3f;
		}
		return 0.42f;
	}

	/**
	 * The map's columns by what they are ({@link WaterMap#columns}). Land away from the water and columns nothing was
	 * read of look alike to the shaders ({@code unknown} holds both where no level reaches); {@link Read#coverage}
	 * tells them apart.
	 */
	public record Columns(int still, int running, int soft, int hard, int land, int guessed, int unknown) {
	}

	/** How much of the map's square was read: columns, and chunks loaded with something in them, of all there are. */
	public record Coverage(int read, int columns, int chunksRead, int chunks) {
	}

	/**
	 * The land under a map round {@code centre}, read straight from the client's chunks (each column's ground and bed,
	 * as the scan reads them), with a margin of a few columns past its edge for the questions asked across it: so the
	 * map never waits on the undergrowth's scan, which reads only so far and so many chunks at a time.
	 */
	public static final class Read implements Terrain {
		private final int[] origin;
		private final int side;
		private final Scan.ColumnRead[] columns;
		private final Motes.Covered[] covered;
		private final Coverage coverage;

		public Read(Scan.World world, byte[] classes, int[] centre) {
			int half = SIDE / 2;
			origin = new int[] {centre[0] - half - MARGIN, centre[1] - half - MARGIN};
			side = SIDE + 2 * MARGIN;
			columns = new Scan.ColumnRead[side * side];
			covered = new Motes.Covered[side * side];
			int k = 0;
			for (int j = 0; j < side; j++) {
				for (int i = 0; i < side; i++) {
					int[] at = {origin[0] + i, origin[1] + j};
					Scan.ColumnRead read = Scan.columnAt(world, classes, at);
					covered[k] = read != null && !read.water() ? coveredAt(world, classes, at, read) : null;
					columns[k] = read;
					k++;
				}
			}
			// (over the map itself)
			int[] lo = {centre[0] - half, centre[1] - half}, hi = {centre[0] + half - 1, centre[1] + half - 1};
			int read = 0, chunks = 0, chunksRead = 0;
			for (int j = 0; j < SIDE; j++) {
				for (int i = 0; i < SIDE; i++) {
					read += columns[(j + MARGIN) * side + i + MARGIN] != null ? 1 : 0;
				}
			}
			for (int cz = lo[1] >> 4; cz <= hi[1] >> 4; cz++) {
				for (int cx = lo[0] >> 4; cx <= hi[0] >> 4; cx++) {
					chunks++;
					chunksRead += world.top(cx * 16, cz * 16) > world.bottom() ? 1 : 0;
				}
			}
			coverage = new Coverage(read, SIDE * SIDE, chunksRead, chunks);
		}

		public Coverage coverage() {
			return coverage;
		}

		private int index(int x, int z) {
			int i = x - origin[0], j = z - origin[1];
			return i >= 0 && i < side && j >= 0 && j < side ? j * side + i : -1;
		}

		private Scan.ColumnRead get(int x, int z) {
			int k = index(x, z);
			return k < 0 ? null : columns[k];
		}

		@Override
		public Motes.Column column(int x, int z) {
			Scan.ColumnRead c = get(x, z);
			return c == null ? null : new Motes.Column(c.groundTop(), c.ground(), c.water(), c.flowing());
		}

		@Override
		public Integer bed(int x, int z) {
			Scan.ColumnRead c = get(x, z);
			return c == null ? null : c.bed();
		}

		@Override
		public Float bedLight(int x, int z) {
			Scan.ColumnRead c = get(x, z);
			return c == null || c.bed() == null ? null : bedLightOf(c.bedGround());
		}

		@Override
		public Motes.Covered covered(int x, int z) {
			int k = index(x, z);
			return k < 0 ? null : covered[k];
		}
	}

	/**
	 * How far under the top of a column water is looked for (an overhang's underside, a lily pad's water, a cave's pool
	 * under the land): a cliff's ledge over the sea may be a score of blocks thick, and a cave's roof more. RC6 (James):
	 * an oasis cave's pool 33 blocks under the desert, a shaft open to the sky over its middle. Looked for 24 blocks
	 * down, the map had only the water under the shaft (Wilds' look) and none under the roof round it (the game's own
	 * water): a grey square in a turquoise pool. Found, the roof's water joins the shaft's at its level, one body of
	 * water with one look ({@link #oneLook}).
	 */
	private static final int COVER_DEPTH = 64;

	/**
	 * The water under the top of column x z (read as {@code read}, not water), if any: straight under a block lying on
	 * it (a lily pad), or under an overhang with air between; its top, bed and whether it runs. Water sealed in the rock
	 * with no air over it (a spring's source in a cave's roof) is looked past, to the water under air below it.
	 */
	public static Motes.Covered coveredAt(Scan.World world, byte[] classes, int[] xz, Scan.ColumnRead read) {
		int x = xz[0], z = xz[1];
		int bottom = world.bottom();
		// (the block over the one looked at is open: air, a plant; the water must have that over it, or be straight
		// under the top. Ground again under a gap is looked under too: a cliff's ledge may have a hollow in it over the
		// water, and the water under both is the sea's still; a pool in a cave under the land is told from it by whether
		// it reaches open water at its level, `WaterMap::build` and `FarMap::build` alike)
		// (whether the block over the one looked at is open, and the one over that: water under a lily pad with air over
		// it is open water, not sealed in the rock. RC6: a cave's pool with lily pads on it under the roof)
		boolean open = false, openOver = true;
		int y = read.groundTop() - 1;
		while (y >= Math.max(bottom, read.groundTop() - COVER_DEPTH)) {
			int c = Scan.classOf(classes, world.block(x, y, z));
			if (Class.isWater(c)) {
				if (!open && !openOver && y != read.groundTop() - 1) {
					// (sealed in the rock: past it)
					while (y >= bottom && Class.isWater(Scan.classOf(classes, world.block(x, y, z)))) {
						y--;
					}
					open = false;
					openOver = false;
					continue;
				}
				int below = y - 1;
				while (below >= bottom && Class.isWater(Scan.classOf(classes, world.block(x, below, z)))) {
					below--;
				}
				int bedClass = below >= bottom ? Scan.classOf(classes, world.block(x, below, z)) : Class.SOLID;
				Integer bed = below >= bottom && bedClass != Class.AIR ? below : null;
				return new Motes.Covered(y, bed, bed == null ? 0.45f : bedLightOf(bedClass), c == Class.FLOWING);
			}
			openOver = open;
			open = !Class.isGround(c);
			y--;
		}
		return null;
	}

	private static final int MARGIN = 3;

	/** What the surface of a source's water is above the block it fills (vanilla's 8/9). */
	public static final float SURFACE = 8.0f / 9.0f;

	private static final int[][] FOUR = {{1, 0}, {-1, 0}, {0, 1}, {0, -1}};
	private static final int[][] EIGHT_ROUND = {{-1, -1}, {0, -1}, {1, -1}, {-1, 0}, {1, 0}, {-1, 1}, {0, 1}, {1, 1}};

	private static boolean inside(int i, int j) {
		return i >= 0 && i < SIDE && j >= 0 && j < SIDE;
	}

	/**
	 * How far in under the land each column's water is ({@code cave::cave}, packed into {@code d}'s fourth,
	 * {@code cave::pack}): at its surface, and at its foot where it stands a block and a half over what is beside it (a
	 * fall's face, look.wgsl, between the two: the game's falling water down a shaft, whether or not it lands in water
	 * the map has). Land takes the most of the water beside it, so the shaders, reading it between the columns'
	 * middles, never fade a cave's pool toward the open sky at its edge; unless it has water of its own under it in a
	 * cave (a pool or a stream under the rock, not the map's water: {@link #coveredAt}), which takes its own, and its
	 * block's y with it ({@code cave::pack_pool}), so the shaders can tone the game's own water there as the cave's.
	 *
	 * <p>Land with no pool under it takes its ground's y ({@code cave::pack_ground}), for water far under it, deep in a
	 * cave the map knows nothing of. Whether any land took it.
	 */
	private static boolean caves(float[] d, Terrain terrain, boolean[] water, float[] surface, float[] a, Motes.Covered[] under, int[] origin) {
		Cave.Top top = (x, z) -> {
			Motes.Column c = terrain.column(x, z);
			return c == null ? Cave.UNKNOWN : c.groundTop() + 1.0f;
		};
		float[] cave = new float[SIDE * SIDE];
		boolean caved = false;
		for (int k = 0; k < SIDE * SIDE; k++) {
			if (!(water[k] && Float.isFinite(surface[k]))) {
				continue;
			}
			int x = origin[0] + k % SIDE, z = origin[1] + k / SIDE;
			float here = Cave.cave(top, new double[] {x + 0.5, surface[k], z + 0.5});
			// (its foot, where it stands a block and a half or more over what is beside it, a face of it showing: where
			// that face ends, on what is lowest beside it or a block over its bed)
			int i = k % SIDE, j = k / SIDE;
			float lowest = Float.POSITIVE_INFINITY;
			for (int[] dd : FOUR) {
				int ni = i + dd[0], nj = j + dd[1];
				if (!inside(ni, nj)) {
					continue;
				}
				int n = nj * SIDE + ni;
				float v = water[n] ? surface[n] : top.top(x + dd[0], z + dd[1]);
				// (a None, NaN here, is passed over)
				if (!Float.isNaN(v)) {
					lowest = min(lowest, v);
				}
			}
			float foot = lowest < surface[k] - 1.5f
					? Cave.cave(top, new double[] {x + 0.5, max(lowest, surface[k] - a[k * 4 + 2] + 1.0f), z + 0.5})
					: here;
			// (in a cave's biome, a cave's pool however much sky a shaft over it lets in: Java, RC4. An oasis cave's pool
			// under a skylight took the open sky's look there, grey and mirror-like, and the cave's under the rock
			// round it, a hard edge between)
			if (caveBiome(terrain, x, (int) Math.floor(surface[k]), z)) {
				here = 1.0f;
				foot = 1.0f;
			}
			cave[k] = here;
			d[k * 4 + 3] = Cave.pack(here, foot);
		}
		oneLook(d, cave, water, surface);
		for (int k = 0; k < SIDE * SIDE; k++) {
			if (water[k]) {
				continue;
			}
			int x = origin[0] + k % SIDE, z = origin[1] + k / SIDE;
			Motes.Covered pool = under[k];
			if (pool != null) {
				float here = caveBiome(terrain, x, pool.top(), z) ? 1.0f
						: Cave.cave(top, new double[] {x + 0.5, (double) (pool.top() + SURFACE), z + 0.5});
				if (here > 0.0f) {
					d[k * 4 + 3] = Cave.packPool(here, pool.top());
					continue;
				}
			}
			int i = k % SIDE, j = k / SIDE;
			float most = 0.0f;
			for (int[] dd : EIGHT_ROUND) {
				int ni = i + dd[0], nj = j + dd[1];
				if (inside(ni, nj)) {
					int n = nj * SIDE + ni;
					if (water[n]) {
						most = max(most, cave[n]);
					}
				}
			}
			Motes.Column c = terrain.column(x, z);
			if (c != null) {
				caved = true;
				d[k * 4 + 3] = Cave.packGround(most, c.groundTop() + 1);
			} else {
				d[k * 4 + 3] = Cave.pack(most, most);
			}
		}
		return caved;
	}

	/**
	 * Whether water at {@code y} is in a cave's biome: there, or in the air over it (Ranges' cave biomes may begin some
	 * blocks over a pool, the land's own biome round the water itself: RC5).
	 */
	private static boolean caveBiome(Terrain terrain, int x, int y, int z) {
		return terrain.caveBiome(x, y, z) || terrain.caveBiome(x, y + 4, z) || terrain.caveBiome(x, y + 8, z);
	}

	/** The share of a body of water's columns under a roof from which all of it takes the cave's look ({@link #oneLook}). */
	static final float BODY_CAVE = 0.4f;

	/**
	 * One look for each body of water (Java, RC5): its columns joined side by side at one level. Where
	 * {@link #BODY_CAVE} or more of them are under a roof, all of it is a cave's water, the columns under a shaft or
	 * an opening in the roof too; otherwise each column keeps its own (a sea or a lake by a ledge). James: an oasis
	 * cave's pool under an 8 by 8 shaft had a grey, mirror-like square in its middle (the open sky's look) and the
	 * cave's clear turquoise round it. The biome can't be asked: Ranges' oasis cave there begins 7 blocks over the
	 * pool, which stands in its desert biome.
	 */
	static void oneLook(float[] d, float[] cave, boolean[] water, float[] surface) {
		int[] body = new int[SIDE * SIDE];
		java.util.Arrays.fill(body, -1);
		int[] queue = new int[SIDE * SIDE];
		for (int start = 0; start < SIDE * SIDE; start++) {
			if (!water[start] || body[start] >= 0 || !Float.isFinite(surface[start])) {
				continue;
			}
			int head = 0, tail = 0, roofed = 0;
			queue[tail++] = start;
			body[start] = start;
			while (head < tail) {
				int k = queue[head++];
				roofed += cave[k] >= 0.5f ? 1 : 0;
				int i = k % SIDE, j = k / SIDE;
				for (int[] dd : FOUR) {
					int ni = i + dd[0], nj = j + dd[1];
					if (!inside(ni, nj)) {
						continue;
					}
					int n = nj * SIDE + ni;
					if (water[n] && body[n] < 0 && Float.isFinite(surface[n]) && Math.abs(surface[n] - surface[k]) < 0.5f) {
						body[n] = start;
						queue[tail++] = n;
					}
				}
			}
			if (roofed > 0 && roofed < tail && roofed >= BODY_CAVE * tail) {
				for (int q = 0; q < tail; q++) {
					int k = queue[q];
					cave[k] = 1.0f;
					d[k * 4 + 3] = Cave.pack(1.0f, 1.0f);
				}
			}
		}
	}

	/** {@link #fallsOf}'s answer: the map's {@code d} and its falls. */
	private record Falls(float[] d, List<MapFall> falls) {
	}

	/**
	 * The falls on a map ({@link WaterMap#d} and {@code falls}), from its columns: which hold water ({@code water}),
	 * the game's running water ({@code flowing}), their water's surface and their entries {@code a} (the depth third).
	 */
	private static Falls fallsOf(int[] origin, boolean[] water, boolean[] flowing, float[] surface, float[] a) {
		int side = SIDE;
		int n = water.length;
		float[] d = new float[n * 4];
		// the falling columns: the game's running water standing a block and a half or more, beside water a block or
		// more lower (its water pours over to it); how far it drops, and the level its water lands at (the lowest beside)
		float[][] fall = new float[n][];
		for (int j = 0; j < side; j++) {
			for (int i = 0; i < side; i++) {
				int k = j * side + i;
				float depth = a[k * 4 + 2];
				if (!water[k] || !flowing[k] || depth < 1.5f) {
					continue;
				}
				float lowest = Float.POSITIVE_INFINITY;
				for (int[] r : FOUR) {
					int ni = i + r[0], nj = j + r[1];
					if (inside(ni, nj) && water[nj * side + ni]) {
						lowest = min(lowest, surface[nj * side + ni]);
					}
				}
				if (surface[k] - lowest >= 1.0f) {
					fall[k] = new float[] {surface[k] - lowest, lowest};
				}
			}
		}
		// where each lands: the water beside it at about its bed's level, churned, the churn spreading over that water
		// and fading, the further the bigger the fall; a fall's own column a lip, the water just above running to it
		List<float[]> sources = new ArrayList<>();
		for (int j = 0; j < side; j++) {
			for (int i = 0; i < side; i++) {
				int k = j * side + i;
				if (fall[k] == null) {
					continue;
				}
				float drop = fall[k][0], landing = fall[k][1];
				d[k * 4 + 1] = 1.0f;
				d[k * 4 + 2] = max(d[k * 4 + 2], drop);
				for (int[] r : FOUR) {
					int ni = i + r[0], nj = j + r[1];
					if (!inside(ni, nj)) {
						continue;
					}
					int k2 = nj * side + ni;
					if (!water[k2]) {
						continue;
					}
					// (a cascade's next fall may be what it lands on: its top churned white, not a still step)
					if (fall[k2] == null && Math.abs(surface[k2] - surface[k]) < 0.5f) {
						d[k2 * 4 + 1] = max(d[k2 * 4 + 1], 0.5f);
					} else if (surface[k2] < landing + 0.6f) {
						sources.add(new float[] {ni, nj, drop, surface[k2]});
					}
				}
			}
		}
		for (float[] s : sources) {
			int si = (int) s[0], sj = (int) s[1];
			float drop = s[2], level = s[3];
			float strength = 0.6f + 0.4f * Env.smoothstep(1.0f, 10.0f, drop);
			float r = Math.min(1.5f + 0.35f * drop, 6.0f);
			int reach = (int) Math.ceil(r) + 1;
			for (int dj = -reach; dj <= reach; dj++) {
				for (int di = -reach; di <= reach; di++) {
					int i = si + di, j = sj + dj;
					if (!inside(i, j)) {
						continue;
					}
					int k = j * side + i;
					if (!water[k] || Math.abs(surface[k] - level) > 1.2f) {
						continue;
					}
					float churn = strength * (float) Math.exp(-((float) (di * di + dj * dj)) / (r * r));
					if (churn > d[k * 4]) {
						d[k * 4] = churn;
						d[k * 4 + 2] = max(d[k * 4 + 2], drop);
					}
				}
			}
		}
		// the falls one by one: the falling columns side by side (any way round) as one, landing where its columns do
		List<MapFall> falls = new ArrayList<>();
		boolean[] seen = new boolean[n];
		for (int start = 0; start < n; start++) {
			if (fall[start] == null || seen[start]) {
				continue;
			}
			float s0 = 0, s1 = 0, s2 = 0, count = 0, drop = 0;
			ArrayList<Integer> group = new ArrayList<>();
			group.add(start);
			seen[start] = true;
			while (!group.isEmpty()) {
				int k = group.remove(group.size() - 1);
				int i = k % SIDE, j = k / SIDE;
				float h = fall[k][0], landing = fall[k][1];
				s0 = s0 + i + 0.5f;
				s1 = s1 + landing;
				s2 = s2 + j + 0.5f;
				count += 1.0f;
				drop = max(drop, h);
				for (int dj = -1; dj <= 1; dj++) {
					for (int di = -1; di <= 1; di++) {
						int ni = i + di, nj = j + dj;
						if (inside(ni, nj) && fall[nj * side + ni] != null && !seen[nj * side + ni]) {
							seen[nj * side + ni] = true;
							group.add(nj * side + ni);
						}
					}
				}
			}
			falls.add(new MapFall(new float[] {origin[0] + s0 / count, s1 / count, origin[1] + s2 / count}, drop, count));
		}
		return new Falls(d, falls);
	}

	private static final float[][] EIGHT_WAYS = {{1, 0}, {-1, 0}, {0, 1}, {0, -1}, {1, 1}, {-1, 1}, {1, -1}, {-1, -1}};
	private static final float[][] REACH_WAYS = {{1.0f, 0.0f}, {-1.0f, 0.0f}, {0.0f, 1.0f}, {0.0f, -1.0f}, {0.7071f, 0.7071f},
			{-0.7071f, 0.7071f}, {0.7071f, -0.7071f}, {-0.7071f, -0.7071f}};
	private static final Ground[] SOFT_GROUNDS = {Ground.SAND, Ground.RED_SAND, Ground.GRAVEL, Ground.MUD, Ground.DIRT, Ground.GRASS, Ground.SNOW};

	/** {@code WaterMap::build}: the map round block {@code centre}, the wind blowing {@code wind} (x, z). */
	static WaterMap build(Terrain terrain, int[] centre, float[] wind) {
		int half = SIDE / 2;
		int[] origin = {centre[0] - half, centre[1] - half};
		int n = SIDE * SIDE;
		// each column: water (and its surface), or land (and its top), or unknown
		boolean[] water = new boolean[n];
		float[] surface = nans(n), top = nans(n), floor = nans(n);
		boolean[] soft = new boolean[n], unread = new boolean[n], flowing = new boolean[n];
		boolean wet = false;
		Motes.Covered[] under = new Motes.Covered[n];
		float[] tints = new float[n * 4];
		for (int k = 0; k < n; k++) {
			tints[k * 4] = PLAIN_TINT[0];
			tints[k * 4 + 1] = PLAIN_TINT[1];
			tints[k * 4 + 2] = PLAIN_TINT[2];
			tints[k * 4 + 3] = 0.45f;
		}
		float[] tintSum = new float[3];
		int tinted = 0;
		for (int j = 0; j < SIDE; j++) {
			for (int i = 0; i < SIDE; i++) {
				int x = origin[0] + i, z = origin[1] + j;
				int k = j * SIDE + i;
				Motes.Column c = terrain.column(x, z);
				if (c == null) {
					unread[k] = true;
					continue;
				}
				if (c.water()) {
					water[k] = true;
					flowing[k] = c.flowing();
					wet = true;
					surface[k] = c.groundTop() + SURFACE;
					Integer bed = terrain.bed(x, z);
					floor[k] = bed == null ? Float.NaN : bed + 1.0f;
					float[] tint = orPlain(terrain.waterTint(x, z));
					Float light = terrain.bedLight(x, z);
					setTint(tints, k, tint, light == null ? 0.45f : light);
					for (int t = 0; t < 3; t++) {
						tintSum[t] += tint[t];
					}
					tinted++;
				} else {
					under[k] = terrain.covered(x, z);
					top[k] = c.groundTop() + 1.0f;
					int g = (c.ground() - Class.GROUND) & 0xFF;
					boolean s = false;
					if (c.ground() >= Class.GROUND) {
						for (Ground ground : SOFT_GROUNDS) {
							s |= ground.ordinal() == g;
						}
					}
					soft[k] = s;
				}
			}
		}
		// water under something (a lily pad, an overhang): water still, where it reaches open water at its level
		// through more water under something (the sea under a ledge, however far in among its pillars; not a pool in
		// a cave under the land), and never shore
		ArrayDeque<Integer> reached = new ArrayDeque<>();
		for (int k = 0; k < n; k++) {
			if (water[k]) {
				reached.add(k);
			}
		}
		while (!reached.isEmpty()) {
			int k = reached.poll();
			int i = k % SIDE, j = k / SIDE;
			for (int[] dd : FOUR) {
				int ni = i + dd[0], nj = j + dd[1];
				if (!inside(ni, nj)) {
					continue;
				}
				int k2 = nj * SIDE + ni;
				Motes.Covered cover = under[k2];
				if (cover == null || water[k2]) {
					continue;
				}
				float level = cover.top() + SURFACE;
				if (Math.abs(surface[k] - level) >= 0.05f) {
					continue;
				}
				int x = origin[0] + ni, z = origin[1] + nj;
				water[k2] = true;
				flowing[k2] = cover.flowing();
				surface[k2] = level;
				top[k2] = Float.NaN;
				soft[k2] = false;
				floor[k2] = cover.bed() == null ? Float.NaN : cover.bed() + 1.0f;
				float[] tint = orPlain(terrain.waterTint(x, z));
				setTint(tints, k2, tint, cover.bedLight());
				for (int t = 0; t < 3; t++) {
					tintSum[t] += tint[t];
				}
				tinted++;
				reached.add(k2);
			}
		}
		// the distance to the other side of the water's edge, either way (a chamfer pass down and back up)
		float[] inside = distance(water, true), outside = distance(water, false);
		// the surface of the water nearest each column of land, carried out from the edge
		float[] level = nearestLevel(water, surface);
		// how each column's water runs (still water: none)
		float[][] runs = new float[n][];
		for (int j = 0; j < SIDE; j++) {
			for (int i = 0; i < SIDE; i++) {
				int k = j * SIDE + i;
				if (water[k]) {
					float[] r = Motes.current(terrain, origin[0] + i + 0.5, origin[1] + j + 0.5);
					runs[k] = r != null && (float) Math.hypot(r[0], r[1]) > 0.05f ? r : null;
				}
			}
		}
		// (the game's flowing water with no current known for it: running downhill, toward its lowest neighbour, and
		// rough, as a cascade's steps are; on the flat, barely)
		for (int j = 0; j < SIDE; j++) {
			for (int i = 0; i < SIDE; i++) {
				int k = j * SIDE + i;
				if (!water[k] || !flowing[k] || runs[k] != null) {
					continue;
				}
				float wx = 0.0f, wz = 0.0f, drop = 0.0f;
				for (float[] dd : EIGHT_WAYS) {
					int di = (int) dd[0], dj = (int) dd[1];
					int ni = i + di, nj = j + dj;
					if (inside(ni, nj)) {
						int k2 = nj * SIDE + ni;
						float fall = water[k2] ? surface[k] - surface[k2] : 0.0f;
						if (fall > drop + 0.01f) {
							float len = (float) Math.sqrt(di * di + dj * dj);
							wx = di / len;
							wz = dj / len;
							drop = fall;
						}
					}
				}
				runs[k] = drop > 0.0f ? new float[] {wx * 1.8f, wz * 1.8f, 0.8f} : new float[] {0.1f, 0.0f, 0.3f};
			}
		}
		boolean[] still = new boolean[n];
		for (int k = 0; k < n; k++) {
			still[k] = water[k] && runs[k] == null;
		}
		// how far open water reaches from each column of still water, the longest of eight ways (the map's edge
		// counting as open water), carried out onto the land by it as its level is
		float[] reach = nans(n);
		for (int j = 0; j < SIDE; j++) {
			for (int i = 0; i < SIDE; i++) {
				int k = j * SIDE + i;
				if (!still[k]) {
					continue;
				}
				float best = 0.0f;
				for (float[] way : REACH_WAYS) {
					float step = 1.0f;
					float run = FETCH_MAX;
					while (step < FETCH_MAX) {
						float fi = i + 0.5f + way[0] * step, fj = j + 0.5f + way[1] * step;
						if (fi < 0.0f || fj < 0.0f || fi >= SIDE || fj >= SIDE) {
							break;
						}
						if (!still[(int) fj * SIDE + (int) fi]) {
							run = step;
							break;
						}
						step += 2.0f;
					}
					best = max(best, run);
					if (best >= FETCH_MAX) {
						break;
					}
				}
				reach[k] = best;
			}
		}
		reach = nearestLevel(still, reach);
		// walls: land the swash can't run up (rock, a high bank) and columns nothing is known of; the waves die away
		// toward them over a few blocks rather than ending in a face, and the hard shore's slam is blended the same
		boolean[] beach = new boolean[n], known = new boolean[n], open = new boolean[n], rock = new boolean[n], notRock = new boolean[n];
		for (int k = 0; k < n; k++) {
			beach[k] = !water[k] && soft[k] && !Float.isNaN(level[k]) && !Float.isNaN(top[k]) && top[k] - level[k] < 0.75f;
			known[k] = water[k] || !Float.isNaN(top[k]);
			open[k] = water[k] || beach[k];
			rock[k] = !water[k] && !beach[k] && known[k] && !Float.isNaN(level[k]);
			notRock[k] = !rock[k];
		}
		float[] fromWall = distance(open, true);
		float[] fromRock = distance(notRock, true);
		float[] a = new float[n * 4], b = new float[n * 4];
		float wx = wind[0], wz = wind[1];
		float windLen = (float) Math.hypot(wx, wz);
		for (int j = 0; j < SIDE; j++) {
			for (int i = 0; i < SIDE; i++) {
				int k = j * SIDE + i;
				if (water[k]) {
					float s = Math.min(inside[k] - 0.5f, SHORE_REACH);
					// (no bed known: the beach shelving as it goes, a block down for every two out)
					float depth = Float.isNaN(floor[k]) ? Math.min(0.6f + 0.5f * s, 12.0f) : max(surface[k] - floor[k], 0.1f);
					float[] run = runs[k];
					boolean running = run != null;
					// over the water upwind: how far until land, the map's edge counting as open water
					float fetch = 0.0f;
					if (!running && windLen > 0.01f) {
						float ux = -wx / windLen, uz = -wz / windLen;
						float step = 1.0f;
						fetch = FETCH_MAX;
						while (step < FETCH_MAX) {
							float fi = i + 0.5f + ux * step, fj = j + 0.5f + uz * step;
							if (fi < 0.0f || fj < 0.0f || fi >= SIDE || fj >= SIDE) {
								break;
							}
							if (!water[(int) fj * SIDE + (int) fi]) {
								fetch = step;
								break;
							}
							step += 1.5f;
						}
					} else if (!running) {
						fetch = Math.min(s, FETCH_MAX);
					}
					put(a, k, surface[k], s, depth, fetch);
					float free = Env.smoothstep(0.5f, 5.0f, fromWall[k]);
					float hard = 1.0f - Env.smoothstep(1.0f, 6.0f, fromRock[k]);
					if (running) {
						put(b, k, run[0], run[1], run[2], Kind.RUNNING);
					} else {
						put(b, k, reach[k], free, hard, Kind.STILL);
					}
				} else if (!Float.isNaN(level[k]) && !Float.isNaN(top[k])) {
					float s = -Math.min(outside[k] - 0.5f, SHORE_REACH);
					float height = top[k] - level[k];
					float what = soft[k] && height < 0.75f ? Kind.SOFT : outside[k] < 2.0f ? Kind.HARD : Kind.NONE;
					put(a, k, level[k], s, height, 0.0f);
					float free = what == Kind.SOFT ? 1.0f : 0.0f, hard = what == Kind.SOFT ? 0.0f : rock[k] ? 1.0f : 0.0f;
					put(b, k, Float.isNaN(reach[k]) ? 0.0f : reach[k], free, hard, what);
				} else {
					put(a, k, -1.0e4f, -SHORE_REACH, 0.0f, 0.0f);
				}
			}
		}
		// running water's breadth (in place of the fetch it has no use for): twice the furthest it lies from a bank
		// anywhere within a dozen blocks, so a river forty blocks across looks a river, and a brook a brook
		{
			final int r = 12;
			float[] halfWidth = new float[n];
			for (int k = 0; k < n; k++) {
				halfWidth[k] = water[k] && runs[k] != null ? max(a[k * 4 + 1], 0.0f) : 0.0f;
			}
			float[] rows = new float[n];
			for (int j = 0; j < SIDE; j++) {
				for (int i = 0; i < SIDE; i++) {
					float m = 0.0f;
					for (int dd = Math.max(i - r, 0); dd <= Math.min(i + r, SIDE - 1); dd++) {
						m = max(m, halfWidth[j * SIDE + dd]);
					}
					rows[j * SIDE + i] = m;
				}
			}
			for (int j = 0; j < SIDE; j++) {
				for (int i = 0; i < SIDE; i++) {
					int k = j * SIDE + i;
					if (water[k] && runs[k] != null) {
						float m = 0.0f;
						for (int dd = Math.max(j - r, 0); dd <= Math.min(j + r, SIDE - 1); dd++) {
							m = max(m, rows[dd * SIDE + i]);
						}
						a[k * 4 + 3] = 2.0f * m;
					}
				}
			}
		}
		// the columns nothing was read of, where the map has still water: the open sea at its commonest level (the
		// shaders draw it only over the game's own water at that level, so an unread bit of land stays as it is)
		List<int[]> levels = new ArrayList<>();
		for (int k = 0; k < n; k++) {
			if (still[k]) {
				int y = (int) round(surface[k] * 9.0f);
				int[] found = null;
				for (int[] l : levels) {
					if (l[0] == y) {
						found = l;
						break;
					}
				}
				if (found != null) {
					found[1]++;
				} else {
					levels.add(new int[] {y, 1});
				}
			}
		}
		// (Rust's `max_by_key`: the last of the most)
		int[] most = null;
		for (int[] l : levels) {
			if (most == null || l[1] >= most[1]) {
				most = l;
			}
		}
		Float commonest = most == null ? null : most[0] / 9.0f;
		if (commonest != null) {
			for (int k = 0; k < n; k++) {
				if (unread[k]) {
					put(a, k, commonest, SHORE_REACH, 12.0f, FETCH_MAX);
					put(b, k, FETCH_MAX, 1.0f, 0.0f, Kind.GUESSED);
				}
			}
		}
		float[] tint = tinted == 0 ? PLAIN_TINT.clone() : new float[] {tintSum[0] / tinted, tintSum[1] / tinted, tintSum[2] / tinted};
		// (the land carrying its nearest water's tint and bed out a couple of columns, so the shaders' blend has no
		// seam at the water's edge)
		boolean[] filled = water.clone();
		for (int pass = 0; pass < 2; pass++) {
			float[] beforeTints = tints.clone();
			boolean[] beforeFilled = filled.clone();
			for (int j = 0; j < SIDE; j++) {
				for (int i = 0; i < SIDE; i++) {
					int k = j * SIDE + i;
					if (beforeFilled[k]) {
						continue;
					}
					for (int[] dd : FOUR) {
						int ni = i + dd[0], nj = j + dd[1];
						if (inside(ni, nj) && beforeFilled[nj * SIDE + ni]) {
							System.arraycopy(beforeTints, (nj * SIDE + ni) * 4, tints, k * 4, 4);
							filled[k] = true;
							break;
						}
					}
				}
			}
		}
		for (int k = 0; k < n; k++) {
			if (unread[k]) {
				setTint(tints, k, tint, 0.45f);
			}
		}
		Falls f = fallsOf(origin, water, flowing, surface, a);
		boolean caved = caves(f.d(), terrain, water, surface, a, under, origin);
		WaterMap map = new WaterMap();
		map.origin = origin;
		map.a = a;
		map.b = b;
		map.c = tints;
		map.d = f.d();
		map.falls = f.falls();
		map.wet = wet;
		map.caved = caved;
		map.tint = tint;
		map.sea = commonest;
		map.finds = Beach.finds(map, terrain);
		return map;
	}

	/**
	 * Cells across the far map ({@link FarMap}), and blocks to a cell's side: 1024 blocks across, out past the render
	 * distance most play at.
	 */
	public static final int FAR_SIDE = 256;
	public static final int FAR_CELL = 4;
	/**
	 * The far map is made round the player's block snapped to this many blocks: its cells keep their place in the
	 * world as it is made again, so nothing drawn from them shifts as the player goes.
	 */
	public static final int FAR_SNAP = 64;

	/** What a far cell is (water.rs {@code far_kind}). */
	public static final class FarKind {
		/** Nothing read (no chunk loaded there). */
		public static final float UNKNOWN = 0.0f;
		public static final float LAND = 1.0f;
		public static final float STILL = 2.0f;
		public static final float RUNNING = 3.0f;

		private FarKind() {
		}
	}

	/**
	 * The water out to the render distance, coarsely, for the water's look past the map ({@link WaterMap}): one column
	 * read a cell, each saying its water's surface, how deep it is, its tint and bed, and whether it runs. So the water
	 * far off is drawn as the water near is (dark out at sea, clear only where it is shallow), with no edge where the
	 * map ends.
	 */
	public static final class FarMap {
		/** The block at the corner of cell (0, 0), row by row (z then x). */
		public int[] origin = new int[2];
		/**
		 * Surface y (the top of the water; land: its top, -1e4 nothing read), depth, the tint packed
		 * ({@code r << 16 | g << 8 | b}, each 0 to 255, as an exact float), and {@code drop * 256 + kind * 16 + bed
		 * lightness * 15} ({@code drop}: for running water, how many blocks it falls to its lowest wet neighbour, 0 to
		 * 15). Four floats a cell.
		 */
		public float[] cells = new float[FAR_SIDE * FAR_SIDE * 4];
		/** Cells of water on it. */
		public int water;

		/** The corner of the far map made round block {@code centre}. */
		public static int[] originFor(int[] centre) {
			int half = FAR_SIDE * FAR_CELL / 2;
			return new int[] {Math.floorDiv(centre[0], FAR_SNAP) * FAR_SNAP - half, Math.floorDiv(centre[1], FAR_SNAP) * FAR_SNAP - half};
		}

		/** The water a column holds (its own, or under a lily pad or a ledge): its top, bed, bed's lightness, running. */
		private record Held(int top, Integer bed, float light, boolean flowing) {
		}

		/** A column read for the far map, and the water it holds (null: none). */
		private record WaterOf(Scan.ColumnRead read, Held water) {
		}

		private static WaterOf waterOf(Scan.World world, byte[] classes, int x, int z) {
			if (world.top(x, z) <= world.bottom()) {
				return null;
			}
			Scan.ColumnRead read = Scan.columnAt(world, classes, x, z);
			if (read == null) {
				return null;
			}
			Held water;
			if (read.water()) {
				water = new Held(read.groundTop(), read.bed(), read.bed() != null ? bedLightOf(read.bedGround()) : 0.45f, read.flowing());
			} else {
				Motes.Covered c = coveredAt(world, classes, new int[] {x, z}, read);
				water = c == null ? null : new Held(c.top(), c.bed(), c.bedLight(), c.flowing());
			}
			return new WaterOf(read, water);
		}

		private static float pack(float[] rgb) {
			int r = (int) round(Math.clamp(rgb[0], 0.0f, 1.0f) * 255.0f), g = (int) round(Math.clamp(rgb[1], 0.0f, 1.0f) * 255.0f),
					b = (int) round(Math.clamp(rgb[2], 0.0f, 1.0f) * 255.0f);
			return (float) (r << 16 | g << 8 | b);
		}

		/**
		 * The far map round block {@code centre}, from the world's loaded chunks ({@code tint}: the biome's water tint
		 * at a block {x, y, z}, null where unknown).
		 */
		public static FarMap build(Scan.World world, byte[] classes, int[] centre, Function<int[], float[]> tint) {
			int[] origin = originFor(centre);
			int count = FAR_SIDE * FAR_SIDE;
			float[] cells = new float[count * 4];
			for (int k = 0; k < count; k++) {
				cells[k * 4] = -1.0e4f;
				cells[k * 4 + 3] = FarKind.UNKNOWN * 16.0f;
			}
			// (cells whose water is under something, and their land as it would be without it)
			float[][] under = new float[count][];
			int wet = 0;
			for (int j = 0; j < FAR_SIDE; j++) {
				for (int i = 0; i < FAR_SIDE; i++) {
					int[] corner = {origin[0] + i * FAR_CELL, origin[1] + j * FAR_CELL};
					int[] middle = {corner[0] + FAR_CELL / 2, corner[1] + FAR_CELL / 2};
					WaterOf got = waterOf(world, classes, middle[0], middle[1]);
					if (got == null) {
						continue;
					}
					Scan.ColumnRead read = got.read();
					Held water = got.water();
					// (dry in its middle: the rest of the cell, two blocks apart, so a stream two blocks wide anywhere in
					// it is found)
					int[] at = middle;
					if (water == null) {
						for (int[] off : new int[][] {{0, 0}, {FAR_CELL / 2, 0}, {0, FAR_CELL / 2}}) {
							int[] there = {corner[0] + off[0], corner[1] + off[1]};
							WaterOf w = waterOf(world, classes, there[0], there[1]);
							if (w != null && w.water() != null) {
								water = w.water();
								at = there;
								break;
							}
						}
					}
					int x = at[0], z = at[1];
					int k = j * FAR_SIDE + i;
					if (water != null) {
						Scan.ColumnRead here = at == middle ? read : Scan.columnAt(world, classes, at);
						if (here != null && !here.water()) {
							under[k] = new float[] {here.groundTop() + 1.0f, 0.0f, 0.0f, FarKind.LAND * 16.0f};
						}
					}
					if (water != null) {
						wet++;
						float surface = water.top() + SURFACE;
						float depth = water.bed() == null ? 24.0f : max(surface - (water.bed() + 1), 0.1f);
						float kind = water.flowing() ? FarKind.RUNNING : FarKind.STILL;
						float[] t = tint.apply(new int[] {x, water.top(), z});
						set4(cells, k, surface, depth, pack(t == null ? PLAIN_TINT : t), kind * 16.0f + round(water.light() * 15.0f));
					} else {
						set4(cells, k, read.groundTop() + 1.0f, 0.0f, 0.0f, FarKind.LAND * 16.0f);
					}
				}
			}
			// (water under something is water only where it reaches open water at its level through more water under
			// something, as in `WaterMap::build`: the sea under a ledge, not a pool in a cave under the land)
			boolean[] reached = new boolean[count];
			ArrayDeque<Integer> queue = new ArrayDeque<>();
			for (int k = 0; k < count; k++) {
				if (under[k] == null && cells[k * 4 + 3] >= FarKind.STILL * 16.0f) {
					queue.add(k);
					reached[k] = true;
				}
			}
			while (!queue.isEmpty()) {
				int k = queue.poll();
				int i = k % FAR_SIDE, j = k / FAR_SIDE;
				for (int[] dd : EIGHT_ROUND) {
					int ni = i + dd[0], nj = j + dd[1];
					if (ni < 0 || ni >= FAR_SIDE || nj < 0 || nj >= FAR_SIDE) {
						continue;
					}
					int m = nj * FAR_SIDE + ni;
					if (!reached[m] && under[m] != null && Math.abs(cells[m * 4] - cells[k * 4]) < 0.05f) {
						reached[m] = true;
						queue.add(m);
					}
				}
			}
			for (int k = 0; k < count; k++) {
				if (under[k] != null && !reached[k]) {
					System.arraycopy(under[k], 0, cells, k * 4, 4);
					wet--;
				}
			}
			// (running water falls across its cells, a stream down a mountain a block or more a block: how far each
			// falls to its lowest neighbour of running or still water, so its surface is known anywhere between)
			float[] drops = new float[count];
			for (int j = 0; j < FAR_SIDE; j++) {
				for (int i = 0; i < FAR_SIDE; i++) {
					int k = j * FAR_SIDE + i;
					if ((float) Math.floor(cells[k * 4 + 3] / 16.0f) != FarKind.RUNNING) {
						continue;
					}
					float low = cells[k * 4];
					for (int[] dd : EIGHT_ROUND) {
						int ni = i + dd[0], nj = j + dd[1];
						if (ni < 0 || ni >= FAR_SIDE || nj < 0 || nj >= FAR_SIDE) {
							continue;
						}
						int m = nj * FAR_SIDE + ni;
						if (cells[m * 4 + 3] >= FarKind.STILL * 16.0f) {
							low = min(low, cells[m * 4]);
						}
					}
					drops[k] = Math.clamp((float) Math.ceil(cells[k * 4] - low), 0.0f, 15.0f);
				}
			}
			for (int k = 0; k < count; k++) {
				cells[k * 4 + 3] += drops[k] * 256.0f;
			}
			FarMap far = new FarMap();
			far.origin = origin;
			far.cells = cells;
			far.water = wet;
			return far;
		}

		/** A cell unpacked ({@link #cell}): surface, depth, tint (0 to 1), kind and bed lightness. */
		public record Cell(float surface, float depth, float[] tint, float kind, float bed) {
		}

		/** Cell i j's surface, depth, tint, kind and bed lightness, if it is on the map (else null; Rust: tests only). */
		public Cell cell(int i, int j) {
			if (i < 0 || i >= FAR_SIDE || j < 0 || j >= FAR_SIDE) {
				return null;
			}
			int k = (j * FAR_SIDE + i) * 4;
			int rgb = (int) cells[k + 2];
			int packed = (int) cells[k + 3];
			float kind = packed >> 4 & 15;
			return new Cell(cells[k], cells[k + 1], new float[] {(rgb >> 16 & 0xFF) / 255.0f, (rgb >> 8 & 0xFF) / 255.0f, (rgb & 0xFF) / 255.0f},
					kind, (packed & 15) / 15.0f);
		}
	}

	/**
	 * For each column, how far it is (centre to centre, in blocks) to the nearest column that is not {@code side}; 0 for
	 * those that aren't {@code side}. Up to {@code SHORE_REACH} and a little over.
	 */
	static float[] distance(boolean[] water, boolean side) {
		float far = SHORE_REACH + 2.0f;
		float[] d = new float[water.length];
		for (int k = 0; k < water.length; k++) {
			d[k] = water[k] == side ? far : 0.0f;
		}
		int n = SIDE;
		float diagonal = (float) Math.sqrt(2.0);
		float[][] down = {{-1, 0, 1.0f}, {0, -1, 1.0f}, {-1, -1, diagonal}, {1, -1, diagonal}};
		for (int j = 0; j < n; j++) {
			for (int i = 0; i < n; i++) {
				pass(d, i, j, down);
			}
		}
		float[][] up = {{1, 0, 1.0f}, {0, 1, 1.0f}, {1, 1, diagonal}, {-1, 1, diagonal}};
		for (int j = n - 1; j >= 0; j--) {
			for (int i = n - 1; i >= 0; i--) {
				pass(d, i, j, up);
			}
		}
		return d;
	}

	private static void pass(float[] d, int i, int j, float[][] steps) {
		int n = SIDE;
		int k = j * n + i;
		if (d[k] == 0.0f) {
			return;
		}
		for (float[] s : steps) {
			int a = i + (int) s[0], b = j + (int) s[1];
			if (a >= 0 && a < n && b >= 0 && b < n) {
				d[k] = min(d[k], d[b * n + a] + s[2]);
			}
		}
	}

	/**
	 * For each column of land, {@code of} the water nearest it (the most of it, where several are as near; NaN past a
	 * few blocks); the water's own for water.
	 */
	static float[] nearestLevel(boolean[] water, float[] surface) {
		int n = SIDE;
		float[] level = new float[water.length];
		for (int k = 0; k < water.length; k++) {
			level[k] = water[k] ? surface[k] : Float.NaN;
		}
		// (spread a column at a time, four times over: as far as the swash and the shore's foam reach)
		for (int pass = 0; pass < 6; pass++) {
			float[] before = level.clone();
			for (int j = 0; j < n; j++) {
				for (int i = 0; i < n; i++) {
					int k = j * n + i;
					if (!Float.isNaN(before[k])) {
						continue;
					}
					float best = Float.NaN;
					for (int[] dd : FOUR) {
						int a = i + dd[0], b = j + dd[1];
						if (a >= 0 && a < n && b >= 0 && b < n) {
							float v = before[b * n + a];
							if (!Float.isNaN(v) && (Float.isNaN(best) || v > best)) {
								best = v;
							}
						}
					}
					level[k] = best;
				}
			}
		}
		return level;
	}

	// ---- Rust's float helpers

	/** Rust's {@code f32::min}: a NaN on either side gives the other. */
	static float min(float a, float b) {
		return Float.isNaN(a) ? b : Float.isNaN(b) ? a : Math.min(a, b);
	}

	/** Rust's {@code f32::max}: a NaN on either side gives the other. */
	static float max(float a, float b) {
		return Float.isNaN(a) ? b : Float.isNaN(b) ? a : Math.max(a, b);
	}

	/** Rust's {@code f32::round}: halves away from zero. */
	static float round(float v) {
		return (float) Math.copySign(Math.floor(Math.abs((double) v) + 0.5), v);
	}

	private static float[] nans(int n) {
		float[] v = new float[n];
		Arrays.fill(v, Float.NaN);
		return v;
	}

	private static float[] orPlain(float[] tint) {
		return tint == null ? PLAIN_TINT : tint;
	}

	private static void setTint(float[] tints, int k, float[] tint, float bed) {
		put(tints, k, tint[0], tint[1], tint[2], bed);
	}

	private static void put(float[] to, int k, float x, float y, float z, float w) {
		to[k * 4] = x;
		to[k * 4 + 1] = y;
		to[k * 4 + 2] = z;
		to[k * 4 + 3] = w;
	}

	private static void set4(float[] to, int k, float x, float y, float z, float w) {
		put(to, k, x, y, z, w);
	}

	private Water() {
	}
}
