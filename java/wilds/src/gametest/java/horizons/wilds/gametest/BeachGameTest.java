package horizons.wilds.gametest;

import horizons.wilds.Wind;
import horizons.wilds.beach.Beach;
import horizons.wilds.client.FrameStats;
import horizons.wilds.client.WaterMaps;
import horizons.wilds.client.WildsClient;
import horizons.wilds.client.render.PassTimer;
import horizons.wilds.client.render.Render;
import horizons.wilds.client.render.WorldDrawn;
import horizons.wilds.water.Water;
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
 * The beach's finds in the real game (beach.rs, drawn with the motes: {@code Beach}, {@code BeachFinds}, driven by
 * {@code Wilds.frame} from the water map {@code WaterMaps} makes). The finds lie only by the sea, the water at the
 * game's sea level (its top block at y 62), so in the flat world (grass at y -61) the sea is built up in the air: a
 * stone basin 81 across and 70 out, its water y 56 to 62, its near side a sand beach level with the water's top block. The camera stands on the beach looking out to sea, at noon, the motes' own kinds off (so only
 * the finds and the waves differ between the pictures).
 *
 * <p>Checked: the map has the sea at its level and finds on the sand; Wilds hands them to the motes. pass; pictures with the
 * finds on and off ({@code /wilds beach}) in the same tick differ on the sand and not on the sea; GPU time.
 *
 * <p>Run (opens a game window): {@code gradlew :wilds:runClientGameTest -PwildsTests=beach}. Screenshots and
 * {@code beach-results.txt} land in {@code build/run/clientGameTest/screenshots}.
 */
public final class BeachGameTest implements FabricClientGameTest {
	/** The basin's middle (x), its water's top block, its floor. */
	private static final int BEACH_X = 1200, SEA_Y = 62, FLOOR_Y = 55;

	@Override
	public void runTest(ClientGameTestContext context) {
		if (!Shots.selected("beach")) {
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
		// (the motes' own kinds none: they drift between the pictures; the finds still drawn by the motes' pass)
		WildsClient.settings(s -> {
			s.motes = 0.0f;
			s.beach = true;
			s.look = true;
			s.waves = true;
		});
		// (the undergrowth off: it sways between the screenshots; FloraGameTest measures it)
		horizons.wilds.client.render.FloraPass.setOn(false);
		try (TestSingleplayerContext world = context.worldBuilder().setUseConsistentSettings(true).create()) {
			world.getServer().runCommand("gamemode spectator @a");
			world.getServer().runCommand("weather clear");
			world.getServer().runCommand("time set 6000");
			world.getServer().runOnServer(server -> beach(server.overworld()));
			context.runOnClient(mc -> {
				if (!mc.gui.hud.isHidden()) {
					mc.gui.hud.toggle();
				}
			});
			Render.seaOverride = null;
			Wind.set(180.0f, 0.3f);
			double x = BEACH_X + 0.5, y = 67.2, z = -9.5;
			float yaw = 0, pitch = 38;
			world.getServer().runCommand(String.format(Locale.ROOT, "tp @a %.2f %.2f %.2f %.1f %.1f", x, y, z, yaw, pitch));
			context.waitTicks(20);
			context.waitFor(mc -> {
				var r = net.caffeinemc.mods.sodium.client.render.SodiumWorldRenderer.instanceNullable();
				return r != null && r.getVisibleChunkCount() > 0 && r.isTerrainRenderComplete();
			}, 1200);
			// (the land read, the map made round the camera with the finds in it)
			int[] origin = {(int) Math.floor(x) - Water.SIDE / 2, (int) Math.floor(z) - Water.SIDE / 2};
			context.waitFor(mc -> Render.FRAME.water != null && Render.FRAME.water.origin[0] == origin[0] && Render.FRAME.water.origin[1] == origin[1]
					&& !WaterMaps.busy(), 1200);
			context.waitTicks(60);
			context.waitFor(mc -> !WaterMaps.busy(), 600);
			Water.WaterMap map = Render.FRAME.water;
			int onSand = 0, kinds = 0;
			boolean[] seen = new boolean[32];
			for (Beach.Find f : map.finds) {
				int bx = (int) Math.floor(f.pos()[0]), bz = (int) Math.floor(f.pos()[2]);
				if (Math.abs(bx - BEACH_X) <= 40 && bz >= -14 && bz <= 5) {
					onSand++;
				}
				int c = (int) f.sprite();
				if (c >= 0 && c < seen.length && !seen[c]) {
					seen[c] = true;
					kinds++;
				}
			}
			report.add("== camera " + x + " " + y + " " + z + ", yaw " + yaw + ", pitch " + pitch);
			report.add(String.format(Locale.ROOT, "map: sea %s (want %.2f); %d finds, %d on the beach, %d kinds; the first: %s",
					map.sea, SEA_Y + Water.SURFACE, map.finds.size(), onSand, kinds, map.finds.isEmpty() ? "-" : map.finds.get(0)));
			report.add("map: " + WaterMaps.describe(map, WaterMaps.coverage()));
			report.add("place: " + WildsClient.wilds().status());
			if (map.finds.isEmpty()) {
				// (why: the soft shore's columns by what beach.rs asks of them)
				int soft = 0, sOk = 0, levelOk = 0, sand = 0;
				StringBuilder few = new StringBuilder();
				for (int k = 0; k < Water.SIDE * Water.SIDE; k++) {
					if (map.b[k * 4 + 3] != Water.Kind.SOFT) {
						continue;
					}
					soft++;
					float a0 = map.a[k * 4], sv = map.a[k * 4 + 1];
					boolean ok1 = sv < -0.3f && sv > -7.0f, ok2 = Math.abs(a0 - map.sea) < 0.25f;
					sOk += ok1 ? 1 : 0;
					levelOk += ok2 ? 1 : 0;
					int bx = map.origin[0] + k % Water.SIDE, bz = map.origin[1] + k / Water.SIDE;
					var col = WildsClient.wilds().land.column(bx, bz);
					sand += col != null && !col.water() && col.ground() >= horizons.wilds.scan.Scan.Class.GROUND ? 1 : 0;
					if (few.length() < 600) {
						few.append(String.format(Locale.ROOT, " [%d %d a %.2f s %.2f b %.1f col %s]", bx, bz, a0, sv, map.b[k * 4], col));
					}
				}
				report.add(String.format(Locale.ROOT, "soft shore %d: s in range %d, at the sea's level %d, ground read %d;%s", soft, sOk, levelOk, sand, few));
				Shots.write(context.takeScreenshot(TestScreenshotOptions.of("beach_end").withSize(64, 36)).getParent().resolve("beach-results.txt"), report);
				throw new AssertionError("No finds on the beach: " + report);
			}

			context.waitTicks(5);
			int drawnOn = WildsClient.wilds().out.motes.size();
			Path on = Shots.shot(context, "beach_finds");
			WildsClient.settings(s -> s.beach = false);
			context.waitTicks(2);
			int drawnOff = WildsClient.wilds().out.motes.size();
			Path off = Shots.shot(context, "beach_finds_off");
			WildsClient.settings(s -> s.beach = true);
			report.add(String.format(Locale.ROOT, "Wilds' frame gave the motes' pass %d with the finds on, %d off", drawnOn, drawnOff));

			// (the sand: the picture below the water's edge, a little over a third down; the sea above it, its waves moving
			// between the two pictures)
			int w = Shots.W, h = Shots.H;
			boolean[] sand = new boolean[w * h], sea = new boolean[w * h];
			for (int k = 0; k < sand.length; k++) {
				sand[k] = k / w >= h * 0.4;
				sea[k] = k / w < h / 3;
			}
			double onTheSand = Shots.diff(on, off, sand), onTheSea = Shots.diff(on, off, sea);
			report.add(String.format(Locale.ROOT, "changed by the finds (on vs off): the beach (below the water's edge) %.3f%%, the sea (the waves moving between the pictures) %.3f%%",
					onTheSand, onTheSea));
			for (boolean finds : new boolean[] {false, true, false, true}) {
				WildsClient.settings(s -> s.beach = finds);
				context.waitTicks(10);
				FrameStats.reset();
				PassTimer.reset();
				context.waitTicks(120);
				double[] st = FrameStats.summary();
				report.add(String.format(Locale.ROOT, "frame time, finds %s: mean %.3f ms, p95 %.3f ms over %d frames; Wilds' passes: %s",
						finds ? "on " : "off", st[0], st[1], (int) st[2], PassTimer.summary()));
			}
			// a close look, standing at the water's edge
			world.getServer().runCommand(String.format(Locale.ROOT, "tp @a %.2f %.2f %.2f %.1f %.1f", BEACH_X + 3.5, 64.8, 1.5, 200.0, 55.0));
			context.waitTicks(40);
			Shots.shot(context, "beach_finds_close");
			report.add("passes ran " + WorldDrawn.frames() + " frames; broken: " + WorldDrawn.broken());

			if (onSand < 10) {
				failures.add("too few finds on the beach: " + onSand + " of " + map.finds.size());
			}
			if (drawnOn <= drawnOff) {
				failures.add("the motes' pass drew no finds: " + drawnOn + " on, " + drawnOff + " off");
			}
			if (!(onTheSand > 0.02)) {
				failures.add(String.format(Locale.ROOT, "the finds changed only %.3f%% of the beach", onTheSand));
			}
			Shots.write(context.takeScreenshot(TestScreenshotOptions.of("beach_end").withSize(64, 36)).getParent().resolve("beach-results.txt"), report);
			if (WorldDrawn.broken() || WorldDrawn.frames() == 0) {
				throw new AssertionError("Wilds' passes did not run: " + report);
			}
			if (!failures.isEmpty()) {
				throw new AssertionError("The beach's finds: " + failures + "; " + report);
			}
		} finally {
			horizons.wilds.client.render.FloraPass.setOn(true);
			WildsClient.settings(s -> {
				s.motes = new horizons.wilds.Wilds.Settings().motes;
				s.beach = true;
			});
		}
	}

	private static void set(ServerLevel level, int x, int y, int z, BlockState state) {
		level.setBlock(new BlockPos(x, y, z), state, Block.UPDATE_CLIENTS);
	}

	/**
	 * The basin: a stone floor at y 55 from x -41 to +41 round the middle, z -16 to 77; the sea from z 3 out (water y 56
	 * to 62, held by a stone rim); the beach from z 2 back to -16, sand level with the water's top block (y 62, as the game's beaches lie: beach.rs takes
	 * a shore for soft sand only within 0.75 of the water's surface), a block higher from z -11 back.
	 */
	private static void beach(ServerLevel level) {
		for (int x = BEACH_X - 41; x <= BEACH_X + 41; x++) {
			for (int z = -16; z <= 77; z++) {
				set(level, x, FLOOR_Y, z, Blocks.STONE.defaultBlockState());
				boolean rim = Math.abs(x - BEACH_X) == 41 || z == 77;
				if (rim) {
					for (int y = FLOOR_Y + 1; y <= SEA_Y + 1; y++) {
						set(level, x, y, z, Blocks.STONE.defaultBlockState());
					}
				} else if (z >= 3) {
					for (int y = FLOOR_Y + 1; y <= SEA_Y; y++) {
						set(level, x, y, z, Blocks.WATER.defaultBlockState());
					}
				} else {
					int top = z >= -10 ? SEA_Y : SEA_Y + 1;
					for (int y = FLOOR_Y + 1; y <= top; y++) {
						set(level, x, y, z, Blocks.SAND.defaultBlockState());
					}
				}
			}
		}
	}

}
