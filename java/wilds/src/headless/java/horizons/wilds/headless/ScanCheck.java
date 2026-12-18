package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;

import horizons.wilds.env.Habitat;
import horizons.wilds.env.Habitat.Ground;
import horizons.wilds.scan.Scan;
import horizons.wilds.scan.Scan.ChunkInfo;
import horizons.wilds.scan.Scan.Class;
import horizons.wilds.scan.Scan.Flora;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** scan.rs's tests: vents, water under a roof, grass grown only in the open, leaves and water and flowers, falls, names. */
final class ScanCheck {
	private ScanCheck() {
	}

	/** A world of a few blocks over a flat floor. */
	static final class Flat implements Scan.World {
		final int floor;
		final Map<List<Integer>, Integer> blocks = new HashMap<>();

		Flat(int floor) {
			this.floor = floor;
		}

		void put(int x, int y, int z, int state) {
			blocks.put(List.of(x, y, z), state);
		}

		@Override
		public int block(int x, int y, int z) {
			Integer b = blocks.get(List.of(x, y, z));
			if (b != null) {
				return b;
			}
			return y <= 63 ? floor : 0;
		}

		@Override
		public int biome(int x, int y, int z) {
			return 0;
		}

		@Override
		public int top(int x, int z) {
			return 96;
		}

		@Override
		public int bottom() {
			return 48;
		}
	}

	/** Block states: 0 air, 1 grass block, 2 water, 3 oak leaves, 4 stone, 5 poppy, and any {@code more}. */
	static byte[] classes(int... more) {
		int[] base = {Class.AIR, Class.GROUND + Ground.GRASS.ordinal(), Class.WATER, Class.LEAVES, Class.GROUND + Ground.STONE.ordinal(), Class.FLOWER};
		byte[] out = new byte[base.length + more.length];
		for (int i = 0; i < base.length; i++) {
			out[i] = (byte) base[i];
		}
		for (int i = 0; i < more.length; i++) {
			out[base.length + i] = (byte) more[i];
		}
		return out;
	}

	static Scan.BiomeFacts plains(int biome, int x, int z) {
		return new Scan.BiomeFacts(Habitat.habitat("minecraft:plains"), 0x91BD59, 0x77AB2F);
	}

	static ChunkInfo scan(Flat world, byte[] classes, byte[] heard) {
		return Scan.scanChunk(world, classes, heard, new int[] {0, 0}, ScanCheck::plains, 7);
	}

	static int cls(String name, Boolean water) {
		return Scan.classify("minecraft:" + name, false, water, false, true);
	}

	static void run() {
		// a_copper_caves_vents_are_found_and_nothing_else
		boolean ok = true;
		for (String aged : new String[] {"waxed_exposed_copper_grate", "waxed_weathered_copper_grate", "waxed_oxidized_copper_grate"}) {
			ok &= cls(aged, null) == Class.GRATE;
		}
		for (String not : new String[] {"copper_grate", "waxed_copper_grate", "exposed_copper_grate", "oxidized_copper_grate"}) {
			ok &= cls(not, null) == Class.SOLID;
		}
		ok &= cls("waxed_oxidized_copper_grate", true) == Class.WATER && cls("magma_block", null) == Class.MAGMA;
		// states: 0 air, 1 grass, 2 water, 3 leaves, 4 stone, 5 poppy, 6 aged grate, 7 magma, 8 an unaged grate
		byte[] classes = classes(Class.GRATE, Class.MAGMA, Class.SOLID);
		Flat world = new Flat(4);
		// a roof over the whole chunk at 70: a cave from 64 to 69
		for (int x = 0; x < 16; x++) {
			for (int z = 0; z < 16; z++) {
				world.put(x, 70, z, 4);
			}
		}
		int[][] puts = {
				{2, 63, 2, 6, 7}, // a vent
				{9, 63, 4, 6, 7}, // another
				{5, 63, 12, 8, 7}, // a trial chamber's: unaged
				{12, 63, 12, 6, 4}, // an aged grate over stone
				{7, 69, 7, 6, 7}, // an aged grate over magma with the roof over it
				// chimneys (Ranges RC3): two and three grates tall, found at their tops; four tall is no vent
				{4, 65, 8, 6, 6}, {4, 64, 8, 6, 7},
				{11, 66, 9, 6, 6}, {11, 65, 9, 6, 6}, {11, 64, 9, 6, 7},
				{13, 67, 2, 6, 6}, {13, 66, 2, 6, 6}, {13, 65, 2, 6, 6}, {13, 64, 2, 6, 7},
		};
		for (int[] p : puts) {
			world.put(p[0], p[1], p[2], p[3]);
			world.put(p[0], p[1] - 1, p[2], p[4]);
		}
		ChunkInfo info = scan(world, classes, classes);
		List<int[]> found = new ArrayList<>(info.vents);
		found.sort(Comparator.<int[]>comparingInt(a -> a[0]).thenComparingInt(a -> a[1]).thenComparingInt(a -> a[2]));
		ok &= Arrays.deepEquals(found.toArray(), new int[][] {{2, 63, 2}, {4, 65, 8}, {9, 63, 4}, {11, 66, 9}});
		check(ok, "a copper cave's vents are found (chimneys at their tops), and nothing else");

		// water_under_a_roof_is_a_caves
		classes = classes(Class.FLOWING);
		world = new Flat(4);
		for (int x = 0; x < 8; x++) {
			for (int z = 0; z < 16; z++) {
				world.put(x, 70, z, 4);
			}
		}
		for (int z = 0; z < 16; z++) {
			for (int x : new int[] {3, 4, 11, 12}) {
				world.put(x, 63, z, x < 8 && z < 10 ? 6 : 2);
			}
		}
		info = scan(world, classes, classes);
		check(info.caveWaterCount == 32 && info.caveFlowingCount == 20 && Math.abs(info.caveWaterCenter[0] - 4.0f) < 0.01f
						&& Math.abs(info.caveWaterCenter[1] - 64.0f) < 0.01f && info.waterCount == 32,
				"water under a roof is a cave's (" + info.caveWaterCount + ", " + info.caveFlowingCount + " running), the sky's apart (" + info.waterCount + ")");

		// open_grass_grows_and_covered_grass_does_not
		world = new Flat(1);
		for (int x = 0; x < 8; x++) {
			for (int z = 0; z < 16; z++) {
				world.put(x, 64, z, 4);
			}
		}
		info = scan(world, classes(), classes());
		ok = !info.flora.isEmpty();
		for (Flora f : info.flora) {
			ok &= f.pos[0] >= 8 && f.pos[1] == 64 && f.ground == Ground.GRASS.ordinal() && !f.roofed;
		}
		ok &= info.skyTop[info.column(0, 0)] == 64 && info.skyTop[info.column(12, 3)] == 63;
		ok &= info.flora.equals(scan(world, classes(), classes()).flora);
		check(ok, "open grass grows (" + info.flora.size() + " plants) and covered grass does not; the same scan gives the same plants");

		// leaves_water_and_flowers_are_found
		world = new Flat(1);
		world.put(3, 70, 3, 3);
		world.put(5, 63, 5, 2);
		world.put(9, 64, 9, 5);
		info = scan(world, classes(), classes());
		ok = info.leafCount == 1 && info.leaves.size() == 1 && Arrays.equals(info.leaves.get(0).pos(), new int[] {3, 69, 3})
				&& info.leaves.get(0).tint() == 0x77AB2F;
		ok &= info.waterCount == 1 && info.waterEdges.size() == 1 && Arrays.equals(info.waterEdges.get(0).pos(), new int[] {5, 63, 5})
				&& !info.waterEdges.get(0).flowing();
		ok &= info.flowers.size() == 1 && Arrays.equals(info.flowers.get(0), new int[] {9, 64, 9});
		int c = info.column(3, 3);
		ok &= info.skyTop[c] == 70 && info.groundTop[c] == 63 && (info.flags[c] & Scan.COLUMN_CANOPY) == Scan.COLUMN_CANOPY;
		ok &= (info.flags[info.column(5, 5)] & Scan.COLUMN_WATER) == Scan.COLUMN_WATER;
		for (Flora f : info.flora) {
			ok &= !Arrays.equals(f.pos, new int[] {5, 64, 5}) && !Arrays.equals(f.pos, new int[] {9, 64, 9});
		}
		check(ok, "leaves, water and flowers are found, with the canopy and the water's columns");

		// the_game_s_falling_water_is_counted
		byte[] withRunning = classes(Class.FLOWING);
		world = new Flat(4);
		for (int y = 64; y < 76; y++) {
			for (int z : new int[] {4, 5}) {
				world.put(6, y, z, 6);
				world.put(7, y, z, 4);
			}
		}
		for (int x = 10; x < 14; x++) {
			world.put(x, 63, 10, 6);
		}
		world.put(2, 70, 2, 4);
		world.put(2, 66, 2, 6);
		world.put(2, 65, 2, 6);
		info = scan(world, withRunning, classes());
		check(info.dropCount == 2 * 11 && info.dropTallest == 11 && Math.abs(info.dropCenter[1] - 69.5f) < 0.6f
						&& Math.abs(info.dropCenter[0] - 6.5f) < 1e-3f
						&& (info.flags[info.column(11, 10)] & Scan.COLUMN_FLOWING) == Scan.COLUMN_FLOWING
						&& info.waterCount == 0 && info.fallingCount == 0,
				"the game's falling water is counted (" + info.dropCount + ", tallest " + info.dropTallest + "); the soundscape's own hears none of it");

		// names_classify
		ok = Scan.classify("minecraft:air", true, null, false, false) == Class.AIR;
		ok &= Scan.classify("minecraft:water", false, true, false, false) == Class.WATER;
		ok &= Scan.classify("minecraft:seagrass", false, true, false, false) == Class.WATER;
		ok &= Scan.classify("minecraft:water", false, false, false, false) == Class.FLOWING;
		ok &= Scan.classify("minecraft:water", false, true, false, true) == Class.WATER;
		ok &= Scan.classify("minecraft:water", false, false, false, true) == Class.FLOWING;
		ok &= Scan.classify("minecraft:bubble_column", false, true, false, true) == Class.WATER;
		ok &= Scan.classify("minecraft:kelp_plant", false, true, false, false) == Class.WATER;
		ok &= Scan.classify("minecraft:oak_slab", false, true, false, true) == Class.WATER;
		ok &= Scan.classify("minecraft:oak_stairs", false, true, false, true) == Class.WATER;
		ok &= Scan.classify("minecraft:oak_stairs", false, null, false, true) == Class.SOLID;
		ok &= Scan.classify("minecraft:spruce_leaves", false, null, false, true) == Class.LEAVES_SPRUCE;
		ok &= Scan.classify("minecraft:short_grass", false, null, false, false) == Class.PLANT;
		ok &= Scan.classify("minecraft:red_tulip", false, null, false, false) == Class.FLOWER;
		ok &= Scan.classify("minecraft:grass_block", false, null, false, true) == Class.GROUND;
		ok &= Scan.classify("minecraft:farmland", false, null, false, true) == Class.SOLID;
		check(ok, "block names classify as scan.rs's (water, waterlogged, leaves, plants, flowers, grounds)");
	}
}
