package horizons.wilds.gametest;

import horizons.ranges.map.Column;
import horizons.wilds.client.WaterMaps;
import horizons.wilds.client.WildsClient;
import horizons.wilds.client.render.Render;
import horizons.wilds.water.Water;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.gui.screens.worldselection.WorldCreationUiState;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;

/**
 * RC3 (James): a river by spawn with foam on its banks and no flow at all (24 81 39, ranges:riverwood). Ranges' map
 * has a current there (0.66 blocks a second, west by south) and its senses' lattice carries it. This makes a Ranges
 * world of James's seed, stands where he stood and at other rivers by spawn and further off, and counts, of the
 * columns round each that Ranges' map has as a stream (wet, a channel, a current), how many Wilds' water map draws as
 * running water. Each place must have most of them running.
 *
 * <p>Needs Ranges: {@code gradlew :wilds:runClientGameTest -PwildsTests=rivers -PwildsWithRanges}.
 */
public final class RangesRiversGameTest implements FabricClientGameTest {
	private static final long SEED = -6103709017890052448L;
	/** James's (first) and others: by spawn, then a long way off. */
	private static final int[][] PLACES = places();

	/** (-Dwilds.riversAt=x,z: one place only) */
	private static int[][] places() {
		String one = System.getProperty("wilds.riversAt");
		if (one != null && !one.isBlank()) {
			String[] xz = one.split(",");
			return new int[][] {{Integer.parseInt(xz[0].trim()), Integer.parseInt(xz[1].trim())}};
		}
		return new int[][] {{24, 39}, {-20, 77}, {40, -69}, {-62, 231}, {-1660, 842}, {-1360, 600}};
	}

	@Override
	public void runTest(ClientGameTestContext context) {
		if (!Shots.selected("rivers") || !FabricLoader.getInstance().isModLoaded("ranges")) {
			return;
		}
		horizons.wilds.client.render.MotesPass.setOn(false);
		horizons.wilds.client.render.FloraPass.setOn(false);
		List<String> report = new ArrayList<>();
		List<String> failures = new ArrayList<>();
		context.runOnClient(mc -> {
			mc.options.renderDistance().set(8);
			mc.options.enableVsync().set(false);
			mc.options.framerateLimit().set(260);
		});
		try (TestSingleplayerContext world = context.worldBuilder().setUseConsistentSettings(false)
				.adjustSettings(ui -> preset(ui)).create()) {
			world.getServer().runCommand("gamemode spectator @a");
			world.getServer().runCommand("time set noon");
			world.getServer().runCommand("gamerule advance_time false");
			world.getServer().runCommand("weather clear");
			context.runOnClient(mc -> {
				if (!mc.gui.hud.isHidden()) {
					mc.gui.hud.toggle();
				}
			});
			horizons.ranges.map.World map = horizons.ranges.map.World.of(SEED);
			Path first = null;
			for (int[] p : PLACES) {
				int x = p[0], z = p[1];
				// (his look: from the bank, west and down)
				Column here = map.cachedColumn(x, z);
				world.getServer().runCommand(String.format(Locale.ROOT, "tp @a %.1f %.1f %.1f 61 45", x + 0.5, here.water + 2.0, z + 0.5));
				context.waitTicks(40);
				context.waitFor(mc -> {
					var r = net.caffeinemc.mods.sodium.client.render.SodiumWorldRenderer.instanceNullable();
					return r != null && r.getVisibleChunkCount() > 0 && r.isTerrainRenderComplete();
				}, 2400);
				// (the senses heard and a map built with them: give it time, as a player standing there would)
				context.waitTicks(200);
				context.waitFor(mc -> Render.FRAME.water != null && !WaterMaps.busy(), 1200);
				context.waitTicks(100);
				context.waitFor(mc -> !WaterMaps.busy(), 1200);
				Water.WaterMap m = Render.FRAME.water;
				int stream = 0, running = 0, still = 0;
				for (int dz = -16; dz <= 16; dz++) {
					for (int dx = -16; dx <= 16; dx++) {
						Column c = map.cachedColumn(x + dx, z + dz);
						boolean wet = c.water > Column.DRY && (c.water > c.ground + 0.5f || c.bottom > Column.DRY && c.bottom < c.water - 0.5f);
						if (!wet || c.channel == -1 || c.toSea <= 0.0f || Math.hypot(c.currentX, c.currentZ) < 0.05) {
							continue;
						}
						int i = x + dx - m.origin[0], j = z + dz - m.origin[1];
						if (i < 0 || j < 0 || i >= Water.SIDE || j >= Water.SIDE) {
							continue;
						}
						stream++;
						float kind = m.b[(j * Water.SIDE + i) * 4 + 3];
						if (kind == Water.Kind.RUNNING) {
							running++;
						} else if (kind == Water.Kind.STILL) {
							still++;
						}
					}
				}
				float[] heard = WildsClient.wilds().currents.at(x + 0.5, z + 0.5);
				String line = String.format(Locale.ROOT,
						"%d %d (y %.0f, Ranges' current %.2f %.2f): of %d stream columns within 16 blocks, Wilds' map has %d running, %d still; current heard there: %s; points heard: %d",
						x, z, here.water, here.currentX, here.currentZ, stream, running, still,
						heard == null ? "none" : String.format(Locale.ROOT, "%.2f %.2f", heard[0], heard[1]), WildsClient.wilds().currents.size());
				report.add(line);
				// how plainly it runs, as RiverMeasure scores it: a plain frame (the look and waves off) finds the
				// water; four frames 0.4 s apart: the streaks' spread of light, and the share of the water changing by
				// more than 12 levels in 0.4 s (plain to the eye)
				WildsClient.settings(s -> {
					s.look = false;
					s.waves = false;
				});
				context.waitTicks(4);
				Path plain = Shots.shot(context, String.format(Locale.ROOT, "rivers_%d_%d_plain", x, z));
				WildsClient.settings(s -> {
					s.look = true;
					s.waves = true;
				});
				context.waitTicks(4);
				Path[] frames = new Path[4];
				for (int k = 0; k < 4; k++) {
					if (k > 0) {
						context.waitTicks(8);
					}
					frames[k] = Shots.shot(context, String.format(Locale.ROOT, "rivers_%d_%d_%d", x, z, k));
				}
				if (first == null) {
					first = frames[0];
				}
				double[] flow = flow(plain, frames);
				line = String.format(Locale.ROOT, "  water %.0f px; light mean %.1f, spread %.3f of the mean; in 0.4 s %.1f%% of it changes by more than 12",
						flow[0], flow[1], flow[2], flow[3]);
				report.add(line);
				if (stream < 8) {
					failures.add(x + " " + z + ": too few stream columns to judge (" + stream + ")");
				} else if (running < stream * 0.8) {
					failures.add(String.format(Locale.ROOT, "%d %d: only %d of %d stream columns running", x, z, running, stream));
				}
				if (flow[0] > 2000 && flow[3] < MOVING) {
					failures.add(String.format(Locale.ROOT, "%d %d: the flow hardly shows (%.1f%% of the water changing in 0.4 s, under %.0f%%)", x, z, flow[3], MOVING));
				}
			}
			Shots.write(first.getParent().resolve("rivers-results.txt"), report);
			if (!failures.isEmpty()) {
				throw new AssertionError("Rivers without their flow: " + failures + "; " + report);
			}
		}
	}

	/** The share of a running river's water (%) that must change plainly (> 12 levels) in 0.4 s: its streaks moving. */
	private static final double MOVING = 15.0;

	/**
	 * RiverMeasure's scores ({@code java/wilds/tools}): the water found in the plain frame (blue and darker than the sky:
	 * b > r + 25, b > g, light under 150), foam left out; {water pixels, light mean, spread over mean, % changing > 12}.
	 */
	private static double[] flow(Path plainShot, Path[] shots) {
		java.awt.image.BufferedImage plain = Shots.read(plainShot);
		java.awt.image.BufferedImage[] f = new java.awt.image.BufferedImage[shots.length];
		for (int k = 0; k < shots.length; k++) {
			f[k] = Shots.read(shots[k]);
		}
		int w = plain.getWidth(), h = plain.getHeight();
		boolean[] water = new boolean[w * h];
		int n = 0;
		for (int y = 0; y < h; y++) {
			for (int x = 0; x < w; x++) {
				int p = plain.getRGB(x, y);
				int r = p >> 16 & 255, g = p >> 8 & 255, b = p & 255;
				int q = f[0].getRGB(x, y);
				boolean foam = (q >> 16 & 255) > 170 && (q >> 8 & 255) > 170 && (q & 255) > 170;
				if (b > r + 25 && b > g && luma(p) < 150 && !foam) {
					water[y * w + x] = true;
					n++;
				}
			}
		}
		double sum = 0, sq = 0;
		for (int i = 0; i < w * h; i++) {
			if (water[i]) {
				double l = luma(f[0].getRGB(i % w, i / w));
				sum += l;
				sq += l * l;
			}
		}
		double mean = sum / Math.max(n, 1), sd = Math.sqrt(Math.max(sq / Math.max(n, 1) - mean * mean, 0));
		double over12 = 0;
		int pairs = 0;
		for (int k = 0; k + 1 < f.length; k++) {
			for (int i = 0; i < w * h; i++) {
				if (water[i]) {
					int a = f[k].getRGB(i % w, i / w), b = f[k + 1].getRGB(i % w, i / w);
					int d = Math.max(Math.abs((a >> 16 & 255) - (b >> 16 & 255)), Math.max(Math.abs((a >> 8 & 255) - (b >> 8 & 255)), Math.abs((a & 255) - (b & 255))));
					over12 += d > 12 ? 1 : 0;
				}
			}
			pairs++;
		}
		return new double[] {n, mean, sd / Math.max(mean, 1e-6), 100.0 * over12 / Math.max((double) n * pairs, 1.0)};
	}

	private static double luma(int p) {
		return 0.2126 * (p >> 16 & 255) + 0.7152 * (p >> 8 & 255) + 0.0722 * (p & 255);
	}

	/** Create World: James's seed, the Ranges world type. */
	private static void preset(WorldCreationUiState ui) {
		ui.setSeed(Long.toString(SEED));
		ResourceKey<net.minecraft.world.level.levelgen.presets.WorldPreset> key = ResourceKey.create(Registries.WORLD_PRESET, Identifier.fromNamespaceAndPath("ranges", "ranges"));
		for (WorldCreationUiState.WorldTypeEntry e : ui.getNormalPresetList()) {
			if (e.preset() != null && e.preset().is(key)) {
				ui.setWorldType(e);
				return;
			}
		}
		throw new AssertionError("World type ranges:ranges is not listed in Create World");
	}
}
