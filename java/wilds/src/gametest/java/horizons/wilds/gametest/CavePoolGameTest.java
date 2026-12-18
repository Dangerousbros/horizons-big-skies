package horizons.wilds.gametest;

import horizons.wilds.client.WaterMaps;
import horizons.wilds.client.WildsClient;
import horizons.wilds.client.render.Render;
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
 * RC2 (James, an oasis cave): a pool under the land drawn in hard, blocky patches, pale and dark, along the block
 * grid, its shallows near white. As that pool is (read from his save): three deep, its bed pale sandstone round its
 * rim and dark mud in its middle, the edge between them ragged block by block; here in a stone chamber lit by
 * glowstone in its roof, a shaft open to the sky over its far end (his was partly under one: how far in a cave each
 * column of it is runs from 0 under the shaft to 1 under the roof). Seen from its edge, looking down across it, with
 * Wilds' water on, and off (neither its look nor its waves' surface: the game's own water).
 *
 * <p>Scores of the pool's surface: its patchiness (how much its light, blurred over a block's width so the texture's
 * grain is gone, varies), its light and its colour (saturation). With Wilds' water on: a fifth less patchy than the
 * game's clear water (which shows its bed block by block), no brighter, and its colour at least 0.65 of the game's
 * (calmer, not grey).
 *
 * <p>Run: {@code gradlew :wilds:runClientGameTest -PwildsTests=cavepool}.
 */
public final class CavePoolGameTest implements FabricClientGameTest {
	/** The chamber's floor (the flat world's grass top is -61): its pool's surface block at -61. */
	private static final int X0 = 300, Z0 = 0;
	/** RC4: the twin chamber, in a cave's biome (minecraft:lush_caves, by /fillbiome). */
	private static final int X1 = 360;
	/** The camera: its pitch, its field of view, its eye (spectator's, 1.62 over the feet at -59) and the pool's surface. */
	private static final double PITCH = 38.0, FOV = 70.0, EYE = -59.0 + 1.62, SURFACE = -61.0 + 8.0 / 9.0;

	@Override
	public void runTest(ClientGameTestContext context) {
		if (!Shots.selected("cavepool")) {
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
			world.getServer().runOnServer(server -> {
				chamber(server.overworld(), X0);
				chamber(server.overworld(), X1);
			});
			context.runOnClient(mc -> {
				if (!mc.gui.hud.isHidden()) {
					mc.gui.hud.toggle();
				}
				mc.options.fov().set((int) FOV);
				mc.options.fovEffectScale().set(0.0);
			});
			double[] plain = scene(context, world, X0, "cavepool", report);
			double[] caved = scene(context, world, X1, "cavepool_cave_biome", report);
			Shots.write(context.takeScreenshot(net.fabricmc.fabric.api.client.gametest.v1.screenshot.TestScreenshotOptions.of("cavepool_end").withSize(64, 36)).getParent().resolve("cavepool-results.txt"), report);
			List<String> failures = new ArrayList<>();
			for (double[] s : new double[][] {plain, caved}) {
				if (s[0] > s[3] * 0.8 || s[1] > s[4] * 1.05 || s[2] < s[5] * 0.65) {
					failures.add("a cave pool is patchier, brighter or greyer than the game's water");
				}
			}
			// (RC4, RC5: one look to the pool, in a cave's biome or not, the shaft's sky over part of it: no change of
			// look inside it, and no edge in the picture where the shaft's sky ends)
			for (double[] s : new double[][] {plain, caved}) {
				if (s[7] > 0) {
					failures.add(String.format(Locale.ROOT, "the pool has two looks: %.0f changes of look inside it", s[7]));
				}
				if (s[6] > 12.0) {
					failures.add(String.format(Locale.ROOT, "the pool has an edge under the shaft (%.1f)", s[6]));
				}
			}
			if (!failures.isEmpty()) {
				throw new AssertionError(failures + ": " + report);
			}
		}
	}

	/**
	 * The chamber at x0, seen from its pool's west edge: the map's caves along its middle, frames with Wilds' water on
	 * and off, and their scores ({@link #scores}, on then off), and with it on the step in the surface's colour
	 * between half-block bins of x along the pool's middle, across where the shaft over it ends ({@link #edge}).
	 */
	private static double[] scene(ClientGameTestContext context, TestSingleplayerContext world, int x0, String name, List<String> report) {
		report.add("== " + name + " (x " + x0 + ")");
		// from the pool's west edge, the eye 2.6 over its surface, looking east and down across it
		world.getServer().runCommand(String.format(Locale.ROOT, "tp @a %.2f %.2f %.2f %.1f %.1f", x0 - 8.5, -59.0, Z0 + 0.5, -90.0, PITCH));
		context.waitTicks(20);
		if (x0 == X1) {
			// (RC4: the twin chamber's biome a cave's, as an oasis cave's is; its chunks loaded round the camera now)
			world.getServer().runCommand(String.format(Locale.ROOT, "fillbiome %d -64 %d %d -48 %d minecraft:lush_caves",
					X1 - 16, Z0 - 16, X1 + 16, Z0 + 16));
			context.waitTicks(20);
		}
		context.waitFor(mc -> {
			var r = net.caffeinemc.mods.sodium.client.render.SodiumWorldRenderer.instanceNullable();
			return r != null && r.getVisibleChunkCount() > 0 && r.isTerrainRenderComplete();
		}, 1200);
		context.waitTicks(60);
		context.waitFor(mc -> Render.FRAME.water != null && !WaterMaps.busy(), 600);
		context.waitTicks(80);
		context.waitFor(mc -> !WaterMaps.busy(), 600);
		Water.WaterMap made = Render.FRAME.water;
		String biome = context.computeOnClient(mc -> String.valueOf(mc.level.registryAccess()
				.lookupOrThrow(net.minecraft.core.registries.Registries.BIOME).getKey(mc.level.getBiome(new net.minecraft.core.BlockPos(x0 + 5, -61, Z0)).value())));
		report.add("the biome at the pool, as the game has it: " + biome);
		report.add("map: " + WaterMaps.describe(made, WaterMaps.coverage()));
		// (how far in a cave the map has the pool, column by column along its middle, west to east: d's fourth, its
		// top's 0-31 of 31, as cave_of reads it; and over 1024 a cave pool's block)
		StringBuilder caves = new StringBuilder("how far in a cave, along the pool's middle (x -7 to 7):");
		for (int x = -7; x <= 7; x++) {
			int i = x0 + x - made.origin[0], j = Z0 - made.origin[1];
			if (i < 0 || j < 0 || i >= Water.SIDE || j >= Water.SIDE) {
				caves.append(" ?");
				continue;
			}
			float v = made.d[(j * Water.SIDE + i) * 4 + 3];
			float low = v - 1024.0f * (float) Math.floor(v / 1024.0f + 0.0001f);
			caves.append(String.format(Locale.ROOT, " %.2f%s", (low - 32.0f * (float) Math.floor(low / 32.0f + 0.001f)) / 31.0f, v >= 1024.0f ? "p" : ""));
		}
		report.add(caves.toString());
		// (RC5: one look to one body of water. Of the pool's map water, the pairs of columns side by side whose caves
		// differ, the cave's look on one and the open sky's on the other)
		int changes = 0, columns = 0;
		for (int z = Z0 - 12; z <= Z0 + 12; z++) {
			for (int x = x0 - 12; x <= x0 + 12; x++) {
				float here = caveOf(made, x, z);
				if (Float.isNaN(here)) {
					continue;
				}
				columns++;
				for (int[] dd : new int[][] {{1, 0}, {0, 1}}) {
					float there = caveOf(made, x + dd[0], z + dd[1]);
					if (!Float.isNaN(there) && Math.abs(there - here) > 0.25f) {
						changes++;
					}
				}
			}
		}
		report.add(String.format(Locale.ROOT, "look changes inside the pool (neighbouring columns of its water whose caves differ by over a quarter): %d, of %d columns", changes, columns));

		Path on = Shots.shot(context, name + "_on");
		// (the game's own water: neither the look nor the waves' surface over it)
		WildsClient.settings(s -> {
			s.look = false;
			s.waves = false;
		});
		context.waitTicks(5);
		Path off = Shots.shot(context, name + "_off");
		WildsClient.settings(s -> {
			s.look = true;
			s.waves = true;
		});
		context.waitTicks(5);

		BufferedImage a = Shots.read(on), b = Shots.read(off);
		// the pool's surface: the middle of the picture, where it lies (checked by eye against the frames)
		int w = a.getWidth(), h = a.getHeight();
		int x0p = (int) (w * 0.25), x1p = (int) (w * 0.75), y0 = (int) (h * 0.32), y1 = (int) (h * 0.70);
		double[] sa = scores(a, x0p, x1p, y0, y1), sb = scores(b, x0p, x1p, y0, y1);
		report.add(String.format(Locale.ROOT, "the pool's surface, look on: patchiness %.2f, light %.1f, saturation %.3f", sa[0], sa[1], sa[2]));
		report.add(String.format(Locale.ROOT, "the same, look off (the game's): patchiness %.2f, light %.1f, saturation %.3f", sb[0], sb[1], sb[2]));
		StringBuilder bins = new StringBuilder();
		double step = edge(a, bins);
		report.add(String.format(Locale.ROOT, "look on, the step across the shaft's edge (the pool at x 0.5 to 1.5 against 2.5 to 3.5; the shaft over 2 to 8): %.1f; along x -1 to 5:%s", step, bins));
		return new double[] {sa[0], sa[1], sa[2], sb[0], sb[1], sb[2], step, changes};
	}

	/** How far in a cave the map has the still water at x z (0 to 1), or NaN where it has none. */
	private static float caveOf(Water.WaterMap made, int x, int z) {
		int i = x - made.origin[0], j = z - made.origin[1];
		if (i < 0 || j < 0 || i >= Water.SIDE || j >= Water.SIDE) {
			return Float.NaN;
		}
		int k = j * Water.SIDE + i;
		if (made.b[k * 4 + 3] != Water.Kind.STILL) {
			return Float.NaN;
		}
		float v = made.d[k * 4 + 3];
		float low = v - 1024.0f * (float) Math.floor(v / 1024.0f + 0.0001f);
		return (low - 32.0f * (float) Math.floor(low / 32.0f + 0.001f)) / 31.0f;
	}

	/**
	 * The pool's surface seen through each pixel (a pinhole camera at the scene's eye, as the game's at {@link #FOV}),
	 * where it lands within 3 of the pool's middle and at x -1 to 5 (under the roof, then the shaft from 2): the mean
	 * colour in half-block bins of x, and the step (summed over r g b) across the shaft's edge.
	 */
	private static double edge(BufferedImage img, StringBuilder bins) {
		int w = img.getWidth(), h = img.getHeight(), count = 12;
		double[][] sum = new double[count][3];
		int[] n = new int[count];
		double t = Math.tan(Math.toRadians(FOV / 2.0)), aspect = (double) w / h, p = Math.toRadians(PITCH);
		// facing east (+x): right is +z; forward down by the pitch
		double fx = Math.cos(p), fy = -Math.sin(p), ux = Math.sin(p), uy = Math.cos(p);
		for (int py = 0; py < h; py++) {
			for (int px = 0; px < w; px++) {
				double nx = (px + 0.5) / w * 2.0 - 1.0, ny = 1.0 - (py + 0.5) / h * 2.0;
				double dx = fx + ny * t * ux, dy = fy + ny * t * uy, dz = nx * t * aspect;
				if (dy >= -1e-4) {
					continue;
				}
				double s = (SURFACE - EYE) / dy;
				double x = -8.5 + s * dx, z = 0.5 + s * dz;
				int bin = (int) Math.floor((x + 1.0) * 2.0);
				if (Math.abs(z - 0.5) > 3.0 || bin < 0 || bin >= count) {
					continue;
				}
				int c = img.getRGB(px, py);
				sum[bin][0] += c >> 16 & 255;
				sum[bin][1] += c >> 8 & 255;
				sum[bin][2] += c & 255;
				n[bin]++;
			}
		}
		for (int bin = 0; bin < count; bin++) {
			if (n[bin] > 0 && bin % 2 == 0) {
				bins.append(String.format(Locale.ROOT, " %d:(%.0f %.0f %.0f)", bin / 2 - 1, sum[bin][0] / n[bin], sum[bin][1] / n[bin], sum[bin][2] / n[bin]));
			}
		}
		// (the step across the shaft's edge at x 2: the pool from x 0.5 to 1.5, under the roof, against 2.5 to 3.5,
		// under the shaft)
		double[] under = new double[3], open = new double[3];
		int nu = 0, no = 0;
		for (int k = 0; k < 3; k++) {
			under[k] = sum[3][k] + sum[4][k];
			open[k] = sum[7][k] + sum[8][k];
		}
		nu = n[3] + n[4];
		no = n[7] + n[8];
		double step = 0.0;
		for (int k = 0; k < 3; k++) {
			step += Math.abs(under[k] / Math.max(nu, 1) - open[k] / Math.max(no, 1));
		}
		return step;
	}

	/**
	 * Over the box: how patchy its light is (the deviation of its light blurred over 9 by 9 pixels, about a block's
	 * width here), its mean light (0-255) and its mean saturation ((max - min) / max).
	 */
	private static double[] scores(BufferedImage im, int x0, int x1, int y0, int y1) {
		int w = x1 - x0, h = y1 - y0;
		double[] l = new double[w * h];
		double sum = 0, sat = 0;
		for (int y = 0; y < h; y++) {
			for (int x = 0; x < w; x++) {
				int c = im.getRGB(x0 + x, y0 + y);
				l[y * w + x] = luma(c);
				sum += l[y * w + x];
				int r = c >> 16 & 255, g = c >> 8 & 255, bl = c & 255;
				int hi = Math.max(r, Math.max(g, bl)), lo = Math.min(r, Math.min(g, bl));
				sat += hi == 0 ? 0 : (hi - lo) / (double) hi;
			}
		}
		double s1 = 0, s2 = 0;
		int n = 0;
		for (int y = 4; y < h - 4; y++) {
			for (int x = 4; x < w - 4; x++) {
				double m = 0;
				for (int j = -4; j <= 4; j++) {
					for (int i = -4; i <= 4; i++) {
						m += l[(y + j) * w + x + i];
					}
				}
				m /= 81;
				s1 += m;
				s2 += m * m;
				n++;
			}
		}
		double mean = s1 / n;
		return new double[] {Math.sqrt(Math.max(s2 / n - mean * mean, 0)), sum / (w * h), sat / (w * h)};
	}

	private static double luma(int p) {
		return 0.2126 * (p >> 16 & 255) + 0.7152 * (p >> 8 & 255) + 0.0722 * (p & 255);
	}

	/**
	 * A stone chamber 23 by 15 and 6 high on the flat world (floor at -61, roof at -55), glowstone in its roof and a
	 * shaft 7 by 7 open to the sky in it over the pool's east end; in its floor a pool 15 by 11, three deep (its
	 * surface block at -61), its bed (at -64) pale sandstone round its rim, dark mud in its ragged middle.
	 */
	private static void chamber(ServerLevel level, int x0) {
		BlockState stone = Blocks.STONE.defaultBlockState(), air = Blocks.AIR.defaultBlockState();
		for (int x = -11; x <= 11; x++) {
			for (int z = -7; z <= 7; z++) {
				boolean wall = Math.abs(x) == 11 || Math.abs(z) == 7;
				for (int y = -64; y <= -55; y++) {
					BlockState s;
					if (y == -55 && x >= 2 && x <= 8 && Math.abs(z) <= 3) {
						// (a shaft open to the sky over the pool's east end, as over James's)
						s = air;
					} else if (y == -55) {
						s = (x % 4 == 0 && z % 4 == 0) ? Blocks.GLOWSTONE.defaultBlockState() : stone;
					} else if (wall || y <= -63) {
						s = stone;
					} else if (y >= -60) {
						s = air;
					} else {
						s = stone;
					}
					set(level, x0, x, y, z, s);
				}
			}
		}
		// the pool: x -7..7, z -5..5
		for (int x = -7; x <= 7; x++) {
			for (int z = -5; z <= 5; z++) {
				// (its middle's mud, its edge ragged block by block)
				int r = Math.floorMod(x * 734287 + z * 912931, 7);
				boolean middle = Math.abs(x) + (r < 2 ? 1 : 0) <= 4 && Math.abs(z) + (r > 4 ? 1 : 0) <= 3;
				set(level, x0, x, -64, z, (middle ? Blocks.MUD : Blocks.SANDSTONE).defaultBlockState());
				for (int y = -63; y <= -61; y++) {
					set(level, x0, x, y, z, Blocks.WATER.defaultBlockState());
				}
			}
		}
	}

	private static void set(ServerLevel level, int x0, int x, int y, int z, BlockState s) {
		level.setBlock(new BlockPos(x0 + x, y, Z0 + z), s, Block.UPDATE_CLIENTS);
	}
}
