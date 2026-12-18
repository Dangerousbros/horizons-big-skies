package horizons.wilds.gametest;

import horizons.wilds.Wilds;
import horizons.wilds.Wind;
import horizons.wilds.client.FrameStats;
import horizons.wilds.client.WildsClient;
import horizons.wilds.client.render.FloraPass;
import horizons.wilds.client.render.MotesPass;
import horizons.wilds.client.render.PassTimer;
import horizons.wilds.client.render.Render;
import horizons.wilds.client.render.WorldDrawn;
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
 * The undergrowth in the real game (lib.rs {@code plant}, render.rs's plant pass, flora.wgsl and light.wgsl ported:
 * {@code Wilds.plant}, {@code FloraPass}, core/flora and core/flora_light). A grass meadow in the flat world (grass at
 * y -61, plains), with a stone patch and a pool of water in it, seen from a low camera, mid-morning, a fresh breeze.
 * The motes, the waves and the water's look are off, so what changes on screen is the undergrowth's alone.
 *
 * <ul>
 *   <li>it draws: pixels change with it on against off, and the change lies on the grass (not on the stone or the
 *   water: where they are is found by setting them to other blocks for one shot, nor in the sky);</li>
 *   <li>it moves with the wind: two shots half a second apart differ with it on, hardly at all with it off;</li>
 *   <li>it thins with fog: with a fog of 1 (the reach down to 0.45 of itself) it changes fewer pixels;</li>
 *   <li>its GPU cost: Wilds' passes' timestamps with it on and off.</li>
 * </ul>
 *
 * <p>Run (opens a game window): {@code gradlew :wilds:runClientGameTest -PwildsTests=flora}. Screenshots and
 * {@code flora-results.txt} land in {@code build/run/clientGameTest/screenshots}.
 */
public final class FloraGameTest implements FabricClientGameTest {
	/** The stone patch and the pool: x and z ranges, south of the camera. */
	private static final int STONE_X0 = -4, STONE_X1 = 1, STONE_Z0 = 9, STONE_Z1 = 13;
	private static final int POOL_X0 = 3, POOL_X1 = 8, POOL_Z0 = 6, POOL_Z1 = 10;
	private static final float PITCH = 14.0f;

	@Override
	public void runTest(ClientGameTestContext context) {
		if (!Shots.selected("flora")) {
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
		MotesPass.setOn(false);
		FloraPass.setOn(true);
		WildsClient.settings(s -> {
			s.waves = false;
			s.look = false;
			s.flora = 1.0f;
			s.reach = 48.0f;
		});
		try (TestSingleplayerContext world = context.worldBuilder().setUseConsistentSettings(true).create()) {
			world.getServer().runCommand("gamemode spectator @a");
			world.getServer().runCommand("weather clear");
			world.getServer().runCommand("time set 3000");
			world.getServer().runOnServer(server -> patches(server.overworld(), Blocks.STONE.defaultBlockState(), Blocks.WATER.defaultBlockState()));
			context.runOnClient(mc -> {
				if (!mc.gui.hud.isHidden()) {
					mc.gui.hud.toggle();
				}
			});
			Wind.set(60.0f, 0.55f);
			world.getServer().runCommand(String.format(Locale.ROOT, "tp @a 0.5 -60.0 0.5 0.0 %.1f", PITCH));
			context.waitTicks(20);
			context.waitFor(mc -> {
				var r = net.caffeinemc.mods.sodium.client.render.SodiumWorldRenderer.instanceNullable();
				return r != null && r.getVisibleChunkCount() > 0 && r.isTerrainRenderComplete();
			}, 1200);
			// (the land read, the plants placed, their light read in)
			context.waitTicks(120);
			int[] placed = new int[1];
			String[] status = new String[1];
			context.runOnClient(mc -> {
				placed[0] = WildsClient.wilds().plantsCount();
				status[0] = WildsClient.wilds().status();
			});
			report.add("camera 0.5 -58.38 0.5 (feet -60), yaw 0, pitch " + PITCH + "; wind toward 60 degrees, strength 0.55; time 3000");
			report.add("status: " + status[0]);
			report.add("plants placed: " + placed[0] + "; chunks read " + WildsClient.chunksRead());

			// on and off, and on again half a second later
			Path on0 = Shots.shot(context, "flora_on");
			int drawn = FloraPass.drawn();
			context.waitTicks(10);
			Path on10 = Shots.shot(context, "flora_on_t10");
			FloraPass.setOn(false);
			context.waitTicks(5);
			Path off0 = Shots.shot(context, "flora_off");
			context.waitTicks(10);
			Path off10 = Shots.shot(context, "flora_off_t10");
			// where the stone and the water are: set to other blocks for a shot
			world.getServer().runOnServer(server -> patches(server.overworld(), Blocks.GOLD_BLOCK.defaultBlockState(), Blocks.LAPIS_BLOCK.defaultBlockState()));
			context.waitTicks(20);
			Path marked = Shots.shot(context, "flora_off_marked");
			world.getServer().runOnServer(server -> patches(server.overworld(), Blocks.STONE.defaultBlockState(), Blocks.WATER.defaultBlockState()));
			context.waitTicks(20);
			FloraPass.setOn(true);
			context.waitTicks(10);

			double onOff = Shots.diff(on0, off0), moving = Shots.diff(on0, on10), still = Shots.diff(off0, off10);
			boolean[] changed = Shots.differs(on0, off0);
			boolean[] notGrass = Shots.differs(off0, marked);
			int horizon = horizonRow(off0);
			var onImage = Shots.read(on0);
			long all = 0, onGrass = 0, onPatches = 0, inSky = 0, patchPixels = 0;
			for (int i = 0; i < changed.length; i++) {
				int row = i / Shots.W;
				if (notGrass[i]) {
					patchPixels++;
				}
				if (!changed[i]) {
					continue;
				}
				all++;
				if (row < horizon - 2) {
					// (a plant drawn in the sky is green there; Big Skies' clouds drifting between the shots are not)
					if (greenAt(onImage, i)) {
						inSky++;
					}
				} else if (notGrass[i]) {
					onPatches++;
				} else {
					onGrass++;
				}
			}
			double grassShare = all == 0 ? 0 : 100.0 * onGrass / all;
			double patchCover = patchPixels == 0 ? 0 : 100.0 * onPatches / patchPixels;
			report.add(String.format(Locale.ROOT, "plants drawn: %d; changed pixels, on vs off: %.3f%%; on, t0 vs t10: %.3f%%; off, t0 vs t10: %.3f%%",
					drawn, onOff, moving, still));
			report.add(String.format(Locale.ROOT, "of the change: %.2f%% on the grass, %.2f%% over the stone and the water (%.2f%% of their %d pixels), "
					+ "%d pixels above the horizon (row %d)", grassShare, all == 0 ? 0 : 100.0 * onPatches / all, patchCover, patchPixels, inSky, horizon));
			report.add("pixel band by distance (rows from the horizon down): " + bands(changed, horizon));

			// from straight above the stone and the pool: what is drawn over them is only what leans in from the grass
			// round them (a plant's foot is within its block, its top bends at most 0.62 of its height downwind)
			world.getServer().runCommand("tp @a 2.5 -44.0 9.5 0.0 90.0");
			context.waitTicks(40);
			Path topOn = Shots.shot(context, "flora_top_on");
			FloraPass.setOn(false);
			context.waitTicks(5);
			Path topOff = Shots.shot(context, "flora_top_off");
			world.getServer().runOnServer(server -> patches(server.overworld(), Blocks.GOLD_BLOCK.defaultBlockState(), Blocks.LAPIS_BLOCK.defaultBlockState()));
			context.waitTicks(20);
			Path topMarked = Shots.shot(context, "flora_top_marked");
			world.getServer().runOnServer(server -> patches(server.overworld(), Blocks.STONE.defaultBlockState(), Blocks.WATER.defaultBlockState()));
			context.waitTicks(20);
			FloraPass.setOn(true);
			// (the patches' inside: their pixels a block and more from their edges, eroded on screen)
			boolean[] patch = erode(Shots.differs(topOff, topMarked), 24);
			boolean[] topChanged = Shots.differs(topOn, topOff);
			long inside = 0, insideChanged = 0, outsideChanged = 0, outside = 0;
			for (int i = 0; i < patch.length; i++) {
				if (patch[i]) {
					inside++;
					insideChanged += topChanged[i] ? 1 : 0;
				} else {
					outside++;
					outsideChanged += topChanged[i] ? 1 : 0;
				}
			}
			double onPatchInside = inside == 0 ? 100 : 100.0 * insideChanged / inside;
			double onGrassAround = outside == 0 ? 0 : 100.0 * outsideChanged / outside;
			report.add(String.format(Locale.ROOT, "from above (15 blocks over the patches): %.3f%% of the stone's and the water's inside changed "
					+ "(%d pixels, a block in from their edges), %.3f%% of the rest", onPatchInside, inside, onGrassAround));
			world.getServer().runCommand(String.format(Locale.ROOT, "tp @a 0.5 -60.0 0.5 0.0 %.1f", PITCH));
			context.waitTicks(40);

			// the cost, on and off
			for (boolean on : new boolean[] {false, true, false, true}) {
				FloraPass.setOn(on);
				context.waitTicks(10);
				FrameStats.reset();
				PassTimer.reset();
				context.waitTicks(120);
				double[] s = FrameStats.summary();
				report.add(String.format(Locale.ROOT, "frame time, undergrowth %s: mean %.3f ms, p95 %.3f ms over %d frames; Wilds' passes: %s",
						on ? "on " : "off", s[0], s[1], (int) s[2], PassTimer.summary()));
			}
			FloraPass.setOn(true);

			// fog: the reach drawn in to 0.45 of itself
			Wilds.fogSet = 1.0f;
			context.waitTicks(40);
			float[] reach = new float[1];
			context.runOnClient(mc -> reach[0] = Render.FRAME.reach);
			Path fog = Shots.shot(context, "flora_fog");
			double fogged = Shots.diff(fog, off0);
			// (the far ground: the dozen rows under the horizon, past about 25 blocks)
			double farClear = rows(changed, horizon, horizon + 12), farFog = rows(Shots.differs(fog, off0), horizon, horizon + 12);
			report.add(String.format(Locale.ROOT, "fog 1: reach %.1f blocks; changed pixels against off: %.3f%% (clear: %.3f%%); "
					+ "in the 12 rows under the horizon %.2f%% (clear: %.2f%%); by band: %s",
					reach[0], fogged, onOff, farFog, farClear, bands(Shots.differs(fog, off0), horizon)));

			// the checks
			if (placed[0] == 0 || drawn == 0) {
				failures.add("no plants placed or drawn (" + placed[0] + " / " + drawn + ")");
			}
			if (!(onOff > 1.0)) {
				failures.add(String.format(Locale.ROOT, "the undergrowth changed too little on screen (%.3f%%)", onOff));
			}
			if (!(grassShare > 90.0)) {
				failures.add(String.format(Locale.ROOT, "only %.2f%% of the change lies on the grass", grassShare));
			}
			if (inSky > 0) {
				failures.add(inSky + " pixels changed above the horizon");
			}
			if (!(moving > 3.0 * Math.max(still, 0.05))) {
				failures.add(String.format(Locale.ROOT, "the undergrowth does not move with the wind (%.3f%% on, %.3f%% off)", moving, still));
			}
			if (!(Math.abs(reach[0] - 48.0f * 0.45f) < 0.5f && rows(Shots.differs(fog, off0), horizon, Shots.H) < rows(changed, horizon, Shots.H) && farFog < 0.5 * farClear)) {
				failures.add(String.format(Locale.ROOT, "the fog did not thin it (reach %.1f, far rows %.2f%% against %.2f%%)", reach[0], farFog, farClear));
			}
			if (!(onPatchInside < 5.0)) {
				failures.add(String.format(Locale.ROOT, "from above, %.2f%% of the stone's and the water's inside is drawn over", onPatchInside));
			}
			report.add("passes ran " + WorldDrawn.frames() + " frames; broken: " + WorldDrawn.broken() + "; undergrowth drawn in " + FloraPass.framesDrawn() + " frames");
			report.add(failures.isEmpty() ? "PASSED" : "FAILED: " + failures);
			Path dir = context.takeScreenshot(TestScreenshotOptions.of("flora_end").withSize(64, 36)).getParent();
			Shots.write(dir.resolve("flora-results.txt"), report);
			if (WorldDrawn.broken() || WorldDrawn.frames() == 0) {
				throw new AssertionError("Wilds' passes did not run: " + report);
			}
			if (!failures.isEmpty()) {
				throw new AssertionError("The undergrowth: " + failures + "; " + report);
			}
		} finally {
			Wilds.fogSet = -1.0f;
			Wind.clear();
			MotesPass.setOn(true);
			FloraPass.setOn(true);
			WildsClient.settings(s -> {
				s.waves = true;
				s.look = true;
			});
		}
	}

	/** The picture's row of the horizon: the first, from the top, whose middle is grass green (not the sky, nor Big Skies'
	 *  pale haze along the horizon). */
	private static int horizonRow(Path off) {
		var image = Shots.read(off);
		for (int y = 0; y < image.getHeight(); y++) {
			if (green(image.getRGB(image.getWidth() / 2, y))) {
				return y;
			}
		}
		return image.getHeight();
	}

	private static boolean green(int rgb) {
		int r = rgb >> 16 & 255, g = rgb >> 8 & 255, b = rgb & 255;
		return g > b + 30 && g > r;
	}

	private static boolean greenAt(java.awt.image.BufferedImage image, int i) {
		return green(image.getRGB(i % Shots.W, i / Shots.W));
	}

	/** The share of {@code changed} in rows {@code r0} to {@code r1}, percent. */
	private static double rows(boolean[] changed, int r0, int r1) {
		long n = 0, c = 0;
		for (int y = Math.max(r0, 0); y < Math.min(r1, Shots.H); y++) {
			for (int x = 0; x < Shots.W; x++) {
				n++;
				c += changed[y * Shots.W + x] ? 1 : 0;
			}
		}
		return n == 0 ? 0 : 100.0 * c / n;
	}

	/** {@code m} shrunk by {@code by} pixels (a pixel kept only with the whole square round it in). */
	private static boolean[] erode(boolean[] m, int by) {
		int w = Shots.W, h = Shots.H;
		// (rows, then columns: a run at least 2 by + 1 long round the pixel)
		boolean[] across = new boolean[m.length], out = new boolean[m.length];
		for (int y = 0; y < h; y++) {
			int run = 0;
			int[] runs = new int[w];
			for (int x = 0; x < w; x++) {
				run = m[y * w + x] ? run + 1 : 0;
				runs[x] = run;
			}
			for (int x = by; x < w - by; x++) {
				across[y * w + x] = runs[x + by] >= 2 * by + 1;
			}
		}
		for (int x = 0; x < w; x++) {
			int run = 0;
			int[] runs = new int[h];
			for (int y = 0; y < h; y++) {
				run = across[y * w + x] ? run + 1 : 0;
				runs[y] = run;
			}
			for (int y = by; y < h - by; y++) {
				out[y * w + x] = runs[y + by] >= 2 * by + 1;
			}
		}
		return out;
	}

	/** The share of changed pixels in four bands of rows below the horizon, near the horizon (far) first. */
	private static String bands(boolean[] changed, int horizon) {
		int rows = Shots.H - Math.max(horizon, 0);
		StringBuilder b = new StringBuilder();
		for (int k = 0; k < 4; k++) {
			int r0 = Math.max(horizon, 0) + rows * k / 4, r1 = Math.max(horizon, 0) + rows * (k + 1) / 4;
			long n = 0, c = 0;
			for (int y = r0; y < r1; y++) {
				for (int x = 0; x < Shots.W; x++) {
					n++;
					c += changed[y * Shots.W + x] ? 1 : 0;
				}
			}
			b.append(String.format(Locale.ROOT, "%s%.2f%%", k == 0 ? "" : " / ", n == 0 ? 0 : 100.0 * c / n));
		}
		return b.toString();
	}

	private static void set(ServerLevel level, int x, int y, int z, BlockState state) {
		level.setBlock(new BlockPos(x, y, z), state, Block.UPDATE_CLIENTS);
	}

	/** The stone patch and the pool in the meadow's grass (or other blocks in their place, to find them on screen). */
	private static void patches(ServerLevel level, BlockState stone, BlockState water) {
		for (int x = STONE_X0; x <= STONE_X1; x++) {
			for (int z = STONE_Z0; z <= STONE_Z1; z++) {
				set(level, x, -61, z, stone);
			}
		}
		for (int x = POOL_X0; x <= POOL_X1; x++) {
			for (int z = POOL_Z0; z <= POOL_Z1; z++) {
				set(level, x, -61, z, water);
			}
		}
	}
}
