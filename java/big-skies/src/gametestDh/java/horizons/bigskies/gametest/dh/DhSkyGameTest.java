package horizons.bigskies.gametest.dh;

import com.seibel.distanthorizons.api.DhApi;
import horizons.bigskies.client.SkiesGlue;
import horizons.bigskies.client.render.DistantDepth;
import horizons.bigskies.client.render.SkyPass;
import horizons.bigskies.gametest.BobCheck;
import horizons.ranges.mc.dh.DistantHorizons;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.fabricmc.fabric.api.client.gametest.v1.screenshot.TestScreenshotOptions;
import net.minecraft.client.gui.screens.worldselection.WorldCreationUiState;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.level.chunk.ChunkGenerator;
import net.minecraft.world.level.levelgen.Heightmap;
import net.minecraft.world.level.levelgen.RandomState;
import org.joml.Matrix4f;
import org.joml.Vector3f;

/**
 * The sky over Distant Horizons' far terrain (run with {@code gradlew :big-skies:runClientGameTest -Pdh}): Ranges, Big
 * Skies, DH and Sodium in a Ranges world of seed 20261112, from the viewpoint of Ranges' own DH test (high over the coast
 * at -192 -4600, looking south over the island toward the mountains, far past vanilla's 12 chunks). Once DH has drawn
 * its far terrain: a clear and an overcast sky, then for comparison the same view with Big Skies off (DH's own look),
 * and with DH's rendering off (the sky alone).
 */
public final class DhSkyGameTest implements FabricClientGameTest {
	private static final int W = 1280, H = 720;
	private static final String SEED = "20261112";
	private static Path lastShot;

	@Override
	public void runTest(ClientGameTestContext context) {
		List<String> report = new ArrayList<>();
		context.runOnClient(mc -> {
			mc.options.renderDistance().set(12);
			mc.options.enableVsync().set(false);
			mc.options.framerateLimit().set(260);
			mc.options.fov().set(80);
		});
		try (TestSingleplayerContext world = context.worldBuilder().setUseConsistentSettings(false).adjustSettings(DhSkyGameTest::ranges).create()) {
			world.getServer().runCommand("gamemode spectator @a");
			world.getServer().runCommand("time set 6000");
			world.getServer().runCommand("tp @a -192 230 -4600 0 8");
			context.runOnClient(mc -> {
				if (!mc.gui.hud.isHidden()) {
					mc.gui.hud.toggle();
				}
			});
			context.waitFor(mc -> DhApi.Delayed.configs != null, 1200);
			DhApi.Delayed.configs.graphics().chunkRenderDistance().setValue(256);
			DhApi.Delayed.configs.graphics().renderingEnabled().setValue(true);
			context.waitFor(mc -> DistantHorizons.REGISTERED.get() > 0, 2400);
			waitForSodium(context);
			context.waitFor(mc -> SkiesGlue.get() != null && SkiesGlue.get().skies.inWorld() && SkyPass.live(), 2400);
			// until DH's far generation settles (under 1% more chunks in 10 s), at most 6 minutes
			long before = -1;
			for (int i = 0; i < 36; i++) {
				long now = DistantHorizons.CHUNKS.get();
				if (before > 0 && now - before < Math.max(50, now / 100)) {
					break;
				}
				before = now;
				context.waitTicks(200);
			}
			report.add("far chunks made by Ranges' generator: " + DistantHorizons.CHUNKS.get());
			report.add("DH depth: " + context.computeOnClient(mc -> {
				var r = DhApi.Delayed.renderProxy;
				return r.getRenderingApi() + ", " + r.getDepthRange() + ", " + r.getDepthDirection() + ", native " + r.isNativeRenderer();
			}));

			// DH builds its far LODs after the far chunks exist: wait until the share of the picture DH draws stops growing
			report.add(waitForDh(context));
			// clear (with the distance check), overcast, dusk and night from high over the island, with DH and without it
			var rendering = DhApi.Delayed.configs.graphics().renderingEnabled();
			for (boolean dh : new boolean[]{true, false}) {
				rendering.setValue(dh);
				context.waitTicks(dh ? 200 : 60);
				String on = dh ? "dh" : "nodh";
				sky(context, "/skies weather clear", "/skies clear");
				report.add(scene(context, world, on + "_clear", 6000));
				if (dh) {
					report.addAll(probeDistances(context, world));
					report.add(edges(context, "day", false));
				}
				sky(context, "/skies weather overcast", "/skies overcast here");
				report.add(scene(context, world, on + "_overcast", 6000));
				// walking's view bob: the deck, DH's far ridge against the sky (with the haze over it), the far coast and
				// the near land move together
				report.addAll(BobCheck.run(context, on, W, H,
						new BobCheck.Band("sky (cloud deck's edge)", W / 2 - 150, 170, W / 2 + 150, 250, true),
						new BobCheck.Band("far ridge against the sky", 430, 280, W, 340, true),
						new BobCheck.Band("far coast and sea", 0, 315, 420, 365, true),
						new BobCheck.Band("near land", W / 2 - 150, 560, W / 2 + 150, 715, false)));
				sky(context, "/skies weather clear", "/skies clear");
				report.add(scene(context, world, on + "_dusk", DUSK));
				report.add(scene(context, world, on + "_night", NIGHT));
				if (dh) {
					// RC3: a light line along DH's far land against the night sky
					report.add(edges(context, "night", false));
					context.takeScreenshot(TestScreenshotOptions.of("night_wide").withSize(2560, 1080));
				}
			}
			rendering.setValue(true);
			sky(context, "/skies off");
			report.add(scene(context, world, "dh_skies_off", 6000));
			report.add(scene(context, world, "dh_skies_off_night", NIGHT));
			report.add(edges(context, "night, the sky off", true));
			context.takeScreenshot(TestScreenshotOptions.of("night_wide_sky_off").withSize(2560, 1080));
			sky(context, "/skies on");

			report.add("DH render events seen: " + horizons.bigskies.client.render.DistantDepth.events + "; frames the pass used DH's depth: "
					+ horizons.bigskies.client.render.DistantDepth.used + "; DH's depth target: " + horizons.bigskies.client.render.DistantDepth.targetKind);
			report.add("pass ran on " + SkyPass.ran + " frames; failed: " + SkyPass.failed());
			write(lastShot.getParent().resolve("dh-skies-results.txt"), report);
			if (SkyPass.failed()) {
				throw new AssertionError("The sky's pass failed: " + report);
			}
		}
	}

	private static void sky(ClientGameTestContext context, String... commands) {
		context.runOnClient(mc -> {
			for (String c : commands) {
				SkiesGlue.get().skies.command(c.substring("/skies".length()).trim()).ifPresent(t -> System.out.println("[skies] " + t));
			}
		});
	}

	/**
	 * The distance the sky pass read for a spread of pixels (the merged depth, read back), against the true distance
	 * along the view to the world's surface there (a march over the generator's own surface heights, water included).
	 */
	private static String waitForDh(ClientGameTestContext context) {
		StringBuilder b = new StringBuilder("DH's share of the picture while it builds:");
		int last = -1, still = 0;
		for (int round = 0; round < 30 && still < 3; round++) {
			DistantDepth.probe = null;
			DistantDepth.probeWanted = true;
			context.waitTicks(200);
			DistantDepth.Probe p = DistantDepth.probe;
			if (p == null || p.dhRaw() == null) {
				b.append(" ?");
				continue;
			}
			int drawn = 0;
			for (float v : p.dhRaw()) {
				drawn += v != 0f ? 1 : 0;
			}
			int pct = drawn * 100 / p.dhRaw().length;
			b.append(' ').append(pct).append('%');
			still = pct <= last ? still + 1 : 0;
			last = Math.max(last, pct);
		}
		return b.toString();
	}

	/**
	 * The world's silhouette against the sky, over six frames: in each column, the topmost land pixel under the sky
	 * (from the merged depth, DH's far land included), against the land three rows below it and the sky two rows
	 * above. A pixel on the edge lighter than both by more than 12 (of 255, luminance) is a halo; the sky's own pixel
	 * just above the edge is checked the same way.
	 */
	private static DistantDepth.Probe lastEdgeProbe;

	private static String edges(ClientGameTestContext context, String name, boolean reuse) {
		int frames = 6, silhouette = 0, halo = 0, skyHalo = 0, haloMax = 0;
		List<String> where = new ArrayList<>();
		for (int f = 0; f < frames; f++) {
			DistantDepth.Probe p;
			if (reuse) {
				// (with the sky off its pass, and so the probe, does not run: the last silhouette read, the camera
				// and DH's land unmoved)
				context.waitTicks(3);
				p = lastEdgeProbe;
			} else {
				DistantDepth.probe = null;
				DistantDepth.probeWanted = true;
				for (int t = 0; t < 40 && DistantDepth.probe == null; t++) {
					context.waitTicks(1);
				}
				p = DistantDepth.probe;
				lastEdgeProbe = p;
			}
			if (p == null) {
				return name + " edge: no frame read back";
			}
			java.awt.image.BufferedImage img = horizons.bigskies.gametest.SkyGameTest.read(
					context.takeScreenshot(TestScreenshotOptions.of("edge_" + name + "_" + f).withSize(p.w(), p.h())));
			int topSky = 0, bottomSky = 0;
			for (int x = 0; x < p.w(); x += 16) {
				topSky += p.along()[x] == 0f ? 1 : 0;
				bottomSky += p.along()[(p.h() - 1) * p.w() + x] == 0f ? 1 : 0;
			}
			boolean topFirst = topSky >= bottomSky;
			int n = 0;
			for (int x = 2; x < p.w() - 2; x++) {
				for (int y = 3; y < p.h() - 4; y++) {
					if (land(p, topFirst, x, y) && !land(p, topFirst, x, y - 1) && !land(p, topFirst, x, y - 2)
							&& land(p, topFirst, x, y + 1) && land(p, topFirst, x, y + 3)) {
						silhouette++;
						double top = lum(img.getRGB(x, y)), below = lum(img.getRGB(x, y + 3)), sky = lum(img.getRGB(x, y - 2));
						double above = lum(img.getRGB(x, y - 1));
						if (top > Math.max(below, sky) + 12) {
							halo++;
							n++;
							haloMax = (int) Math.max(haloMax, top - Math.max(below, sky));
							if (where.size() < 6) {
								where.add(String.format(Locale.ROOT, "%d,%d #%06x (land #%06x, sky #%06x)", x, y,
										img.getRGB(x, y) & 0xffffff, img.getRGB(x, y + 3) & 0xffffff, img.getRGB(x, y - 2) & 0xffffff));
							}
						}
						if (above > Math.max(below, sky) + 12) {
							skyHalo++;
						}
						break;
					}
				}
			}
		}
		return String.format(Locale.ROOT, "%s edge: over %d frames, %d silhouette pixels; lighter than the land and the sky by more than 12: "
				+ "%d on the edge (most by %d), %d just above it; e.g. %s", name, frames, silhouette, halo, haloMax, skyHalo, where);
	}

	/** Whether the merged depth has land at the picture's pixel x, y (y counted from the top). */
	private static boolean land(DistantDepth.Probe p, boolean topFirst, int x, int y) {
		int row = topFirst ? y : p.h() - 1 - y;
		return p.along()[row * p.w() + x] > 0f;
	}

	private static double lum(int c) {
		return 0.2126 * ((c >> 16) & 255) + 0.7152 * ((c >> 8) & 255) + 0.0722 * (c & 255);
	}

	private static List<String> probeDistances(ClientGameTestContext context, TestSingleplayerContext world) {
		List<String> out = new ArrayList<>();
		DistantDepth.probe = null;
		DistantDepth.probeWanted = true;
		context.waitTicks(10);
		DistantDepth.Probe p = DistantDepth.probe;
		if (p == null) {
			out.add("depth probe: no frame read back");
			return out;
		}
		Matrix4f invView = new Matrix4f(p.view()).invert();
		float sx = p.projection().m00(), sy = p.projection().m11();
		// sky rows first: is row 0 the top? (the top of this view is sky)
		int topSky = 0, bottomSky = 0;
		for (int x = 0; x < p.w(); x += 16) {
			topSky += p.along()[x] == 0f ? 1 : 0;
			bottomSky += p.along()[(p.h() - 1) * p.w() + x] == 0f ? 1 : 0;
		}
		boolean topFirst = topSky >= bottomSky;
		out.add(String.format(Locale.ROOT, "depth probe %dx%d: camera %.1f %.1f %.1f; sky texels on the first row %d, on the last %d (row 0 is the %s)",
				p.w(), p.h(), p.pos()[0], p.pos()[1], p.pos()[2], topSky, bottomSky, topFirst ? "top" : "bottom"));
		out.add(String.format(Locale.ROOT, "DH's projection depth row: a %.6f, b %.4f (near %.2f, far %.1f); DH's depth %s",
				DistantDepth.projA, DistantDepth.projB, DistantDepth.projB / (1f + DistantDepth.projA), DistantDepth.far, p.dhFormat()));
		int[][] at = new int[40][];
		int n = 0;
		for (int row : new int[]{330, 345, 360, 380, 400, 430, 470, 520, 580, 650, 700}) {
			for (int col : new int[]{200, 640, 1080}) {
				if (n < at.length) {
					at[n++] = new int[]{col * p.w() / 1280, row * p.h() / 720};
				}
			}
		}
		final int count = n;
		double[][] truth = world.getServer().computeOnServer(server -> {
			ServerLevel level = server.overworld();
			ChunkGenerator gen = level.getChunkSource().getGenerator();
			RandomState rs = level.getChunkSource().randomState();
			double[][] r = new double[count][];
			for (int i = 0; i < count; i++) {
				int px = at[i][0], py = at[i][1];
				float ndcX = (px + 0.5f) / p.w() * 2f - 1f;
				float ndcY = 1f - (py + 0.5f) / p.h() * 2f;
				Vector3f dir = invView.transformDirection(new Vector3f(ndcX / sx, ndcY / sy, -1f));
				double hit = 0;
				int surface = 0;
				for (double t = 1; t < 12000; t += t < 400 ? 1 : 4) {
					double x = p.pos()[0] + dir.x * t, y = p.pos()[1] + dir.y * t, z = p.pos()[2] + dir.z * t;
					if (y > 400) {
						break;
					}
					int hgt = gen.getFirstFreeHeight((int) Math.floor(x), (int) Math.floor(z), Heightmap.Types.WORLD_SURFACE_WG, level, rs);
					if (y < hgt) {
						hit = t;
						surface = hgt;
						break;
					}
				}
				r[i] = new double[]{hit, surface};
			}
			return r;
		});
		for (int i = 0; i < count; i++) {
			int px = at[i][0], py = at[i][1];
			int row = topFirst ? py : p.h() - 1 - py;
			float read = p.along()[row * p.w() + px];
			String raw = "";
			if (p.dhRaw() != null) {
				int dx = px * p.dhW() / p.w(), dy = row * p.dhH() / p.h();
				raw = String.format(Locale.ROOT, ", DH raw %.6f", p.dhRaw()[dy * p.dhW() + dx]);
			}
			out.add(String.format(Locale.ROOT, "  pixel %4d %3d: read %8.1f, true %8.1f (surface y %d)%s%s", px, py, read, truth[i][0], (int) truth[i][1], raw,
					truth[i][0] > 0 && read > 0 ? String.format(Locale.ROOT, ", ratio %.3f", read / truth[i][0]) : ""));
		}
		return out;
	}

	/** Dusk and night as the six-sky test has them. */
	private static final int DUSK = 12400, NIGHT = 18000;

	private static String scene(ClientGameTestContext context, TestSingleplayerContext world, String name, int time) {
		// (DH's far generation takes minutes: the clock is set again for every shot)
		world.getServer().runCommand("time set " + time);
		world.getServer().runCommand("tp @a -192 230 -4600 0 8");
		context.waitTicks(80);
		SkyPass.timing = true;
		SkyPass.resetTimes();
		context.waitTicks(40);
		double[] g = SkyPass.gpuTimes();
		SkyPass.timing = false;
		lastShot = context.takeScreenshot(TestScreenshotOptions.of(name).withSize(W, H));
		int fps = context.computeOnClient(mc -> mc.getFps());
		String status = context.computeOnClient(mc -> SkiesGlue.get().skies.command("status").orElse("").replace('\n', ' '));
		return String.format(Locale.ROOT, "%s: %d fps; sky pass GPU %.3f ms mean, %.3f p95 over %d frames at %dx%d%n    status: %s", name, fps,
				g[0], g[2], (int) g[3], W, H, status);
	}

	/** Create World: seed 20261112, world type Ranges. */
	private static void ranges(WorldCreationUiState ui) {
		ui.setSeed(SEED);
		for (WorldCreationUiState.WorldTypeEntry e : ui.getNormalPresetList()) {
			if (e.preset() != null && e.preset().is(net.minecraft.resources.ResourceKey.create(net.minecraft.core.registries.Registries.WORLD_PRESET,
					net.minecraft.resources.Identifier.fromNamespaceAndPath("ranges", "ranges")))) {
				ui.setWorldType(e);
				return;
			}
		}
		throw new AssertionError("Ranges is not listed in Create World");
	}

	private static void waitForSodium(ClientGameTestContext context) {
		context.waitFor(mc -> {
			var r = net.caffeinemc.mods.sodium.client.render.SodiumWorldRenderer.instanceNullable();
			return r != null && r.getVisibleChunkCount() > 0 && r.isTerrainRenderComplete();
		}, 2400);
	}

	static void write(Path p, List<String> lines) {
		try {
			Files.write(p, lines);
		} catch (IOException e) {
			throw new RuntimeException(e);
		}
	}
}
