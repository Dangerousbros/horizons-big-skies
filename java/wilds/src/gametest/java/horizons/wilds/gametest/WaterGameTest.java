package horizons.wilds.gametest;

import horizons.wilds.Wind;
import horizons.wilds.client.FrameStats;
import horizons.wilds.client.WaterMaps;
import horizons.wilds.client.render.PassTimer;
import horizons.wilds.client.render.Render;
import horizons.wilds.client.render.WorldDrawn;
import horizons.wilds.water.Water;
import java.awt.image.BufferedImage;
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
import net.minecraft.world.level.block.state.BlockState;

/**
 * The water's look and waves in the real game (render.rs's water passes ported: {@code Render}, {@code WaterLook},
 * {@code SeaMesh}): three scenes in a flat world (grass at y -61, bedrock at -64), each seen with Wilds' water on and
 * off, its map made as in play: read from the client's chunks and made on its own thread ({@link WaterMaps}, water.rs):
 *
 * <ol>
 *   <li>a calm lake, a light breeze;</li>
 *   <li>a rough sea at a sand shore, a storm's wind and a full swell (through {@code Render.seaOverride});</li>
 *   <li>a river: flowing water down a stepped channel into a pool.</li>
 * </ol>
 *
 * For each: screenshots with the water on (twice, 5 ticks apart) and off, the share of the changed pixels that are on
 * water (blue-dominant in the plain frame) or on the land just by it (the swash's reach, {@link #SWASH}), and the
 * passes' GPU time. The sea and the river must move; a calm lake barely does, and need not.
 *
 * <p>Run (opens a game window): {@code gradlew :wilds:runClientGameTest -PwildsTests=water}. Screenshots and
 * {@code water-results.txt} land in {@code build/run/clientGameTest/screenshots}.
 */
public final class WaterGameTest implements FabricClientGameTest {
	/** Where each scene is built, apart (x), so each loads on its own. */
	private static final int LAKE_X = 0, SEA_X = 400, RIVER_X = 800;

	@Override
	public void runTest(ClientGameTestContext context) {
		if (!Shots.selected("water")) {
			return;
		}
		// (the motes off: they drift between the screenshots, and these measure only what their own passes change)
		horizons.wilds.client.render.MotesPass.setOn(false);
		// (the undergrowth off: it sways between the screenshots; FloraGameTest measures it)
		horizons.wilds.client.render.FloraPass.setOn(false);
		List<String> report = new ArrayList<>();
		List<String> failures = new ArrayList<>();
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
			world.getServer().runOnServer(server -> {
				ServerLevel level = server.overworld();
				lake(level);
				sea(level);
				river(level);
			});
			context.runOnClient(mc -> {
				if (!mc.gui.hud.isHidden()) {
					mc.gui.hud.toggle();
				}
			});

			// 1. a calm lake: a light breeze, noon
			Render.seaOverride = null;
			Wind.set(60.0f, 0.15f);
			scene(context, world, report, failures, "lake", "time set 6000", LAKE_X + 0.5, -56.5, -3.5, 0, 28, 95.0, false);

			// 2. a rough sea at a sand shore: a storm's wind blowing onshore (toward -z), the full swell, morning sun
			Render.Sea storm = Render.calm();
			storm.wind = new float[]{0.0f, -1.0f, 0.95f, 0.85f};
			storm.swell = 1.0f;
			storm.cover = 0.3f;
			Render.seaOverride = storm;
			Wind.set(180.0f, 0.95f);
			// (the swash runs up the sand, as on Horizon: the sand by the water counts as the water's)
			scene(context, world, report, failures, "sea", "time set 2000", SEA_X + 0.5, -56.0, -6.5, 0, 16, 95.0, true);

			// 3. a river: flowing water down a stepped channel into a pool, seen from below it
			Render.seaOverride = null;
			Wind.set(60.0f, 0.3f);
			// (the stream must have run down its channel first: its water at the channel's foot)
			world.getServer().runCommand(String.format(Locale.ROOT, "tp @a %.2f %.2f %.2f %.1f %.1f", RIVER_X + 0.5, -52.0, 70.5, 180.0, 24.0));
			context.waitFor(mc -> mc.level != null && mc.level.getFluidState(new BlockPos(RIVER_X, riverTop(54), 54)).isEmpty() == false, 1200);
			// (running water moves in the look (look.wgsl's running water): it must move. The map is made again for the
			// stream's run down its channel, the chunks written to told it by ClientLevelMixin)
			scene(context, world, report, failures, "river", "time set 6000", RIVER_X + 0.5, -52.0, 70.5, 180, 24, 90.0, true);

			report.add("passes ran " + WorldDrawn.frames() + " frames; broken: " + WorldDrawn.broken());
			Shots.write(context.takeScreenshot(net.fabricmc.fabric.api.client.gametest.v1.screenshot.TestScreenshotOptions.of("water_end").withSize(64, 36))
					.getParent().resolve("water-results.txt"), report);
			if (WorldDrawn.broken() || WorldDrawn.frames() == 0) {
				throw new AssertionError("The water's passes did not run: " + report);
			}
			if (!failures.isEmpty()) {
				throw new AssertionError("The water's passes: " + failures + "; " + report);
			}
		} finally {
			horizons.wilds.client.render.FloraPass.setOn(true);
			Render.seaOverride = null;
			set(true);
		}
	}

	/**
	 * One scene: the camera placed, the map made round it, screenshots with the water on and off, its numbers, its
	 * GPU time; and its checks (the look draws, moves, and draws on the water, {@code onWaterAtLeast} percent of it).
	 */
	private static void scene(ClientGameTestContext context, TestSingleplayerContext world, List<String> report, List<String> failures,
			String name, String time, double x, double y, double z, float yaw, float pitch, double onWaterAtLeast, boolean mustMove) {
		world.getServer().runCommand(time);
		world.getServer().runCommand(String.format(Locale.ROOT, "tp @a %.2f %.2f %.2f %.1f %.1f", x, y, z, yaw, pitch));
		context.waitTicks(20);
		context.waitFor(mc -> {
			var r = net.caffeinemc.mods.sodium.client.render.SodiumWorldRenderer.instanceNullable();
			return r != null && r.getVisibleChunkCount() > 0 && r.isTerrainRenderComplete();
		}, 1200);
		context.waitTicks(60);
		// the map made round the camera as in play (WaterMaps, on its own thread), the chunks under it loaded
		int[] origin = {(int) Math.floor(x) - Water.SIDE / 2, (int) Math.floor(z) - Water.SIDE / 2};
		context.waitFor(mc -> Render.FRAME.water != null && Render.FRAME.water.origin[0] == origin[0] && Render.FRAME.water.origin[1] == origin[1]
				&& !WaterMaps.busy(), 600);
		context.waitTicks(40);
		context.waitFor(mc -> !WaterMaps.busy(), 600);
		Water.WaterMap made = Render.FRAME.water;
		report.add("== " + name + ": camera " + x + " " + y + " " + z + ", yaw " + yaw + ", pitch " + pitch + "; map: " + columns(made)
				+ "; " + WaterMaps.describe(made, WaterMaps.coverage()) + "; " + made.finds.size() + " beach finds; " + WaterMaps.copyCost());

		set(true);
		context.waitTicks(5);
		Path on0 = Shots.shot(context, "water_" + name + "_on_t0");
		context.waitTicks(5);
		Path on5 = Shots.shot(context, "water_" + name + "_on_t5");
		// (the look alone, the moving surface off: what each pass adds)
		horizons.wilds.client.render.SeaMesh.setOn(false);
		context.waitTicks(3);
		Path lookOnly = Shots.shot(context, "water_" + name + "_look_only");
		horizons.wilds.client.render.SeaMesh.setOn(true);
		set(false);
		context.waitTicks(5);
		Path off0 = Shots.shot(context, "water_" + name + "_off_t0");
		context.waitTicks(5);
		Path off5 = Shots.shot(context, "water_" + name + "_off_t5");
		set(true);

		double moving = Shots.diff(on0, on5), still = Shots.diff(off0, off5), onOff = Shots.diff(on0, off0);
		double seaAdds = Shots.diff(on0, lookOnly);
		boolean[] changed = Shots.differs(on0, off0);
		double onWater = shareOnBlue(off0, changed, 0);
		double bySwash = shareOnBlue(off0, changed, SWASH);
		double blue = shareOnBlue(off0, null, 0);
		report.add(String.format(Locale.ROOT, "water (blue) in the plain frame: %.1f%% of the picture", blue));
		report.add(String.format(Locale.ROOT, "changed pixels, on vs off: %.2f%%; on, t0 vs t5: %.2f%%; off, t0 vs t5: %.2f%%; the moving surface's own (on vs look only): %.2f%%",
				onOff, moving, still, seaAdds));
		report.add(String.format(Locale.ROOT, "of the pixels the water's passes changed, on water (blue in the plain frame): %.1f%%; on it or the land within the swash's reach of it: %.1f%%",
				onWater, bySwash));
		for (boolean on : new boolean[]{false, true, false, true}) {
			set(on);
			context.waitTicks(10);
			FrameStats.reset();
			PassTimer.reset();
			context.waitTicks(120);
			double[] s = FrameStats.summary();
			report.add(String.format(Locale.ROOT, "frame time, water %s: mean %.3f ms, p95 %.3f ms over %d frames; Wilds' passes: %s",
					on ? "on " : "off", s[0], s[1], (int) s[2], PassTimer.summary()));
		}
		set(true);

		if (!(onOff > 0.5)) {
			failures.add(name + ": the water's passes changed nothing on screen");
		}
		if (mustMove && !(moving > 0.2 && moving > 2.0 * still)) {
			failures.add(name + ": nothing the passes drew moves");
		}
		if (bySwash < onWaterAtLeast) {
			failures.add(String.format(Locale.ROOT, "%s: only %.1f%% of what the passes changed is on water or the land within the swash's reach (wanted %.0f%%)",
					name, bySwash, onWaterAtLeast));
		}
	}

	private static void set(boolean on) {
		horizons.wilds.client.WildsClient.settings(s -> {
			s.look = on;
			s.waves = on;
		});
	}

	private static String columns(Water.WaterMap map) {
		int still = 0, running = 0, soft = 0, hard = 0, guessed = 0, land = 0;
		for (int k = 0; k < Water.SIDE * Water.SIDE; k++) {
			float kind = map.b[k * 4 + 3];
			if (kind == Water.Kind.STILL) {
				still++;
			} else if (kind == Water.Kind.RUNNING) {
				running++;
			} else if (kind == Water.Kind.SOFT) {
				soft++;
			} else if (kind == Water.Kind.HARD) {
				hard++;
			} else if (kind == Water.Kind.GUESSED) {
				guessed++;
			} else if (map.a[k * 4] > -1000.0f) {
				land++;
			}
		}
		return "still " + still + ", running " + running + ", soft " + soft + ", hard " + hard + ", guessed " + guessed
				+ ", land near water " + land + ", sea level " + map.sea;
	}

	/**
	 * How far below the water's edge on screen (pixels, at the shots' 960 by 540) the land counts as the swash's: a
	 * few blocks of beach at the scenes' distances (the sea's near beach, ten blocks off, runs some 65 pixels down).
	 */
	static final int SWASH = 72;

	private static boolean isBlue(int c) {
		int r = c >> 16 & 255, g = c >> 8 & 255, b = c & 255;
		return b > r + 10 && b > g;
	}

	/**
	 * Of the pixels marked (all, when null), the share that are blue-dominant (water) in the plain frame, or within
	 * {@code reach} pixels of a blue one in the same column: the land by the water, below it on screen (the near shore
	 * the swash runs up) or above it (the far shore, behind the waves' crests).
	 */
	private static double shareOnBlue(Path plain, boolean[] mask, int reach) {
		BufferedImage img = Shots.read(plain);
		int w = img.getWidth(), h = img.getHeight();
		long all = 0, blue = 0;
		for (int x = 0; x < w; x++) {
			boolean[] water = new boolean[h];
			for (int y = 0; y < h; y++) {
				water[y] = isBlue(img.getRGB(x, y));
			}
			// (how far each pixel is from the nearest water above and below it in its column)
			int[] near = new int[h];
			int last = -1_000_000;
			for (int y = 0; y < h; y++) {
				last = water[y] ? y : last;
				near[y] = y - last;
			}
			last = 1_000_000;
			for (int y = h - 1; y >= 0; y--) {
				last = water[y] ? y : last;
				near[y] = Math.min(near[y], last - y);
			}
			for (int y = 0; y < h; y++) {
				if (mask != null && !mask[y * w + x]) {
					continue;
				}
				all++;
				if (near[y] <= reach) {
					blue++;
				}
			}
		}
		return all == 0 ? 0 : 100.0 * blue / all;
	}

	/** The top of the river's ramp at z (the channel's water stands at it). */
	private static int riverTop(int z) {
		return Math.max(z <= 10 ? -49 : -49 - (z - 10 + 3) / 4, -61);
	}

	private static void set(ServerLevel level, int x, int y, int z, BlockState state) {
		level.setBlock(new BlockPos(x, y, z), state, Block.UPDATE_CLIENTS);
	}

	/** A lake three blocks deep, 33 across, in front of the camera. */
	private static void lake(ServerLevel level) {
		for (int x = LAKE_X - 16; x <= LAKE_X + 16; x++) {
			for (int z = 2; z <= 34; z++) {
				for (int y = -63; y <= -61; y++) {
					set(level, x, y, z, Blocks.WATER.defaultBlockState());
				}
			}
		}
	}

	/**
	 * A sea four blocks deep (the bedrock taken out under it too), 121 across and 70 out, its near side a sand beach
	 * shelving into it: sand from z -12 to 5, the water from z 6, two deep over its first six blocks.
	 */
	private static void sea(ServerLevel level) {
		for (int x = SEA_X - 60; x <= SEA_X + 60; x++) {
			for (int z = -12; z <= 76; z++) {
				if (z <= 5) {
					for (int y = -63; y <= -61; y++) {
						set(level, x, y, z, Blocks.SAND.defaultBlockState());
					}
				} else {
					// (two deep over a sand shelf near the beach, then four, the bedrock taken out)
					int bed = z <= 11 ? -62 : -64;
					if (bed > -64) {
						set(level, x, bed - 1, z, Blocks.SAND.defaultBlockState());
					}
					for (int y = bed; y <= -61; y++) {
						set(level, x, y, z, Blocks.WATER.defaultBlockState());
					}
				}
			}
		}
	}

	/**
	 * A stream down a stepped valley: a ramp of stone and grass across x from RIVER_X - 20 to + 20, from y -49 at z
	 * 6 down a block every four to the plain at z 54, with a channel three wide cut into it, a spring of source blocks
	 * at its head, running into a pool at the foot (z 56 to 66).
	 */
	private static void river(ServerLevel level) {
		for (int x = RIVER_X - 20; x <= RIVER_X + 20; x++) {
			for (int z = 6; z <= 54; z++) {
				int top = riverTop(z);
				for (int y = -61; y < top; y++) {
					set(level, x, y, z, Blocks.STONE.defaultBlockState());
				}
				boolean channel = Math.abs(x - RIVER_X) <= 1 && z >= 9;
				set(level, x, top, z, channel ? Blocks.AIR.defaultBlockState() : Blocks.GRASS_BLOCK.defaultBlockState());
				if (channel) {
					set(level, x, top - 1, z, Blocks.GRAVEL.defaultBlockState());
				}
				if (channel && z <= 10) {
					// (with neighbour updates, so the game's own flow takes it down the channel)
					level.setBlock(new BlockPos(x, top, z), Blocks.WATER.defaultBlockState(), Block.UPDATE_ALL);
				}
			}
		}
		// the pool at the foot, two deep, and the channel's last stretch into it
		for (int x = RIVER_X - 8; x <= RIVER_X + 8; x++) {
			for (int z = 55; z <= 66; z++) {
				for (int y = -62; y <= -61; y++) {
					set(level, x, y, z, Blocks.WATER.defaultBlockState());
				}
			}
		}
	}
}
