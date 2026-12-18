package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;

import horizons.wilds.env.Cave;
import horizons.wilds.env.Habitat;
import horizons.wilds.env.Habitat.Ground;
import horizons.wilds.motes.Motes;
import horizons.wilds.motes.Motes.Column;
import horizons.wilds.motes.Motes.Terrain;
import horizons.wilds.scan.Scan;
import horizons.wilds.scan.Scan.Class;
import horizons.wilds.water.Water;
import horizons.wilds.water.Water.FarKind;
import horizons.wilds.water.Water.FarMap;
import horizons.wilds.water.Water.Kind;
import horizons.wilds.water.Water.WaterMap;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * water.rs's tests: the far map's streams and ledges, water sealed in rock, the sea under a hollow ledge, the map's
 * shore, depth, fetch and current, the map read straight from the blocks, unread columns, falls and a shaft's cave.
 *
 * <p>Not ported: {@code a_river_reads_the_same_however_often_the_map_is_made_round_the_player_walking_along_it}, which
 * tests motes.rs's {@code Currents} (Ranges' current kept by column) as much as the map; it goes with motes.rs's port.
 */
final class WaterCheck {
	private WaterCheck() {
	}

	static final float SURFACE = Water.SURFACE;

	static byte[] bytes(int... classes) {
		byte[] out = new byte[classes.length];
		for (int i = 0; i < classes.length; i++) {
			out[i] = (byte) classes[i];
		}
		return out;
	}

	static final int STONE = Class.GROUND + Ground.STONE.ordinal(), SAND = Class.GROUND + Ground.SAND.ordinal();

	/** A world from a block function, its top and bottom. */
	interface Blocky {
		int block(int x, int y, int z);
	}

	static Scan.World world(Blocky blocks, int top) {
		return new Scan.World() {
			@Override
			public int block(int x, int y, int z) {
				return blocks.block(x, y, z);
			}

			@Override
			public int biome(int x, int y, int z) {
				return NO_BIOME;
			}

			@Override
			public int top(int x, int z) {
				return top;
			}

			@Override
			public int bottom() {
				return 0;
			}
		};
	}

	/**
	 * Stone to y 60 everywhere; a stream two blocks wide (x 0 and 1 of every 64, the side of its cells away from their
	 * middle columns) with its water at 61; a pond at x 32 to 40, z 0 to 8, with a lily pad on it at x 34 z 2.
	 */
	static final Scan.World BROOK = world((x, y, z) -> {
		boolean stream = Math.floorMod(x, 64) < 2;
		boolean pond = x >= 32 && x < 40 && z >= 0 && z < 8;
		if (y <= 60) {
			return 1;
		} else if (y == 61 && (stream || pond)) {
			return 2;
		} else if (y == 62 && x == 34 && z == 2) {
			return 3;
		}
		return 0;
	}, 64);

	/**
	 * The sea (water from y 50 to 62 on stone) with a ledge over it at x 10 to 19: air at 63 and 64, rock from 65 to 81
	 * (as thick as one of James's cliffs over the sea).
	 */
	static final Scan.World LEDGE = world((x, y, z) -> {
		boolean ledge = x >= 10 && x < 20 && z >= 0 && z < 8;
		if (y <= 49) {
			return 1;
		} else if (y <= 62) {
			return 2;
		} else if (y >= 65 && y <= 81 && ledge) {
			return 1;
		}
		return 0;
	}, 90);

	/**
	 * James's cliff over the sea: the sea west of x 10 (water 50 to 62 on stone); from x 10 to 39 a ledge over it (air
	 * at 63 and 64, rock 65 to 81), hollow inside (air at 72 to 74, x 12 to 37), on pillars two blocks square every
	 * eight; east of x 40 the land, solid to 81, with a pool in a cave under it at the sea's level (x 60 to 63, z 0 to 3:
	 * water at 62, air 63 to 65).
	 */
	static final Scan.World HOLLOW = world((x, y, z) -> {
		boolean pillar = x >= 10 && x < 40 && Math.floorMod(x, 8) < 2 && Math.floorMod(z, 8) < 2;
		boolean pool = x >= 60 && x < 64 && z >= 0 && z < 4;
		if (y <= 49) {
			return 1;
		} else if (x < 10) {
			return y <= 62 ? 2 : 0;
		} else if (x < 40 && !pillar) {
			if (y <= 62) {
				return 2;
			} else if ((y == 63 || y == 64 || (y >= 72 && y <= 74)) && (y < 72 || (x >= 12 && x < 38))) {
				return 0;
			} else if (y >= 65 && y <= 81) {
				return 1;
			}
			return 0;
		} else if (x < 40) {
			return y <= 81 ? 1 : 0;
		} else if (pool && y == 62) {
			return 2;
		} else if (pool && y >= 63 && y <= 65) {
			return 0;
		}
		return y <= 81 ? 1 : 0;
	}, 90);

	/** A stream running down a slope a block a block (x 0 to 63, z 0 to 7), each column's running water on stone. */
	static final Scan.World STEEP = world((x, y, z) -> {
		int top = 100 - Math.clamp(x, 0, 63);
		boolean stream = x >= 0 && x < 64 && z >= 0 && z < 8;
		if (y < top || (y == top && !stream)) {
			return 1;
		} else if (y == top) {
			return 2;
		}
		return 0;
	}, 110);

	static FarMap.Cell cell(FarMap far, int x, int z) {
		return far.cell((x - far.origin[0]) / Water.FAR_CELL, (z - far.origin[1]) / Water.FAR_CELL);
	}

	/**
	 * The sea north of z 10, its floor shelving a block for every three out; a sand beach south of it, its top level
	 * with the water; a stream running east across the sand at z -20 to -17; the wind blowing onshore (south).
	 */
	static final class Coast implements Terrain {
		@Override
		public Column column(int x, int z) {
			if (z >= 10 || (z >= -20 && z < -17)) {
				return new Column(62, Class.WATER, true, false);
			}
			return new Column(62, SAND, false, false);
		}

		@Override
		public Integer bed(int x, int z) {
			return z >= 10 ? 61 - (z - 10) / 3 : 60;
		}

		@Override
		public float[] flow(double x, double z) {
			return z >= -20.0 && z < -17.0 ? new float[] {1.2f, 0.0f, 0.1f} : null;
		}
	}

	/** {@link Coast} without Ranges' current. */
	static final class NoCurrent implements Terrain {
		@Override
		public Column column(int x, int z) {
			return new Coast().column(x, z);
		}

		@Override
		public Integer bed(int x, int z) {
			return new Coast().bed(x, z);
		}

		// (its bed sand, as the blocks have it)
		@Override
		public Float bedLight(int x, int z) {
			Column c = column(x, z);
			return c != null && c.water() ? Water.bedLightOf(SAND) : null;
		}
	}

	/**
	 * The coast of {@link Coast} (sea, beach, the stream), as blocks in chunks: what the client holds after a teleport,
	 * every chunk loaded and none of it read by the scan yet. Kelp on the sea's floor, grass tufts on the sand. Block
	 * states: 0 air, 1 water, 2 sand, 3 stone, 4 kelp (water to the classes), 5 a grass tuft.
	 */
	static final class Blocks implements Scan.World {
		/** Chunks loaded (null: all of them). */
		final List<int[]> loaded;

		Blocks(List<int[]> loaded) {
			this.loaded = loaded;
		}

		boolean isLoaded(int x, int z) {
			if (loaded == null) {
				return true;
			}
			for (int[] c : loaded) {
				if (c[0] == x >> 4 && c[1] == z >> 4) {
					return true;
				}
			}
			return false;
		}

		@Override
		public int block(int x, int y, int z) {
			if (!isLoaded(x, z)) {
				return 0;
			}
			boolean water = z >= 10 || (z >= -20 && z < -17);
			int bed = new Coast().bed(x, z);
			if (y <= bed - 1) {
				return 3;
			} else if (y == bed) {
				return 2;
			} else if (water && y <= 62) {
				return y == bed + 1 && x % 3 == 0 ? 4 : 1;
			} else if (!water && y == 61) {
				return 2;
			} else if (!water && y == 62) {
				// (the sand's top at 62, a tuft on every fourth column)
				return 2;
			} else if (!water && y == 63 && x % 4 == 0) {
				return 5;
			}
			return 0;
		}

		@Override
		public int biome(int x, int y, int z) {
			return 0;
		}

		@Override
		public int top(int x, int z) {
			return isLoaded(x, z) ? 80 : bottom();
		}

		@Override
		public int bottom() {
			return 0;
		}
	}

	static byte[] classes() {
		return bytes(Class.AIR, Class.WATER, SAND, Class.SOLID, Class.WATER, Class.PLANT);
	}

	static float[] d(WaterMap map, int x, int z) {
		int k = ((z - map.origin[1]) * Water.SIDE + (x - map.origin[0])) * 4;
		return Arrays.copyOfRange(map.d, k, k + 4);
	}

	static void run() {
		// the_far_map_finds_a_narrow_stream
		{
			byte[] classes = bytes(Class.AIR, STONE, Class.WATER, Class.SOLID);
			FarMap far = FarMap.build(BROOK, classes, new int[] {0, 0}, p -> null);
			boolean ok = true;
			for (int z : new int[] {-100, 0, 37, 200}) {
				FarMap.Cell c = cell(far, 0, z);
				ok &= c.kind() == FarKind.STILL && Math.abs(c.surface() - (61.0f + SURFACE)) < 1e-4f && Math.abs(c.depth() - SURFACE) < 1e-3f;
				ok &= cell(far, 8, z).kind() == FarKind.LAND;
			}
			ok &= cell(far, 32, 0).kind() == FarKind.STILL && cell(far, 36, 4).kind() == FarKind.STILL;
			// (the lily pad's cell, its middle column the pad's own: the water under it)
			ok &= cell(far, 34, 2).kind() == FarKind.STILL;
			check(ok, "the far map finds water anywhere two blocks wide in a cell, and under a lily pad");
		}

		// the_sea_under_a_thick_ledge_is_water
		{
			byte[] classes = bytes(Class.AIR, STONE, Class.WATER);
			Scan.ColumnRead read = Scan.columnAt(LEDGE, classes, 15, 4);
			boolean ok = read != null && !read.water() && read.groundTop() == 81;
			Motes.Covered under = Water.coveredAt(LEDGE, classes, new int[] {15, 4}, read);
			ok &= under != null && under.top() == 62;
			FarMap far = FarMap.build(LEDGE, classes, new int[] {0, 0}, p -> null);
			FarMap.Cell c = cell(far, 14, 2);
			ok &= c.kind() == FarKind.STILL && Math.abs(c.surface() - (62.0f + SURFACE)) < 1e-4f;
			check(ok, "the sea under a thick ledge is water at the sea's level, to the water map and the far map");
		}

		// the_water_under_a_spring_sealed_in_the_rock_is_found
		{
			Scan.World spring = world((x, y, z) -> y == 62 || y == 63 || y == 73 ? 2 : (y >= 64 && y <= 66) || y >= 76 ? 0 : 1, 90);
			byte[] classes = bytes(Class.AIR, STONE, Class.WATER);
			Scan.ColumnRead read = Scan.columnAt(spring, classes, 0, 0);
			boolean ok = read != null && !read.water() && read.groundTop() == 75;
			Motes.Covered under = Water.coveredAt(spring, classes, new int[] {0, 0}, read);
			ok &= under != null && under.top() == 63 && Integer.valueOf(61).equals(under.bed());
			check(ok, "the water under a spring sealed in the rock is found (top 63, bed 61): " + under);
		}

		// the_sea_under_a_hollow_ledge_among_pillars_is_water_and_a_cave_pool_is_not
		{
			byte[] classes = bytes(Class.AIR, STONE, Class.WATER);
			Scan.ColumnRead read = Scan.columnAt(HOLLOW, classes, 30, 4);
			boolean ok = read != null && !read.water() && read.groundTop() == 81;
			Motes.Covered c = Water.coveredAt(HOLLOW, classes, new int[] {30, 4}, read);
			ok &= c != null && c.top() == 62;
			WaterMap map = WaterMap.build(new Water.Read(HOLLOW, classes, new int[] {30, 4}), new int[] {30, 4}, new float[] {1.0f, 0.0f});
			for (int x : new int[] {10, 20, 30, 37}) {
				float[][] at = map.at(x, 4);
				ok &= at[1][3] == Kind.STILL && Math.abs(at[0][0] - (62.0f + SURFACE)) < 1e-4f;
			}
			// (no shore where the sea goes under the ledge: well out from any, but by the pillars and the land)
			ok &= map.at(9, 4)[0][1] > 1.5f && map.at(10, 4)[0][1] > 1.5f;
			// (the cave's pool: land)
			ok &= map.at(61, 1)[1][3] != Kind.STILL;
			FarMap far = FarMap.build(HOLLOW, classes, new int[] {30, 4}, p -> null);
			for (int x : new int[] {12, 22, 30, 36}) {
				ok &= cell(far, x, 4).kind() == FarKind.STILL;
			}
			ok &= cell(far, 60, 0).kind() == FarKind.LAND;
			check(ok, "the sea under a hollow ledge among pillars is water with no shore where it goes under; a cave's pool is not");
		}

		// the_far_map_knows_how_far_a_stream_falls
		{
			byte[] classes = bytes(Class.AIR, STONE, Class.FLOWING);
			FarMap far = FarMap.build(STEEP, classes, new int[] {0, 0}, p -> null);
			int i = (20 - far.origin[0]) / Water.FAR_CELL, j = (4 - far.origin[1]) / Water.FAR_CELL;
			FarMap.Cell c = far.cell(i, j);
			int drop = (int) far.cells[(j * Water.FAR_SIDE + i) * 4 + 3] >> 8;
			boolean ok = c.kind() == FarKind.RUNNING && Math.abs(c.surface() - (78.0f + SURFACE)) < 1e-4f && drop >= 4 && drop <= 5;
			// (still water and land keep none)
			ok &= ((int) far.cells[(j * Water.FAR_SIDE + i + 30) * 4 + 3] >> 8) == 0;
			check(ok, "the far map knows a stream falls four blocks a cell: " + drop);
		}

		// the_map_knows_the_shore_the_depth_the_fetch_and_the_current
		{
			WaterMap map = WaterMap.build(new Coast(), new int[] {0, 0}, new float[] {0.0f, -1.0f});
			boolean ok = map.wet;
			float[][] at = map.at(0, 10);
			float[] a = at[0], b = at[1];
			// (the first column of sea: on the edge, a block and a bit deep, the wind across the whole sea behind it)
			ok &= Math.abs(a[0] - (62.0f + SURFACE)) < 1e-4f && Math.abs(a[1]) < 0.6f && Math.abs(a[2] - (62.0f + SURFACE - 62.0f)) < 1e-4f;
			ok &= a[3] >= 50.0f && b[3] == Kind.STILL && b[0] >= 50.0f;
			a = map.at(0, 30)[0];
			ok &= a[1] > 19.0f && a[2] > 6.0f;
			// (the beach: up the land, soft, level with the water; further up, nothing)
			at = map.at(0, 8);
			a = at[0];
			b = at[1];
			ok &= a[1] < -1.0f && a[1] > -2.0f && b[3] == Kind.SOFT && Math.abs(a[0] - (62.0f + SURFACE)) < 1e-4f;
			// (the sea reaching wide from it, as from the sea's own edge; a beach: the waves free up to it, no rock)
			ok &= b[0] >= 50.0f && b[1] == 1.0f && b[2] == 0.0f;
			// (out on the sea, far from any wall, the waves are free; by the beach as well)
			b = map.at(0, 30)[1];
			ok &= b[1] > 0.99f && b[2] < 0.01f;
			ok &= map.at(0, 10)[1][1] > 0.99f;
			ok &= map.at(0, -5)[1][3] == Kind.NONE;
			// (the stream: running, its current east; three blocks across, its breadth where the sea's fetch would be)
			at = map.at(0, -19);
			ok &= at[1][3] == Kind.RUNNING && Math.abs(at[1][0] - 1.2f) < 0.01f && Math.abs(at[0][3] - 3.0f) < 0.01f;
			// (with the wind blowing along the shore the fetch at the edge is the sea's breadth still)
			WaterMap along = WaterMap.build(new Coast(), new int[] {0, 0}, new float[] {1.0f, 0.0f});
			ok &= along.at(0, 12)[0][3] > 50.0f;
			check(ok, "the map knows the shore, the depth, the fetch and the current");
		}

		// a_column_read_on_its_own_is_the_scans
		{
			Blocks world = new Blocks(null);
			boolean ok = true;
			String why = "";
			for (int[] chunk : new int[][] {{0, 0}, {0, -2}, {-1, 1}, {3, 4}}) {
				Scan.ChunkInfo info = Scan.scanChunk(world, classes(), classes(), chunk,
						(id, x, z) -> new Scan.BiomeFacts(Habitat.habitat("minecraft:beach"), 0, 0), 7);
				for (int dz = 0; dz < 16; dz++) {
					for (int dx = 0; dx < 16; dx++) {
						int x = chunk[0] * 16 + dx, z = chunk[1] * 16 + dz;
						int c = info.column(x, z);
						Scan.ColumnRead read = Scan.columnAt(world, classes(), x, z);
						Integer bed = info.bed[c] != Scan.NO_Y ? (int) info.bed[c] : null;
						boolean same = read != null && read.groundTop() == info.groundTop[c] && read.ground() == (info.ground[c] & 0xFF)
								&& read.water() == ((info.flags[c] & Scan.COLUMN_WATER) != 0)
								&& read.flowing() == ((info.flags[c] & Scan.COLUMN_FLOWING) != 0) && java.util.Objects.equals(read.bed(), bed);
						if (!same && ok) {
							why = " (" + x + " " + z + ": " + read + ")";
						}
						ok &= same;
					}
				}
			}
			ok &= Scan.columnAt(new Blocks(new ArrayList<>()), classes(), 0, 0) == null;
			check(ok, "a column read on its own is the column the scan reads" + why);
		}

		// a_map_made_on_arriving_reads_the_whole_coast
		{
			Water.Read read = new Water.Read(new Blocks(null), classes(), new int[] {0, 0});
			Water.Coverage coverage = read.coverage();
			boolean ok = coverage.read() == coverage.columns() && coverage.chunksRead() == coverage.chunks() && coverage.chunks() == 64;
			WaterMap map = WaterMap.build(read, new int[] {0, 0}, new float[] {0.0f, -1.0f});
			Water.Columns columns = map.columns();
			// (sand far from the water carries no level: "unknown" to the shaders, though it was read)
			ok &= columns.still() > 7000 && columns.guessed() == 0;
			// (Coast with no current on its stream, which the blocks don't carry: the same map, column for column)
			boolean same = map.sameAs(WaterMap.build(new NoCurrent(), new int[] {0, 0}, new float[] {0.0f, -1.0f}));
			check(ok && same, "a map made on arriving reads the whole coast, and is the coast's own map: " + coverage + " " + columns
					+ (same ? "" : " (not the coast's own)"));
		}

		// unread_columns_are_counted_and_taken_for_the_open_sea
		{
			List<int[]> loaded = new ArrayList<>();
			for (int cz = -4; cz < 4; cz++) {
				for (int cx = -4; cx < 0; cx++) {
					loaded.add(new int[] {cx, cz});
				}
			}
			Water.Read read = new Water.Read(new Blocks(loaded), classes(), new int[] {0, 0});
			Water.Coverage coverage = read.coverage();
			boolean ok = coverage.read() == coverage.columns() / 2 && coverage.chunksRead() == 32 && coverage.chunks() == 64;
			WaterMap map = WaterMap.build(read, new int[] {0, 0}, new float[] {0.0f, -1.0f});
			Water.Columns columns = map.columns();
			ok &= columns.guessed() == coverage.columns() / 2;
			float[][] at = map.at(20, 30);
			ok &= at[1][3] == Kind.GUESSED && Math.abs(at[0][0] - (62.0f + SURFACE)) < 1e-4f;
			// (read columns are as they were)
			ok &= map.at(-20, 30)[1][3] == Kind.STILL;
			// (and with no water read at all, nothing is taken for sea)
			WaterMap dry = WaterMap.build(new Water.Read(new Blocks(new ArrayList<>()), classes(), new int[] {0, 0}), new int[] {0, 0},
					new float[] {0.0f, -1.0f});
			ok &= dry.columns().guessed() == 0 && !dry.wet;
			check(ok, "unread columns are counted and taken for the open sea: " + coverage + " " + columns);
		}

		// a_fall_is_known_where_it_pours_over_and_where_it_lands
		{
			Terrain drop = new Terrain() {
				@Override
				public Column column(int x, int z) {
					if (x <= -1 && z == 0) {
						return new Column(70, Class.WATER, true, true);
					} else if (x <= -1) {
						return new Column(72, Class.GROUND, false, false);
					} else if (x == 0 && z == 0) {
						return new Column(70, Class.WATER, true, true);
					} else if (x >= 0 && x <= 12 && z >= -5 && z <= 5) {
						return new Column(63, Class.WATER, true, false);
					}
					return new Column(66, Class.GROUND, false, false);
				}

				@Override
				public Integer bed(int x, int z) {
					return x < 0 ? 69 : 59;
				}
			};
			WaterMap map = WaterMap.build(drop, new int[] {0, 0}, new float[] {0.0f, 0.0f});
			boolean ok = d(map, 0, 0)[1] == 1.0f && Math.abs(d(map, 0, 0)[2] - 7.0f) < 0.01f && d(map, -1, 0)[1] == 0.5f;
			ok &= d(map, 1, 0)[0] > 0.8f && d(map, 3, 0)[0] > 0.05f && d(map, 3, 0)[0] < d(map, 1, 0)[0] && d(map, 11, 4)[0] == 0.0f;
			ok &= map.falls.size() == 1;
			if (ok) {
				Water.MapFall f = map.falls.get(0);
				ok &= Math.abs(f.foot()[0] - 0.5f) < 0.01f && Math.abs(f.foot()[1] - (63.0f + SURFACE)) < 0.01f && f.width() == 1.0f;
			}
			// (all of it under the open sky: lit as now, `caves`)
			for (int k = 0; k < Water.SIDE * Water.SIDE; k++) {
				float[] u = Cave.unpack(map.d[k * 4 + 3]);
				ok &= u[0] == 0.0f && u[1] == 0.0f;
			}
			check(ok, "a fall is known where it pours over (a lip, seven blocks) and where it lands (churned, less further off)");
		}

		// water_down_a_shaft_is_in_a_cave_at_its_foot
		{
			Terrain shaft = new Terrain() {
				@Override
				public Column column(int x, int z) {
					if (x == 0 && z == 0) {
						return new Column(73, Class.FLOWING, true, true);
					} else if (x >= -1 && x <= 1 && z >= -3 && z <= 0) {
						return new Column(62, Class.GROUND, false, false);
					}
					return new Column(75, Class.GROUND, false, false);
				}

				@Override
				public Integer bed(int x, int z) {
					return 62;
				}

				// (its water running off under the rock, a block down)
				@Override
				public Motes.Covered covered(int x, int z) {
					return x >= 0 && x <= 1 && z >= 1 && z <= 4 ? new Motes.Covered(61, 60, 0.4f, true) : null;
				}
			};
			WaterMap map = WaterMap.build(shaft, new int[] {0, 0}, new float[] {0.0f, 0.0f});
			float[] lipFoot = Cave.unpack(d(map, 0, 0)[3]);
			boolean ok = lipFoot[0] < 0.05f && lipFoot[1] > 0.95f;
			ok &= Cave.unpack(d(map, 0, -1)[3])[0] == lipFoot[0];
			ok &= Arrays.equals(Cave.unpack(d(map, 9, 9)[3]), new float[] {0.0f, 0.0f});
			// the water under the rock: in a cave, at its own level
			ok &= Integer.valueOf(61).equals(Cave.pool(d(map, 1, 3)[3])) && Arrays.equals(Cave.unpack(d(map, 1, 3)[3]), new float[] {1.0f, 1.0f});
			ok &= Cave.pool(d(map, 0, 0)[3]) == null;
			// the land: its ground's y (the water far under it is a cave's), none on the water's own column
			ok &= Integer.valueOf(76).equals(Cave.ground(d(map, 9, 9)[3])) && Integer.valueOf(63).equals(Cave.ground(d(map, 0, -1)[3]))
					&& Cave.ground(d(map, 0, 0)[3]) == null;
			ok &= map.caved;
			check(ok, "water down a shaft is under the sky at its lip and in a cave at its foot (" + lipFoot[0] + " " + lipFoot[1] + ")");
		}
	}
}
