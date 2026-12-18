package horizons.packtests.gametest;

import horizons.ranges.api.Shore;
import horizons.ranges.map.Column;
import horizons.ranges.map.World;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import net.minecraft.core.BlockPos;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.tags.BiomeTags;
import net.minecraft.world.level.biome.Biomes;
import net.minecraft.world.level.chunk.ChunkGenerator;
import net.minecraft.world.level.levelgen.Heightmap;
import net.minecraft.world.level.levelgen.RandomState;

/**
 * Where the three scenes are: found by asking the terrain, never hard-coded. In a Ranges world through Ranges' own map
 * ({@link World}: its columns' water, currents, distance to the sea and heights, the same map the server generates
 * from and the senses read); in a vanilla world through the game's own biome source and noise heights.
 */
final class Places {
	/** A place: the camera's column (its height found on the client once loaded, plus {@code lift}) and what it looks at. */
	record Place(String name, int cx, int cz, float lift, double tx, double ty, double tz, boolean targetOnSurface, String how) {
	}

	/** The Ranges river's current must be at least this (blocks a second), and the river this wide (blocks). */
	static final float RIVER_SPEED = 1.0f;
	static final int RIVER_WIDTH = 5;
	private static final float SEA = 63.0f;
	private static final int STEP = 32, FAR = 4000;

	private Places() {
	}

	// ---- a Ranges world, through Ranges' map --------------------------------------------------------------------

	private static boolean wet(Column c) {
		return c.water > Column.DRY && (c.water > c.ground + 0.5f || c.bottom > Column.DRY && c.bottom < c.water - 0.5f);
	}

	private static boolean sea(Column c) {
		return c.toSea <= 0.0f || (c.water > Column.DRY && c.ground < SEA - 2.0f && c.toSea < 8.0f);
	}

	private static float speed(Column c) {
		return (float) Math.hypot(c.currentX, c.currentZ);
	}

	/** The columns on square rings round sx sz, nearest ring first. */
	private static List<int[]> rings(int sx, int sz) {
		List<int[]> out = new ArrayList<>();
		out.add(new int[]{sx, sz});
		for (int r = STEP; r <= FAR; r += STEP) {
			for (int i = -r; i < r; i += STEP) {
				out.add(new int[]{sx + i, sz - r});
				out.add(new int[]{sx + r, sz + i});
				out.add(new int[]{sx - i, sz + r});
				out.add(new int[]{sx - r, sz - i});
			}
		}
		return out;
	}

	/** Three places in a Ranges world: a river running fast, a coast on open sea (a sand beach if one is near), a mountain view. */
	static Place[] ranges(long seed, int sx, int sz, List<String> report) {
		World w = World.of(seed);
		Place river = null, coast = null, coastAny = null, mountain = null;
		int coastsTried = 0, riversTried = 0, riverWidth = 0;
		long t0 = System.nanoTime();
		for (int[] p : rings(sx, sz)) {
			if (riversTried >= 40 && (coast != null || coastsTried >= 60 && coastAny != null) && mountain != null) {
				break;
			}
			Column c = w.cachedColumn(p[0], p[1]);
			// (the widest of the nearest 40 rivers running fast enough: the easier to see)
			if (riversTried < 40 && wet(c) && !sea(c) && c.channel >= 0 && speed(c) >= RIVER_SPEED && c.toSea >= 120.0f) {
				Place k = river(w, p[0], p[1], c);
				if (k != null) {
					riversTried++;
					int width = Integer.parseInt(k.how().replaceAll(".* (\\d+) blocks wide.*", "$1"));
					if (width > riverWidth) {
						river = k;
						riverWidth = width;
					}
				}
			}
			if ((coast == null) && !wet(c) && c.ground >= 63.5f && c.ground <= 70.0f && c.toSea >= 4.0f && c.toSea <= 20.0f) {
				Place k = coast(w, p[0], p[1], c);
				if (k != null) {
					coastsTried++;
					if (coastAny == null) {
						coastAny = k;
					}
					if (k.how().contains("shore SAND")) {
						coast = k;
					}
				}
			}
			if (mountain == null && c.ground >= 170.0f) {
				mountain = mountain(w, p[0], p[1]);
			}
		}
		if (coast == null) {
			coast = coastAny;
		}
		report.add(String.format(Locale.ROOT, "rivers at least %d wide and running %.1f blocks/s or more looked at: %d (the widest taken)", RIVER_WIDTH, RIVER_SPEED, riversTried));
		report.add(String.format(Locale.ROOT, "places found through Ranges' map round spawn %d %d in %.1f s", sx, sz, (System.nanoTime() - t0) / 1e9));
		return new Place[]{river, coast, mountain};
	}

	private static Place river(World w, int x, int z, Column c) {
		float s = speed(c);
		float dx = c.currentX / s, dz = c.currentZ / s;
		// across the current: how far the water reaches either way
		float px = -dz, pz = dx;
		int a = across(w, x, z, px, pz), b = across(w, x, z, -px, -pz);
		int width = a + b + 1;
		if (width < RIVER_WIDTH || width > 60) {
			return null;
		}
		for (int side : new int[]{1, -1}) {
			int reach = side > 0 ? a : b;
			for (int d = reach + 1; d <= reach + 12; d++) {
				int bx = Math.round(x + side * px * d), bz = Math.round(z + side * pz * d);
				Column bank = w.cachedColumn(bx, bz);
				if (!wet(bank) && bank.ground <= c.water + 8.0f) {
					// the camera a few blocks back from the bank, looking across and down the river
					int camX = Math.round(bx + side * px * 6), camZ = Math.round(bz + side * pz * 6);
					double mid = (a - b) / 2.0;
					double tx = x + px * mid + dx * 20, tz = z + pz * mid + dz * 20;
					String how = String.format(Locale.ROOT, "Ranges' map: river at %d %d, current %.2f blocks/s toward (%.2f, %.2f), %d blocks wide, "
							+ "water at y %.1f, %.0f blocks from the sea; bank at %d %d", x, z, s, dx, dz, width, c.water, c.toSea, bx, bz);
					return new Place("river", camX, camZ, 5.0f, tx, c.water, tz, false, how);
				}
			}
		}
		return null;
	}

	private static int across(World w, int x, int z, float px, float pz) {
		int d = 0;
		while (d < 40 && wet(w.cachedColumn(Math.round(x + px * (d + 1)), Math.round(z + pz * (d + 1))))) {
			d++;
		}
		return d;
	}

	private static Place coast(World w, int x, int z, Column c) {
		float gx = w.cachedColumn(x + 8, z).toSea - w.cachedColumn(x - 8, z).toSea;
		float gz = w.cachedColumn(x, z + 8).toSea - w.cachedColumn(x, z - 8).toSea;
		float len = (float) Math.hypot(gx, gz);
		if (len < 1e-3f) {
			return null;
		}
		float dx = -gx / len, dz = -gz / len;
		// open sea: deep water all the way out
		for (int d : new int[]{40, 80, 140, 200, 300}) {
			Column q = w.cachedColumn(Math.round(x + dx * (c.toSea + d)), Math.round(z + dz * (c.toSea + d)));
			if (!sea(q) || q.ground > 56.0f) {
				return null;
			}
		}
		int lx = Math.round(x + dx * Math.max(c.toSea - 1, 0)), lz = Math.round(z + dz * Math.max(c.toSea - 1, 0));
		Shore shore = horizons.ranges.map.Senses.shoreAt(w, lx, lz);
		int camX = Math.round(x - dx * 6), camZ = Math.round(z - dz * 6);
		double tx = x + dx * (c.toSea + 14), tz = z + dz * (c.toSea + 14);
		String how = String.format(Locale.ROOT, "Ranges' map: coast at %d %d, ground y %.1f, %.0f blocks from the sea toward (%.2f, %.2f), "
				+ "deep sea 40 to 300 blocks out, shore %s at %d %d", x, z, c.ground, c.toSea, dx, dz, shore, lx, lz);
		return new Place("coast", camX, camZ, 6.0f, tx, SEA - 1.0f, tz, false, how);
	}

	private static float ring(World w, int x, int z, double r) {
		float sum = 0;
		for (int k = 0; k < 12; k++) {
			double a = k * Math.PI / 6;
			sum += w.cachedColumn(x + (int) (r * Math.cos(a)), z + (int) (r * Math.sin(a))).ground;
		}
		return sum / 12;
	}

	private static Place mountain(World w, int x, int z) {
		// up to the top near it
		for (int i = 0; i < 40; i++) {
			int bx = x, bz = z;
			float best = w.cachedColumn(x, z).ground;
			for (int dz = -4; dz <= 4; dz += 4) {
				for (int dx = -4; dx <= 4; dx += 4) {
					float g = w.cachedColumn(x + dx, z + dz).ground;
					if (g > best) {
						best = g;
						bx = x + dx;
						bz = z + dz;
					}
				}
			}
			if (bx == x && bz == z) {
				break;
			}
			x = bx;
			z = bz;
		}
		float top = w.cachedColumn(x, z).ground;
		float round = ring(w, x, z, 200);
		if (round > top - 70.0f) {
			return null;
		}
		// looking out the way the land falls furthest
		double bestA = 0;
		float low = Float.MAX_VALUE;
		for (int k = 0; k < 16; k++) {
			double a = k * Math.PI / 8;
			float g = w.cachedColumn(x + (int) (150 * Math.cos(a)), z + (int) (150 * Math.sin(a))).ground;
			if (g < low) {
				low = g;
				bestA = a;
			}
		}
		double tx = x + 150 * Math.cos(bestA), tz = z + 150 * Math.sin(bestA);
		String how = String.format(Locale.ROOT, "Ranges' map: summit at %d %d, ground y %.1f; the land 200 blocks round it %.1f on average; "
				+ "looking toward %.0f %.0f, ground y %.1f", x, z, top, round, tx, tz, low);
		return new Place("mountain", x, z, 8.0f, tx, low, tz, false, how);
	}

	// ---- a vanilla world, through the game's biome source and noise heights -------------------------------------

	private static int height(ServerLevel level, int x, int z, Heightmap.Types type) {
		ChunkGenerator g = level.getChunkSource().getGenerator();
		RandomState rs = level.getChunkSource().randomState();
		return g.getFirstOccupiedHeight(x, z, type, level, rs);
	}

	/** Three places in a vanilla world (the server thread): a river biome, an ocean shore, the highest point near spawn. */
	static Place[] vanilla(ServerLevel level, int sx, int sz, List<String> report) {
		long t0 = System.nanoTime();
		BlockPos spawn = new BlockPos(sx, 64, sz);
		int seaTop = level.getChunkSource().getGenerator().getSeaLevel() - 1;
		Place river = null, coast = null, mountain = null;

		var r = level.findClosestBiome3d(h -> h.is(Biomes.RIVER), spawn, 4000, 16, 64);
		if (r != null) {
			int x = r.getFirst().getX(), z = r.getFirst().getZ();
			int[] land = nearestLand(level, x, z, 48, seaTop + 1);
			if (land != null) {
				double ax = land[0] - x, az = land[1] - z, al = Math.max(Math.hypot(ax, az), 1);
				int camX = (int) Math.round(land[0] + ax / al * 4), camZ = (int) Math.round(land[1] + az / al * 4);
				river = new Place("river", camX, camZ, 5.0f, x, seaTop, z, false,
						String.format(Locale.ROOT, "vanilla: nearest river biome at %d %d (findClosestBiome3d), its bank at %d %d", x, z, land[0], land[1]));
			}
		}

		var o = level.findClosestBiome3d(h -> h.is(BiomeTags.IS_OCEAN), spawn, 4000, 16, 64);
		if (o != null) {
			int x = o.getFirst().getX(), z = o.getFirst().getZ();
			int[] land = nearestLand(level, x, z, 600, seaTop + 2);
			if (land != null) {
				double dx = x - land[0], dz = z - land[1], l = Math.max(Math.hypot(dx, dz), 1);
				dx /= l;
				dz /= l;
				int camX = (int) Math.round(land[0] - dx * 6), camZ = (int) Math.round(land[1] - dz * 6);
				coast = new Place("coast", camX, camZ, 6.0f, land[0] + dx * 16, seaTop, land[1] + dz * 16, false,
						String.format(Locale.ROOT, "vanilla: nearest ocean biome at %d %d (findClosestBiome3d), the nearest land to it at %d %d", x, z, land[0], land[1]));
			}
		}

		int bx = sx, bz = sz, best = Integer.MIN_VALUE;
		for (int dz = -1024; dz <= 1024; dz += 32) {
			for (int dx = -1024; dx <= 1024; dx += 32) {
				int h = height(level, sx + dx, sz + dz, Heightmap.Types.WORLD_SURFACE_WG);
				if (h > best) {
					best = h;
					bx = sx + dx;
					bz = sz + dz;
				}
			}
		}
		double bestA = 0;
		int low = Integer.MAX_VALUE;
		for (int k = 0; k < 16; k++) {
			double a = k * Math.PI / 8;
			int h = height(level, bx + (int) (150 * Math.cos(a)), bz + (int) (150 * Math.sin(a)), Heightmap.Types.WORLD_SURFACE_WG);
			if (h < low) {
				low = h;
				bestA = a;
			}
		}
		mountain = new Place("mountain", bx, bz, 8.0f, bx + 150 * Math.cos(bestA), low, bz + 150 * Math.sin(bestA), false,
				String.format(Locale.ROOT, "vanilla: highest noise height within 1024 of spawn, y %d at %d %d; looking the way it falls furthest (y %d 150 blocks off)",
						best, bx, bz, low));
		report.add(String.format(Locale.ROOT, "places found through the vanilla biome source and noise heights round spawn %d %d in %.1f s", sx, sz,
				(System.nanoTime() - t0) / 1e9));
		return new Place[]{river, coast, mountain};
	}

	/** The nearest column within {@code reach} whose ground (the ocean floor heightmap) is at least {@code minY}, by rings. */
	private static int[] nearestLand(ServerLevel level, int x, int z, int reach, int minY) {
		for (int r = 4; r <= reach; r += 4) {
			int n = Math.max(16, (int) (2 * Math.PI * r / 6));
			for (int k = 0; k < n; k++) {
				double a = 2 * Math.PI * k / n;
				int qx = x + (int) Math.round(r * Math.cos(a)), qz = z + (int) Math.round(r * Math.sin(a));
				if (height(level, qx, qz, Heightmap.Types.OCEAN_FLOOR_WG) >= minY) {
					return new int[]{qx, qz};
				}
			}
		}
		return null;
	}
}
