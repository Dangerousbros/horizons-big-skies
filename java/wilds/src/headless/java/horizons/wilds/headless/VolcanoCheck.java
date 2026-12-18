package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;

import horizons.wilds.motes.Motes.Column;
import horizons.wilds.motes.Motes.Terrain;
import horizons.wilds.motes.Volcano;
import horizons.wilds.scan.Scan;
import java.util.Arrays;
import java.util.Objects;

/** volcano.rs's tests: a crater on a summit is found, a lava lake on the ground is not, and a crater's lava is looked for. */
final class VolcanoCheck {
	private VolcanoCheck() {
	}

	/** A volcano: a cone rising to a rim at 150 round a crater of lava at 146 ({@code lava} blocks across), its flanks falling away a block for every two out. */
	static Terrain cone(int[] at, double lava) {
		return (x, z) -> {
			double r = Math.hypot(x - at[0], z - at[1]);
			double half = lava / 2.0;
			if (r < half) {
				return new Column(146, Scan.Class.LAVA, false, false);
			} else if (r < half + 4.0) {
				return new Column(150, Scan.Class.SOLID, false, false);
			}
			return new Column((int) Math.max(150.0 - (r - half - 4.0) * 0.5, 70.0), Scan.Class.SOLID, false, false);
		};
	}

	static void run() {
		// a_craters_lava_is_looked_for
		Terrain cone = cone(new int[] {60, -40}, 9.0);
		double[] at = {60.5, 146.9, -39.5};
		Terrain empty = (x, z) -> {
			Column c = cone.column(x, z);
			return c.ground() == Scan.Class.LAVA ? new Column(140, Scan.Class.SOLID, c.water(), c.flowing()) : c;
		};
		Terrain unloaded = (x, z) -> null;
		Terrain half = (x, z) -> x < 60 ? empty.column(x, z) : null;
		check(Objects.equals(Volcano.lavaIn(cone, at, 9.0f), true)
						&& Objects.equals(Volcano.lavaIn(cone, new double[] {60.5, 147.9, -39.5}, 9.0f), true)
						&& Objects.equals(Volcano.lavaIn(empty, at, 9.0f), false)
						&& Volcano.lavaIn(unloaded, at, 9.0f) == null
						&& Volcano.lavaIn(half, at, 9.0f) == null
						&& Objects.equals(Volcano.lavaIn(cone, new double[] {60.5, 156.9, -39.5}, 9.0f), false),
				"a crater's lava is looked for: there, it smokes; an empty crater not; its chunks not loaded, not known; lava far under the level, not the crater's");

		// a_crater_on_a_summit_is_found
		Volcano.Crater found = Volcano.find(cone, new double[] {0.0, 80.0, 0.0});
		boolean placed = found != null && Math.abs(found.at()[0] - 60.5) < 1.0 && Math.abs(found.at()[2] + 39.5) < 1.0
				&& Math.abs(found.at()[1] - 146.9) < 0.2 && found.size() >= 7.0f && found.size() < 11.0f;
		check(placed && Volcano.find(cone, new double[] {500.0, 80.0, 0.0}) == null,
				"a crater on a summit is found (" + (found == null ? "none" : Arrays.toString(found.at()) + ", " + found.size() + " across") + "); too far, none");

		// a_lava_lake_on_the_ground_is_no_volcano
		Terrain plateau = (x, z) -> Math.hypot(x, z) < 5.0
				? new Column(110, Scan.Class.LAVA, false, false)
				: new Column(111, Scan.Class.GROUND, false, false);
		Terrain low = (x, z) -> Math.hypot(x, z) < 5.0
				? new Column(70, Scan.Class.LAVA, false, false)
				: new Column(71, Scan.Class.SOLID, false, false);
		Terrain spill = (x, z) -> {
			int h = (int) Math.max(160.0 - x * 0.8, 70.0);
			boolean lava = x >= 0 && x < 12 && z >= -2 && z < 3;
			return new Column(h, lava ? Scan.Class.LAVA : Scan.Class.SOLID, false, false);
		};
		check(Volcano.find(plateau, new double[] {10.0, 112.0, 10.0}) == null && Volcano.find(low, new double[] {10.0, 72.0, 10.0}) == null
						&& Volcano.find(spill, new double[] {0.0, 160.0, 30.0}) == null,
				"a lava lake on a plateau, one low by the sea, and lava spilling down a mountain's side are no volcano");
	}
}
