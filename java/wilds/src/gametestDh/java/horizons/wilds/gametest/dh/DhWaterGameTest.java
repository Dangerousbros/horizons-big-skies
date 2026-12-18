package horizons.wilds.gametest.dh;

import com.seibel.distanthorizons.api.DhApi;
import horizons.ranges.mc.dh.DistantHorizons;
import horizons.wilds.client.WaterMaps;
import horizons.wilds.client.render.DistantWater;
import horizons.wilds.client.render.Render;
import java.awt.image.BufferedImage;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import javax.imageio.ImageIO;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.fabricmc.fabric.api.client.gametest.v1.screenshot.TestScreenshotOptions;
import net.minecraft.client.gui.screens.worldselection.WorldCreationUiState;

/**
 * James, RC3 (rc3-night-dh-outline.webp): "a hard, stepped seam in the sea where the near water (Wilds' look) meets
 * Distant Horizons' far water". With Ranges, DH and Wilds (and Big Skies with -PwildsWithSkies) in a Ranges world of seed
 * 20261112, from a hillside over open sea (-135 -4462, looking north, 40 blocks over the water), the game's render
 * distance 8 chunks so its edge is in view: once DH has drawn its far land, by day and at night, the sea with the near
 * water's fade into DH's ({@link DistantWater}) and without it (the look as it was). The seam is measured as the sea's
 * mean colour in 2-block rings of distance round the edge of the game's chunks, along the middle of the picture: the
 * largest step between neighbouring rings. With the fade it must be less than half of what it was without. And with
 * DH's rendering off, the fade must be off (the distance passed to the shaders 0, so the water is as it always was).
 *
 * <p>{@code gradlew :wilds:runClientGameTest -PwildsTests=dh -PwildsWithDh} (Ranges and DH on the test's classpath only).
 */
public final class DhWaterGameTest implements FabricClientGameTest {
	private static final int W = 1280, H = 720;
	private static final long SEED = 20261112L;
	private static final double X = -135.5, Z = -4461.5, EYE = 103.0, PITCH = 12.0, FOV = 70.0;
	/** The game's render distance (chunks) for the test. */
	private static final int CHUNKS = 8;
	/** The sea's surface (the game draws its water's top 8/9 up the block under sea level 63). */
	private static final double SEA = 62.89;

	@Override
	public void runTest(ClientGameTestContext context) {
		List<String> report = new ArrayList<>();
		List<String> failures = new ArrayList<>();
		context.runOnClient(mc -> {
			mc.options.renderDistance().set(CHUNKS);
			mc.options.enableVsync().set(false);
			mc.options.framerateLimit().set(260);
			mc.options.fov().set((int) FOV);
			mc.options.fovEffectScale().set(0.0);
			mc.options.bobView().set(false);
		});
		try (TestSingleplayerContext world = context.worldBuilder().setUseConsistentSettings(false).adjustSettings(DhWaterGameTest::ranges).create()) {
			world.getServer().runCommand("gamemode spectator @a");
			world.getServer().runCommand("gamerule advance_time false");
			world.getServer().runCommand("weather clear");
			world.getServer().runCommand("time set 6000");
			world.getServer().runCommand(String.format(Locale.ROOT, "tp @a %.1f %.1f %.1f 180 %.1f", X, EYE - 1.62, Z, PITCH));
			context.runOnClient(mc -> {
				if (!mc.gui.hud.isHidden()) {
					mc.gui.hud.toggle();
				}
			});
			context.waitFor(mc -> DhApi.Delayed.configs != null, 1200);
			DhApi.Delayed.configs.graphics().chunkRenderDistance().setValue(64);
			DhApi.Delayed.configs.graphics().renderingEnabled().setValue(true);
			context.waitFor(mc -> DistantHorizons.REGISTERED.get() > 0, 2400);
			context.waitFor(mc -> {
				var r = net.caffeinemc.mods.sodium.client.render.SodiumWorldRenderer.instanceNullable();
				return r != null && r.getVisibleChunkCount() > 0 && r.isTerrainRenderComplete();
			}, 2400);
			// until DH's far generation settles (under 1% more chunks in 10 s), at most 5 minutes, then its LODs
			long before = -1;
			for (int i = 0; i < 30; i++) {
				long now = DistantHorizons.CHUNKS.get();
				if (before > 0 && now - before < Math.max(50, now / 100)) {
					break;
				}
				before = now;
				context.waitTicks(200);
			}
			context.waitTicks(400);
			context.waitFor(mc -> Render.FRAME.water != null && !WaterMaps.busy(), 1200);
			report.add("far chunks made by Ranges' generator: " + DistantHorizons.CHUNKS.get() + "; render distance " + CHUNKS + " chunks");
			// (RC4: DH's far water drawn with the look; the near water's fade (RC3) only without it)
			long far0 = DistantWater.farFrames;
			context.waitTicks(20);
			long farDrawn = DistantWater.farFrames - far0;
			float fadeTo = context.computeOnClient(DistantWater::fadeTo);
			report.add("frames the far water was drawn in 20 ticks: " + farDrawn + "; the near water's fade distance then: " + fadeTo + " blocks");
			report.add("DH's events: before its passes " + DistantWater.waterEvents + ", its frame " + DistantWater.frameEvents + "; last: " + DistantWater.lastSeen);
			if (farDrawn <= 0) {
				failures.add("DH's far water was never drawn with the look");
			}
			DistantWater.farOff = true;
			context.waitTicks(10);
			float fadeOnly = context.computeOnClient(DistantWater::fadeTo);
			report.add("with the far water's look off, the near water's fade (RC3): " + fadeOnly + " blocks");
			if (fadeOnly != CHUNKS * 16) {
				failures.add("with the far look off, the fade's distance is " + fadeOnly + ", not the render distance " + CHUNKS * 16);
			}
			DistantWater.farOff = false;

			for (String when : new String[] {"day", "night"}) {
				world.getServer().runCommand(when.equals("day") ? "time set 6000" : "time set 18000");
				context.waitTicks(40);
				double[] step = new double[3];
				String[] states = {"_before", "_fade", "_after"};
				for (int on = 0; on < 3; on++) {
					// (before: neither; fade: RC3's, the near water fading into DH's as drawn; after: DH's water with the look)
					DistantWater.off = on == 0;
					DistantWater.farOff = on == 1;
					context.waitTicks(10);
					String name = "dh_" + when + states[on];
					Path shot = context.takeScreenshot(TestScreenshotOptions.of(name).withSize(W, H));
					Seam seam = seam(read(shot));
					step[on] = seam.step;
					report.add(String.format(Locale.ROOT, "%s: largest step in the sea's colour between 2-block rings round the edge %.1f (at %d blocks); the near water's last 32 blocks against DH's first 32: %.1f apart; every 8 blocks: %s",
							name, seam.step, seam.at, seam.gap, seam.rings));
				}
				DistantWater.off = false;
				DistantWater.farOff = false;
				if (!(step[2] < 0.5 * step[0])) {
					failures.add(String.format(Locale.ROOT, "%s: the seam is not gone (%.1f with the far look, %.1f without)", when, step[2], step[0]));
				}
			}

			// DH's rendering off: no fade (the water as it always was)
			DhApi.Delayed.configs.graphics().renderingEnabled().setValue(false);
			context.waitTicks(60);
			float offTo = context.computeOnClient(DistantWater::fadeTo);
			report.add("the fade's distance with DH's rendering off: " + offTo);
			if (offTo != 0.0f) {
				failures.add("with DH's rendering off the fade is on (" + offTo + ")");
			}
			world.getServer().runCommand("time set 18000");
			context.waitTicks(20);
			Path last = context.takeScreenshot(TestScreenshotOptions.of("dh_night_dh_off").withSize(W, H));
			DhApi.Delayed.configs.graphics().renderingEnabled().setValue(true);
			write(last.getParent().resolve("dh-water-results.txt"), report);
			if (!failures.isEmpty()) {
				throw new AssertionError("The near water's seam with DH: " + failures + "; " + report);
			}
		}
	}

	private record Seam(double step, int at, String rings, double gap) {}

	/**
	 * The sea's mean colour in 2-block rings of distance from the camera, R - 64 to R + 64 (R the render distance in
	 * blocks), where the view's rays along the middle 40 % of the picture meet the sea's surface (a pinhole camera with
	 * the test's eye, look and field of view); the largest step (summed over r, g and b) between neighbouring rings.
	 */
	private static Seam seam(BufferedImage img) {
		int r = CHUNKS * 16, lo = r - 64, bins = 64;
		double[][] sum = new double[bins][3];
		int[] n = new int[bins];
		double t = Math.tan(Math.toRadians(FOV / 2.0)), aspect = (double) W / H, p = Math.toRadians(PITCH);
		// facing north (-z): right is +x; forward down by the pitch
		double fy = -Math.sin(p), fz = -Math.cos(p), uy = Math.cos(p), uz = -Math.sin(p);
		for (int py = 0; py < H; py++) {
			for (int px = (int) (W * 0.3); px < (int) (W * 0.7); px++) {
				double nx = (px + 0.5) / W * 2.0 - 1.0, ny = 1.0 - (py + 0.5) / H * 2.0;
				double dx = nx * t * aspect, dy = fy + ny * t * uy, dz = fz + ny * t * uz;
				if (dy >= -1e-4) {
					continue;
				}
				double s = (SEA - EYE) / dy;
				double d = s * Math.hypot(dx, dz);
				int b = (int) Math.floor((d - lo) / 2.0);
				if (b < 0 || b >= bins) {
					continue;
				}
				int c = img.getRGB(px, py);
				sum[b][0] += c >> 16 & 255;
				sum[b][1] += c >> 8 & 255;
				sum[b][2] += c & 255;
				n[b]++;
			}
		}
		StringBuilder rings = new StringBuilder();
		double best = 0.0;
		int at = 0;
		double[] last = null;
		for (int b = 0; b < bins; b++) {
			if (n[b] == 0) {
				continue;
			}
			double[] m = {sum[b][0] / n[b], sum[b][1] / n[b], sum[b][2] / n[b]};
			if (b % 4 == 0) {
				rings.append(String.format(Locale.ROOT, " %d:(%.0f %.0f %.0f)", lo + 2 * b, m[0], m[1], m[2]));
			}
			if (last != null) {
				double step = Math.abs(m[0] - last[0]) + Math.abs(m[1] - last[1]) + Math.abs(m[2] - last[2]);
				if (step > best) {
					best = step;
					at = lo + 2 * b;
				}
			}
			last = m;
		}
		// (the near water's last 32 blocks before the edge's chunks, r - 40 to r - 8, against DH's first past it)
		double[] in = new double[3], out = new double[3];
		int nin = 0, nout = 0;
		for (int b = 0; b < bins; b++) {
			if (b >= 12 && b < 28) {
				for (int k = 0; k < 3; k++) {
					in[k] += sum[b][k];
				}
				nin += n[b];
			} else if (b >= 36 && b < 52) {
				for (int k = 0; k < 3; k++) {
					out[k] += sum[b][k];
				}
				nout += n[b];
			}
		}
		double gap = 0.0;
		for (int k = 0; k < 3; k++) {
			gap += Math.abs(in[k] / Math.max(nin, 1) - out[k] / Math.max(nout, 1));
		}
		return new Seam(best, at, rings.toString(), gap);
	}

	private static BufferedImage read(Path p) {
		try {
			return ImageIO.read(p.toFile());
		} catch (IOException e) {
			throw new RuntimeException(e);
		}
	}

	private static void write(Path p, List<String> lines) {
		try {
			Files.write(p, lines);
		} catch (IOException e) {
			throw new RuntimeException(e);
		}
	}

	private static void ranges(WorldCreationUiState ui) {
		ui.setSeed(Long.toString(SEED));
		for (WorldCreationUiState.WorldTypeEntry e : ui.getNormalPresetList()) {
			if (e.preset() != null && e.preset().is(net.minecraft.resources.ResourceKey.create(net.minecraft.core.registries.Registries.WORLD_PRESET,
					net.minecraft.resources.Identifier.fromNamespaceAndPath("ranges", "ranges")))) {
				ui.setWorldType(e);
				return;
			}
		}
		throw new AssertionError("Ranges is not listed in Create World");
	}
}
