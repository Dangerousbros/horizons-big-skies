package horizons.wilds.gametest;

import horizons.wilds.Wind;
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

/**
 * RC2 (James): "when you fly and drop down back to the ground all the foliage wobbles aggressively". The place's wind
 * is stronger up high (Env.skyWind: up to a quarter more from y 90 to 220) and eases back after landing; the sway's
 * phase was the clock times a rate that follows the strength, so while it eased the plants spun through their sway.
 *
 * <p>Three blocks of leaves (which tremble every way, whichever way the wind blows) four blocks apart before a
 * white wall; the camera stands three and a half blocks off them, flies straight up to y 160 until the wind there
 * has strengthened, and drops straight back to the same place and look, the wind's clock an hour in. How much of
 * the leaves' outline against the wall changes from one frame to the next, a tick apart, for 0.6 s after landing;
 * and likewise with a camera that never moved, in a steady wind as strong as the one up high (the most they may
 * honestly tremble while it eases). The leaves may move no more after landing than in that steady wind (a quarter's
 * leeway). Needs Big Skies (the place's wind follows its, height and all):
 * {@code gradlew :wilds:runClientGameTest -PwildsTests=landing -PwildsWithSkies}.
 */
public final class LandingGameTest implements FabricClientGameTest {
	private static final int X0 = -200, Z0 = 0;
	private static final String EYE = "%.2f %.2f %.2f 180 8";

	@Override
	public void runTest(ClientGameTestContext context) {
		// (with Big Skies only: without it the place's wind doesn't strengthen with height, and there is nothing to land
		// from)
		if (!Shots.selected("landing") || !net.fabricmc.loader.api.FabricLoader.getInstance().isModLoaded("big_skies")) {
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
			world.getServer().runCommand("time set noon");
			world.getServer().runCommand("gamerule advance_time false");
			world.getServer().runCommand("weather clear");
			world.getServer().runOnServer(server -> row(server.overworld()));
			context.runOnClient(mc -> {
				if (!mc.gui.hud.isHidden()) {
					mc.gui.hud.toggle();
				}
			});
			tp(world, -60.0);
			context.waitFor(mc -> {
				var r = net.caffeinemc.mods.sodium.client.render.SodiumWorldRenderer.instanceNullable();
				return r != null && r.getVisibleChunkCount() > 0 && r.isTerrainRenderComplete();
			}, 1200);
			context.waitTicks(200);
			// (the wind's clock an hour in, as in a long session: the old clock-times-rate spun the faster the later)
			context.runOnClient(mc -> {
				try {
					java.lang.reflect.Field f = Wind.class.getDeclaredField("seconds");
					f.setAccessible(true);
					f.setFloat(null, 3000.0f);
				} catch (ReflectiveOperationException e) {
					throw new AssertionError(e);
				}
			});
			context.waitTicks(20);
			float ground = Wind.air().strength();

			// up, until the wind there has strengthened; then straight back down, the same look
			tp(world, 160.0);
			context.waitTicks(300);
			float high = Wind.air().strength();
			tp(world, -60.0);
			context.waitTicks(2);
			List<Path> landing = frames(context, "landing_");
			float after = Wind.air().strength();

			// a camera that never moved, in a steady wind as strong as the one up high
			context.waitTicks(200);
			Wind.set((float) Math.toDegrees(Math.atan2(-Wind.air().dirX(), Wind.air().dirZ())), high);
			context.waitTicks(60);
			List<Path> steady = frames(context, "landing_steady_");
			Wind.clear();

			double[] land = speed(landing), still = speed(steady);
			report.add(String.format(Locale.ROOT, "the wind's strength: %.3f on the ground, %.3f up at y 160, %.3f 0.6 s after landing", ground, high, after));
			report.add(String.format(Locale.ROOT, "the leaves' outline changing a tick apart, the first 0.6 s after landing: mean %.2f%%, most %.2f%% (leaves cover %.1f%% of the picture)", land[0], land[1], land[2]));
			report.add(String.format(Locale.ROOT, "the same, a camera that never moved, a steady wind of %.3f: mean %.2f%%, most %.2f%%", high, still[0], still[1]));
			Shots.write(landing.get(0).getParent().resolve("landing-results.txt"), report);
			if (!(high > ground + 0.05f) || land[2] < 1.0 || still[0] < 0.05) {
				throw new AssertionError("The scene is not as meant (is Big Skies loaded? are the leaves seen, and trembling?): " + report);
			}
			if (land[0] > still[0] * 1.25 + 0.1 || land[1] > still[1] * 1.25 + 0.3) {
				throw new AssertionError("The plants move faster after landing than in a steady wind as strong: " + report);
			}
		}
	}

	private static void tp(TestSingleplayerContext world, double feet) {
		world.getServer().runCommand("tp @a " + String.format(Locale.ROOT, EYE, X0 + 0.5, feet, Z0 + 3.5));
	}

	private static List<Path> frames(ClientGameTestContext context, String name) {
		List<Path> out = new ArrayList<>();
		for (int k = 0; k < 13; k++) {
			if (k > 0) {
				context.waitTicks(1);
			}
			out.add(Shots.shot(context, name + k));
		}
		return out;
	}

	/**
	 * Blocks of oak leaves at x -4, 0, 4 (on dirt, at the flat world's grass top, y -60; kept, so they never decay) and
	 * a white (quartz) wall two blocks behind them (z -2), from y -61 to -56 and 21 wide. The camera at z 3.5 looks
	 * north.
	 */
	private static void row(ServerLevel level) {
		for (int x = -10; x <= 10; x++) {
			for (int y = -61; y <= -56; y++) {
				level.setBlock(new BlockPos(X0 + x, y, Z0 - 2), Blocks.QUARTZ_BLOCK.defaultBlockState(), Block.UPDATE_CLIENTS);
			}
			for (int z = -1; z <= 4; z++) {
				level.setBlock(new BlockPos(X0 + x, -61, Z0 + z), Blocks.DIRT.defaultBlockState(), Block.UPDATE_CLIENTS);
				level.setBlock(new BlockPos(X0 + x, -60, Z0 + z), Blocks.AIR.defaultBlockState(), Block.UPDATE_CLIENTS);
			}
		}
		for (int x = -4; x <= 4; x += 4) {
			level.setBlock(new BlockPos(X0 + x, -60, Z0),
					Blocks.OAK_LEAVES.defaultBlockState().setValue(net.minecraft.world.level.block.LeavesBlock.PERSISTENT, true), Block.UPDATE_CLIENTS);
		}
	}

	/** A leaf pixel: greener than it is red or blue (the wall is white, the dirt brown). */
	private static boolean plant(int c) {
		int r = c >> 16 & 255, g = c >> 8 & 255, b = c & 255;
		return g > r + 12 && g > b + 12;
	}

	/**
	 * How much the leaves move: the mean and the most, frame to next frame, of the share (percent) of their pixels that
	 * are leaf in one frame and not the next or the other way round; and the share of the picture they cover.
	 */
	private static double[] speed(List<Path> paths) {
		List<boolean[]> masks = new ArrayList<>();
		for (Path p : paths) {
			BufferedImage im = Shots.read(p);
			int w = im.getWidth(), h = im.getHeight();
			boolean[] m = new boolean[w * h];
			for (int y = 0; y < h; y++) {
				for (int x = 0; x < w; x++) {
					m[y * w + x] = plant(im.getRGB(x, y));
				}
			}
			masks.add(m);
		}
		double sum = 0, most = 0, cover = 0;
		for (int k = 0; k + 1 < masks.size(); k++) {
			boolean[] a = masks.get(k), b = masks.get(k + 1);
			int changed = 0, leaf = 0;
			for (int i = 0; i < a.length; i++) {
				changed += a[i] != b[i] ? 1 : 0;
				leaf += a[i] ? 1 : 0;
			}
			double d = 100.0 * changed / Math.max(leaf, 1);
			sum += d;
			most = Math.max(most, d);
			cover += 100.0 * leaf / a.length;
		}
		int n = masks.size() - 1;
		return new double[] {sum / n, most, cover / n};
	}
}
