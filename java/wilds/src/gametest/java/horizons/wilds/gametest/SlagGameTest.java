package horizons.wilds.gametest;

import horizons.wilds.client.FrameStats;
import horizons.wilds.client.WildsClient;
import horizons.wilds.client.render.MotesPass;
import horizons.wilds.client.render.PassTimer;
import horizons.wilds.client.render.Render;
import horizons.wilds.client.render.SlagPass;
import horizons.wilds.client.render.WorldDrawn;
import horizons.wilds.client.slag.SlagMaps;
import horizons.wilds.slag.Slag;
import java.awt.image.BufferedImage;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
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
 * The slag in the real game (slag.rs, slag.wgsl and render.rs's slag pass ported: {@code Slag}, {@code SlagPass},
 * {@code SlagMaps}), in a flat world (grass at y -61): a cave of stone roofed over the camera, and in its floor
 * two lava streams the same in every way (three wide, two deep, banked by smooth basalt, welling up at a magma
 * fissure), in a plains biome (no copper caves' biome, as in James's RC3 save):
 *
 * <ul>
 *   <li>the stream on the camera's right (x -8) has aged waxed copper (a copper cave's machine) beside it: slag, by
 *   the 1.0.1 fix's rule;</li>
 *   <li>the one on its left (x +8) has none within 12 blocks: the game's own lava.</li>
 * </ul>
 *
 * The map made round the player is checked (the right stream in it, the left not), then screenshots with the slag on
 * and off ({@code SlagPass.setOn}) in the same tick (so the game's own lava looks the same in both), and one a second
 * later, the water's look on as in play (and once off, to show it draws nothing on the lava); the share of each half of the picture the slag changed; the colours
 * it drew (glowing seams, dark crust); the passes' GPU time with it on and off.
 *
 * <p>Run (opens a game window): {@code gradlew :wilds:runClientGameTest -PwildsTests=slag}. Screenshots and
 * {@code slag-results.txt} land in {@code build/run/clientGameTest/screenshots}.
 */
public final class SlagGameTest implements FabricClientGameTest {
	/** The streams' x (the copper one, the plain one), their z, the lava's top block. */
	private static final int COPPER_X = -8, PLAIN_X = 8, Z0 = 4, Z1 = 20, LAVA_Y = -61;

	@Override
	public void runTest(ClientGameTestContext context) {
		if (!Shots.selected("slag")) {
			return;
		}
		// (the motes off: they drift between the screenshots, and these measure only what the slag changes; the water's
		// look on, as in play: with the far map made (WaterMaps), it no longer takes a lava top for the game's water,
		// which is checked below, `slag_water_look_off`)
		MotesPass.setOn(false);
		// (the undergrowth off: it sways between the screenshots; FloraGameTest measures it)
		horizons.wilds.client.render.FloraPass.setOn(false);
		horizons.wilds.client.render.WaterLook.setOn(true);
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
			world.getServer().runCommand("time set 6000");
			world.getServer().runOnServer(server -> build(server.overworld()));
			context.runOnClient(mc -> {
				if (!mc.gui.hud.isHidden()) {
					mc.gui.hud.toggle();
				}
			});
			WildsClient.settings(st -> st.look = true);
			SlagPass.setOn(true);
			double x = 0.5, y = -58.2, z = -1.5;
			float yaw = 0, pitch = 30;
			world.getServer().runCommand(String.format(Locale.ROOT, "tp @a %.2f %.2f %.2f %.1f %.1f", x, y, z, yaw, pitch));
			context.waitTicks(20);
			context.waitFor(mc -> {
				var r = net.caffeinemc.mods.sodium.client.render.SodiumWorldRenderer.instanceNullable();
				return r != null && r.getVisibleChunkCount() > 0 && r.isTerrainRenderComplete();
			}, 1200);
			// (the land read under the roof, the place deep in a cave, the slag's map made from the blocks as they are now)
			context.waitFor(mc -> WildsClient.wilds().env.under > 0.3f, 2400);
			long before = SlagMaps.made();
			context.waitFor(mc -> SlagMaps.made() >= before + 2 && SlagMaps.slag() != null, 600);
			context.waitTicks(20);
			report.add("== camera " + x + " " + y + " " + z + ", yaw " + yaw + ", pitch " + pitch);

			// the map: the copper stream in it, whole, drifting away from its fissure; the plain one not
			int[] copperCols = {0}, plainCols = {0}, way = {0};
			String[] about = new String[1];
			context.runOnClient(mc -> {
				Slag.SlagMap map = SlagMaps.slag();
				for (int cz = Z0; cz <= Z1; cz++) {
					for (int dx = -1; dx <= 1; dx++) {
						float[] c = map.at(COPPER_X + dx, cz);
						if (c != null && c[0] > Slag.NONE) {
							copperCols[0]++;
							if (c[2] > 0.9f) {
								way[0]++;
							}
						}
						float[] p = map.at(PLAIN_X + dx, cz);
						if (p != null && p[0] > Slag.NONE) {
							plainCols[0]++;
						}
					}
				}
				about[0] = String.format(Locale.ROOT, "map: %d columns of slag (origin %s); the copper stream %d of %d (%d drifting north, away from its fissure), "
								+ "the plain one %d; its middle column %s; place: under %.2f, slag heard %.2f",
						map.count, Arrays.toString(map.origin), copperCols[0], 3 * (Z1 - Z0 + 1), way[0], plainCols[0],
						Arrays.toString(map.at(COPPER_X, 12)), WildsClient.wilds().env.under, WildsClient.wilds().env.slag);
			});
			report.add(about[0]);
			int columns = 3 * (Z1 - Z0 + 1);
			if (copperCols[0] != columns) {
				failures.add("the copper stream is not all slag in the map: " + copperCols[0] + " of " + columns);
			}
			if (plainCols[0] != 0) {
				failures.add("the plain stream is in the map: " + plainCols[0]);
			}
			if (way[0] < columns * 3 / 4) {
				failures.add("the crust does not drift away from the fissure: " + way[0] + " of " + columns);
			}

			// the pictures: on, then off in the same tick (the game ticks only when the test waits, so the game's own
			// lava is the same in both), off again 40 ticks on (the game's own change), on a second on
			Path on = Shots.shot(context, "slag_on");
			SlagPass.setOn(false);
			Path off = Shots.shot(context, "slag_off");
			context.waitTicks(40);
			Path off2 = Shots.shot(context, "slag_off_again");
			SlagPass.setOn(true);
			context.waitTicks(20);
			Path later = Shots.shot(context, "slag_on_later");
			// (the water's look's own pass off, in the same tick: what it drew over the plain lava, if anything)
			horizons.wilds.client.render.WaterLook.setOn(false);
			Path unlooked = Shots.shot(context, "slag_water_look_off");
			horizons.wilds.client.render.WaterLook.setOn(true);


			int w = Shots.W;
			boolean[] right = new boolean[w * Shots.H], left = new boolean[w * Shots.H];
			for (int k = 0; k < right.length; k++) {
				right[k] = k % w >= w / 2;
				left[k] = k % w < w / 2;
			}
			double copperHalf = Shots.diff(on, off, right), plainHalf = Shots.diff(on, off, left);
			double lookOnLava = Shots.diff(later, unlooked, left);
			double blueOnLava = blueOnLava(later, unlooked, left);
			double plainOwn = Shots.diff(off, off2, left), copperOwn = Shots.diff(off, off2, right);
			double moving = Shots.diff(on, later, right);
			int[] colours = colours(on, off);
			report.add(String.format(Locale.ROOT, "changed by the slag (on vs off): right half (the copper stream) %.2f%%, left half (the plain stream) %.3f%%",
					copperHalf, plainHalf));
			report.add(String.format(Locale.ROOT, "the game's own change 40 ticks on (off vs off): right %.3f%%, left %.3f%%; the slag a second on (on vs on, right): %.2f%%",
					copperOwn, plainOwn, moving));
			report.add(String.format(Locale.ROOT, "the water's look's own pass (with the far map): the left half (the plain lava) changed %.3f%% by it (on vs off: "
					+ "the lava's own texture moving between the frames), %.3f%% of it turned blue", lookOnLava, blueOnLava));
			report.add("of the pixels the slag drew: " + colours[0] + " glowing seam, " + colours[1] + " dark crust, of " + colours[2]);
			for (boolean slagOn : new boolean[]{false, true, false, true}) {
				SlagPass.setOn(slagOn);
				context.waitTicks(10);
				FrameStats.reset();
				PassTimer.reset();
				context.waitTicks(120);
				double[] s = FrameStats.summary();
				report.add(String.format(Locale.ROOT, "frame time, slag %s: mean %.3f ms, p95 %.3f ms over %d frames; Wilds' passes: %s",
						slagOn ? "on " : "off", s[0], s[1], (int) s[2], PassTimer.summary()));
			}
			SlagPass.setOn(true);
			// a closer look, from beside the copper stream, its machine across it
			world.getServer().runCommand("tp @a -3.5 -58.8 9.5 90 40");
			context.waitTicks(40);
			Shots.shot(context, "slag_close");
			context.waitTicks(20);
			Shots.shot(context, "slag_close_later");
			report.add("passes ran " + WorldDrawn.frames() + " frames, the slag in " + SlagPass.framesDrawn() + "; broken: " + WorldDrawn.broken());

			if (!(copperHalf > 3.0)) {
				failures.add(String.format(Locale.ROOT, "the slag changed only %.2f%% of the copper stream's half", copperHalf));
			}
			if (plainHalf > 0.05) {
				failures.add(String.format(Locale.ROOT, "the plain lava's half changed %.3f%% (the game's own: %.3f%%)", plainHalf, plainOwn));
			}
			if (blueOnLava > 0.01) {
				failures.add(String.format(Locale.ROOT, "the water's look drew water on the plain lava: %.3f%% of its half turned blue", blueOnLava));
			}
			if (!(moving > 0.5)) {
				failures.add(String.format(Locale.ROOT, "the crust does not move: %.2f%%", moving));
			}
			if (colours[0] < 500 || colours[1] < 500) {
				failures.add("no glowing seams over a dark crust: " + colours[0] + " / " + colours[1]);
			}
			Shots.write(context.takeScreenshot(TestScreenshotOptions.of("slag_end").withSize(64, 36)).getParent().resolve("slag-results.txt"), report);
			if (WorldDrawn.broken() || SlagPass.framesDrawn() == 0) {
				throw new AssertionError("The slag's pass did not run: " + report);
			}
			if (!failures.isEmpty()) {
				throw new AssertionError("The slag: " + failures + "; " + report);
			}
		} finally {
			MotesPass.setOn(true);
			horizons.wilds.client.render.FloraPass.setOn(true);
			SlagPass.setOn(true);
			horizons.wilds.client.render.WaterLook.setOn(true);
		}
	}

	/** The share (percent) of {@code mask}'s pixels warm (lava) without the look and blue (water) with it. */
	private static double blueOnLava(Path with, Path without, boolean[] mask) {
		BufferedImage a = Shots.read(with), b = Shots.read(without);
		int w = a.getWidth(), blue = 0, all = 0;
		for (int k = 0; k < mask.length; k++) {
			if (!mask[k]) {
				continue;
			}
			all++;
			int p = a.getRGB(k % w, k / w), q = b.getRGB(k % w, k / w);
			boolean warm = (q >> 16 & 255) > (q & 255) + 40;
			boolean cold = (p & 255) > (p >> 16 & 255) + 10;
			if (warm && cold) {
				blue++;
			}
		}
		return all == 0 ? 0 : 100.0 * blue / all;
	}

	/** Of the pixels that differ between {@code with} and {@code without}: glowing seams (bright orange), dark crust, all. */
	private static int[] colours(Path with, Path without) {
		BufferedImage a = Shots.read(with), b = Shots.read(without);
		int glow = 0, crust = 0, all = 0;
		for (int y = 0; y < a.getHeight(); y++) {
			for (int x = 0; x < a.getWidth(); x++) {
				int c = a.getRGB(x, y);
				if (Shots.delta(c, b.getRGB(x, y)) <= 24) {
					continue;
				}
				all++;
				int r = c >> 16 & 255, g = c >> 8 & 255, bl = c & 255;
				if (r > 200 && r > g * 1.2 && g > bl) {
					glow++;
				} else if (r + g + bl < 150) {
					crust++;
				}
			}
		}
		return new int[]{glow, crust, all};
	}

	/** A block's default state by its id path (26.4 keeps the copper blocks in collections). */
	private static BlockState named(String path) {
		Block b = net.minecraft.core.registries.BuiltInRegistries.BLOCK.getValue(net.minecraft.resources.Identifier.withDefaultNamespace(path));
		if (b == Blocks.AIR) {
			throw new IllegalStateException("no block " + path);
		}
		return b.defaultBlockState();
	}

	private static void set(ServerLevel level, int x, int y, int z, BlockState state) {
		level.setBlock(new BlockPos(x, y, z), state, Block.UPDATE_CLIENTS);
	}

	/**
	 * The cave: a stone roof (y -50 to -47) and walls round x and z -30 to 30 over the flat world's grass; in its
	 * floor the two streams, and the copper beside the first.
	 */
	private static void build(ServerLevel level) {
		BlockState stone = Blocks.STONE.defaultBlockState();
		for (int x = -30; x <= 30; x++) {
			for (int z = -30; z <= 30; z++) {
				for (int y = -50; y <= -47; y++) {
					set(level, x, y, z, stone);
				}
				if (Math.abs(x) == 30 || Math.abs(z) == 30) {
					for (int y = -60; y <= -51; y++) {
						set(level, x, y, z, stone);
					}
				}
			}
		}
		stream(level, COPPER_X);
		stream(level, PLAIN_X);
		// a copper cave's machine: aged waxed copper (oxidized, a weathered bulb on it) standing on the floor 5 blocks off the
		// copper stream
		set(level, COPPER_X - 5, -60, 10, named("waxed_oxidized_copper"));
		set(level, COPPER_X - 5, -59, 10, named("waxed_weathered_copper_bulb"));
	}

	/** A stream three wide along z from Z0 to Z1, two deep, its top at LAVA_Y, banked by smooth basalt, a magma fissure at its head. */
	private static void stream(ServerLevel level, int cx) {
		for (int z = Z0; z <= Z1; z++) {
			for (int dx = -1; dx <= 1; dx++) {
				set(level, cx + dx, LAVA_Y, z, Blocks.LAVA.defaultBlockState());
				set(level, cx + dx, LAVA_Y - 1, z, Blocks.LAVA.defaultBlockState());
			}
			set(level, cx - 2, LAVA_Y, z, Blocks.SMOOTH_BASALT.defaultBlockState());
			set(level, cx + 2, LAVA_Y, z, Blocks.SMOOTH_BASALT.defaultBlockState());
		}
		set(level, cx, LAVA_Y, Z0 - 1, Blocks.MAGMA_BLOCK.defaultBlockState());
	}
}
