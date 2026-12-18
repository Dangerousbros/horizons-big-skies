package horizons.packtests.gametest;

import horizons.bigskies.client.SkiesGlue;
import horizons.bigskies.client.render.SkyPass;
import horizons.packtests.gametest.Places.Place;
import horizons.ranges.api.Ranges;
import horizons.ranges.api.Senses;
import horizons.wilds.client.WaterMaps;
import horizons.wilds.client.WildsClient;
import horizons.wilds.client.render.FloraPass;
import horizons.wilds.client.render.MotesPass;
import horizons.wilds.client.render.PassTimer;
import horizons.wilds.client.render.Render;
import horizons.wilds.client.render.WorldDrawn;
import horizons.wilds.water.Water;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Optional;
import java.util.function.Predicate;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.fabricmc.fabric.api.client.gametest.v1.screenshot.TestScreenshotOptions;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.worldselection.WorldCreationUiState;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.world.level.levelgen.Heightmap;

/**
 * The whole pack in the real game: Ranges, Big Skies and Wilds loaded together (with Sodium, no shader pack), in a
 * Ranges world of seed 20261112 and then a vanilla world of the same seed. In each, three places found by asking the
 * terrain ({@link Places}): a river, a coast on open sea, a mountain view. In each place: screenshots with everything
 * on, with Wilds' passes off and with Big Skies' off; checks that Wilds hears Ranges' currents and its water map runs
 * with them, that the water moves and the sea breaks white on the shore, that Big Skies' sky draws and Wilds' passes
 * come after it in the frame; the frame times and each mod's cost; and at the end, the log's errors.
 *
 * <p>Run (opens a game window, plays itself): {@code gradlew :pack-tests:runClientGameTest}. Screenshots land in
 * {@code build/run/clientGameTest/screenshots}; the pictures and {@code pack_results.txt} are copied to
 * {@code pack-tests/docs}.
 */
public final class PackGameTest implements FabricClientGameTest {
	static final long SEED = 20261112L;
	static final int W = 960, H = 540;
	static final int FOV = 70;

	private final List<String> report = new ArrayList<>();
	private final List<String> failures = new ArrayList<>();
	private final List<Path> pictures = new ArrayList<>();

	@Override
	public void runTest(ClientGameTestContext context) {
		context.runOnClient(mc -> {
			mc.options.renderDistance().set(10);
			mc.options.enableVsync().set(false);
			mc.options.framerateLimit().set(260);
			// (not the 30 fps cap the game sets after a minute without input: it clocks the GPU down)
			mc.options.inactivityFpsLimit().set(net.minecraft.client.InactivityFpsLimit.MINIMIZED);
			mc.options.cloudStatus().set(net.minecraft.client.CloudStatus.OFF);
			mc.options.particles().set(net.minecraft.server.level.ParticleStatus.MINIMAL);
			mc.options.fov().set(FOV);
			mc.options.fovEffectScale().set(0.0);
			mc.options.bobView().set(false);
		});
		report.add("whole-pack client gametest: Ranges, Big Skies, Wilds and Sodium; seed " + SEED + "; " + W + "x" + H + ", fov " + FOV);
		try {
			world(context, true);
			world(context, false);
		} catch (Throwable t) {
			failures.add("the test stopped: " + t);
			report.add("STOPPED: " + t);
			throw t;
		} finally {
			report.add("");
			logErrors();
			report.add("");
			report.add(failures.isEmpty() ? "PASS" : "FAIL: " + String.join("; ", failures));
			finish();
		}
		if (!failures.isEmpty()) {
			throw new AssertionError("The pack: " + failures);
		}
	}

	// ---- one world ----------------------------------------------------------------------------------------------

	private void world(ClientGameTestContext context, boolean ranges) {
		String kind = ranges ? "ranges" : "vanilla";
		report.add("");
		report.add("==== " + (ranges ? "a Ranges world (ranges:ranges)" : "a vanilla world (minecraft:normal), the pack installed") + " ====");
		try (TestSingleplayerContext world = context.worldBuilder().setUseConsistentSettings(false)
				.adjustSettings(ui -> preset(ui, ranges ? "ranges" : "minecraft", ranges ? "ranges" : "normal")).create()) {
			String generator = world.getServer().computeOnServer(s -> s.overworld().getChunkSource().getGenerator().getClass().getName());
			long seed = world.getServer().computeOnServer(s -> s.overworld().getSeed());
			report.add("generator: " + generator + "; seed " + seed);
			boolean isRanges = generator.endsWith("RangesChunkGenerator");
			if (isRanges != ranges || seed != SEED) {
				failures.add(kind + ": the world made is not the one asked for (" + generator + ", seed " + seed + ")");
				return;
			}
			world.getServer().runCommand("gamemode spectator @a");
			world.getServer().runCommand("weather clear");
			world.getServer().runCommand("time set 5000");
			context.runOnClient(mc -> {
				if (!mc.gui.hud.isHidden()) {
					mc.gui.hud.toggle();
				}
			});
			waitSodium(context, 2400);
			int[] spawn = context.computeOnClient(mc -> new int[]{(int) Math.floor(mc.player.getX()), (int) Math.floor(mc.player.getZ())});

			// the sky: Big Skies starts once its server half has said which world this is
			int t = until(context, mc -> SkyPass.live() && SkyPass.ran > 0, 600);
			report.add("Big Skies' pass live after " + t + " ticks; " + skies(context, "status").replace('\n', ' '));
			skies(context, "clear");
			skies(context, "wind auto");

			Place[] places = ranges ? Places.ranges(SEED, spawn[0], spawn[1], report)
					: world.getServer().computeOnServer(s -> Places.vanilla(s.overworld(), spawn[0], spawn[1], report));
			for (Place p : places) {
				if (p == null) {
					failures.add(kind + ": a place was not found");
					report.add("a place was not found");
					continue;
				}
				scene(context, world, kind, ranges, p);
			}

			report.add(String.format(Locale.ROOT, "%s world: Wilds' passes ran %d frames, broken %s; Big Skies' pass ran %d frames, failed %s",
					kind, WorldDrawn.frames(), WorldDrawn.broken(), SkyPass.ran, SkyPass.failed()));
			if (WorldDrawn.broken()) {
				failures.add(kind + ": Wilds' passes broke");
			}
			if (SkyPass.failed()) {
				failures.add(kind + ": Big Skies' pass failed");
			}
		}
	}

	/** Create World: seed 20261112 and the world type asked for. */
	private static void preset(WorldCreationUiState ui, String ns, String path) {
		ui.setSeed(Long.toString(SEED));
		ResourceKey<net.minecraft.world.level.levelgen.presets.WorldPreset> key = ResourceKey.create(Registries.WORLD_PRESET, Identifier.fromNamespaceAndPath(ns, path));
		for (WorldCreationUiState.WorldTypeEntry e : ui.getNormalPresetList()) {
			if (e.preset() != null && e.preset().is(key)) {
				ui.setWorldType(e);
				return;
			}
		}
		throw new AssertionError("World type " + ns + ":" + path + " is not listed in Create World");
	}

	// ---- one place ----------------------------------------------------------------------------------------------

	private void scene(ClientGameTestContext context, TestSingleplayerContext world, String kind, boolean ranges, Place p) {
		String name = kind + "_" + p.name();
		world.getServer().runCommand(p.name().equals("coast") ? "time set 2500" : "time set 5000");
		report.add("");
		report.add("== " + name + ": " + p.how());

		// there, high enough for the land under it, until its chunks are drawn; then down to its real ground
		// (a mountain view sees further: 16 chunks there, 10 elsewhere)
		boolean far = p.name().equals("mountain");
		context.runOnClient(mc -> mc.options.renderDistance().set(far ? 16 : 10));
		tp(world, p.cx() + 0.5, 260, p.cz() + 0.5, 0, 30);
		context.waitTicks(20);
		// (the camera's column, what it looks at and the land between them loaded: ClientLevel.hasChunk is true for the
		// empty chunk too, so a column counts as loaded once it has ground)
		int loadedIn = until(context, mc -> {
			for (double f = 0.0; f <= 1.0; f += 0.25) {
				if (!loaded(mc, (int) Math.floor(p.cx() + (p.tx() - p.cx()) * f), (int) Math.floor(p.cz() + (p.tz() - p.cz()) * f))) {
					return false;
				}
			}
			return true;
		}, 2400);
		waitSodium(context, 2400);
		double[] cam = context.computeOnClient(mc -> {
			int ground = mc.level.getHeight(Heightmap.Types.MOTION_BLOCKING, p.cx(), p.cz());
			double ty = p.ty();
			int tx = (int) Math.floor(p.tx()), tz = (int) Math.floor(p.tz());
			if (loaded(mc, tx, tz)) {
				// (the target's real surface, where it is loaded: the water's top or the land's)
				int top = mc.level.getHeight(Heightmap.Types.MOTION_BLOCKING, tx, tz);
				if (top > mc.level.getMinY() + 1) {
					ty = top - 0.5;
				}
			}
			return new double[]{p.cx() + 0.5, ground + p.lift(), p.cz() + 0.5, ty};
		});
		double dx = p.tx() - cam[0], dy = cam[3] - (cam[1] + 1.62), dz = p.tz() - cam[2];
		float yaw = (float) Math.toDegrees(Math.atan2(-dx, dz));
		// (a mountain view looks out over the land, not down at the slope at its feet)
		float pitch = (float) Math.max(2.0, Math.min(far ? 18.0 : 40.0, -Math.toDegrees(Math.atan2(dy, Math.hypot(dx, dz)))));
		tp(world, cam[0], cam[1], cam[2], yaw, pitch);
		report.add(String.format(Locale.ROOT, "camera %.1f %.1f %.1f (feet), yaw %.1f, pitch %.1f, looking at %.1f %.1f %.1f; its land loaded after %d ticks",
				cam[0], cam[1], cam[2], yaw, pitch, p.tx(), cam[3], p.tz(), loadedIn));
		context.waitTicks(20);
		waitSodium(context, 1200);

		// the wind: onshore at the coast (from the sea), the weather's own elsewhere
		if (p.name().equals("coast")) {
			double from = Math.toDegrees(Math.atan2(p.tz() - cam[2], p.tx() - cam[0]));
			skies(context, String.format(Locale.ROOT, "wind %.0f 14", (from % 360 + 360) % 360));
		} else {
			skies(context, "wind auto");
		}

		// Wilds' water map made round the camera, its chunks read (WaterMaps, on its own thread)
		int[] origin = {(int) Math.floor(cam[0]) - Water.SIDE / 2, (int) Math.floor(cam[2]) - Water.SIDE / 2};
		int mapTicks = until(context, mc -> Render.FRAME.water != null && Render.FRAME.water.origin[0] == origin[0]
				&& Render.FRAME.water.origin[1] == origin[1] && !WaterMaps.busy(), 900);
		// (at the coast, time for Wilds' sea to rise with Big Skies' wind)
		context.waitTicks(p.name().equals("coast") ? 240 : 60);
		until(context, mc -> !WaterMaps.busy(), 600);

		// Ranges, through its API (what Wilds and Big Skies read): the senses here
		int sx = (int) Math.floor(cam[0]), sz = (int) Math.floor(cam[2]);
		int sensesTicks = until(context, mc -> Ranges.api().senses(sx, sz).filter(s -> Math.abs(s.x() - sx) <= 10 && Math.abs(s.z() - sz) <= 10).isPresent(),
				ranges ? 900 : 100);
		Optional<Senses> senses = Ranges.api().senses(sx, sz);
		if (ranges) {
			if (senses.isEmpty()) {
				failures.add(name + ": Ranges' API said nothing here");
				report.add("Ranges' API: nothing");
			} else {
				Senses s = senses.get();
				long flowing = s.flow().points().stream().filter(f -> f != null).count();
				report.add(String.format(Locale.ROOT, "Ranges' API senses here (after %d ticks): ground %.1f, water %.1f, %.0f blocks to the sea, shore %s, exposure %.2f, "
								+ "%d streams (nearest: %s), flow lattice %d of %d points on running water",
						sensesTicks, s.ground(), s.water(), s.toSea(), s.shore(), s.exposure(), s.streams().size(),
						s.streams().isEmpty() ? "none" : String.format(Locale.ROOT, "%.1f blocks/s, %.0f wide, at %.0f %.0f", s.streams().get(0).speed(),
								s.streams().get(0).width(), s.streams().get(0).x(), s.streams().get(0).z()),
						flowing, s.flow().points().size()));
			}
		} else {
			report.add("Ranges' API here: " + (senses.isEmpty() ? "nothing (as it must: not a Ranges world)" : "SENSES " + senses.get())
					+ "; seed " + Ranges.api().seed());
			if (senses.isPresent() || Ranges.api().seed().isPresent()) {
				failures.add(name + ": Ranges answered in a vanilla world");
			}
		}

		// Wilds: what it heard of Ranges' currents, and its water map's flow
		if (p.name().equals("river") && ranges) {
			until(context, mc -> WildsClient.wilds().currents.size() > 0, 600);
			// (the map made again with the currents heard: the next one after they came in)
			context.waitTicks(40);
			until(context, mc -> !WaterMaps.busy(), 600);
		}
		String[] wilds = context.computeOnClient(mc -> new String[]{
				Integer.toString(WildsClient.wilds().currents.size()), WildsClient.wilds().status(), mapFlow(p)});
		int currents = Integer.parseInt(wilds[0]);
		report.add("Wilds: " + wilds[1]);
		report.add("Wilds' water map (made after " + mapTicks + " ticks): " + (Render.FRAME.water == null ? "none"
				: WaterMaps.describe(Render.FRAME.water, WaterMaps.coverage())));
		report.add("Wilds heard " + currents + " current points from Ranges; " + wilds[2]);
		if (ranges && p.name().equals("river")) {
			if (currents <= 0) {
				failures.add(name + ": Wilds heard no currents from Ranges");
			}
			if (!wilds[2].startsWith("RANGES-FLOW")) {
				failures.add(name + ": Wilds' water map has no flow from Ranges' currents near the river");
			}
		}
		if (!ranges && currents != 0) {
			failures.add(name + ": Wilds heard currents in a vanilla world");
		}
		if (!wilds[1].contains("sky from big_skies")) {
			failures.add(name + ": Wilds does not read its sky from Big Skies");
		}

		shots(context, name, p, pitch, ranges);
		measure(context, name);
		context.runOnClient(mc -> mc.options.renderDistance().set(10));
	}

	/**
	 * The water map's flow: of its running columns, how many have Ranges' current at them ({@code Shore.flow}, which is
	 * {@code currents.at}), their mean and fastest speed. Starts {@code RANGES-FLOW} when some do. Client thread.
	 */
	private static String mapFlow(Place p) {
		Water.WaterMap m = Render.FRAME.water;
		if (m == null) {
			return "no water map";
		}
		var currents = WildsClient.wilds().currents;
		int running = 0, fromRanges = 0, withFlow = 0;
		double sum = 0, top = 0;
		for (int j = 0; j < Water.SIDE; j++) {
			for (int i = 0; i < Water.SIDE; i++) {
				int k = j * Water.SIDE + i;
				if (m.b[k * 4 + 3] != Water.Kind.RUNNING) {
					continue;
				}
				running++;
				double sp = Math.hypot(m.b[k * 4], m.b[k * 4 + 1]);
				float[] f = currents.at(m.origin[0] + i + 0.5, m.origin[1] + j + 0.5);
				if (f != null && Math.hypot(f[0], f[1]) > 0.05) {
					fromRanges++;
					if (sp > 0.05) {
						withFlow++;
						sum += sp;
						top = Math.max(top, sp);
					}
				}
			}
		}
		return String.format(Locale.ROOT, "%sthe map's running columns: %d; with Ranges' current at them (Shore.flow): %d, %d of them flowing in the map, "
				+ "mean %.2f blocks/s, fastest %.2f", withFlow > 0 ? "RANGES-FLOW: " : "", running, fromRanges, withFlow,
				withFlow == 0 ? 0 : sum / withFlow, top);
	}

	// ---- pictures and their checks ------------------------------------------------------------------------------

	private void shots(ClientGameTestContext context, String name, Place p, float pitch, boolean ranges) {
		int from = Pics.horizon(pitch, FOV, H) + 6;
		// everything on
		wilds(true, true);
		context.waitTicks(10);
		Path all = shot(context, "pack_" + name + "_all", true);
		// the water alone moving: the motes and the undergrowth (which drift and sway) off
		wilds(true, false);
		context.waitTicks(5);
		Path w0 = shot(context, "pack_" + name + "_water_t0", false);
		context.waitTicks(5);
		Path w5 = shot(context, "pack_" + name + "_water_t5", false);
		// Wilds' passes off
		wilds(false, false);
		context.waitTicks(5);
		Path o0 = shot(context, "pack_" + name + "_wilds_off", true);
		context.waitTicks(5);
		Path o5 = shot(context, "pack_" + name + "_wilds_off_t5", false);
		wilds(true, true);
		// Big Skies' pass off (its sky, clouds and fog: vanilla's back)
		skies(context, "off");
		context.waitTicks(10);
		Path skiesOff = shot(context, "pack_" + name + "_skies_off", true);
		skies(context, "on");
		int back = until(context, mc -> SkyPass.live(), 200);
		context.waitTicks(10);

		double moving = Pics.changedBelow(w0, w5, from), still = Pics.changedBelow(o0, o5, from);
		// (on the pixels Wilds' water draws: those that differ with it on and off)
		double movingOnWater = Pics.changedWhere(w0, w5, w0, o0, from), stillOnWater = Pics.changedWhere(o0, o5, w0, o0, from);
		double wildsAdds = Pics.changedBelow(w0, o0, from), skiesAdds = Pics.changed(all, skiesOff);
		int whiteOn = Pics.foamAdded(w0, o0, from), whiteOff = Pics.foamAdded(o0, w0, from);
		double blue = Pics.blueBelow(o0, from);
		report.add(String.format(Locale.ROOT, "pictures (below the horizon, row %d of %d): water %.1f%% blue-dominant; Wilds on vs off %.2f%% changed; "
						+ "moving in 5 ticks: %.2f%% with Wilds' water on, %.2f%% off (on the pixels Wilds draws: %.2f%% on, %.2f%% off); foam (bright white or blue-white) pixels Wilds adds %d, takes away %d; Big Skies on vs off %.2f%% of the picture; "
						+ "sky brightness %.0f with Big Skies, %.0f without; its pass live again after %d ticks",
				from, H, blue, wildsAdds, moving, still, movingOnWater, stillOnWater, whiteOn, whiteOff, skiesAdds, Pics.skyBrightness(all, Math.max(from - 12, 1)),
				Pics.skyBrightness(skiesOff, Math.max(from - 12, 1)), back));
		if (skiesAdds < 1.0) {
			failures.add(name + ": Big Skies' pass changed nothing on screen");
		}
		if (back < 0) {
			failures.add(name + ": Big Skies did not come back on");
		}
		if (p.name().equals("river") && ranges) {
			if (!(movingOnWater > 2.0 && movingOnWater > 2.0 * stillOnWater)) {
				failures.add(String.format(Locale.ROOT, "%s: the river's water does not move (%.2f%% of its pixels on, %.2f%% off)", name, movingOnWater, stillOnWater));
			}
		}
		if (p.name().equals("coast") && ranges) {
			if (!(movingOnWater > 2.0 && movingOnWater > 2.0 * stillOnWater)) {
				failures.add(String.format(Locale.ROOT, "%s: the sea does not move (%.2f%% of its pixels on, %.2f%% off)", name, movingOnWater, stillOnWater));
			}
			if (!(whiteOn >= 150 && whiteOn > 2 * whiteOff)) {
				failures.add(String.format(Locale.ROOT, "%s: no foam at the shore (%d foam pixels added, %d taken away)", name, whiteOn, whiteOff));
			}
		}
		if (p.name().equals("coast") || p.name().equals("river")) {
			if (wildsAdds < 0.3) {
				failures.add(String.format(Locale.ROOT, "%s: Wilds' water changed nothing on screen (%.2f%%)", name, wildsAdds));
			}
		}
	}

	/** Frame times and each mod's cost: everything on, then Wilds' and Big Skies' passes both off. */
	private void measure(ClientGameTestContext context, String name) {
		wilds(true, true);
		context.waitTicks(20);
		waitSodium(context, 1200);
		Frames.reset();
		PassTimer.reset();
		SkyPass.resetTimes();
		SkyPass.timing = true;
		long skyBefore = SkyPass.ran, wildsBefore = WorldDrawn.frames();
		context.waitTicks(200);
		SkyPass.timing = false;
		double[] f = Frames.frameTimes(), sky = Frames.skyCost(), wc = Frames.wildsCost(), gpu = SkyPass.gpuTimes();
		long[] order = Frames.order();
		String wildsTimer = PassTimer.summary();
		report.add(String.format(Locale.ROOT, "frames, all on: mean %.2f ms (%.0f fps), p95 %.2f ms over %d frames%s",
				f[0], f[0] > 0 ? 1000 / f[0] : 0, f[1], (int) f[2], f[0] > 30 ? " (CAPPED near 30 fps: GPU clocks down; the GPU times below read high)" : " (uncapped)"));
		report.add(String.format(Locale.ROOT, "  Big Skies' pass, render thread: mean %.3f ms, p95 %.3f ms over %d frames; GPU: mean %.3f ms, p95 %.3f ms over %d frames",
				sky[0], sky[1], (int) sky[2], gpu[0], gpu[2], (int) gpu[3]));
		report.add(String.format(Locale.ROOT, "  Wilds' WorldDrawn.frame, render thread (its frame step and passes): mean %.3f ms, p95 %.3f ms over %d frames", wc[0], wc[1], (int) wc[2]));
		report.add("  Wilds' PassTimer (its passes alone): " + wildsTimer);
		report.add(String.format(Locale.ROOT, "  order in the frame: Big Skies then Wilds in %d frames, Wilds before Big Skies in %d, Big Skies alone %d, Wilds alone %d, "
				+ "neither %d, of %d; last frame: %s", order[0], order[1], order[2], order[3], order[4], order[5], Frames.lastOrder()));
		if (order[1] > 0) {
			failures.add(name + ": Wilds' passes ran before Big Skies' sky in " + order[1] + " frames");
		}
		if (order[0] == 0 || SkyPass.ran == skyBefore || WorldDrawn.frames() == wildsBefore) {
			failures.add(name + ": the two mods' passes did not both run in a frame (sky " + (SkyPass.ran - skyBefore) + ", Wilds "
					+ (WorldDrawn.frames() - wildsBefore) + ")");
		}
		// the same view with both mods' passes off, for the frame time they cost together
		wilds(false, false);
		skies(context, "off");
		context.waitTicks(20);
		Frames.reset();
		context.waitTicks(120);
		double[] off = Frames.frameTimes();
		skies(context, "on");
		wilds(true, true);
		until(context, mc -> SkyPass.live(), 200);
		report.add(String.format(Locale.ROOT, "frames, Wilds' and Big Skies' passes off: mean %.2f ms, p95 %.2f ms over %d frames", off[0], off[1], (int) off[2]));
	}

	// ---- the mods' switches -------------------------------------------------------------------------------------

	/** Wilds' water (its look and waves) on or off, and its motes and undergrowth. */
	private static void wilds(boolean water, boolean drifting) {
		WildsClient.settings(s -> {
			s.look = water;
			s.waves = water;
		});
		MotesPass.setOn(drifting);
		FloraPass.setOn(drifting);
	}

	/** A {@code /skies} command, as a player types it (client thread). */
	private static String skies(ClientGameTestContext context, String command) {
		return context.computeOnClient(mc -> SkiesGlue.get().skies.command(command).orElse(""));
	}

	// ---- helpers ------------------------------------------------------------------------------------------------

	private static void tp(TestSingleplayerContext world, double x, double y, double z, float yaw, float pitch) {
		world.getServer().runCommand(String.format(Locale.ROOT, "tp @a %.2f %.2f %.2f %.1f %.1f", x, y, z, yaw, pitch));
	}

	/** Ticks until {@code done} held (on the client thread), or -1 past {@code most}. */
	private static int until(ClientGameTestContext context, Predicate<Minecraft> done, int most) {
		for (int t = 0; t < most; t++) {
			if (context.computeOnClient(mc -> done.test(mc))) {
				return t;
			}
			context.waitTick();
		}
		return -1;
	}

	/** Whether the client has column x z: its chunk received (it has ground over the world's floor). */
	private static boolean loaded(Minecraft mc, int x, int z) {
		return mc.level.getHeight(Heightmap.Types.MOTION_BLOCKING, x, z) > mc.level.getMinY() + 1;
	}

	/** Fabric's waitForChunksRender watches vanilla's chunk renderer, which Sodium replaces: ask Sodium. */
	private static void waitSodium(ClientGameTestContext context, int most) {
		until(context, mc -> {
			var r = net.caffeinemc.mods.sodium.client.render.SodiumWorldRenderer.instanceNullable();
			return r != null && r.getVisibleChunkCount() > 0 && r.isTerrainRenderComplete();
		}, most);
	}

	private Path shot(ClientGameTestContext context, String name, boolean keep) {
		Path p = context.takeScreenshot(TestScreenshotOptions.of(name).withSize(W, H));
		if (keep) {
			pictures.add(p);
		}
		return p;
	}

	/** The client's log so far: every ERROR line and exception, the known harmless ones set apart. */
	private void logErrors() {
		Path log = Path.of("logs", "latest.log");
		report.add("==== the log (" + log.toAbsolutePath() + ") ====");
		List<String> lines;
		try {
			lines = Files.readAllLines(log, StandardCharsets.UTF_8);
		} catch (IOException e) {
			report.add("could not read it: " + e);
			failures.add("the log could not be read");
			return;
		}
		List<String> ignored = new ArrayList<>(), errors = new ArrayList<>();
		for (int i = 0; i < lines.size(); i++) {
			String l = lines.get(i);
			boolean error = l.contains("/ERROR]") || l.contains("/FATAL]");
			boolean exception = !error && (l.matches("^(\\S+\\.)+\\w*(Exception|Error)(: .*)?$") || l.startsWith("Caused by: "));
			if (!error && !exception) {
				continue;
			}
			String why = harmless(l, i + 1 < lines.size() ? lines.get(i + 1) : "");
			(why != null ? ignored : errors).add((why != null ? "[" + why + "] " : "") + l.trim());
		}
		report.add("ERROR lines and exceptions: " + errors.size() + " (" + ignored.size() + " known harmless, listed after)");
		errors.forEach(e -> report.add("  " + e));
		ignored.forEach(e -> report.add("  ignored " + e));
		long fromMods = errors.stream().filter(PackGameTest::fromMods).count();
		if (fromMods > 0) {
			failures.add(fromMods + " ERROR lines or exceptions from the pack's mods in the log");
		}
		if (errors.size() > fromMods) {
			report.add("(" + (errors.size() - fromMods) + " of them not from the pack's mods)");
		}
	}

	/** Why a log line is known harmless dev-environment noise, or null. */
	private static String harmless(String line, String next) {
		if (line.contains("Realms") || line.contains("realms") || next.contains("realms")) {
			return "Realms in a dev environment (no account: 401)";
		}
		if (line.contains("status: 401") || line.contains("status=401") || line.contains("Status: 401") || line.contains("Failed to fetch user properties")) {
			return "no Minecraft account in a dev environment (401)";
		}
		if (line.contains("Anisotropic Filtering")) {
			return "the dev run's options.txt (anisotropic filtering 0)";
		}
		if (line.contains("loader_get_json")) {
			return "the Vulkan loader: other software's layers registered on this PC";
		}
		if (line.contains("NOTICE.md")) {
			return "Wilds' NOTICE.md is not a resource path";
		}
		return null;
	}

	private static boolean fromMods(String line) {
		String l = line.toLowerCase(Locale.ROOT);
		return l.contains("ranges") || l.contains("big_skies") || l.contains("big skies") || l.contains("bigskies") || l.contains("wilds")
				|| l.contains("horizons.") || l.contains("pack_tests");
	}

	/** The results and the pictures, in the run's screenshots folder and copied to pack-tests/docs. */
	private void finish() {
		try {
			Path dir = pictures.isEmpty() ? Path.of("screenshots") : pictures.get(0).getParent();
			Files.createDirectories(dir);
			Path results = dir.resolve("pack_results.txt");
			Files.write(results, report, StandardCharsets.UTF_8);
			String docs = System.getProperty("pack.docs");
			if (docs != null) {
				Path d = Path.of(docs);
				Files.createDirectories(d);
				Files.copy(results, d.resolve("pack_results.txt"), StandardCopyOption.REPLACE_EXISTING);
				for (Path p : pictures) {
					// (Fabric numbers its screenshots: 0001_pack_... ; the docs keep the names)
					String file = p.getFileName().toString().replaceFirst("^\\d+_", "");
					Files.copy(p, d.resolve(file), StandardCopyOption.REPLACE_EXISTING);
				}
			}
		} catch (IOException e) {
			throw new RuntimeException(e);
		}
	}
}
