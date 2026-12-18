package horizons.wilds.gametest;

import horizons.wilds.Wind;
import horizons.wilds.client.Compat;
import horizons.wilds.client.FrameStats;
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
import net.minecraft.world.level.block.CropBlock;
import net.minecraft.world.level.block.DoublePlantBlock;
import net.minecraft.world.level.block.LeavesBlock;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.block.state.properties.DoubleBlockHalf;
import net.minecraft.world.level.levelgen.Heightmap;

/**
 * Wind in plants, in the real game under Sodium: a flat world, a field of grass, flowers, tall grass, wheat and a
 * leaf hedge, a fixed wind blowing across the view. Screenshots a few ticks apart differ where the plants moved;
 * with the wind off, two frames are the same. Frame times are recorded with the wind on and off.
 *
 * <p>Run (opens a game window; see RESULTS.md): {@code gradlew runClientGameTest}. Screenshots and
 * {@code wind-results.txt} land in {@code build/run/clientGameTest/screenshots}.
 */
public final class WindInPlantsGameTest implements FabricClientGameTest {
	private static final int W = 960, H = 540;

	@Override
	public void runTest(ClientGameTestContext context) {
		if (!Shots.selected("wind")) {
			return;
		}
		// (the motes off: they drift between the screenshots, and these measure only what their own passes change)
		horizons.wilds.client.render.MotesPass.setOn(false);
		// (the undergrowth off: it sways between the screenshots; FloraGameTest measures it)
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
			world.getServer().runCommand("weather clear");
			world.getServer().runOnServer(server -> plantField(server.overworld()));
			world.getServer().runCommand("tp @a 0.5 -58.2 -3.5 0 22");
			context.runOnClient(mc -> {
				if (!mc.gui.hud.isHidden()) {
					mc.gui.hud.toggle(); // no HUD in the screenshots
				}
			});
			// (Fabric's waitForChunksRender watches vanilla's chunk renderer, which Sodium replaces: ask Sodium)
			context.waitFor(mc -> {
				var r = net.caffeinemc.mods.sodium.client.render.SodiumWorldRenderer.instanceNullable();
				return r != null && r.getVisibleChunkCount() > 0 && r.isTerrainRenderComplete();
			}, 1200);
			context.waitTicks(40);

			report.add("Compat: " + Compat.describe());
			if (!Compat.working()) {
				throw new AssertionError("Wind in plants is not wired in: " + Compat.describe());
			}

			// a fixed wind across the view (the camera looks toward +z; this blows toward -x), fairly strong
			Wind.set(90.0f, 0.6f);
			Wind.setEnabled(true);
			context.waitTicks(20);
			Path a = shot(context, "wind_on_t0");
			context.waitTicks(3);
			Path b = shot(context, "wind_on_t3");
			context.waitTicks(3);
			Path c = shot(context, "wind_on_t6");

			Wind.setEnabled(false);
			context.waitTicks(5);
			Path offA = shot(context, "wind_off_t0");
			context.waitTicks(3);
			Path offB = shot(context, "wind_off_t3");

			Wind.set(90.0f, 1.0f);
			Wind.setEnabled(true);
			context.waitTicks(20);
			Path gale = shot(context, "wind_gale");

			double ab = diff(a, b), bc = diff(b, c), off = diff(offA, offB), onOff = diff(a, offA);
			report.add(String.format(Locale.ROOT, "changed pixels, wind on, t0 vs t3: %.2f%%", ab));
			report.add(String.format(Locale.ROOT, "changed pixels, wind on, t3 vs t6: %.2f%%", bc));
			report.add(String.format(Locale.ROOT, "changed pixels, wind off, t0 vs t3: %.2f%%", off));
			report.add(String.format(Locale.ROOT, "changed pixels, wind on vs off: %.2f%%", onOff));
			report.add("gale screenshot: " + gale.getFileName());

			// frame times: the same view, 300 frames each way (wind off still runs the patched shader's early-out)
			for (boolean on : new boolean[]{false, true, false, true}) {
				Wind.setEnabled(on);
				context.waitTicks(10);
				FrameStats.reset();
				context.waitTicks(300);
				double[] s = FrameStats.summary();
				report.add(String.format(Locale.ROOT, "frame time, wind %s: mean %.3f ms, p95 %.3f ms over %d frames",
						on ? "on " : "off", s[0], s[1], (int) s[2]));
			}

			// RC1 (James): plants swayed under the land. The same field under a roof of stone running far past it every
			// way (no sky light reaches the plants), lit by night vision so the picture is not black: in a gale, still
			world.getServer().runOnServer(server -> roof(server.overworld()));
			world.getServer().runCommand("effect give @a night_vision infinite 0 true");
			context.waitFor(mc -> {
				var r = net.caffeinemc.mods.sodium.client.render.SodiumWorldRenderer.instanceNullable();
				return r != null && r.isTerrainRenderComplete();
			}, 1200);
			context.waitTicks(40);
			Wind.set(90.0f, 1.0f);
			Wind.setEnabled(true);
			context.waitTicks(20);
			Path roofA = shot(context, "wind_roofed_t0");
			context.waitTicks(3);
			Path roofB = shot(context, "wind_roofed_t3");
			double roofed = diff(roofA, roofB);
			report.add(String.format(Locale.ROOT, "changed pixels, a gale over the field under a roof (no sky light): %.2f%%", roofed));

			write(a.getParent().resolve("wind-results.txt"), report);
			if (roofed > 0.01) {
				throw new AssertionError("Plants out of the sky's light sway: " + report);
			}
			if (!(ab > 0.05 && bc > 0.05)) {
				throw new AssertionError("The plants did not move between frames: " + report);
			}
			if (off > 0.01) {
				throw new AssertionError("Frames differ with the wind off (something else moves?): " + report);
			}
		}
	}

	private static Path shot(ClientGameTestContext context, String name) {
		return context.takeScreenshot(TestScreenshotOptions.of(name).withSize(W, H));
	}

	/** A roof of stone six blocks over the field, 20 blocks past it every way (the camera under it too). */
	private static void roof(ServerLevel level) {
		int top = level.getHeight(Heightmap.Types.MOTION_BLOCKING, 0, 0) + 5;
		for (int x = -45; x <= 45; x++) {
			for (int z = -25; z <= 60; z++) {
				level.setBlock(new BlockPos(x, top, z), Blocks.STONE.defaultBlockState(), Block.UPDATE_CLIENTS);
			}
		}
	}

	/** A field in front of the camera: grass with flowers and tall grass, a strip of wheat, a leaf hedge behind. */
	private static void plantField(ServerLevel level) {
		BlockState[] flowers = {Blocks.POPPY.defaultBlockState(), Blocks.DANDELION.defaultBlockState(),
				Blocks.CORNFLOWER.defaultBlockState(), Blocks.OXEYE_DAISY.defaultBlockState(), Blocks.AZURE_BLUET.defaultBlockState()};
		for (int x = -24; x <= 24; x++) {
			for (int z = 0; z <= 40; z++) {
				int ground = level.getHeight(Heightmap.Types.MOTION_BLOCKING, x, z) - 1;
				BlockPos at = new BlockPos(x, ground + 1, z);
				int h = Math.floorMod(x * 734287 + z * 912931, 97);
				if (z >= 18 && z <= 21) {
					level.setBlock(at.below(), Blocks.FARMLAND.defaultBlockState(), Block.UPDATE_CLIENTS);
					level.setBlock(at, ((CropBlock) Blocks.WHEAT).getStateForAge(7), Block.UPDATE_CLIENTS);
				} else if (z >= 36) {
					for (int y = 0; y < 3; y++) {
						level.setBlock(at.above(y), Blocks.OAK_LEAVES.defaultBlockState().setValue(LeavesBlock.PERSISTENT, true), Block.UPDATE_CLIENTS);
					}
				} else if (h < 12) {
					level.setBlock(at, flowers[h % flowers.length], Block.UPDATE_CLIENTS);
				} else if (h < 26) {
					BlockState tall = (h < 24 ? Blocks.TALL_GRASS : Blocks.SUNFLOWER).defaultBlockState();
					level.setBlock(at, tall.setValue(DoublePlantBlock.HALF, DoubleBlockHalf.LOWER), Block.UPDATE_CLIENTS);
					level.setBlock(at.above(), tall.setValue(DoublePlantBlock.HALF, DoubleBlockHalf.UPPER), Block.UPDATE_CLIENTS);
				} else if (h < 80) {
					level.setBlock(at, Blocks.SHORT_GRASS.defaultBlockState(), Block.UPDATE_CLIENTS);
				} else if (h < 86) {
					level.setBlock(at, Blocks.FERN.defaultBlockState(), Block.UPDATE_CLIENTS);
				}
			}
		}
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
