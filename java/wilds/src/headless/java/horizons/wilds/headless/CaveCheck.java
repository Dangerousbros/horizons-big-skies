package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;

import horizons.wilds.env.Cave;
import java.util.Arrays;
import java.util.Objects;

/** cave.rs's tests: open water under the sky, water under the land in a cave, the land's own rock, the packing. */
final class CaveCheck {
	private CaveCheck() {
	}

	interface Open {
		boolean at(int x, int z);
	}

	/** Land at {@code ground} everywhere but where {@code open} says (there {@code low}). */
	static Cave.Top ground(Open open, float ground, float low) {
		return (x, z) -> open.at(x, z) ? low : ground;
	}

	static double[] p(double x, double y, double z) {
		return new double[] {x, y, z};
	}

	static void run() {
		// open_water_is_under_the_sky
		Cave.Top plain = (x, z) -> 63.0f;
		Cave.Top cliff = (x, z) -> x < 3 ? 63.0f : 100.0f;
		Cave.Top gorge = ground((x, z) -> x >= -4 && x < 4, 73.0f, 63.0f);
		Cave.Top slot = ground((x, z) -> x >= -3 && x < 3, 83.0f, 63.0f);
		Cave.Top lily = (x, z) -> x == 0 && z == 0 ? 64.0f : 63.0f;
		Cave.Top none = (x, z) -> Cave.UNKNOWN;
		double[] w = p(0.5, 62.9, 0.5);
		check(Cave.cave(plain, w) == 0.0f && Cave.cave(cliff, w) == 0.0f && Cave.cave(gorge, w) == 0.0f
						&& Cave.cave(slot, w) == 0.0f && Cave.cave(lily, w) == 0.0f && Cave.cave(none, w) == 0.0f,
				"open water is under the sky: a lake, a river under a cliff, gorges ten and twenty deep, under a lily pad, nothing known");

		// water_under_the_land_is_in_a_cave
		Cave.Top chamber = (x, z) -> 76.0f;
		Cave.Top pit = ground((x, z) -> x >= -1 && x <= 1 && z >= -3 && z <= 0, 76.0f, 63.0f);
		float half = Cave.cave(pit, p(0.5, 68.0, 0.5));
		check(Cave.cave(chamber, p(0.5, 61.9, 0.5)) == 1.0f && Cave.cave(pit, p(0.5, 61.9, 2.5)) == 1.0f
						&& Cave.cave(pit, p(0.5, 63.0, 0.5)) == 1.0f && Cave.cave(pit, p(0.5, 66.0, 0.5)) > 0.75f
						&& half >= 0.3f && half < 0.7f && Cave.cave(pit, p(0.5, 74.9, 0.5)) == 0.0f,
				"water under the land is in a cave; down a shaft, a cave at its foot, half one half way up (" + half + "), the sky at its lip");

		// only_the_lands_own_rock_roofs_a_cave
		String[] land = {"minecraft:stone", "deepslate", "tuff", "dirt", "coarse_dirt", "sandstone", "yellow_terracotta", "iron_ore",
				"deepslate_redstone_ore", "packed_ice", "basalt", "smooth_basalt", "cobblestone", "gravel", "moss_block",
				"amethyst_block", "netherrack", "pointed_dripstone", "grass_block", "mud", "calcite"};
		String[] built = {"oak_planks", "glass", "white_stained_glass", "stone_bricks", "polished_andesite", "stone_slab",
				"cobblestone_wall", "smooth_stone", "cut_sandstone", "chiseled_deepslate", "deepslate_tiles", "packed_mud",
				"mud_bricks", "redstone_block", "oak_log", "oak_leaves", "white_wool", "white_concrete", "cut_copper",
				"waxed_copper_block", "spruce_door", "quartz_pillar"};
		StringBuilder wrong = new StringBuilder();
		for (String n : land) {
			if (!Cave.natural(n)) {
				wrong.append(' ').append(n);
			}
		}
		for (String n : built) {
			if (Cave.natural(n)) {
				wrong.append(' ').append(n);
			}
		}
		check(wrong.isEmpty(), "only the land's own rock roofs a cave (" + land.length + " natural, " + built.length + " built)" + wrong);
		check(Cave.rayCover(false, 30) == 0.0f && Cave.rayCover(true, 1) == 0.0f && Cave.rayCover(true, 2) < 0.5f
				&& Cave.rayCover(true, Cave.THICK) == 1.0f, "a built roof is a house's; the land's own, the thicker the more a cave's");

		// under_trees_or_a_roof_is_no_cave
		boolean ok = true;
		for (float sky : new float[] {0.0f, 0.5f, 1.0f}) {
			ok &= Arrays.equals(Cave.underground(sky, 0.0f, 0.0f), new float[] {0.0f, 0.0f});
		}
		check(ok, "under trees or a built roof: no cover, no cave, however little sky is seen");
		Cave.Top bank = (x, z) -> 67.0f;
		float thin = (5.0f * Cave.rayCover(true, 2) + 6.0f * Cave.rayCover(true, 1)) / 11.0f;
		float[] u = Cave.underground(Cave.cave(bank, p(0.5, 64.6, 0.5)), thin, 0.0f);
		check(u[0] < 0.05f && u[1] < 0.2f, "a dug-out under a bank, a block or two of soil over it, is on the surface (" + u[0] + ", " + u[1] + ")");
		Cave.Top hill = (x, z) -> x < 0 ? 64.0f : 90.0f;
		ok = true;
		StringBuilder got = new StringBuilder();
		for (double x : new double[] {1.5, 3.5, 6.5, 10.5}) {
			double[] at = p(x, 64.6, 0.5);
			float[] r = Cave.underground(Cave.cave(hill, at), 1.0f, Cave.house(0.35f, Cave.fromOpen(hill, at)));
			ok &= r[0] < 0.1f && r[1] < 0.1f;
			got.append(String.format(java.util.Locale.ROOT, " %.1f:%.2f/%.2f", x, r[0], r[1]));
		}
		check(ok, "a house dug into a hillside is on the surface up to a dozen blocks in" + got);
		check(Cave.underground(1.0f, 1.0f, Cave.house(0.6f, Cave.REACH))[0] == 1.0f, "a mineshaft far under the land is built too, but a cave's");

		// under_thick_rock_a_cave_is_a_cave
		double[] at = p(0.5, 61.9, 0.5);
		check(Arrays.equals(Cave.underground(Cave.cave(chamber, at), 1.0f, Cave.house(0.0f, Cave.fromOpen(chamber, at))), new float[] {1.0f, 1.0f}),
				"a chamber twelve under the land is a cave");
		check(Cave.underground(Cave.cave(pit, p(0.5, 63.0, 0.5)), 8.0f / 11.0f, 0.0f)[0] == 1.0f, "by a skylight or at a shaft's foot: still a cave");
		Cave.Top hill2 = (x, z) -> x < 0 ? 64.0f : 100.0f;
		ok = true;
		for (double x : new double[] {2.5, 12.5, 30.5}) {
			double[] a = p(x, 64.6, 0.5);
			ok &= Arrays.equals(Cave.underground(Cave.cave(hill2, a), 1.0f, Cave.house(0.05f, Cave.fromOpen(hill2, a))), new float[] {1.0f, 1.0f});
		}
		check(ok, "two blocks into a cave's mouth on a hillside, its walls the land's own: in it");
		check(Cave.fromOpen(hill2, p(3.5, 64.6, 0.5)) == 4.0 && Cave.fromOpen((x, z) -> 100.0f, p(3.5, 64.6, 0.5)) == Cave.REACH,
				"from the open: the hill's face in front (4), none in reach (" + Cave.REACH + ")");

		// a_columns_caves_pack_into_one_number
		ok = true;
		for (float[] tf : new float[][] {{0, 0}, {1, 1}, {0, 1}, {1, 0}, {0.4f, 0.8f}}) {
			float[] r = Cave.unpack(Cave.pack(tf[0], tf[1]));
			ok &= Math.abs(r[0] - tf[0]) < 0.02f && Math.abs(r[1] - tf[1]) < 0.02f;
		}
		ok &= Cave.pack(0.0f, 0.0f) == 0.0f && Cave.pool(Cave.pack(1.0f, 1.0f)) == null;
		for (int y : new int[] {-64, 0, 62, 319}) {
			float v = Cave.packGround(0.8f, y);
			ok &= Cave.pool(v) == null && Objects.equals(Cave.ground(v), y);
			v = Cave.packPool(0.8f, y);
			ok &= Cave.ground(v) == null && Objects.equals(Cave.pool(v), y);
			float[] r = Cave.unpack(v);
			ok &= Math.abs(r[0] - 0.8f) < 0.02f && Math.abs(r[1] - 0.8f) < 0.02f;
		}
		check(ok, "a column's caves, a pool's y and a ground's y pack into one number and back");
	}
}
