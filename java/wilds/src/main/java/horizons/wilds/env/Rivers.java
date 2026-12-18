package horizons.wilds.env;

import static horizons.wilds.env.Env.smoothstep;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * Running water heard by its size (James, 2026-12-05: every river sounded like "water from a fountain flowing into a
 * pond"; rivers wider than a few blocks should roar). Ports Horizon Wilds {@code mod/api/src/rivers.rs}.
 *
 * <p>Each stream plays in three recorded beds by its width, crossfaded at equal power so a blend never dips: a small
 * stream babbles, a river rushes, a big river roars, with the rush kept under the roar 6 dB down so a big river has
 * its body ({@link #tiers}). The widths are Ranges' (senses.rs, by the area a channel drains), and the crossings follow
 * what its rivers are (James's seed 20261112, by length along the network: half under 3.8 wide, a quarter over 5.1, a
 * tenth over 6.6, none over 11.3; heard by their currents, 3.75, 5.3, 6.8 and 13.2; {@link #RUSH}, {@link #ROAR}). A
 * fast river is heard as a wider one ({@link #gorge}: Ranges' current is its slope as much as its size), so a steep
 * one in a gorge roars where a lowland one of its width rushes; and the faster the louder. A stream is heard from its
 * bank ({@link #streamVoices}); the slower the duller ({@link Voices#flow}, the synth's low-pass) and the further the
 * duller ({@link Voice#near}, the air). How much of the water near is wider than a brook ({@link Voices#wide}) mutes
 * the block scan's brook and keeps the shore's lapping off a river.
 *
 * <p>The streams come from Ranges' map in the pack (its widths and currents), else from the blocks round the listener
 * ({@link #blockStreams}: a vanilla world, or Ranges' map not read yet): water long and narrow is a river, heard by how
 * wide it is across ({@link #vanillaHeard}: a vanilla river is 6 to 12 blocks, and rushes, the roar coming in), running
 * water that isn't is a trickle, and standing water that isn't (a pond, a lake, the sea) is no river at all. A fall is
 * heard by its drop and width, loud within 30 blocks for the seed's tallest, a splash up close for a cascade; a big one
 * (from 9 blocks, or wide) in the big waterfall's bed ({@link #fallHeard}, {@link #BIG_FALL}). The map tells its falls
 * of 10 blocks or more; the game's own falling water, every fall of 3 or more close by ({@link #blockFall}).
 *
 * <p>Nothing here touches the game.
 */
public final class Rivers {
	private Rivers() {
	}

	/**
	 * A stream heard from where the listener stands: its width (blocks), its current (blocks a second), the way to it
	 * (a unit vector x z), how far its water is (blocks: the nearest point of it read) and how far apart the points it
	 * was read at are (blocks: the bank may be up to half that nearer).
	 */
	public record Water(float width, float speed, float[] dir, float distance, float spacing) {
	}

	/** {@link #runningHeard}'s answer: the blocks of running water heard, and the way to it (summed, not a unit). */
	public record Running(float blocks, float[] toward) {
	}

	/**
	 * Running water heard, in blocks of its surface (each point {@code width} across and {@code spacing} along) by how
	 * far off ({@link Env#heard}), the quicker the more (a still-looking channel drawn running half as much as a quick
	 * one), and the way to it (summed, not a unit). For a river under the rock (Ranges' deep river, its points from the
	 * caves' senses): it joins the running water the blocks show (lib.rs {@code sense}, {@code Env::running}).
	 */
	public static Running runningHeard(Iterable<Water> waters) {
		float blocks = 0.0f;
		float[] toward = new float[2];
		for (Water w : waters) {
			float quick = 0.5f + 0.5f * smoothstep(0.2f, 1.5f, w.speed());
			float heard = Math.max(w.width(), 0.0f) * w.spacing() * Env.heard(w.distance()) * quick;
			blocks += heard;
			toward[0] += w.dir()[0] * heard;
			toward[1] += w.dir()[1] * heard;
		}
		return new Running(blocks, toward);
	}

	/** How loud the rush stays under a big river's roar: -6 dB. */
	public static final float BODY = 0.5f;

	/**
	 * Where the babble gives way to the rush (blocks wide, as Ranges reports them): a stream under 3.4 babbles, all of
	 * the network's wider half rushes or roars (its median is 3.8: the brooks of the hills against the rivers).
	 */
	public static final float[] RUSH = {3.4f, 4.6f};
	/**
	 * Where the rush gives way to the roar: in full from 6.15, the widest sixth of the network's length as heard (by
	 * {@link #gorge}: its 85th percentile 6.16, its 90th 6.8; 15% roars in full, 15% between); a river at its 75th
	 * (5.3) rushes with the roar coming in.
	 */
	public static final float[] ROAR = {4.7f, 6.15f};

	/**
	 * Each bed's share of a stream heard {@code width} blocks wide, as gains {babble, rush, roar}: the babble giving way
	 * to the rush across {@link #RUSH} and the rush to the roar across {@link #ROAR}, each crossing at equal power (the
	 * shares' squares sum to 1), and the rush kept under the roar at {@link #BODY}.
	 */
	public static float[] tiers(float width) {
		float w = Math.max(width, 1.0f);
		float up = smoothstep(RUSH[0], RUSH[1], w);
		float roar = smoothstep(ROAR[0], ROAR[1], w);
		float babble = 1.0f - up, rush = up * (1.0f - roar);
		return new float[] {(float) Math.sqrt(babble), Math.max((float) Math.sqrt(rush), BODY * (float) Math.sqrt(roar)), (float) Math.sqrt(roar)};
	}

	/**
	 * How much wider than it is a stream {@code width} wide running {@code speed} blocks a second sounds: a river (from
	 * 4 wide to 6) a third again when fast (from 0.8 a second to 2), any stream a tenth less when it barely moves (under
	 * 0.3 to 0.8). Ranges' current is a channel's slope as much as its size (senses.rs: 3 times the root of drop over
	 * run), so a steep river in a gorge, 6 to 8 wide at 2 a second, roars like the widest where a lowland one of its
	 * width at 0.6 rushes more; a brook, steep or not, babbles (Ranges' brooks are its fastest water: half over 1.3 a
	 * second).
	 */
	public static float gorge(float speed, float width) {
		return 1.0f + 0.35f * smoothstep(0.8f, 2.0f, speed) * smoothstep(4.0f, 6.0f, width) - 0.1f * (1.0f - smoothstep(0.3f, 0.8f, speed));
	}

	/**
	 * One bed's voice: how loud, the way to it (a unit vector x z) and how near (its distance's share of its loudness,
	 * 1 at the bank: the further, the duller).
	 */
	public static final class Voice {
		public float level;
		public float[] dir = new float[2];
		public float near;

		public Voice() {
		}

		public Voice(float level, float[] dir, float near) {
			this.level = level;
			this.dir = dir;
			this.near = near;
		}

		@Override
		public boolean equals(Object o) {
			return o instanceof Voice v && v.level == level && Arrays.equals(v.dir, dir) && v.near == near;
		}

		@Override
		public int hashCode() {
			return Float.hashCode(level);
		}

		@Override
		public String toString() {
			return "Voice[" + level + ", " + Arrays.toString(dir) + ", near " + near + "]";
		}
	}

	/**
	 * What the streams round the listener sound like: the loudest of each bed and where; how fast the water heard most
	 * runs (0 still to 1 fast: the slower the duller); and how much of the water near is wider than a brook (0 to 1).
	 */
	public static final class Voices {
		public Voice babble = new Voice();
		public Voice rush = new Voice();
		public Voice roar = new Voice();
		public float flow;
		public float wide;

		public float[] levels() {
			return new float[] {babble.level, rush.level, roar.level};
		}

		@Override
		public boolean equals(Object o) {
			return o instanceof Voices v && v.babble.equals(babble) && v.rush.equals(rush) && v.roar.equals(roar)
					&& v.flow == flow && v.wide == wide;
		}

		@Override
		public int hashCode() {
			return babble.hashCode() * 31 + Float.hashCode(flow);
		}

		@Override
		public String toString() {
			return "Voices[babble " + babble + ", rush " + rush + ", roar " + roar + ", flow " + flow + ", wide " + wide + "]";
		}
	}

	/**
	 * Every stream heard by its width and current ({@link #gorge}, {@link #tiers}) and its distance: the loudest of
	 * each bed and the way to it. A brook is a few blocks' sound, a big river is heard far off.
	 */
	public static Voices streamVoices(Iterable<Water> streams) {
		Voices out = new Voices();
		float loudest = 0.0f;
		for (Water s : streams) {
			float w = Math.max(s.width(), 1.0f) * gorge(s.speed(), s.width());
			float[] t = tiers(w);
			// (a fast stream louder than a slow one of its size: Ranges' run from 0.3 to 3 a second, half of them over
			// 1.2)
			float flow = 0.55f + 0.45f * smoothstep(0.3f, 2.2f, s.speed());
			float bank = Math.max(s.distance() - 0.5f * s.spacing(), 0.0f);
			// (the louder the wider within each bed, and the further each carries)
			float[][] beds = {
					{t[0] * (0.55f + 0.45f * smoothstep(2.6f, 3.6f, w)), 4.0f + 1.5f * w},
					{t[1] * (0.6f + 0.4f * smoothstep(4.0f, 6.0f, w)), 8.0f + 2.0f * w},
					{t[2] * (0.75f + 0.25f * smoothstep(6.0f, 9.5f, w)), 12.0f + 5.0f * w},
			};
			float total = 0.0f;
			for (int k = 0; k < 3; k++) {
				float size = beds[k][0], reach = beds[k][1];
				float r = bank / reach;
				float near = 1.0f / (1.0f + r * r);
				float heard = size * flow * near;
				total += heard * heard;
				Voice voice = k == 0 ? out.babble : k == 1 ? out.rush : out.roar;
				if (heard > voice.level) {
					Voice v = new Voice(heard, s.dir(), near);
					if (k == 0) {
						out.babble = v;
					} else if (k == 1) {
						out.rush = v;
					} else {
						out.roar = v;
					}
				}
			}
			if (total > loudest) {
				loudest = total;
				// (the slower the duller: still water dull, from 1.2 a second bright)
				out.flow = smoothstep(0.2f, 1.2f, s.speed());
			}
			float r = bank / (8.0f + 2.0f * w);
			float near = 1.0f / (1.0f + r * r);
			out.wide = Math.max(out.wide, smoothstep(RUSH[0], RUSH[1], w) * near);
		}
		return out;
	}

	/**
	 * Where a fall plays the big waterfall's bed by its drop (blocks): coming in from 5.5, in full from 9. The seed's
	 * falls (James's 20261112, {@code ranges-preview river-sound}: 2,760 of 4 blocks or more) are mostly steps: half 5
	 * or under, 17% 6 or more, under 1% 8 or more, 9 of 10 or more (the tallest 16). A 6-block step keeps the falls'
	 * own splash with a little of the big bed; every fall the senses tell (10 or more) is big in full.
	 */
	public static final float[] BIG_FALL = {5.5f, 9.0f};

	/**
	 * A fall heard: how loud (by its drop and width and how far), how big ({@link #fallSize}: 0 a cascade's splash, 1
	 * the big waterfall's bed), how close (0 to 1: its splash heard up close, the falls' near bed, by how far against its
	 * size) and the way to it (a unit vector x z).
	 */
	public record Fall(float level, float size, float close, float[] dir) {
		public static final Fall NONE = new Fall(0.0f, 0.0f, 0.0f, new float[2]);
	}

	/**
	 * A fall {@code drop} blocks high and {@code width} wide heard {@code distance} blocks off (from the middle of its
	 * plunge) the way {@code dir}: a 16-block fall loud and plain within 30 blocks (about 0.65 there) and heard to 60; a
	 * 5-block cascade a splash of its own close by (about 0.45 at 3 blocks), gone within 30. Nothing hides it: no line
	 * of sight is read.
	 */
	public static Fall fallHeard(float drop, float width, float distance, float[] dir) {
		float power = (0.5f + 0.5f * smoothstep(3.0f, 9.0f, drop)) * (0.7f + 0.3f * smoothstep(1.0f, 5.0f, width));
		float a = distance / (12.0f + 2.5f * drop);
		float level = power / (1.0f + a * a);
		float b = distance / (4.0f + 0.5f * drop);
		float close = 1.0f / (1.0f + b * b);
		return new Fall(level, fallSize(drop, width), close, dir);
	}

	/** How big a fall is, 0 to 1: by its drop ({@link #BIG_FALL}), or from 4 blocks wide to 10 where it drops 3 to 6 or more. */
	public static float fallSize(float drop, float width) {
		return Math.max(smoothstep(BIG_FALL[0], BIG_FALL[1], drop), smoothstep(4.0f, 10.0f, width) * smoothstep(3.0f, 6.0f, drop));
	}

	/**
	 * The least run of the game's running water falling under running water in one column that is a fall to the ear
	 * (2: a drop of 3 blocks; a step of a block or two is a river's riffle).
	 */
	public static final int BLOCK_FALL_LEAST = 2;

	/**
	 * The fall a chunk's blocks show ({@code ChunkInfo.dropCount}, {@code dropTallest}): as high as its tallest column
	 * of falling water and a block (the lip), as wide as its falling water over that, heard {@code distance} off (from
	 * the middle of the falling water) the way {@code dir}; null under {@link #BLOCK_FALL_LEAST}.
	 */
	public static Fall blockFall(int count, int tallest, float distance, float[] dir) {
		if (tallest < BLOCK_FALL_LEAST) {
			return null;
		}
		float width = Math.clamp((float) count / tallest, 1.0f, 16.0f);
		return fallHeard(tallest + 1.0f, width, distance, dir);
	}

	// ---- the water the blocks show ------------------------------------------------------------------------------

	/** A column's water on top, as the scan read it. */
	public static final byte DRY = 0;
	public static final byte STILL = 1;
	public static final byte RUNNING = 2;
	/** Not read yet (a chunk not scanned): water is taken to stop there. */
	public static final byte UNKNOWN = 3;

	/** A column's water paint, for {@link Columns#painted}. */
	@FunctionalInterface
	public interface Paint {
		byte at(int x, int z);
	}

	/**
	 * The columns round the listener: {@code side} by {@code side} from {@code origin} (x, z), each its water
	 * ({@link #DRY}, {@link #STILL}, {@link #RUNNING}, {@link #UNKNOWN}) and the top of it (y).
	 */
	public static final class Columns {
		public final int[] origin;
		public final int side;
		public final byte[] water;
		public final short[] top;

		public Columns(int[] origin, int side) {
			this.origin = origin;
			this.side = side;
			this.water = new byte[side * side];
			Arrays.fill(water, UNKNOWN);
			this.top = new short[side * side];
		}

		/** Made-up columns {@code side} across round x z 0 0, their water by {@code paint(x, z)}, its top at y 62 (the tests and the preview's places). */
		public static Columns painted(int side, Paint paint) {
			int half = side / 2;
			Columns c = new Columns(new int[] {-half, -half}, side);
			for (int j = 0; j < side; j++) {
				for (int i = 0; i < side; i++) {
					int k = j * side + i;
					c.water[k] = paint.at(i - half, j - half);
					c.top[k] = 62;
				}
			}
			return c;
		}

		static boolean wet(byte kind) {
			return kind == STILL || kind == RUNNING;
		}

		/**
		 * For every column, the water in a line through it along {@code d} (counted in columns, itself among them),
		 * and whether that line runs into columns not read (or off the edge): then it may go on further. Two passes
		 * along the lines, one each way.
		 */
		Runs runs(int[] d) {
			int side = this.side;
			int n = side * side;
			int[] count = new int[n];
			boolean[] open = new boolean[n];
			for (int sign : new int[] {1, -1}) {
				int dx = sign * d[0], dz = sign * d[1];
				// (each column after the one behind it along the line)
				int[] back = new int[n];
				boolean[] backOpen = new boolean[n];
				for (int jj = 0; jj < side; jj++) {
					int j = dz >= 0 ? jj : side - 1 - jj;
					for (int ii = 0; ii < side; ii++) {
						int i = dx >= 0 ? ii : side - 1 - ii;
						int k = j * side + i;
						if (!wet(water[k])) {
							continue;
						}
						int pi = i - dx, pj = j - dz;
						int before;
						boolean wasOpen;
						if (pi >= 0 && pi < side && pj >= 0 && pj < side) {
							int p = pj * side + pi;
							byte w = water[p];
							if (w == STILL || w == RUNNING) {
								before = back[p];
								wasOpen = backOpen[p];
							} else if (w == DRY) {
								before = 0;
								wasOpen = false;
							} else {
								before = 0;
								wasOpen = true;
							}
						} else {
							before = 0;
							wasOpen = true;
						}
						// (u16 in Rust: a line is never 65535 long here)
						back[k] = before + 1;
						backOpen[k] = wasOpen;
					}
				}
				for (int k = 0; k < n; k++) {
					count[k] += back[k];
					open[k] |= backOpen[k];
				}
			}
			// (the column itself was counted both ways)
			for (int k = 0; k < n; k++) {
				count[k] = Math.max(count[k] - 1, 0);
			}
			return new Runs(count, open);
		}
	}

	record Runs(int[] count, boolean[] open) {
	}

	/** How far round the listener the blocks are read for streams. */
	private static final float BLOCK_REACH = 32.0f;
	/** The widest water still taken for a river. */
	private static final float RIVER_MOST = 24.0f;
	private static final float[][] MAP = {{1.0f, 2.7f}, {2.0f, 3.0f}, {4.0f, 4.0f}, {6.0f, 4.95f}, {9.0f, 5.5f}, {12.0f, 6.3f}, {24.0f, 8.0f}};

	/**
	 * How wide a vanilla river {@code across} blocks sounds, on Ranges' scale ({@link #tiers}): a vanilla river is 6 to
	 * 12 wide and rushes at 6, the roar blending in to the full at 12; a 2-block stream babbles, 4 is half a rush.
	 * (Ranges' widths are a channel's for the area it drains, its water often wider: 13 blocks of water at a mouth it
	 * calls 6.)
	 */
	public static float vanillaHeard(float across) {
		float a = Math.clamp(across, MAP[0][0], MAP[MAP.length - 1][0]);
		int k = MAP.length - 2;
		for (int i = 0; i + 1 < MAP.length; i++) {
			if (a <= MAP[i + 1][0]) {
				k = i;
				break;
			}
		}
		float x0 = MAP[k][0], y0 = MAP[k][1], x1 = MAP[k + 1][0], y1 = MAP[k + 1][1];
		return y0 + (y1 - y0) * (a - x0) / (x1 - x0);
	}

	/** The current given a river whose water stands (a vanilla river's source blocks: it is a river all the same). */
	static final float STANDING_SPEED = 0.8f;
	/** ...and running water's. */
	static final float RUNNING_SPEED = 1.2f;

	/**
	 * The streams the blocks round {@code eye} show: at each column of water within reach, how wide it is across (the
	 * shortest of four lines through it, the diagonals counted at their length) and how long it runs (the longest).
	 * Water at least three times as long as it is wide (and 16 blocks) and at most {@link #RIVER_MOST} across is a river
	 * of that width (heard as {@link #vanillaHeard} says), running or standing; running water that isn't is a trickle (2
	 * blocks); standing water that isn't is a pond, a lake or the sea, and none of it a stream. In a river the next
	 * shortest line is at most about 1.4 times the shortest (a line square across it, and one at 45 degrees); a column
	 * by a lake's corner, short across the corner only, isn't one. Where the shortest line runs into columns not read
	 * the column says nothing (the sea at the edge of what's read is no river).
	 */
	public static List<Water> blockStreams(Columns cols, float[] eye) {
		float diagonal = (float) Math.sqrt(2.0);
		int[][] dirs = {{1, 0}, {0, 1}, {1, 1}, {1, -1}};
		float[] lens = {1.0f, 1.0f, diagonal, diagonal};
		Runs[] lines = new Runs[4];
		for (int l = 0; l < 4; l++) {
			lines[l] = cols.runs(dirs[l]);
		}
		int side = cols.side;
		List<Water> out = new ArrayList<>();
		float[] len = new float[4];
		boolean[] op = new boolean[4];
		Integer[] order = {0, 1, 2, 3};
		for (int j = 0; j < side; j++) {
			for (int i = 0; i < side; i++) {
				int k = j * side + i;
				byte kind = cols.water[k];
				if (!Columns.wet(kind)) {
					continue;
				}
				int x = cols.origin[0] + i, z = cols.origin[1] + j;
				float dx = x + 0.5f - eye[0], dz = z + 0.5f - eye[2];
				float flat = (float) Math.sqrt(dx * dx + dz * dz);
				if (flat > BLOCK_REACH) {
					continue;
				}
				for (int l = 0; l < 4; l++) {
					len[l] = lines[l].count()[k] * lens[l];
					op[l] = lines[l].open()[k];
				}
				// (sorted by length, stably as Rust's sort_by)
				order[0] = 0;
				order[1] = 1;
				order[2] = 2;
				order[3] = 3;
				Arrays.sort(order, (a, b) -> Float.compare(len[a], len[b]));
				float across = len[order[0]];
				boolean open = op[order[0]];
				float along = len[order[3]];
				boolean river = across <= RIVER_MOST && len[order[1]] <= 1.6f * across + 1.5f && along >= Math.max(3.0f * across, 16.0f);
				float width, speed;
				if (open) {
					continue;
				} else if (river) {
					width = across;
					speed = kind == RUNNING ? RUNNING_SPEED : STANDING_SPEED;
				} else if (kind == RUNNING) {
					width = Math.min(across, 2.0f);
					speed = 1.0f;
				} else {
					continue;
				}
				float dy = cols.top[k] + 1.0f - eye[1];
				float[] dir = flat > 1e-3f ? new float[] {dx / flat, dz / flat} : new float[] {0.0f, 0.0f};
				float distance = (float) Math.sqrt(flat * flat + dy * dy);
				out.add(new Water(vanillaHeard(width), speed, dir, distance, 1.0f));
			}
		}
		return out;
	}
}
