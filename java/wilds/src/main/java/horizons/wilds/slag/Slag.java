package horizons.wilds.slag;

import horizons.wilds.scan.Scan;
import java.util.ArrayDeque;
import java.util.Arrays;
import java.util.function.IntPredicate;
import java.util.function.IntUnaryOperator;

/**
 * Slag: the lava in the overworld's deep copper caves (Ranges' {@code ranges:copper_caves}) drawn as molten metal
 * (slag.fsh): a dark crust drifting slowly along its channel, bright seams glowing between the plates, the air over it
 * shimmering. James (1.0): "lava (slag metal) streams ... Use the same shader tech for the water on the lava". Like the
 * water's look, a pass over the game's own picture (no shaders needed), from a map of the slag round the player: which
 * columns hold it, its surface, the way it runs and how far in from its banks. Only that lava: the overworld's lava
 * anywhere else, and the Nether's, are left exactly as the game draws them (nothing in this map, nothing drawn).
 *
 * <p>Ports Horizon Wilds {@code mod/api/src/slag.rs} with the 1.0.1 fix held on {@code claude/wilds-rc3} (commit
 * dddb89b, "slag never drew"): a stream is slag in the copper-caves biome <em>or</em> with aged waxed copper near it.
 */
public final class Slag {
	private Slag() {
	}

	/** The map's side, blocks, round the player. */
	public static final int SIDE = 64;
	/** How far up and down from the head the slag is looked for, blocks. */
	static final int ABOVE = 10;
	static final int BELOW = 28;
	/** A column without slag. */
	public static final float NONE = -1.0e4f;
	/** The four sides of a column. */
	private static final int[][] SIDES = {{1, 0}, {-1, 0}, {0, 1}, {0, -1}};

	/** A slag stream's rim, by the block's id path ({@code smooth_basalt}): Ranges' caves.md 11. */
	public static boolean rimBlock(String path) {
		return path.equals("smooth_basalt") || path.equals("blackstone");
	}

	/**
	 * Aged waxed copper (exposed, weathered, oxidized: a copper cave's machine, bulb, grate), by the block's id path.
	 */
	public static boolean agedCopperBlock(String path) {
		return path.startsWith("waxed_") && path.contains("copper")
				&& (path.contains("exposed") || path.contains("weathered") || path.contains("oxidized"));
	}

	/**
	 * How near aged waxed copper must be to a stream's rim or fissure, outside a copper-caves biome: blocks across (x,
	 * z) and up or down.
	 */
	static final int[] COPPER_NEAR = {12, 8};
	/** The biome whose lava is slag. */
	public static final String BIOME = "ranges:copper_caves";

	/** What the slag sounds like from a place: how much (0 to 1) and the way to it (x, z; a unit vector or none). */
	public record Heard(float amount, float[] way) {
	}

	/**
	 * The slag round the player: {@code SIDE} x {@code SIDE} columns from {@code origin} (x, z), each
	 * {@code [surface, way x, way z, heat]} (four floats a column in {@link #cells}, row by row in z): the surface's
	 * height (y, {@code NONE} for none), the way the crust drifts (a unit vector, along the channel and down it), and
	 * how far in from the banks (1 in the middle of a channel three or more wide, less at its edge).
	 */
	public static final class SlagMap {
		public final int[] origin;
		public final float[] cells;
		/** How many columns hold slag. */
		public int count;
		/** The middle of the slag (x, y, z): for its sound. */
		public float[] middle = new float[3];

		private SlagMap(int[] origin) {
			this.origin = origin.clone();
			this.cells = new float[SIDE * SIDE * 4];
		}

		public static SlagMap empty(int[] origin) {
			SlagMap m = new SlagMap(origin);
			for (int c = 0; c < SIDE * SIDE; c++) {
				m.cells[c * 4] = NONE;
			}
			return m;
		}

		/** The column at (x, z), if it is in the map (a copy of its four floats), else null. */
		public float[] at(int x, int z) {
			int i = x - origin[0], j = z - origin[1];
			if (i < 0 || i >= SIDE || j < 0 || j >= SIDE) {
				return null;
			}
			int k = (j * SIDE + i) * 4;
			return Arrays.copyOfRange(cells, k, k + 4);
		}

		/** Sets the column at (x, z) of the map (for tests and fixtures). */
		public void set(int x, int z, float[] cell) {
			int k = ((z - origin[1]) * SIDE + (x - origin[0])) * 4;
			System.arraycopy(cell, 0, cells, k, 4);
		}

		/** The corner for a map round {@code centre} (x, z). */
		public static int[] originFor(int[] centre) {
			return new int[]{centre[0] - SIDE / 2, centre[1] - SIDE / 2};
		}

		/**
		 * The slag round {@code centre} (the head, a block) in {@code world}: lava ({@code classes}) with no lava over
		 * it, in a column whose block there is in a slag biome ({@code slagBiome}, by the world's biome id), its height
		 * by how full it is ({@code amount}: a block state's lava, 8 a source, 1 to 7 running, as the game fills it:
		 * its top that many ninths up). Only Ranges' slag streams (caves.md 11): lava banked by their rim ({@code rim}:
		 * smooth basalt, blackstone) beside it, or with the stream's head (the magma fissure in the floor) beside it,
		 * and the lava joined to either (a pool's middle, a stretch banked by tuff where the rim fell away); the crust
		 * drifting away from the head toward the pool.
		 *
		 * <p>The stream's place: its biome a copper cave's ({@code slagBiome}), or else aged waxed copper
		 * ({@code agedCopper}: the copper caves' machines, bulbs, grates) within {@code COPPER_NEAR} of its rim or
		 * fissure. James's RC3 world keeps no Ranges cave biome in its chunks (the slag at go.cmd rc3-slag is
		 * {@code minecraft:plains} there), so the blocks have to say it: in that world every one of its 91 streams has
		 * aged copper within 9.4 blocks, and of the 12 other lava bodies touching basalt, blackstone or magma (a surface
		 * lava pool by magma, deep lava lakes) 10 have none anywhere near.
		 *
		 * <p>{@code classes} is read masked ({@code & 0xFF}), a state past its end SOLID; {@code slagBiome} is never
		 * asked of {@link Scan.World#NO_BIOME} (Rust's {@code None}).
		 */
		public static SlagMap build(Scan.World world, byte[] classes, IntUnaryOperator amount, IntPredicate rim,
				IntPredicate agedCopper, IntPredicate slagBiome, int[] centre) {
			int[] origin = originFor(new int[]{centre[0], centre[2]});
			SlagMap map = empty(origin);
			int n2 = SIDE * SIDE;
			float[] level = new float[n2];
			Arrays.fill(level, NONE);
			// (each slag column's: banked by a rim beside it; a stream's head, the fissure beside it)
			boolean[] banked = new boolean[n2];
			boolean[] head = new boolean[n2];
			// (and in a copper cave: by its biome, or by the aged copper near it)
			boolean[] copper = new boolean[n2];
			for (int j = 0; j < SIDE; j++) {
				for (int i = 0; i < SIDE; i++) {
					int x = origin[0] + i, z = origin[1] + j;
					int top = Math.min(centre[1] + ABOVE, world.top(x, z));
					int y = top;
					boolean aboveLava = false;
					while (y > centre[1] - BELOW) {
						int id = world.block(x, y, z);
						boolean lava = Scan.classOf(classes, id) == Scan.Class.LAVA;
						if (lava && !aboveLava) {
							// the top of this lava: slag if it is a stream's in a copper cave (below)
							int c = j * SIDE + i;
							float full = Math.clamp(amount.applyAsInt(id), 1, 8);
							level[c] = (float) y + full / 9.0f;
							for (int[] s : SIDES) {
								int beside = world.block(x + s[0], y, z + s[1]);
								banked[c] |= rim.test(beside);
								head[c] |= Scan.classOf(classes, beside) == Scan.Class.MAGMA;
							}
							if (banked[c] || head[c]) {
								int biome = world.biome(x, y, z);
								copper[c] = biome != Scan.World.NO_BIOME && slagBiome.test(biome)
										|| copperNear(world, agedCopper, x, y, z);
							}
							break;
						}
						aboveLava = lava;
						y -= 1;
					}
				}
			}
			// only the streams: the banked lava and the lava at a fissure, and the lava joined to them (across, a step
			// up or down at most)
			boolean[] kept = new boolean[n2];
			ArrayDeque<Integer> queue = new ArrayDeque<>();
			for (int c = 0; c < n2; c++) {
				if ((banked[c] || head[c]) && copper[c] && level[c] > NONE) {
					queue.add(c);
					kept[c] = true;
				}
			}
			while (!queue.isEmpty()) {
				int c = queue.poll();
				for (int n : joined(c, level)) {
					if (n >= 0 && !kept[n]) {
						kept[n] = true;
						queue.add(n);
					}
				}
			}
			for (int c = 0; c < n2; c++) {
				if (!kept[c]) {
					level[c] = NONE;
				}
			}
			// (how far along its stream from the head, columns: the crust drifts away from it)
			final int far = Integer.MAX_VALUE;
			int[] along = new int[n2];
			Arrays.fill(along, far);
			for (int c = 0; c < n2; c++) {
				if (head[c] && copper[c] && level[c] > NONE) {
					queue.add(c);
					along[c] = 0;
				}
			}
			while (!queue.isEmpty()) {
				int c = queue.poll();
				for (int n : joined(c, level)) {
					if (n >= 0 && along[n] == far) {
						along[n] = along[c] + 1;
						queue.add(n);
					}
				}
			}
			double[] sum = new double[3];
			int count = 0;
			for (int j = 0; j < SIDE; j++) {
				for (int i = 0; i < SIDE; i++) {
					float here = slag(level, i, j);
					if (here <= NONE) {
						continue;
					}
					// the channel's way: the long axis of the slag round it (its spread's main axis), down its slope
					float xx = 0.0f, xz = 0.0f, zz = 0.0f;
					float gx = 0.0f, gz = 0.0f;
					float hx = 0.0f, hz = 0.0f;
					int fromHead = along[j * SIDE + i];
					int near = 0;
					for (int dj = -3; dj <= 3; dj++) {
						for (int di = -3; di <= 3; di++) {
							float there = slag(level, i + di, j + dj);
							if (there <= NONE) {
								continue;
							}
							float fx = di, fz = dj;
							xx += fx * fx;
							xz += fx * fz;
							zz += fz * fz;
							gx += fx * (there - here);
							gz += fz * (there - here);
							int farAlong = along[(j + dj) * SIDE + (i + di)];
							if (fromHead != far && farAlong != far) {
								float d = (float) farAlong - (float) fromHead;
								hx += fx * d;
								hz += fz * d;
							}
							if (Math.abs(di) <= 1 && Math.abs(dj) <= 1) {
								near += 1;
							}
						}
					}
					// (the main axis of [[xx, xz], [xz, zz]])
					float angle = 0.5f * (float) Math.atan2(2.0f * xz, xx - zz);
					float wx = (float) Math.cos(angle), wz = (float) Math.sin(angle);
					// (away from the stream's head; or down the slope where it has one; else one way for every channel,
					// so its crust drifts all one way)
					float onward = wx * hx + wz * hz;
					float slope = wx * gx + wz * gz;
					boolean back;
					if (Math.abs(onward) > 0.05f) {
						back = onward < 0.0f;
					} else {
						back = slope > 0.05f || Math.abs(slope) <= 0.05f && wx * 1.0f + wz * 0.37f < 0.0f;
					}
					if (back) {
						wx = -wx;
						wz = -wz;
					}
					float heat = Math.clamp((near - 3.0f) / 6.0f, 0.0f, 1.0f);
					int k = (j * SIDE + i) * 4;
					map.cells[k] = here;
					map.cells[k + 1] = wx;
					map.cells[k + 2] = wz;
					map.cells[k + 3] = heat;
					map.count += 1;
					sum[0] += (double) (origin[0] + i) + 0.5;
					sum[1] += here;
					sum[2] += (double) (origin[1] + j) + 0.5;
					count += 1;
				}
			}
			if (count > 0) {
				map.middle = new float[]{(float) (sum[0] / count), (float) (sum[1] / count), (float) (sum[2] / count)};
			}
			return map;
		}

		/** Aged waxed copper within {@code COPPER_NEAR} of (x, y, z) (slag.rs's {@code copper_near}). */
		private static boolean copperNear(Scan.World world, IntPredicate agedCopper, int x, int y, int z) {
			for (int dy = -COPPER_NEAR[1]; dy <= COPPER_NEAR[1]; dy++) {
				for (int dz = -COPPER_NEAR[0]; dz <= COPPER_NEAR[0]; dz++) {
					for (int dx = -COPPER_NEAR[0]; dx <= COPPER_NEAR[0]; dx++) {
						if (agedCopper.test(world.block(x + dx, y + dy, z + dz))) {
							return true;
						}
					}
				}
			}
			return false;
		}

		/** The columns beside {@code c} holding lava a step up or down at most (-1 where none). */
		private static int[] joined(int c, float[] level) {
			int i = c % SIDE, j = c / SIDE;
			int[] out = {-1, -1, -1, -1};
			for (int s = 0; s < 4; s++) {
				int ni = i + SIDES[s][0], nj = j + SIDES[s][1];
				if (ni < 0 || ni >= SIDE || nj < 0 || nj >= SIDE) {
					continue;
				}
				int n = nj * SIDE + ni;
				if (level[n] > NONE && Math.abs(level[n] - level[c]) <= 1.0f) {
					out[s] = n;
				}
			}
			return out;
		}

		/** The slag's level at column (i, j) of the map, or NONE. */
		private static float slag(float[] level, int i, int j) {
			if (i < 0 || i >= SIDE || j < 0 || j >= SIDE) {
				return NONE;
			}
			return level[j * SIDE + i];
		}

		/**
		 * The slag heard from {@code eye}: how much (0 to 1, a channel at hand about 1) and the way to it (x, z, a unit
		 * vector or none).
		 */
		public Heard heard(double[] eye) {
			float amount = 0.0f;
			float[] toward = new float[2];
			for (int j = 0; j < SIDE; j++) {
				for (int i = 0; i < SIDE; i++) {
					float c0 = cells[(j * SIDE + i) * 4];
					if (c0 <= NONE) {
						continue;
					}
					float fx = (float) ((double) (origin[0] + i) + 0.5 - eye[0]);
					float fy = (float) ((double) c0 - eye[1]);
					float fz = (float) ((double) (origin[1] + j) + 0.5 - eye[2]);
					float d = (float) Math.sqrt(fx * fx + fy * fy + fz * fz);
					float r = d / 6.0f;
					float heard = 1.0f / (1.0f + r * r);
					amount += heard;
					float flat = Math.max((float) Math.sqrt(fx * fx + fz * fz), 1e-3f);
					toward[0] += fx / flat * heard;
					toward[1] += fz / flat * heard;
				}
			}
			float pull = (float) Math.sqrt(toward[0] * toward[0] + toward[1] * toward[1]);
			float[] way = pull > 1e-3f
					? new float[]{toward[0] / Math.max(amount, pull), toward[1] / Math.max(amount, pull)}
					: new float[]{0.0f, 0.0f};
			// (a channel three wide running past at hand is some fifteen columns heard nearly in full)
			return new Heard(Math.min(amount / 12.0f, 1.0f), way);
		}
	}
}
