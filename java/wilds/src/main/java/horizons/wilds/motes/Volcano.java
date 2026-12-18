package horizons.wilds.motes;

import horizons.wilds.scan.Scan;
import java.util.ArrayList;
import java.util.List;

/**
 * Volcanoes: a crater of lava on a summit, found from the land as the motes see it (the client's chunks), for the
 * smoke drifting off it and the embers rising from its lava ({@link Motes}). The game's own blocks only: a pool of lava
 * well above the sea, walled in by a rim, on a peak the land falls away from all round. A lava lake lying on the ground
 * (a vanilla surface lake, a lake on a plateau) is no volcano and never smokes like one. Ports Horizon Wilds
 * {@code mod/api/src/volcano.rs}.
 */
public final class Volcano {
	private Volcano() {
	}

	/** The sea's level: a crater lies well above it. */
	static final int SEA = 63;
	/** How far round the player craters are looked for (blocks): most of the way the smoke is seen. */
	public static final int REACH = 256;

	/** A crater: its middle on the lava's surface, and how wide its lava is across (blocks). */
	public record Crater(double[] at, float size) {
	}

	/** The nearest crater round {@code eye}, or null. */
	public static Crater find(Motes.Terrain terrain, double[] eye) {
		int ex = (int) Math.floor(eye[0]), ez = (int) Math.floor(eye[2]);
		List<int[]> tried = new ArrayList<>();
		double bestD = 0.0;
		Crater best = null;
		for (int gz = -REACH; gz <= REACH; gz += 3) {
			for (int gx = -REACH; gx <= REACH; gx += 3) {
				if (gx * gx + gz * gz > REACH * REACH) {
					continue;
				}
				int x = ex + gx, z = ez + gz;
				Motes.Column c = terrain.column(x, z);
				if (c == null) {
					continue;
				}
				if (c.ground() != Scan.Class.LAVA || c.groundTop() < SEA + 30) {
					continue;
				}
				// (a crater's lava is looked at once, from the first of its columns found)
				boolean seen = false;
				for (int[] t : tried) {
					if (Math.abs(t[0] - x) < 20 && Math.abs(t[1] - z) < 20) {
						seen = true;
						break;
					}
				}
				if (seen) {
					continue;
				}
				tried.add(new int[] {x, z});
				Crater crater = craterAt(terrain, x, z, c.groundTop());
				if (crater != null) {
					double d = Math.hypot(crater.at[0] - eye[0], crater.at[2] - eye[2]);
					if (best == null || d < bestD) {
						bestD = d;
						best = crater;
					}
				}
			}
		}
		return best;
	}

	/**
	 * Whether the lava at (x, z), its top at {@code y}, is a crater's: its pool (the lava at that height round it),
	 * walled in by a rim at or above it nearly all round, on a summit the land falls well below further out. Its middle
	 * on the lava's surface and how wide its lava is.
	 */
	static Crater craterAt(Motes.Terrain terrain, int x, int z, int y) {
		final int window = 16;
		int n = 0;
		long sx = 0, sz = 0;
		for (int dz = -window; dz <= window; dz++) {
			for (int dx = -window; dx <= window; dx++) {
				Motes.Column c = terrain.column(x + dx, z + dz);
				if (c != null && c.ground() == Scan.Class.LAVA && Math.abs(c.groundTop() - y) <= 2) {
					n++;
					sx += x + dx;
					sz += z + dz;
				}
			}
		}
		if (n < 4) {
			return null;
		}
		double cx = (double) sx / n + 0.5, cz = (double) sz / n + 0.5;
		// (how far its lava reaches from its middle, as an even pool of that many columns would)
		double r = Math.sqrt(n / Math.PI);
		int walled = 0, fallen = 0, known = 0;
		for (int k = 0; k < 16; k++) {
			double a = k * (2.0 * Math.PI) / 16.0;
			double[] d = {Math.cos(a), Math.sin(a)};
			// walled in: past the lava, the ground stands at or above it before long
			boolean wall = false;
			double at = 1.0;
			while (at < r + 8.0) {
				Motes.Column c = top(terrain, cx, cz, d, at);
				if (c != null && c.ground() != Scan.Class.LAVA) {
					wall = c.groundTop() >= y;
					break;
				}
				at += 1.0;
			}
			walled += wall ? 1 : 0;
			// on a summit: well out, the land lies far below it
			Motes.Column c = top(terrain, cx, cz, d, r + 40.0);
			if (c != null) {
				known++;
				fallen += c.groundTop() <= y - 12 ? 1 : 0;
			}
		}
		if (walled >= 13 && known >= 8 && fallen * 4 >= known * 3) {
			return new Crater(new double[] {cx, y + 0.9, cz}, (float) (2.0 * r));
		}
		return null;
	}

	private static Motes.Column top(Motes.Terrain terrain, double cx, double cz, double[] d, double at) {
		return terrain.column((int) Math.floor(cx + d[0] * at), (int) Math.floor(cz + d[1] * at));
	}

	/**
	 * Whether a crater a volcano's sense tells of ({@code at}: its middle, on its lava's surface; {@code radius} blocks)
	 * really holds lava in the land as loaded: a few dozen of its columns looked at, a lava top at or a few blocks under
	 * the lava's level in any of them is lava (true); none, with most of them loaded, is an empty crater (false); too
	 * few loaded yet, not known (null: wait, rather than smoke over a crater not seen).
	 */
	public static Boolean lavaIn(Motes.Terrain terrain, double[] at, float radius) {
		int level = (int) Math.floor(at[1]);
		double r = Math.clamp(radius, 1.0f, 40.0f);
		int looked = 0, loaded = 0;
		// (a spiral of points over the crater: its middle out to its rim, evenly)
		for (int k = 0; k < 48; k++) {
			double d = r * Math.sqrt(k + 0.5) / Math.sqrt(48.0);
			double a = k * 2.399_963;
			int x = (int) Math.floor(at[0] + Math.cos(a) * d), z = (int) Math.floor(at[2] + Math.sin(a) * d);
			looked++;
			Motes.Column c = terrain.column(x, z);
			if (c == null) {
				continue;
			}
			loaded++;
			if (c.ground() == Scan.Class.LAVA && c.groundTop() >= level - 4 && c.groundTop() <= level + 1) {
				return true;
			}
		}
		return loaded * 4 >= looked * 3 ? Boolean.FALSE : null;
	}
}
