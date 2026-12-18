package horizons.wilds.gametest;

import horizons.wilds.Wind;
import horizons.wilds.client.WildsClient;
import horizons.wilds.client.render.FloraPass;
import horizons.wilds.client.render.MotesPass;
import java.awt.image.BufferedImage;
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
 * RC4 (James, rc4-shrubs-glow-night.webp): "small wilds desert and savannah shrubs seem to glow at night". They are
 * Wilds' undergrowth (dead bushes and dry grass, {@code Habitat}'s desert plants, drawn by {@code FloraPass}), lit by
 * the light read off the ground they stand on. Here a desert (by /fillbiome) of coarse dirt, as the dark patches in
 * James's desert are: its west half with Wilds' plants only, its east half with the game's own dead bushes and short
 * dry grass on it, the same textures, as blocks lit by the game. Seen from above, by day and at night: the mean light
 * of Wilds' plants' pixels against the game's plants'. Lit as the game lights its own, that proportion is the same by
 * night as by day; a plant that glows at night has it higher at night.
 *
 * <p>Run: {@code gradlew :wilds:runClientGameTest -PwildsTests=shrubs} (with {@code -PwildsWithSkies} for Big Skies'
 * night, as James plays).
 */
public final class NightShrubsGameTest implements FabricClientGameTest {
	private static final float PITCH = 42.0f;

	@Override
	public void runTest(ClientGameTestContext context) {
		if (!Shots.selected("shrubs")) {
			return;
		}
		List<String> report = new ArrayList<>();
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
			world.getServer().runCommand("gamerule advance_time false");
			world.getServer().runCommand("fillbiome -48 -64 -48 48 -40 48 minecraft:desert");
			world.getServer().runOnServer(server -> ground(server.overworld(), true));
			context.runOnClient(mc -> {
				if (!mc.gui.hud.isHidden()) {
					mc.gui.hud.toggle();
				}
			});
			Wind.set(60.0f, 0.1f);
			// over the line between the halves, 34 blocks up (as James looked, from high over the desert), looking north and down
			world.getServer().runCommand(String.format(Locale.ROOT, "tp @a 0.0 -27.0 32.0 180.0 %.1f", PITCH));
			double[] glow = new double[2];
			String[] times = {"day", "night"};
			int[] ticks = {6000, 18000};
			for (int k = 0; k < 2; k++) {
				world.getServer().runCommand("time set " + ticks[k]);
				context.waitTicks(20);
				context.waitFor(mc -> {
					var r = net.caffeinemc.mods.sodium.client.render.SodiumWorldRenderer.instanceNullable();
					return r != null && r.getVisibleChunkCount() > 0 && r.isTerrainRenderComplete();
				}, 1200);
				// (the land read, the plants placed, their light read in and settled)
				context.waitTicks(160);
				int[] placed = new int[1];
				context.runOnClient(mc -> placed[0] = WildsClient.wilds().plantsCount());
				FloraPass.setOn(true);
				context.waitTicks(10);
				Path a = Shots.shot(context, "shrubs_" + times[k] + "_wilds_on");
				FloraPass.setOn(false);
				context.waitTicks(5);
				Path b = Shots.shot(context, "shrubs_" + times[k] + "_wilds_off");
				world.getServer().runOnServer(server -> ground(server.overworld(), false));
				context.waitTicks(10);
				Path c = Shots.shot(context, "shrubs_" + times[k] + "_bare");
				world.getServer().runOnServer(server -> ground(server.overworld(), true));
				FloraPass.setOn(true);
				BufferedImage ia = Shots.read(a), ib = Shots.read(b), ic = Shots.read(c);
				// Wilds' plants: what turning them on changes in the west half; the game's: what its blocks change in the
				// east half (with Wilds' off); and the bare ground under each
				double[] wilds = mean(ia, ib, 0, Shots.W / 2 - 20);
				double[] game = mean(ib, ic, Shots.W / 2 + 20, Shots.W);
				glow[k] = wilds[0] / Math.max(game[0], 0.01);
				report.add(String.format(Locale.ROOT,
						"%s: %d plants placed; Wilds' plants' pixels %d, light %.1f (the ground under them %.1f); the game's %d, light %.1f (ground %.1f); Wilds' / the game's %.3f",
						times[k], placed[0], (int) wilds[2], wilds[0], wilds[1], (int) game[2], game[0], game[1], glow[k]));
			}
			double rise = glow[1] / Math.max(glow[0], 0.01);
			report.add(String.format(Locale.ROOT, "night's proportion over day's: %.3f", rise));
			Shots.write(context.takeScreenshot(TestScreenshotOptions.of("shrubs_end").withSize(64, 36)).getParent().resolve("shrubs-results.txt"), report);
			if (rise > 1.2) {
				throw new AssertionError("Wilds' shrubs are lit brighter at night than the game's own: " + report);
			}
		}
	}

	/**
	 * Between frames p and q, over columns x0 to x1 (below the horizon, the lower 85 % of the picture): the mean light
	 * of p's pixels where they differ from q's (by more than 24), the mean light of q's there, and how many.
	 */
	private static double[] mean(BufferedImage p, BufferedImage q, int x0, int x1) {
		double sp = 0, sq = 0;
		int n = 0;
		for (int y = (int) (Shots.H * 0.15); y < Shots.H; y++) {
			for (int x = x0; x < x1; x++) {
				int u = p.getRGB(x, y), v = q.getRGB(x, y);
				if (Shots.delta(u, v) > 24) {
					sp += luma(u);
					sq += luma(v);
					n++;
				}
			}
		}
		return new double[] {n == 0 ? 0 : sp / n, n == 0 ? 0 : sq / n, n};
	}

	private static double luma(int p) {
		return 0.2126 * (p >> 16 & 255) + 0.7152 * (p >> 8 & 255) + 0.0722 * (p & 255);
	}

	/**
	 * Coarse dirt at y -61 (the flat world's top) from x -40 to 40, z -40 to 40; on its east half (x 2 and on), with
	 * {@code plants}, the game's dead bushes and short dry grass on every other block, and air there without.
	 */
	private static void ground(ServerLevel level, boolean plants) {
		for (int x = -40; x <= 40; x++) {
			for (int z = -40; z <= 40; z++) {
				set(level, x, -61, z, Blocks.COARSE_DIRT.defaultBlockState());
				BlockState above = Blocks.AIR.defaultBlockState();
				if (plants && x >= 2 && Math.floorMod(x + z, 2) == 0) {
					above = Math.floorMod(x * 7 + z * 3, 3) == 0 ? Blocks.DEAD_BUSH.defaultBlockState() : Blocks.SHORT_DRY_GRASS.defaultBlockState();
				}
				set(level, x, -60, z, above);
			}
		}
	}

	private static void set(ServerLevel level, int x, int y, int z, BlockState s) {
		level.setBlock(new BlockPos(x, y, z), s, Block.UPDATE_CLIENTS);
	}
}
