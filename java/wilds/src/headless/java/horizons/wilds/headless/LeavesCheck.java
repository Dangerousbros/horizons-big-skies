package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;

import horizons.wilds.WindMath;
import horizons.wilds.motes.Leaves;
import horizons.wilds.motes.Leaves.Leaf;
import horizons.wilds.motes.Motes;
import horizons.wilds.scan.Scan;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/** wind.rs's tests of the leaves (motes.Leaves): they fall straight in still air and blow downwind in a gale; each tree sheds its own. */
final class LeavesCheck {
	private LeavesCheck() {
	}

	record Fall(List<Leaves.Airborne> airborne, Leaves leaves) {
	}

	static Fall fall(float strength, float seconds) {
		WindMath.Air air = new WindMath.Air(1.0f, 0.0f, strength, 0.6f, 0.0f, 0.0f);
		List<Leaves.Source> sources = new ArrayList<>();
		// (many sources, so a still air sheds a few too)
		for (int rep = 0; rep < 40; rep++) {
			for (int i = 0; i < 12; i++) {
				sources.add(new Leaves.Source(new int[] {i % 4, 70, i / 4}, Leaf.TINTED.ordinal(), 0x48B518));
			}
		}
		Leaves leaves = new Leaves();
		Motes.Terrain flat = (x, z) -> new Motes.Column(63, Scan.Class.GROUND, false, false);
		float travel = 0.0f;
		int steps = (int) (seconds / 0.05f);
		for (int i = 0; i < steps; i++) {
			travel = (travel + WindMath.gustSpeed(strength) * 0.05f) % WindMath.TRAVEL_WRAP;
			air = air.at(travel, i * 0.05f);
			leaves.step(0.05f, new double[] {0.0, 66.0, 0.0}, air, sources, 1.0f, flat);
		}
		return new Fall(leaves.airborne(), leaves);
	}

	private static float mean(List<Leaves.Airborne> v, int i) {
		float s = 0.0f;
		for (Leaves.Airborne l : v) {
			s += l.vel()[i];
		}
		return s / v.size();
	}

	static void run() {
		// leaves_fall_straight_in_still_air_and_blow_downwind_in_a_gale
		Fall calm = fall(0.0f, 12.0f);
		Fall gale = fall(0.9f, 6.0f);
		List<Leaves.Airborne> c = calm.airborne(), g = gale.airborne();
		boolean some = !c.isEmpty() && !g.isEmpty();
		boolean more = some && g.size() > c.size() * 3;
		boolean straight = some && mean(c, 1) < -0.5f && Math.abs(mean(c, 0)) < 0.2f;
		boolean downwind = some && mean(g, 0) > 5.0f && Math.abs(mean(g, 0)) > 4.0f * Math.abs(mean(g, 2));
		boolean rising = g.stream().anyMatch(l -> l.vel()[1] > 0.2f);
		List<Motes.Drawn> out = new ArrayList<>();
		gale.leaves().draw(new double[] {0.0, 66.0, 0.0}, out);
		boolean drawn = !out.isEmpty() && out.stream().allMatch(d -> d.glow == Motes.Light.LEAF && d.flat != 0.0f);
		check(some && more && straight && downwind && rising && drawn,
				String.format(Locale.ROOT, "leaves fall straight in still air (%d, down %.2f, across %.2f) and blow downwind in a gale (%d, downwind %.2f), some rising; drawn as leaves",
						c.size(), some ? mean(c, 1) : 0.0f, some ? mean(c, 0) : 0.0f, g.size(), some ? mean(g, 0) : 0.0f));

		// each_tree_sheds_its_own
		check(Leaf.of("minecraft:oak_leaves") == Leaf.TINTED && Leaf.of("minecraft:cherry_leaves") == Leaf.CHERRY
						&& Leaf.of("minecraft:orange_poplar_leaves") == Leaf.ORANGE_POPLAR && Leaf.of("minecraft:spruce_leaves") == Leaf.NONE
						&& Leaf.of("minecraft:stone") == Leaf.NONE,
				"each tree sheds its own");

		// (not one of wind.rs's tests) the breeze gathers its sources from the scan's leaves, none from under the land
		Leaves.Breeze breeze = new Leaves.Breeze();
		breeze.readBlocks(4, List.of(new Leaves.Breeze.Named(1, "minecraft:oak_leaves"), new Leaves.Breeze.Named(2, "minecraft:spruce_leaves"),
				new Leaves.Breeze.Named(3, "minecraft:cherry_leaves")));
		Scan.ChunkInfo info = new Scan.ChunkInfo(new int[] {0, 0});
		info.windLeaves.add(new Scan.WindLeaf(new int[] {1, 70, 1}, 1, 0x48B518));
		info.windLeaves.add(new Scan.WindLeaf(new int[] {2, 70, 2}, 2, 0x48B518));
		info.windLeaves.add(new Scan.WindLeaf(new int[] {3, 70, 3}, 3, 0x48B518));
		info.windLeaves.add(new Scan.WindLeaf(new int[] {4, 40, 4}, 1, 0x48B518));
		Motes.Terrain land = (x, z) -> new Motes.Column(x == 4 ? 80 : 63, Scan.Class.GROUND, false, false);
		breeze.step(0.05f, new double[] {0.0, 66.0, 0.0}, new WindMath.Air(1.0f, 0.0f, 0.5f, 0.5f, 0.0f, 0.0f), 1.0f, List.of(info), land);
		check(breeze.sources() == 2, "the breeze gathers the oak's and the cherry's leaves, not the spruce's nor those under the land (" + breeze.sources() + ")");
	}
}
