package horizons.bigskies.gametest;

import horizons.bigskies.client.SkiesGlue;
import horizons.bigskies.client.render.SkyPass;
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
import net.minecraft.core.BlockPos;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;

/**
 * Big Skies in the real game, under Sodium, without a shader pack: the whole mod running (the sim, the server half's
 * world key and climate, the pass), driven by {@code /skies} as a player would, through six skies: clear, overcast,
 * rain, a storm with lightning, dusk and night. Each is a screenshot, with the pass's GPU time measured there.
 *
 * <p>Run (opens a game window, plays itself): {@code gradlew :big-skies:runClientGameTest}. Screenshots and
 * {@code skies-results.txt} land in {@code build/run/clientGameTest/screenshots}.
 */
public final class SkyGameTest implements FabricClientGameTest {
	private static final int W = 960, H = 540;
	private static final int WALL = 40;
	private static Path lastShot;

	@Override
	public void runTest(ClientGameTestContext context) {
		if ("dh".equals(System.getProperty("bigskies.gametest"))) {
			// -Pdh: the sky over Distant Horizons' far terrain instead (src/gametestDh, compiled only then)
			try {
				((FabricClientGameTest) Class.forName("horizons.bigskies.gametest.dh.DhSkyGameTest").getDeclaredConstructor().newInstance())
						.runTest(context);
			} catch (ReflectiveOperationException e) {
				throw new AssertionError(e);
			}
			return;
		}
		List<String> report = new ArrayList<>();
		context.runOnClient(mc -> {
			mc.options.renderDistance().set(8);
			mc.options.enableVsync().set(false);
			mc.options.framerateLimit().set(260);
			mc.options.bobView().set(false);
		});
		try (TestSingleplayerContext world = context.worldBuilder().setUseConsistentSettings(true).create()) {
			world.getServer().runCommand("gamemode spectator @a");
			world.getServer().runCommand("time set 1000");
			world.getServer().runOnServer(server -> wall(server.overworld()));
			world.getServer().runCommand("tp @a 0.5 -58 0.5 0 -8");
			context.runOnClient(mc -> {
				if (!mc.gui.hud.isHidden()) {
					mc.gui.hud.toggle();
				}
			});
			context.waitFor(mc -> {
				var r = net.caffeinemc.mods.sodium.client.render.SodiumWorldRenderer.instanceNullable();
				return r != null && r.getVisibleChunkCount() > 0 && r.isTerrainRenderComplete();
			}, 1200);
			// the sky starts once the server half has said which world this is
			context.waitFor(mc -> SkyPass.live() && SkyPass.ran > 0, 600);
			report.add("the sky started; in a world: " + context.computeOnClient(mc -> SkiesGlue.get().skies.inWorld()));
			// the climate read (48 x 48 columns, a slice a tick on the server) comes back in a few seconds
			context.waitTicks(200);

			sky(context, "/skies clear");
			report.add(scene(context, world, "clear", 3000, 0, -8));
			BufferedImage clear = read(lastShot);
			report.add(String.format(Locale.ROOT, "clear: sky top #%06x, wall #%06x", clear.getRGB(W / 2, 5) & 0xffffff,
					clear.getRGB(W / 2, H / 2 + 40) & 0xffffff));

			sky(context, "/skies weather overcast", "/skies overcast here");
			report.add(scene(context, world, "overcast", 3000, 0, -8));
			// walking's view bob, under the overcast's textured deck: the deck, the horizon (left of the wall) and the
			// wall 40 blocks off move together
			report.addAll(BobCheck.run(context, "overcast", W, H,
					new BobCheck.Band("sky (cloud deck)", W / 2 - 150, 90, W / 2 + 150, 150, true),
					new BobCheck.Band("horizon (sky over ground)", 10, H / 2 + 10, 250, H / 2 + 100, false),
					new BobCheck.Band("wall 40 blocks off", W / 2 - 120, H / 2 - 90, W / 2 + 120, H / 2 + 40, false)));

			sky(context, "/skies weather rainy", "/skies front here");
			report.add(scene(context, world, "rain", 3000, 0, -8));
			report.add("vanilla weather under the front: " + context.computeOnClient(mc -> mc.level.isRaining() ? "raining" : "clear"));

			// a great storm cell 6 km upwind (to the west, the wind held from there), the camera facing it, a bolt into it
			sky(context, "/skies clear", "/skies weather thundery", "/skies wind west 6", "/skies storm cell 6");
			report.add(scene(context, world, "storm", 6000, 90, -10, "/skies bolt 5000"));

			sky(context, "/skies clear", "/skies wind auto");
			report.add(scene(context, world, "dusk", 12400, 90, -4));

			sky(context, "/skies clear", "/skies aurora");
			report.add(scene(context, world, "night", 18000, 180, -15));
			// the same night four days on: a new moon (vanilla's phase 4), the clouds lit by little but the sky's glow
			sky(context, "/skies aurora");
			report.add(scene(context, world, "night_new_moon", 4 * 24000 + 18000, 180, -15));

			// /skies from the server's command tree (as the console runs it): the host's sky runs it
			world.getServer().runCommand("skies weather showery");
			context.waitTicks(5);
			report.add("after the console's /skies weather showery: " + context.computeOnClient(mc -> SkiesGlue.get().skies.command("state").orElse("")));
			// the settings page: Options shows its button, and the page its seven
			report.add("Options has the Big Skies button: " + context.computeOnClient(mc -> {
				var options = new net.minecraft.client.gui.screens.options.OptionsScreen(null, mc.options);
				mc.gui.setScreen(options);
				return net.fabricmc.fabric.api.client.screen.v1.Screens.getWidgets(options).stream()
						.anyMatch(w -> w.getMessage().getString().equals("Big Skies..."));
			}));
			context.runOnClient(mc -> mc.gui.setScreen(new horizons.bigskies.client.SkiesScreen(null)));
			context.waitTicks(5);
			report.add("the settings page: " + context.computeOnClient(mc -> String.join(" | ",
					net.fabricmc.fabric.api.client.screen.v1.Screens.getWidgets(mc.gui.screen()).stream().map(w -> w.getMessage().getString()).toList())));
			context.takeScreenshot(TestScreenshotOptions.of("sky_settings").withSize(W, H));
			context.runOnClient(mc -> mc.gui.setScreen(null));

			report.add("pass ran on " + SkyPass.ran + " frames; failed: " + SkyPass.failed());
			write(lastShot.getParent().resolve("skies-results.txt"), report);
			if (SkyPass.ran == 0 || SkyPass.failed()) {
				throw new AssertionError("The sky's pass did not run right: " + report);
			}
		}
	}

	/** The sky set by {@code /skies} commands, as a player would type them. */
	private static void sky(ClientGameTestContext context, String... commands) {
		context.runOnClient(mc -> {
			for (String c : commands) {
				run(c);
			}
		});
	}

	private static void run(String command) {
		SkiesGlue.get().skies.command(command.substring("/skies".length()).trim()).ifPresent(t -> System.out.println("[skies] " + t));
	}

	/**
	 * A scene: the clock, the view, time for the grid to be drawn, the pass's GPU time there, then a screenshot (after
	 * {@code last}, if any: a lightning bolt is on screen for a moment only).
	 */
	private static String scene(ClientGameTestContext context, TestSingleplayerContext world, String name, long time, float yaw,
			float pitch, String... last) {
		world.getServer().runCommand("time set " + time);
		world.getServer().runCommand(String.format(Locale.ROOT, "tp @a 0.5 -58 0.5 %.1f %.1f", yaw, pitch));
		// two grid draws (one every 20 ticks, eight ticks each)
		context.waitTicks(60);
		SkyPass.timing = true;
		SkyPass.resetTimes();
		context.waitTicks(40);
		double[] g = SkyPass.gpuTimes();
		SkyPass.timing = false;
		sky(context, last);
		if (last.length > 0) {
			context.waitTicks(2);
		}
		lastShot = context.takeScreenshot(TestScreenshotOptions.of("sky_" + name).withSize(W, H));
		String status = context.computeOnClient(mc -> SkiesGlue.get().skies.command("status").orElse("").replace('\n', ' '));
		return String.format(Locale.ROOT, "%s: GPU %.3f ms mean, %.3f median, %.3f p95 over %d frames at %dx%d; CPU recording %.3f ms%n    status: %s",
				name, g[0], g[1], g[2], (int) g[3], W, H, SkyPass.lastRecordNanos / 1e6, status);
	}

	/** A stone wall 41 wide, 21 high, 40 blocks ahead of the eye. */
	private static void wall(ServerLevel level) {
		for (int x = -20; x <= 20; x++) {
			for (int y = -60; y <= -50; y++) {
				level.setBlock(new BlockPos(x, y, WALL), Blocks.STONE.defaultBlockState(), Block.UPDATE_CLIENTS);
			}
		}
	}

	public static BufferedImage read(Path p) {
		try {
			return ImageIO.read(p.toFile());
		} catch (IOException e) {
			throw new RuntimeException(e);
		}
	}

	static void write(Path p, List<String> lines) {
		try {
			Files.write(p, lines);
		} catch (IOException e) {
			throw new RuntimeException(e);
		}
	}
}
