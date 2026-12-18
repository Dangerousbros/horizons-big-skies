package horizons.ranges.gametest;

import com.seibel.distanthorizons.api.DhApi;
import horizons.ranges.mc.RangesChunkGenerator;
import horizons.ranges.mc.dh.DistantHorizons;
import java.awt.image.BufferedImage;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;
import javax.imageio.ImageIO;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.fabricmc.fabric.api.client.gametest.v1.screenshot.TestScreenshotOptions;
import net.minecraft.client.gui.screens.worldselection.WorldCreationUiState;

/**
 * Distant Horizons' far terrain in a Ranges world (Q8), in the real game with DH and Sodium: a Ranges world of seed
 * 20261112, the camera high over the coast at -192 -4416 looking south over the land toward the mountains round
 * 289 -1317 (some 3,000 blocks off, far past the 12 chunks of vanilla's view). Once DH has drawn its far terrain
 * (Ranges' own far generator, {@code horizons.ranges.mc.dh}), a screenshot with DH on and one with DH's rendering off;
 * the frame rate and the integrated server's tick times with DH on (while it generates, and after) and off.
 *
 * <p>Run (opens a game window): {@code gradlew :ranges:runClientGameTest}. Screenshots and {@code dh-results.txt} land
 * in {@code build/run/clientGameTest/screenshots}.
 */
public final class DistantGameTest implements FabricClientGameTest {
	private static final int W = 1280, H = 720;
	private static final String SEED = "20261112";

	@Override
	public void runTest(ClientGameTestContext context) {
		List<String> report = new ArrayList<>();
		context.runOnClient(mc -> {
			mc.options.renderDistance().set(12);
			mc.options.enableVsync().set(false);
			mc.options.framerateLimit().set(260);
			mc.options.cloudStatus().set(net.minecraft.client.CloudStatus.OFF);
			mc.options.fov().set(80);
		});

		try (TestSingleplayerContext world = context.worldBuilder().setUseConsistentSettings(false).adjustSettings(DistantGameTest::ranges).create()) {
			String generator = world.getServer().computeOnServer(s -> s.overworld().getChunkSource().getGenerator().getClass().getName());
			report.add("generator: " + generator);
			if (!generator.equals(RangesChunkGenerator.class.getName())) {
				throw new AssertionError("Not a Ranges world: " + generator);
			}
			world.getServer().runCommand("gamemode spectator @a");
			world.getServer().runCommand("time set noon");
			world.getServer().runCommand("weather clear");
			world.getServer().runCommand("tp @a -192 230 -4600 0 8");
			context.runOnClient(mc -> {
				if (!mc.gui.hud.isHidden()) {
					mc.gui.hud.toggle();
				}
			});

			// DH: its far terrain out to 256 chunks (4,096 blocks), drawn
			context.waitFor(mc -> DhApi.Delayed.configs != null, 1200);
			DhApi.Delayed.configs.graphics().chunkRenderDistance().setValue(256);
			DhApi.Delayed.configs.graphics().renderingEnabled().setValue(true);
			int waited = context.waitFor(mc -> DistantHorizons.REGISTERED.get() > 0, 2400);
			report.add("Ranges' far generator registered after " + waited + " ticks (levels: " + DistantHorizons.REGISTERED.get() + ")");
			waitForSodium(context);

			// the server and the frames while DH generates its far terrain
			report.add(measure(context, world, "DH on, generating"));

			// until DH's far generation settles (under 1% more data sources in 10 s), at most 6 minutes; then 30 s more
			// for DH to merge them into its coarser levels and build what it draws
			long start = System.nanoTime(), before = -1;
			for (int i = 0; i < 36; i++) {
				long now = DistantHorizons.CHUNKS.get();
				if (before > 0 && now - before <= Math.max(1, now / 100)) {
					break;
				}
				before = now;
				context.waitTicks(200);
			}
			double built = (System.nanoTime() - start) / 1e9;
			long chunks = DistantHorizons.CHUNKS.get();
			report.add(String.format(Locale.ROOT, "far data made by Ranges' generator: %d data sources (64 x 64 columns each), %.1f ms each, %.1f s of generator time in all; settled %.0f s after DH was on",
					chunks, chunks == 0 ? 0.0 : DistantHorizons.NANOS.get() / 1e6 / chunks, DistantHorizons.NANOS.get() / 1e9, built));
			report.add("by detail level (column 2^n blocks wide): " + DistantHorizons.LEVELS);
			if (chunks == 0) {
				throw new AssertionError("Ranges' far generator made no data: " + report);
			}
			context.waitTicks(600);
			// the wait can outlast a day: the shots at noon
			world.getServer().runCommand("time set noon");

			context.waitTicks(40);
			Path on = shot(context, "dh_on");
			report.add(measure(context, world, "DH on, settled"));

			DhApi.Delayed.configs.graphics().renderingEnabled().setValue(false);
			context.waitTicks(60);
			Path off = shot(context, "dh_off");
			report.add(measure(context, world, "DH off"));

			DhApi.Delayed.configs.graphics().renderingEnabled().setValue(true);
			double d = diff(on, off);
			report.add(String.format(Locale.ROOT, "pixels differing, DH on against off: %.1f%%", d));
			write(on.getParent().resolve("dh-results.txt"), report);
			if (d < 2.0) {
				throw new AssertionError("DH's far terrain made no visible difference: " + report);
			}
		}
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

	/** Fabric's waitForChunksRender watches vanilla's chunk renderer, which Sodium replaces: ask Sodium. */
	private static void waitForSodium(ClientGameTestContext context) {
		context.waitFor(mc -> {
			var r = net.caffeinemc.mods.sodium.client.render.SodiumWorldRenderer.instanceNullable();
			return r != null && r.getVisibleChunkCount() > 0 && r.isTerrainRenderComplete();
		}, 2400);
	}

	/** Frames a second (sampled once a second) and the integrated server's tick times, over 15 s. */
	private static String measure(ClientGameTestContext context, TestSingleplayerContext world, String what) {
		int[] fps = new int[15];
		long[] ticks = new long[0];
		for (int i = 0; i < fps.length; i++) {
			context.waitTicks(20);
			fps[i] = context.computeOnClient(mc -> mc.getFps());
			if (i == 4 || i == 9 || i == 14) {
				long[] t = world.getServer().computeOnServer(s -> s.getTickTimesNanos().clone());
				ticks = concat(ticks, t);
			}
		}
		double fpsMean = Arrays.stream(fps).average().orElse(0);
		int fpsMin = Arrays.stream(fps).min().orElse(0);
		double tickMean = Arrays.stream(ticks).filter(t -> t > 0).average().orElse(0) / 1e6;
		double tickMax = Arrays.stream(ticks).max().orElse(0) / 1e6;
		long over = Arrays.stream(ticks).filter(t -> t > 50_000_000L).count();
		return String.format(Locale.ROOT, "%s: %.0f fps (lowest second %d, frame %.2f ms); server tick mean %.2f ms, max %.2f ms, over 50 ms %d of %d",
				what, fpsMean, fpsMin, fpsMean == 0 ? 0 : 1000.0 / fpsMean, tickMean, tickMax, over, ticks.length);
	}

	private static long[] concat(long[] a, long[] b) {
		long[] c = Arrays.copyOf(a, a.length + b.length);
		System.arraycopy(b, 0, c, a.length, b.length);
		return c;
	}

	private static Path shot(ClientGameTestContext context, String name) {
		return context.takeScreenshot(TestScreenshotOptions.of(name).withSize(W, H));
	}

	/** Percent of pixels that differ noticeably between two screenshots. */
	private static double diff(Path p, Path q) {
		try {
			BufferedImage a = ImageIO.read(p.toFile()), b = ImageIO.read(q.toFile());
			int w = Math.min(a.getWidth(), b.getWidth()), h = Math.min(a.getHeight(), b.getHeight());
			long changed = 0;
			for (int y = 0; y < h; y++) {
				for (int x = 0; x < w; x++) {
					int u = a.getRGB(x, y), v = b.getRGB(x, y);
					int d = Math.abs((u >> 16 & 255) - (v >> 16 & 255)) + Math.abs((u >> 8 & 255) - (v >> 8 & 255)) + Math.abs((u & 255) - (v & 255));
					if (d > 24) {
						changed++;
					}
				}
			}
			return 100.0 * changed / ((double) w * h);
		} catch (IOException e) {
			throw new RuntimeException(e);
		}
	}

	private static void write(Path file, List<String> lines) {
		try {
			Files.write(file, lines);
		} catch (IOException e) {
			throw new RuntimeException(e);
		}
	}
}
