package horizons.wilds.gametest;

import horizons.wilds.Wind;
import horizons.wilds.client.FrameStats;
import horizons.wilds.client.WildsClient;
import horizons.wilds.client.render.MotesPass;
import horizons.wilds.client.render.PassTimer;
import horizons.wilds.client.render.Render;
import horizons.wilds.client.render.WorldDrawn;
import horizons.wilds.motes.Motes;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.fabricmc.fabric.api.client.gametest.v1.screenshot.TestScreenshotOptions;
import net.minecraft.core.BlockPos;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;

/**
 * The motes in the real game (motes.rs, the motes' pass and motes.wgsl ported: {@code Motes}, {@code MotesPass},
 * core/motes; driven by {@code Wilds}, lib.rs ported). Three scenes in a flat world (grass at y -61, a plains
 * biome), each with the motes on and off:
 *
 * <ol>
 *   <li>a meadow by day: pollen drifting, butterflies;</li>
 *   <li>the same meadow at night: fireflies;</li>
 *   <li>a stream running down a stepped valley, the waves off (so the foam is the motes'): foam riding the water.</li>
 * </ol>
 *
 * For each: the motes alive by kind, the motes drawn, the changed pixels (on vs off), and Wilds' passes' GPU time
 * with the motes on and off.
 *
 * <p>Run (opens a game window): {@code gradlew :wilds:runClientGameTest -PwildsTests=motes}. Screenshots and
 * {@code motes-results.txt} land in {@code build/run/clientGameTest/screenshots}.
 */
public final class MotesGameTest implements FabricClientGameTest {
	private static final int MEADOW_X = 0, STREAM_X = 400;

	@Override
	public void runTest(ClientGameTestContext context) {
		if (!Shots.selected("motes")) {
			return;
		}
		List<String> report = new ArrayList<>();
		List<String> failures = new ArrayList<>();
		context.runOnClient(mc -> {
			mc.options.renderDistance().set(8);
			mc.options.enableVsync().set(false);
			mc.options.framerateLimit().set(260);
			mc.options.cloudStatus().set(net.minecraft.client.CloudStatus.OFF);
			mc.options.particles().set(net.minecraft.server.level.ParticleStatus.MINIMAL);
		});
		MotesPass.setOn(true);
		// (the undergrowth off: it sways between the screenshots; FloraGameTest measures it)
		horizons.wilds.client.render.FloraPass.setOn(false);
		try (TestSingleplayerContext world = context.worldBuilder().setUseConsistentSettings(true).create()) {
			world.getServer().runCommand("gamemode spectator @a");
			world.getServer().runCommand("weather clear");
			world.getServer().runOnServer(server -> {
				ServerLevel level = server.overworld();
				meadow(level);
				stream(level);
			});
			context.runOnClient(mc -> {
				if (!mc.gui.hud.isHidden()) {
					mc.gui.hud.toggle();
				}
			});

			// 1. a meadow by day: a light breeze, mid-morning
			Wind.set(60.0f, 0.2f);
			WildsClient.settings(st -> st.waves = true);
			scene(context, world, report, failures, "meadow_day", "time set 3000", MEADOW_X + 0.5, -59.3, 0.5, 0, 8,
					new Motes.Kind[] {Motes.Kind.POLLEN, Motes.Kind.BUTTERFLY});

			// 2. the meadow at night
			scene(context, world, report, failures, "meadow_night", "time set 16000", MEADOW_X + 0.5, -59.3, 0.5, 0, 8,
					new Motes.Kind[] {Motes.Kind.FIREFLY});

			// 3. a stream down a stepped valley, seen from its bank; the waves off, so the foam on it is the motes'
			WildsClient.settings(st -> st.waves = false);
			scene(context, world, report, failures, "stream", "time set 5000", STREAM_X + 4.5, -50.0, 22.5, 30, 30,
					new Motes.Kind[] {Motes.Kind.FOAM});

			report.add("passes ran " + WorldDrawn.frames() + " frames; broken: " + WorldDrawn.broken() + "; the most motes drawn in a frame: " + MotesPass.most());
			Shots.write(context.takeScreenshot(TestScreenshotOptions.of("motes_end").withSize(64, 36)).getParent().resolve("motes-results.txt"), report);
			if (WorldDrawn.broken() || WorldDrawn.frames() == 0) {
				throw new AssertionError("Wilds' passes did not run: " + report);
			}
			if (!failures.isEmpty()) {
				throw new AssertionError("The motes: " + failures + "; " + report);
			}
		} finally {
			horizons.wilds.client.render.FloraPass.setOn(true);
			WildsClient.settings(st -> st.waves = true);
			MotesPass.setOn(true);
		}
	}

	/** One scene: the camera placed, the motes given time to come, screenshots with them on and off, their numbers, their GPU time. */
	private static void scene(ClientGameTestContext context, TestSingleplayerContext world, List<String> report, List<String> failures,
			String name, String time, double x, double y, double z, float yaw, float pitch, Motes.Kind[] wanted) {
		world.getServer().runCommand(time);
		world.getServer().runCommand(String.format(Locale.ROOT, "tp @a %.2f %.2f %.2f %.1f %.1f", x, y, z, yaw, pitch));
		context.waitTicks(20);
		context.waitFor(mc -> {
			var r = net.caffeinemc.mods.sodium.client.render.SodiumWorldRenderer.instanceNullable();
			return r != null && r.getVisibleChunkCount() > 0 && r.isTerrainRenderComplete();
		}, 1200);
		// (the land read, and the motes given time to come: most live tens of seconds)
		MotesPass.setOn(true);
		context.waitTicks(400);
		report.add("== " + name + ": camera " + x + " " + y + " " + z + ", yaw " + yaw + ", pitch " + pitch);
		StringBuilder kinds = new StringBuilder();
		int[] counts = new int[wanted.length];
		context.runOnClient(mc -> {
			for (Motes.Kind k : Motes.Kind.values()) {
				int n = WildsClient.wilds().motes.count(k);
				if (n > 0) {
					kinds.append(k.name().toLowerCase(Locale.ROOT)).append(' ').append(n).append(", ");
				}
			}
			for (int i = 0; i < wanted.length; i++) {
				counts[i] = WildsClient.wilds().motes.count(wanted[i]);
			}
			// (what the land read says of the column under the camera's gaze and of the game's water)
			var tables = horizons.wilds.client.BlockClasses.tables();
			int waterId = net.minecraft.world.level.block.Block.getId(Blocks.WATER.defaultBlockState());
			int flowId = net.minecraft.world.level.block.Block.getId(Blocks.WATER.defaultBlockState().setValue(net.minecraft.world.level.block.LiquidBlock.LEVEL, 3));
			kinds.append("column at ").append((int) x - 4).append(' ').append((int) z + 8).append(": ")
					.append(WildsClient.wilds().land.column((int) x - 4, (int) z + 8))
					.append("; water's class ").append(tables.classes()[waterId]).append(" / heard ").append(tables.heard()[waterId])
					.append(", running water's ").append(tables.classes()[flowId]).append(" / ").append(tables.heard()[flowId]).append("; ");
			kinds.append("leaves ").append(WildsClient.wilds().breeze.leaves.len()).append("; chunks read ").append(WildsClient.chunksRead());
			kinds.append(String.format(Locale.ROOT, "; place: sun %.2f, under %.2f, water %.2f, foam %.2f, wind %.2f",
					WildsClient.wilds().env.sun, WildsClient.wilds().env.under, WildsClient.wilds().env.water, WildsClient.wilds().env.foam, WildsClient.wilds().env.windSpeed));
		});
		report.add("alive: " + kinds);
		Path on0 = Shots.shot(context, "motes_" + name + "_on");
		int drawn = MotesPass.count();
		context.waitTicks(10);
		Path on10 = Shots.shot(context, "motes_" + name + "_on_t10");
		MotesPass.setOn(false);
		context.waitTicks(5);
		Path off0 = Shots.shot(context, "motes_" + name + "_off");
		context.waitTicks(10);
		Path off10 = Shots.shot(context, "motes_" + name + "_off_t10");
		MotesPass.setOn(true);
		double onOff = Shots.diff(on0, off0), moving = Shots.diff(on0, on10), still = Shots.diff(off0, off10);
		report.add(String.format(Locale.ROOT, "motes drawn: %d; changed pixels, on vs off: %.3f%%; on, t0 vs t10: %.3f%%; off, t0 vs t10: %.3f%%",
				drawn, onOff, moving, still));
		for (boolean on : new boolean[] {false, true, false, true}) {
			MotesPass.setOn(on);
			context.waitTicks(10);
			FrameStats.reset();
			PassTimer.reset();
			context.waitTicks(120);
			double[] s = FrameStats.summary();
			report.add(String.format(Locale.ROOT, "frame time, motes %s: mean %.3f ms, p95 %.3f ms over %d frames; Wilds' passes: %s",
					on ? "on " : "off", s[0], s[1], (int) s[2], PassTimer.summary()));
		}
		MotesPass.setOn(true);

		for (int i = 0; i < wanted.length; i++) {
			if (counts[i] == 0) {
				failures.add(name + ": no " + wanted[i].name().toLowerCase(Locale.ROOT));
			}
		}
		if (drawn == 0) {
			failures.add(name + ": no motes drawn");
		}
		if (!(onOff > 0.02)) {
			failures.add(String.format(Locale.ROOT, "%s: the motes changed nothing on screen (%.3f%%)", name, onOff));
		}
		// (that they move is the headless checks' to show: here the plants sway and the water runs between frames too)
	}

	private static void set(ServerLevel level, int x, int y, int z, BlockState state) {
		level.setBlock(new BlockPos(x, y, z), state, Block.UPDATE_CLIENTS);
	}

	/** A meadow: flowers and grass scattered over the flat world's grass round the camera. */
	private static void meadow(ServerLevel level) {
		BlockState[] plants = {Blocks.SHORT_GRASS.defaultBlockState(), Blocks.POPPY.defaultBlockState(), Blocks.DANDELION.defaultBlockState(),
				Blocks.OXEYE_DAISY.defaultBlockState(), Blocks.CORNFLOWER.defaultBlockState(), Blocks.SHORT_GRASS.defaultBlockState()};
		for (int x = MEADOW_X - 30; x <= MEADOW_X + 30; x++) {
			for (int z = -10; z <= 50; z++) {
				int h = (x * 73856093) ^ (z * 19349663);
				h ^= h >>> 13;
				h *= 0x5bd1e995;
				h ^= h >>> 15;
				if ((h & 7) < 3 && Math.abs(x - MEADOW_X) + Math.abs(z) > 2) {
					set(level, x, -60, z, plants[(h >>> 4 & 0x7fffffff) % plants.length]);
				}
			}
		}
	}

	/**
	 * A stream down a stepped valley: a ramp of stone and grass across x from STREAM_X - 20 to + 20, from y -49 at z
	 * 6 down a block every four to the plain at z 54, a channel three wide cut into it, a spring of source blocks at its
	 * head, running into a pool at the foot.
	 */
	private static void stream(ServerLevel level) {
		for (int x = STREAM_X - 20; x <= STREAM_X + 20; x++) {
			for (int z = 6; z <= 54; z++) {
				int top = z <= 10 ? -49 : -49 - (z - 10 + 3) / 4;
				top = Math.max(top, -61);
				for (int y = -61; y < top; y++) {
					set(level, x, y, z, Blocks.STONE.defaultBlockState());
				}
				boolean channel = Math.abs(x - STREAM_X) <= 1 && z >= 9;
				set(level, x, top, z, channel ? Blocks.AIR.defaultBlockState() : Blocks.GRASS_BLOCK.defaultBlockState());
				if (channel) {
					set(level, x, top - 1, z, Blocks.GRAVEL.defaultBlockState());
				}
				if (channel && z <= 10) {
					set(level, x, top, z, Blocks.WATER.defaultBlockState());
				}
			}
		}
		for (int x = STREAM_X - 8; x <= STREAM_X + 8; x++) {
			for (int z = 55; z <= 66; z++) {
				for (int y = -62; y <= -61; y++) {
					set(level, x, y, z, Blocks.WATER.defaultBlockState());
				}
			}
		}
	}
}
