package horizons.wilds.beach;

import horizons.wilds.env.Env;
import horizons.wilds.env.Habitat.Ground;
import horizons.wilds.motes.Motes;
import horizons.wilds.motes.Motes.Terrain;
import horizons.wilds.scan.Scan.Class;
import horizons.wilds.water.Water;
import horizons.wilds.water.Water.Kind;
import horizons.wilds.water.Water.WaterMap;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * What the sea leaves on a beach (beach.rs): shells, starfish, pebbles, bits of driftwood and kelp wrack, lying on the
 * sand and the gravel of a sea beach. Nothing in the world: each find is a small flat picture from the motes' sheet
 * ({@link horizons.wilds.motes.Sprites}), drawn by the motes' pass where the land is, lit by the ground it lies on, so
 * it is dark at night.
 *
 * <p>Where they lie is the world's, not the player's: each column of beach is asked the same questions wherever the
 * player stands (a hash of its place), so nothing moves or is dealt again as you walk. Sparse, about one find in
 * twenty, most along the high-tide line a block or three back from the water and thinning inland; a few starfish at
 * the water's very edge and on the rock round a rock pool. A warm sea's beaches (its water's tint, the biome's: warm
 * and lukewarm oceans) have more shells and more colour; a cold one's mostly pebbles, mussels and wrack; gravel mostly
 * pebbles and cockles. None on grass, none by a river or a lake: only by the sea (the water map's open still water at
 * its commonest level, the sea's), within a few blocks of it.
 *
 * <p>beach.rs's {@code draw} (the finds as {@code motes::Drawn}, faded in from {@link #SHOWN} to {@link #FADE_FROM})
 * belongs with the motes' pass and is ported with it, once {@code Motes.Drawn} is.
 */
public final class Beach {
	private Beach() {
	}

	/** The sheet's cells for the finds (sprites.rs). */
	public static final class Cell {
		public static final float SCALLOP = 20.0f;
		public static final float CONCH = 21.0f;
		public static final float COCKLE = 22.0f;
		public static final float STARFISH = 23.0f;
		public static final float PEBBLE = 24.0f;
		public static final float MUSSEL = 25.0f;
		public static final float DRIFTWOOD = 26.0f;
		public static final float KELP = 27.0f;

		private Cell() {
		}
	}

	/**
	 * A find on the beach: where it lies (the middle of it, on its block's top), its cell, its colour, its width in
	 * blocks, the way it points, and how many times longer than wide it lies (1 for most; driftwood long: Rust's
	 * {@code long}, a word Java keeps for itself).
	 */
	public record Find(double[] pos, float sprite, float[] color, float size, float spin, float longness)
			implements horizons.wilds.motes.BeachFinds.Find {
		/** How many times longer than wide it lies (beach.rs {@code long}), as the motes' pass reads it. */
		@Override
		public float lying() {
			return longness;
		}

		@Override
		public boolean equals(Object o) {
			return o instanceof Find f && Arrays.equals(pos, f.pos) && sprite == f.sprite && Arrays.equals(color, f.color) && size == f.size
					&& spin == f.spin && longness == f.longness;
		}

		@Override
		public int hashCode() {
			return Arrays.hashCode(pos) * 31 + Float.hashCode(sprite);
		}

		@Override
		public String toString() {
			return "Find" + Arrays.toString(pos) + " cell " + sprite + " size " + size;
		}
	}

	/**
	 * The sea's surface: the game's sea level, its water's top 8/9 up the block under it. A lake or a river's water at
	 * any other level has no finds by it, however wide.
	 */
	private static final float SEA_SURFACE = 62.0f + Water.SURFACE;

	/** How far off finds are drawn, and from how far they start to fade in. */
	public static final double SHOWN = 44.0;
	public static final double FADE_FROM = 32.0;

	/** A number 0 to 1 from a column and a salt, the same wherever the player stands (u32 wrapping, as the Rust). */
	static float hash(int x, int z, int salt) {
		int h = x * 0x9E37_79B1 ^ z * 0x85EB_CA77 ^ salt * 0xC2B2_AE3D;
		h ^= h >>> 15;
		h *= 0x2C1B_3C6D;
		h ^= h >>> 12;
		h *= 0x297A_2D39;
		h ^= h >>> 15;
		return (float) (h >>> 8) / 16_777_216.0f;
	}

	/** One of {@code choices} by weight ({@code weights}), {@code r} 0 to 1. */
	static float pick(float[] choices, float[] weights, float r) {
		float total = 0.0f;
		for (float w : weights) {
			total += w;
		}
		float at = r * total;
		for (int i = 0; i < choices.length; i++) {
			if (at < weights[i]) {
				return choices[i];
			}
			at -= weights[i];
		}
		return choices[choices.length - 1];
	}

	/**
	 * Where the sea is near: for each column of the map, how many columns (four ways round) it is from the sea's water
	 * (open still water, reaching 32 blocks or more, at the sea's level), up to {@code most}; past that,
	 * {@code most + 1}.
	 */
	static int[] fromSea(WaterMap map, float sea, int most) {
		int side = Water.SIDE;
		int n = side * side;
		int[] d = new int[n];
		Arrays.fill(d, most + 1);
		ArrayDeque<Integer> queue = new ArrayDeque<>();
		for (int k = 0; k < n; k++) {
			if (map.b[k * 4 + 3] == Kind.STILL && map.b[k * 4] >= 32.0f && Math.abs(map.a[k * 4] - sea) < 0.2f) {
				d[k] = 0;
				queue.add(k);
			}
		}
		int[][] four = {{1, 0}, {-1, 0}, {0, 1}, {0, -1}};
		while (!queue.isEmpty()) {
			int k = queue.poll();
			if (d[k] >= most) {
				continue;
			}
			int i = k % side, j = k / side;
			for (int[] dd : four) {
				int ni = i + dd[0], nj = j + dd[1];
				if (ni >= 0 && ni < side && nj >= 0 && nj < side) {
					int k2 = nj * side + ni;
					if (d[k2] > d[k] + 1) {
						d[k2] = d[k] + 1;
						queue.add(k2);
					}
				}
			}
		}
		return d;
	}

	/** The finds on the map's beaches ({@code land} for what each column's ground is). */
	public static List<Find> finds(WaterMap map, Terrain land) {
		List<Find> out = new ArrayList<>();
		if (map.sea == null || !(Math.abs(map.sea - SEA_SURFACE) < 0.3f)) {
			return out;
		}
		float sea = map.sea;
		int side = Water.SIDE;
		int[] nearSea = fromSea(map, sea, 8);
		for (int j = 0; j < side; j++) {
			for (int i = 0; i < side; i++) {
				int k = j * side + i;
				if (nearSea[k] > 8) {
					continue;
				}
				float a0 = map.a[k * 4], s = map.a[k * 4 + 1];
				float b0 = map.b[k * 4], kind = map.b[k * 4 + 3];
				int x = map.origin[0] + i, z = map.origin[1] + j;
				// a beach: soft shore (sand or gravel, not much over the water) by water at the sea's level; or the rock
				// round a rock pool (small still water near the sea, at about its level)
				boolean beach = kind == Kind.SOFT && s < -0.3f && s > -7.0f && Math.abs(a0 - sea) < 0.25f;
				boolean rockPool = kind == Kind.HARD && s < -0.3f && s > -1.6f && Math.abs(a0 - sea) < 2.5f && b0 < 16.0f && nearSea[k] >= 2;
				if (!beach && !rockPool) {
					continue;
				}
				Motes.Column col = land.column(x, z);
				if (col == null) {
					continue;
				}
				if (col.water() || col.ground() < Class.GROUND) {
					continue;
				}
				Ground ground = Ground.fromIndex(col.ground() - Class.GROUND);
				boolean gravel = ground == Ground.GRAVEL;
				if (beach && !(ground == Ground.SAND || ground == Ground.RED_SAND || ground == Ground.GRAVEL)) {
					continue;
				}
				if (rockPool && ground != Ground.STONE) {
					continue;
				}
				// (the sea's warmth by its water's tint, the biome's: a warm ocean's turquoise, a cold one's deep blue)
				float g = map.c[k * 4 + 1];
				float warm = Env.smoothstep(0.5f, 0.78f, g);
				float cold = 1.0f - Env.smoothstep(0.3f, 0.42f, g);
				// how many lie here: most along the high-tide line, a block or three back, thinning inland
				float back = -s;
				float band = back < 1.0f ? 0.55f : back < 3.5f ? 1.0f : Math.max(1.0f - (back - 3.5f) / 3.5f, 0.0f);
				float chance = rockPool ? 0.07f : 0.075f * band * (1.0f + 0.4f * warm);
				if (hash(x, z, 1) >= chance) {
					continue;
				}
				float r = hash(x, z, 2);
				boolean byWater = back < 1.4f;
				float what;
				if (rockPool) {
					what = Cell.STARFISH;
				} else if (gravel) {
					what = pick(new float[] {Cell.PEBBLE, Cell.COCKLE, Cell.MUSSEL}, new float[] {0.5f, 0.3f, 0.2f}, r);
				} else if (cold > 0.5f) {
					what = pick(new float[] {Cell.PEBBLE, Cell.MUSSEL, Cell.KELP, Cell.DRIFTWOOD, Cell.COCKLE},
							new float[] {0.4f, 0.25f, 0.2f, 0.1f, 0.05f}, r);
				} else {
					float star = (byWater ? 0.3f : 0.04f) * (0.5f + warm);
					what = pick(new float[] {Cell.SCALLOP, Cell.CONCH, Cell.COCKLE, Cell.STARFISH, Cell.DRIFTWOOD, Cell.PEBBLE, Cell.KELP},
							new float[] {0.35f, 0.12f + 0.1f * warm, 0.15f, star, 0.1f, 0.1f * (1.0f - warm), 0.06f * (1.0f - warm)}, r);
				}
				float hue = hash(x, z, 3);
				float[] color = colour(what, hue, warm);
				float size, longness;
				if (what == Cell.STARFISH) {
					size = 0.3f + 0.12f * hash(x, z, 4);
					longness = 1.0f;
				} else if (what == Cell.PEBBLE) {
					size = 0.17f + 0.08f * hash(x, z, 4);
					longness = 1.0f;
				} else if (what == Cell.DRIFTWOOD) {
					size = 0.22f + 0.08f * hash(x, z, 4);
					longness = 2.6f + 1.2f * hash(x, z, 5);
				} else if (what == Cell.KELP) {
					size = 0.35f + 0.15f * hash(x, z, 4);
					longness = 1.6f;
				} else if (what == Cell.CONCH) {
					size = 0.24f + 0.08f * hash(x, z, 4);
					longness = 1.0f;
				} else {
					size = 0.24f + 0.1f * hash(x, z, 4);
					longness = 1.0f;
				}
				float fx = 0.2f + 0.6f * hash(x, z, 6), fz = 0.2f + 0.6f * hash(x, z, 7);
				out.add(new Find(new double[] {x + (double) fx, col.groundTop() + 1.0 + 0.004, z + (double) fz}, what, color, size,
						hash(x, z, 8) * (float) (2.0 * Math.PI), longness));
			}
		}
		return out;
	}

	/**
	 * A find's colour: shells cream, pink or white (a warm sea's pinker and brighter), a starfish orange, red or purple,
	 * pebbles grey to fawn, a mussel blue-black, driftwood bleached grey-brown, wrack dark olive.
	 */
	static float[] colour(float what, float hue, float warm) {
		float[][] shells = {{0.96f, 0.9f, 0.78f}, {0.98f, 0.8f, 0.78f}, {0.97f, 0.96f, 0.93f}, {0.93f, 0.78f, 0.62f}};
		float[][] stars = {{0.95f, 0.5f, 0.18f}, {0.82f, 0.22f, 0.18f}, {0.55f, 0.25f, 0.6f}};
		if (what == Cell.STARFISH) {
			return stars[Math.min((int) (hue * 3.0f), 2)].clone();
		} else if (what == Cell.PEBBLE) {
			float t = hue;
			return new float[] {0.55f + 0.2f * t, 0.53f + 0.15f * t, 0.5f + 0.08f * t};
		} else if (what == Cell.MUSSEL) {
			return new float[] {0.2f, 0.22f, 0.32f};
		} else if (what == Cell.DRIFTWOOD) {
			return new float[] {0.72f, 0.66f, 0.58f};
		} else if (what == Cell.KELP) {
			return new float[] {0.3f, 0.32f, 0.16f};
		}
		// (a warm sea's shells: the pink and the white more often)
		int i = warm > 0.5f && hue < 0.5f ? 1 + (int) (hue * 4.0f) % 2 : Math.min((int) (hue * 4.0f), 3);
		return shells[i].clone();
	}
}
