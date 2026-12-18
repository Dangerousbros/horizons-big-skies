package horizons.wilds.gametest;

import horizons.wilds.client.WaterMaps;
import horizons.wilds.client.WildsClient;
import horizons.wilds.client.render.Render;
import horizons.wilds.water.Water;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Locale;
import java.util.stream.Stream;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.fabricmc.fabric.api.client.gametest.v1.world.TestWorldSave;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.core.BlockPos;
import net.minecraft.world.level.block.Blocks;

/**
 * RC5 and RC6 (James): his oasis cave's pool (12378 43 6815, ranges:oasis_caves) drawn with two looks, a grey,
 * mirror-like square in its middle (under a shaft to the sky) and clear turquoise round it. This opens a copy of his
 * save (its level.dat and overworld regions, {@code -PwildsSave=<folder>}), stands where he stood, looking as he
 * looked, and takes frames with Wilds' water on and off. It writes out, for every column of the pool, what Wilds draws
 * it with, and counts the changes of look inside it: neighbouring columns of the pool drawn different ways (the map's
 * open water, the map's water in a cave, a pool under the land, land to the map, nothing). There must be none.
 *
 * <p>Needs Ranges and the copy: {@code gradlew :wilds:runClientGameTest -PwildsTests=oasis -PwildsWithRanges
 * -PwildsSave=<folder>}.
 */
public final class OasisSaveGameTest implements FabricClientGameTest {
	private static final double X = 12378.518, Y = 43.255, Z = 6815.807;
	private static final float YAW = 6.4f, PITCH = 23.7f;
	/** The pool (its surface block's y, and round it). */
	private static final int POOL_Y = 41, X0 = 12366, X1 = 12390, Z0 = 6812, Z1 = 6834;

	@Override
	public void runTest(ClientGameTestContext context) {
		String from = System.getProperty("wilds.save");
		if (!Shots.selected("oasis") || from == null || !FabricLoader.getInstance().isModLoaded("ranges")) {
			return;
		}
		horizons.wilds.client.render.MotesPass.setOn(false);
		horizons.wilds.client.render.FloraPass.setOn(false);
		context.runOnClient(mc -> {
			mc.options.renderDistance().set(8);
			mc.options.enableVsync().set(false);
			mc.options.framerateLimit().set(260);
			mc.options.fov().set(70);
			mc.options.fovEffectScale().set(0.0);
		});
		// a world made and closed, then his save's level and land put in its place
		TestWorldSave save;
		try (TestSingleplayerContext made = context.worldBuilder().create()) {
			save = made.getWorldSave();
		}
		Path dir = save.getSaveDirectory();
		try {
			Path src = Path.of(from);
			Files.copy(src.resolve("level.dat"), dir.resolve("level.dat"), StandardCopyOption.REPLACE_EXISTING);
			Files.deleteIfExists(dir.resolve("level.dat_old"));
			Path over = dir.resolve("dimensions/minecraft/overworld");
			for (String sub : new String[] {"region", "entities", "poi"}) {
				wipe(over.resolve(sub));
			}
			Files.createDirectories(over.resolve("region"));
			try (Stream<Path> regions = Files.list(src.resolve("region"))) {
				for (Path r : (Iterable<Path>) regions::iterator) {
					Files.copy(r, over.resolve("region").resolve(r.getFileName()), StandardCopyOption.REPLACE_EXISTING);
				}
			}
		} catch (IOException e) {
			throw new AssertionError("couldn't put his save in place: " + e);
		}
		List<String> report = new ArrayList<>();
		try (TestSingleplayerContext world = save.open()) {
			world.getServer().runCommand("gamemode spectator @a");
			world.getServer().runCommand("time set noon");
			world.getServer().runCommand("gamerule advance_time false");
			world.getServer().runCommand("weather clear");
			context.runOnClient(mc -> {
				if (!mc.gui.hud.isHidden()) {
					mc.gui.hud.toggle();
				}
			});
			String at = String.format(Locale.ROOT, "tp @a %.3f %.3f %.3f %.1f %.1f", X, Y, Z, YAW, PITCH);
			world.getServer().runCommand(at);
			context.waitTicks(40);
			context.waitFor(mc -> {
				var r = net.caffeinemc.mods.sodium.client.render.SodiumWorldRenderer.instanceNullable();
				return r != null && r.getVisibleChunkCount() > 0 && r.isTerrainRenderComplete();
			}, 2400);
			context.waitTicks(200);
			context.waitFor(mc -> Render.FRAME.water != null && !WaterMaps.busy(), 1200);
			context.waitTicks(100);
			context.waitFor(mc -> !WaterMaps.busy(), 1200);
			world.getServer().runCommand(at);
			context.waitTicks(20);
			Water.WaterMap m = Render.FRAME.water;
			report.add("map: " + WaterMaps.describe(m, WaterMaps.coverage()));

			boolean[][] pool = world.getServer().computeOnServer(server -> {
				var level = server.overworld();
				boolean[][] p = new boolean[Z1 - Z0 + 1][X1 - X0 + 1];
				for (int z = Z0; z <= Z1; z++) {
					for (int x = X0; x <= X1; x++) {
						var s = level.getBlockState(new BlockPos(x, POOL_Y, z));
						p[z - Z0][x - X0] = s.is(Blocks.WATER) && level.getBlockState(new BlockPos(x, POOL_Y + 1, z)).getFluidState().isEmpty();
					}
				}
				return p;
			});
			// each column of the pool, how Wilds draws it: O the map's open water, C the map's water in a cave, P a cave's
			// pool the map knows under the land, G land to the map (the game's own water deep under it), - none ('.' not
			// the pool)
			char[][] look = new char[Z1 - Z0 + 1][X1 - X0 + 1];
			report.add(String.format(Locale.ROOT, "the pool, x %d to %d across, z %d to %d down: how each column is drawn (O the map's open water, C the map's water in a cave, P a cave's pool the map knows under the land, G land to the map (the game's own water under it, toned as a cave's where seen), - none of these, . not the pool); then how far in a cave (0-9)", X0, X1, Z0, Z1));
			int columns = 0;
			for (int z = Z0; z <= Z1; z++) {
				StringBuilder a = new StringBuilder(), c = new StringBuilder();
				for (int x = X0; x <= X1; x++) {
					char l = '.';
					char cv = '.';
					if (pool[z - Z0][x - X0]) {
						columns++;
						int i = x - m.origin[0], j = z - m.origin[1];
						l = '-';
						if (i >= 0 && j >= 0 && i < Water.SIDE && j < Water.SIDE) {
							int k = j * Water.SIDE + i;
							float v = m.d[k * 4 + 3];
							float high = (float) Math.floor(v / 1024.0f + 0.0001f);
							boolean pooled = high >= 1.0f && high < 512.0f, grounded = high >= 512.0f;
							float low = v - 1024.0f * (float) Math.floor(v / 1024.0f + 0.0001f);
							float cave = (low - 32.0f * (float) Math.floor(low / 32.0f + 0.001f)) / 31.0f;
							float kind = m.b[k * 4 + 3];
							if (kind == Water.Kind.STILL || kind == Water.Kind.RUNNING) {
								l = cave >= 0.5f ? 'C' : 'O';
							} else if (pooled && cave > 0.004f) {
								l = 'P';
							} else if (grounded) {
								l = 'G';
							}
							cv = (char) ('0' + Math.max(0, Math.min(9, Math.round(cave * 9.0f))));
						}
					}
					look[z - Z0][x - X0] = l;
					a.append(l);
					c.append(cv);
				}
				report.add(String.format(Locale.ROOT, "z %d  %s  %s", z, a, c));
			}
			int changes = 0;
			for (int z = Z0; z <= Z1; z++) {
				for (int x = X0; x <= X1; x++) {
					char l = look[z - Z0][x - X0];
					if (l == '.') {
						continue;
					}
					if (x < X1 && look[z - Z0][x + 1 - X0] != '.' && look[z - Z0][x + 1 - X0] != l) {
						changes++;
					}
					if (z < Z1 && look[z + 1 - Z0][x - X0] != '.' && look[z + 1 - Z0][x - X0] != l) {
						changes++;
					}
				}
			}
			report.add(String.format(Locale.ROOT, "look changes inside the pool (neighbouring columns of it drawn different ways): %d, of %d columns", changes, columns));

			Path on = Shots.shot(context, "oasis_on");
			WildsClient.settings(s -> {
				s.look = false;
				s.waves = false;
			});
			context.waitTicks(6);
			Path off = Shots.shot(context, "oasis_off");
			WildsClient.settings(s -> {
				s.look = true;
				s.waves = true;
			});
			context.waitTicks(6);
			report.add(String.format(Locale.ROOT, "look on against off: %.1f%% of pixels differ", Shots.diff(on, off)));
			Shots.write(on.getParent().resolve("oasis-results.txt"), report);
			if (changes > 0) {
				throw new AssertionError("the pool has more than one look: " + report);
			}
		}
	}

	private static void wipe(Path p) throws IOException {
		if (!Files.exists(p)) {
			return;
		}
		try (Stream<Path> all = Files.walk(p)) {
			for (Path q : all.sorted(Comparator.reverseOrder()).toList()) {
				Files.delete(q);
			}
		}
	}
}
