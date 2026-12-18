package horizons.wilds.gametest;

import horizons.wilds.client.WildsClient;
import horizons.wilds.client.WaterMaps;
import horizons.wilds.client.render.Render;
import horizons.wilds.water.Water;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.minecraft.core.BlockPos;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;

/**
 * Horizon's {@code waves-river-fast} preview scene (render/scenes.rs) built in the game: a stream eight blocks wide
 * (z 6 to 14) running east at 2.4 blocks a second as Ranges' map gives it (its lattice four blocks apart, the
 * roughness senses.rs works out for a surface falling 0.08 a block), still (source) water three deep, lawn either
 * side; seen from the preview's eye along its look. Four frames 0.4 s apart, as the preview's flow strip, and one with
 * the water's look off (to find the water by). {@code RiverMeasure} (java/wilds/tools) scores them and the preview's
 * the same way: how plain the current's streaks are, and how much of the water moves in 0.4 s.
 *
 * <p>Run: {@code gradlew :wilds:runClientGameTest -PwildsTests=river}.
 */
public final class RiverFlowGameTest implements FabricClientGameTest {
	/** The preview's ground: its lawn's top at 63, here the flat world's at -60 (so 123 down). */
	private static final int DOWN = 123;
	/** The stream's current and roughness (scenes.rs: River { speed: 2.4, fall: 0.08 }, roughness()). */
	private static final float SPEED = 2.4f;

	@Override
	public void runTest(ClientGameTestContext context) {
		if (!Shots.selected("river")) {
			return;
		}
		horizons.wilds.client.render.MotesPass.setOn(false);
		horizons.wilds.client.render.FloraPass.setOn(false);
		List<String> report = new ArrayList<>();
		context.runOnClient(mc -> {
			mc.options.renderDistance().set(8);
			mc.options.enableVsync().set(false);
			mc.options.framerateLimit().set(260);
			mc.options.cloudStatus().set(net.minecraft.client.CloudStatus.OFF);
			mc.options.particles().set(net.minecraft.server.level.ParticleStatus.MINIMAL);
		});
		try (TestSingleplayerContext world = context.worldBuilder().setUseConsistentSettings(true).create()) {
			world.getServer().runCommand("gamemode spectator @a");
			world.getServer().runCommand("weather clear");
			world.getServer().runCommand("time set 6000");
			world.getServer().runCommand("gamerule advance_time false");
			world.getServer().runOnServer(server -> {
				stream(server.overworld(), 0, false);
				stream(server.overworld(), CALM_X, true);
			});
			context.runOnClient(mc -> {
				if (!mc.gui.hud.isHidden()) {
					mc.gui.hud.toggle();
				}
			});
			// scenes.rs: River { speed: 2.4, fall: 0.08 } (waves-river-fast) and CALM, { speed: 1.1, fall: 0, rock }
			scene(context, world, report, "fast", 0, 2.4f, 0.08f, false);
			Path last = scene(context, world, report, "calm", CALM_X, 1.1f, 0.0f, true);
			Shots.write(last.getParent().resolve("river-results.txt"), report);
			if (!failures(report).isEmpty()) {
				throw new AssertionError("The stream's current was not heard: " + report);
			}
		}
	}

	/** Where the calm river is built (x), apart from the fast one so each loads and is heard on its own. */
	private static final int CALM_X = 400;

	private static List<String> failures(List<String> report) {
		return report.stream().filter(l -> l.startsWith("FAIL")).toList();
	}

	/** One stream, its current heard as Ranges' map gives it, seen from the preview's eye: four frames 0.4 s apart and one plain. */
	private static Path scene(ClientGameTestContext context, TestSingleplayerContext world, List<String> report, String name, int ox,
			float speed, float fall, boolean rock) {
		// Ranges' current, as its senses would bring it: a lattice 4 blocks apart, the stream's points at z 8, 12;
		// none on the rock, slower in its wake (scenes.rs River::flow)
		context.runOnClient(mc -> {
			int n = 48;
			int[] corner = {ox - 96, -96};
			List<float[]> points = new ArrayList<>();
			for (int k = 0; k < n * n; k++) {
				int x = corner[0] + (k % n) * 4 - ox, z = corner[1] + (k / n) * 4;
				if (z < 6 || z >= 14 || rock && rock(x, z)) {
					points.add(null);
					continue;
				}
				float s = rock && x >= 3 && x < 7 && Math.abs(z - 10) < 2.5 ? speed * 0.45f : speed;
				points.add(new float[] {s, 0.0f, Math.min(smoothstep(0.02f, 0.2f, fall) + 0.6f * smoothstep(0.8f, 2.2f, s), 1.0f)});
			}
			WildsClient.wilds().currents.hear(corner, 4, n, points);
		});
		// the preview's eye (-5.5, 66.2, 0.5) looking along (0.45, -0.5, 1): the feet 1.62 under the eye
		double eyeY = 66.2 - DOWN;
		float yaw = (float) -Math.toDegrees(Math.atan2(0.45, 1.0));
		float pitch = (float) Math.toDegrees(Math.atan2(0.5, Math.hypot(0.45, 1.0)));
		world.getServer().runCommand(String.format(Locale.ROOT, "tp @a %.2f %.2f %.2f %.2f %.2f", ox - 5.5, eyeY - 1.62, 0.5, yaw, pitch));
		context.waitTicks(20);
		context.waitFor(mc -> {
			var r = net.caffeinemc.mods.sodium.client.render.SodiumWorldRenderer.instanceNullable();
			return r != null && r.getVisibleChunkCount() > 0 && r.isTerrainRenderComplete();
		}, 1200);
		context.waitTicks(60);
		int[] origin = {(int) Math.floor(ox - 5.5) - Water.SIDE / 2, (int) Math.floor(0.5) - Water.SIDE / 2};
		context.waitFor(mc -> Render.FRAME.water != null && Render.FRAME.water.origin[0] == origin[0]
				&& Render.FRAME.water.origin[1] == origin[1] && !WaterMaps.busy(), 600);
		context.waitTicks(40);
		context.waitFor(mc -> !WaterMaps.busy(), 600);
		Water.WaterMap made = Render.FRAME.water;
		int running = 0;
		for (int k = 0; k < Water.SIDE * Water.SIDE; k++) {
			if (Math.abs(made.b[k * 4 + 3] - Water.Kind.RUNNING) < 0.5f) {
				running++;
			}
		}
		report.add("== " + name + " (" + speed + " blocks a second): " + running + " running columns; " + WaterMaps.describe(made, WaterMaps.coverage()));
		if (running < 100) {
			report.add("FAIL " + name + ": the stream's current was not heard");
		}
		List<Path> frames = new ArrayList<>();
		for (int k = 0; k < 4; k++) {
			if (k > 0) {
				context.waitTicks(8);
			}
			frames.add(Shots.shot(context, "river_" + name + "_" + k));
		}
		WildsClient.settings(s -> s.look = false);
		context.waitTicks(5);
		Path plain = Shots.shot(context, "river_" + name + "_plain");
		WildsClient.settings(s -> s.look = true);
		report.add(String.format(Locale.ROOT, "changed pixels, 0.4 s apart: %.2f%%, %.2f%%, %.2f%%",
				Shots.diff(frames.get(0), frames.get(1)), Shots.diff(frames.get(1), frames.get(2)), Shots.diff(frames.get(2), frames.get(3))));
		return plain;
	}

	/** The preview's boulder (x 1 to 2, z 9 to 10). */
	private static boolean rock(int x, int z) {
		return x >= 1 && x < 3 && z >= 9 && z < 11;
	}
	private static float smoothstep(float a, float b, float x) {
		float t = Math.clamp((x - a) / (b - a), 0.0f, 1.0f);
		return t * t * (3.0f - 2.0f * t);
	}

	/** The preview's stream at x offset {@code ox}: lawn at the flat world's top (-61), the stream z 6 to 13, x -60 to 79, still water 3 deep; maybe its boulder, its top a block over the lawn. */
	private static void stream(ServerLevel level, int ox, boolean withRock) {
		for (int x = -60; x < 80; x++) {
			for (int z = 6; z < 14; z++) {
				level.setBlock(new BlockPos(ox + x, -64, z), Blocks.DIRT.defaultBlockState(), Block.UPDATE_CLIENTS);
				for (int y = -63; y <= -60; y++) {
					boolean stone = withRock && rock(x, z);
					level.setBlock(new BlockPos(ox + x, y, z), stone ? Blocks.STONE.defaultBlockState() : y <= -61 ? Blocks.WATER.defaultBlockState() : Blocks.AIR.defaultBlockState(), Block.UPDATE_CLIENTS);
				}
			}
		}
	}
}