package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;
import static horizons.wilds.headless.HeadlessCheck.fail;
import static horizons.wilds.headless.HeadlessCheck.resource;

import com.mojang.blaze3d.pipeline.GlslCompiler;
import com.mojang.renderpearl.api.device.DeviceFeatures;
import com.mojang.renderpearl.api.device.DeviceInfo;
import com.mojang.renderpearl.api.device.HintsAndWorkarounds;
import com.mojang.renderpearl.api.pipeline.ShaderType;
import horizons.wilds.scan.Scan;
import horizons.wilds.slag.Slag;
import horizons.wilds.slag.Slag.SlagMap;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.function.IntPredicate;
import java.util.function.IntUnaryOperator;

/**
 * slag.rs's tests (with the 1.0.1 fix's, dddb89b), with their numbers; and the slag's shaders (data/slag.wgsl as
 * wilds' core/slag) compiled with Minecraft 26.4's own GlslCompiler, in both depth conventions.
 *
 * <p>Not ported: {@code the_rc3_slag_place_from_james_s_save} (ignored in Rust too: it needs {@code WILDS_SLAG_DUMP},
 * a dump of James's RC3 save).
 */
final class SlagCheck {
	private static final String SHADERS = "assets/wilds/shaders/";

	private SlagCheck() {
	}

	/** Rock up to y 60, and {@code lava} (a block with its id) where given, in biome 1 ({@code copper}) or 0. */
	static final class Cave implements Scan.World {
		final Map<List<Integer>, Integer> lava = new HashMap<>();
		boolean copper;

		Cave(boolean copper) {
			this.copper = copper;
		}

		void put(int x, int y, int z, int id) {
			lava.put(List.of(x, y, z), id);
		}

		@Override
		public int block(int x, int y, int z) {
			Integer id = lava.get(List.of(x, y, z));
			if (id != null) {
				return id;
			}
			return y < 60 ? ROCK : AIR;
		}

		@Override
		public int biome(int x, int y, int z) {
			return copper ? 1 : 0;
		}

		@Override
		public int top(int x, int z) {
			return 80;
		}

		@Override
		public int bottom() {
			return -64;
		}
	}

	private static final int ROCK = 1, AIR = 0;
	// the states: 0 air, 1 rock, 2 a lava source, 3 lava running (amount 6), 4 smooth basalt (a rim), 5 magma,
	// 6 aged waxed copper (a copper cave's machine)
	private static final byte[] CLASSES = {(byte) Scan.Class.AIR, (byte) Scan.Class.GROUND, (byte) Scan.Class.LAVA,
			(byte) Scan.Class.LAVA, (byte) Scan.Class.SOLID, (byte) Scan.Class.MAGMA, (byte) Scan.Class.SOLID};
	private static final IntPredicate AGED = id -> id == 6;
	private static final IntPredicate RIM = id -> id == 4;
	private static final IntUnaryOperator AMOUNT = id -> switch (id) {
		case 2 -> 8;
		case 3 -> 6;
		default -> 0;
	};
	private static final IntPredicate COPPER_BIOME = b -> b == 1;
	private static final int[] AT = {0, 61, 0};

	/**
	 * A slag stream (Ranges' caves.md 11) three wide running east along z 0..3, its surface at y 59 (sunk a block
	 * into the rock), two deep, its rim smooth basalt either side, welling up at a fissure (magma) at its west end.
	 */
	static Cave channel(boolean copper) {
		Cave cave = new Cave(copper);
		for (int x = -20; x < 20; x++) {
			for (int z = 0; z < 3; z++) {
				cave.put(x, 59, z, 2);
				cave.put(x, 58, z, 2);
			}
			cave.put(x, 59, -1, 4);
			cave.put(x, 59, 3, 4);
		}
		cave.put(-21, 59, 1, 5);
		return cave;
	}

	private static SlagMap build(Cave cave) {
		return SlagMap.build(cave, CLASSES, AMOUNT, RIM, AGED, COPPER_BIOME, AT);
	}

	/** Every column from x -15 to 14 in row z 1 drifting east. */
	private static boolean east(SlagMap map) {
		for (int x = -15; x < 15; x++) {
			float[] c = map.at(x, 1);
			if (c == null || !(c[1] > 0.9f)) {
				return false;
			}
		}
		return true;
	}

	/** Rims made rock (tuff where it was cut). */
	private static void tuffBanked(Cave cave) {
		cave.lava.replaceAll((k, id) -> id == 4 ? 1 : id);
	}

	static void run() throws Exception {
		// a_copper_caves_lava_is_slag
		{
			SlagMap map = build(channel(true));
			float[] mid = map.at(0, 1);
			boolean top = Math.abs(mid[0] - (59.0f + 8.0f / 9.0f)) < 1e-4f;
			boolean along = Math.abs(mid[1]) > 0.95f && Math.abs(mid[2]) < 0.3f;
			Slag.Heard heard = map.heard(new double[]{0.5, 61.6, 4.5});
			check(map.count == 40 * 3 && top && along && east(map) && mid[3] > map.at(0, 0)[3] && map.at(0, 5)[0] == Slag.NONE
							&& heard.amount() > 0.6f,
					"a copper cave's lava is slag: " + map.count + " columns (120), its top 8/9 up (" + mid[0] + "), along the channel "
							+ Arrays.toString(mid) + ", east away from the fissure all along it, hottest mid-channel, heard at hand "
							+ heard.amount());
		}

		// lava_anywhere_else_is_left_alone
		{
			SlagMap map = build(channel(false));
			boolean none = true;
			for (int c = 0; c < Slag.SIDE * Slag.SIDE; c++) {
				none &= map.cells[c * 4] == Slag.NONE;
			}
			check(map.count == 0 && none && map.heard(new double[]{0.5, 61.6, 4.5}).amount() == 0.0f,
					"the same channel outside a copper cave: no slag, nothing heard (" + map.count + ")");
		}

		// lava_without_a_slag_rim_is_left_alone
		{
			Cave cave = channel(true);
			cave.lava.values().removeIf(id -> id != 2);
			SlagMap bare = build(cave);
			// (and a stream's pool: lava with lava either side, joined to its banked lava, is slag too)
			Cave pooled = channel(true);
			for (int x = 10; x < 14; x++) {
				pooled.put(x, 59, -1, 2);
				pooled.put(x, 59, -2, 4);
			}
			SlagMap pool = build(pooled);
			check(bare.count == 0 && pool.count == 40 * 3 + 4,
					"a copper cave's lava pool in the bare rock: the game's own (" + bare.count + "); a stream's pool joined to it: slag ("
							+ pool.count + " of 124)");
		}

		// a_tuff_banked_stream_is_found_by_its_fissure
		{
			Cave cave = channel(true);
			tuffBanked(cave);
			SlagMap map = build(cave);
			boolean found = map.count == 40 * 3 && east(map);
			cave.lava.remove(List.of(-21, 59, 1));
			SlagMap none = build(cave);
			check(found && none.count == 0, "a tuff-banked stream is found by its fissure (" + map.count
					+ " of 120, drifting away from it); no rim, no fissure: the game's own lava (" + none.count + ")");
		}

		// a_stream_by_the_copper_machines_is_slag_whatever_its_biome (the 1.0.1 fix)
		{
			Cave cave = channel(false);
			// (tuff-banked, as at rc3-slag: found by its fissure)
			tuffBanked(cave);
			SlagMap alone = build(cave);
			// a copper bulb in the wall 9 blocks from the fissure, two up
			cave.put(-21, 61, -8, 6);
			SlagMap map = build(cave);
			boolean whole = map.count == 40 * 3 && east(map);
			// (too far: 13 blocks off across)
			cave.lava.remove(List.of(-21, 61, -8));
			cave.put(-21, 61, -14, 6);
			SlagMap far = build(cave);
			check(alone.count == 0 && whole && far.count == 0,
					"a stream by the copper machines is slag whatever its biome: alone " + alone.count + ", by a bulb 9 off "
							+ map.count + " (120, drifting away from its fissure), by one 13 off " + far.count);
		}

		// running_slag_drifts_downhill
		{
			Cave cave = channel(true);
			for (int x = 0; x < 20; x++) {
				for (int z = 0; z < 3; z++) {
					cave.put(x, 59, z, 3);
				}
			}
			SlagMap map = build(cave);
			float[] at = map.at(0, 1);
			check(at[1] > 0.9f && Math.abs(map.at(5, 1)[0] - (59.0f + 6.0f / 9.0f)) < 1e-4f,
					"running slag drifts downhill: east, down the step " + Arrays.toString(at) + ", its top 6/9 up");
		}

		HeadlessCheck.say("  skip  the_rc3_slag_place_from_james_s_save (needs WILDS_SLAG_DUMP, a dump of James's RC3 save; ignored in Rust too)");

		// the shaders
		GlslCompiler compiler;
		try {
			compiler = new GlslCompiler();
		} catch (Throwable t) {
			fail("could not start Minecraft's GlslCompiler (shaderc natives?): " + t);
			return;
		}
		DeviceInfo device = new DeviceInfo("headless check", "none", "none", false, "headless", 1.0f, null,
				new DeviceFeatures(false, false, false, false, false, false, false, false, false), Set.of(),
				new HintsAndWorkarounds(false, false, false, false), null);
		Map<String, String> includes = Map.of("wilds:common.glsl", resource(SHADERS + "include/common.glsl"));
		for (Map<String, String> defs : List.of(Map.<String, String>of(), Map.of("RENDERPEARL_DEPTH_IS_ZERO_TO_ONE", ""))) {
			String depth = defs.isEmpty() ? "depth -1 to 1" : "depth 0 to 1";
			for (ShaderType type : new ShaderType[]{ShaderType.VERTEX, ShaderType.FRAGMENT}) {
				String file = SHADERS + "core/slag" + (type == ShaderType.VERTEX ? ".vsh" : ".fsh");
				byte[] spv = WaterShaderCheck.compile(compiler, device, "wilds:core/slag", resource(file), type, defs, includes);
				check(spv != null, "slag " + type.name().toLowerCase() + " compiles (" + depth + ", "
						+ (spv == null ? "failed" : spv.length + " bytes of SPIR-V") + ")");
			}
		}
		compiler.close();
	}
}
