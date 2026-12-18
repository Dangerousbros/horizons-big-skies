package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;
import static horizons.wilds.headless.HeadlessCheck.fail;
import static horizons.wilds.headless.HeadlessCheck.resource;

import com.mojang.blaze3d.pipeline.GlslCompiler;
import com.mojang.renderpearl.api.device.DeviceFeatures;
import com.mojang.renderpearl.api.device.DeviceInfo;
import com.mojang.renderpearl.api.device.HintsAndWorkarounds;
import com.mojang.renderpearl.api.pipeline.ShaderType;
import horizons.wilds.Wilds;
import horizons.wilds.client.render.FloraPass;
import horizons.wilds.env.Habitat;
import horizons.wilds.scan.Scan;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

/**
 * The undergrowth (lib.rs {@code plant}, render.rs's {@code Plant} and its pass, flora.wgsl and light.wgsl as
 * wilds' core/flora and core/flora_light). render.rs's own tests of it need a GPU (a frame drawn: a good part of the
 * lawn covered, nothing in the sky), which the client gametest {@code FloraGameTest} does in the game; here:
 *
 * <ul>
 *   <li>the plants placed over a made-up meadow ({@link LibCheck.Stand}): every one within the reach (and the eight
 *   blocks past it lib.rs plants), standing on its ground, never on water; exactly the scan's plants whose roll is under
 *   their density times the setting; more with the setting up, none at 0;</li>
 *   <li>placed again only when the player has gone six blocks, the land has changed or the settings have;</li>
 *   <li>each plant's bytes as lib.rs made them: the species' sway, the ground's colour times its tint;</li>
 *   <li>a plant whose texture the resource packs lack left out (lib.rs's layers);</li>
 *   <li>the shaders compiled with Minecraft 26.4's GlslCompiler, both depth conventions, reading the plants' texture
 *   as {@link FloraPass} writes it.</li>
 * </ul>
 */
final class FloraCheck {
	private FloraCheck() {
	}

	static void run() throws Exception {
		placed();
		shaders();
	}

	private static void placed() {
		LibCheck.Stand host = new LibCheck.Stand();
		Wilds w = new Wilds();
		host.time++;
		w.tick(host);
		Wilds.Out o = w.out;
		int[] a = o.anchor;
		check(!o.plants.isEmpty() && o.plantsVersion == 1 && Arrays.equals(a, new int[] {0, 64, 0}),
				o.plants.size() + " plants placed round the feet (0 64 0) once the land is read; anchor " + Arrays.toString(a));
		float reach = w.settings.reach + 8.0f;
		boolean inReach = true, onGround = true, dry = true;
		for (Wilds.Plant p : o.plants) {
			float[] at = p.at();
			int bx = (int) Math.floor(at[0]) + a[0], bz = (int) Math.floor(at[2]) + a[2];
			float dx = (float) Math.floor(at[0]), dz = (float) Math.floor(at[2]);
			inReach &= dx * dx + at[1] * at[1] + dz * dz <= reach * reach;
			onGround &= at[1] == 0.0f && host.world.block(bx, 63, bz) == 1 && host.world.block(bx, 64, bz) == 0;
			dry &= host.world.block(bx, 63, bz) != 2;
			// (the foot within the block, 0.56 of it at most off its middle)
			inReach &= Math.abs(at[0] - dx - 0.5f) <= 0.281f && Math.abs(at[2] - dz - 0.5f) <= 0.281f;
		}
		check(inReach, "every plant within the reach and eight blocks past it, its foot within its block");
		check(onGround, "every plant stands on the grass (its foot on the block's top), with air over it");
		check(dry, "none on the water");
		int want = kept(host, 1.0f, a, reach);
		check(o.plants.size() == Math.min(want, Wilds.MAX_PLANTS),
				"the scan's plants whose roll is under their density times the setting (" + want + "), no others");

		// not placed again for a step or two; placed again six blocks on
		long v = o.plantsVersion;
		w.plant(new double[] {5.4, 64.0, 0.5}, w.settings);
		check(o.plantsVersion == v, "five blocks on: not placed again");
		w.plant(new double[] {6.5, 64.0, 0.5}, w.settings);
		check(o.plantsVersion == v + 1 && o.anchor[0] == 6, "six blocks on: placed again, from there");
		// the setting: twice as thick, none
		int one = o.plants.size();
		w.settings.flora = 2.0f;
		w.plant(new double[] {6.5, 64.0, 0.5}, w.settings);
		int two = o.plants.size();
		check(two > one && two == Math.min(kept(host, 2.0f, o.anchor, reach), Wilds.MAX_PLANTS),
				"undergrowth 200%: placed again at once, " + two + " plants (" + one + " at 100%)");
		w.settings.flora = 0.0f;
		w.plant(new double[] {6.5, 64.0, 0.5}, w.settings);
		check(o.plants.isEmpty(), "undergrowth 0%: none");
		w.settings.flora = 1.0f;

		// the bytes: the species' sway in the tint's alpha, the ground's colour times its tint
		float[][] albedo = new float[Habitat.Ground.COUNT][];
		albedo[Habitat.Ground.GRASS.ordinal()] = new float[] {0.6f, 0.4f, 0.8f};
		boolean[] drawn = new boolean[Habitat.SPECIES.length];
		Arrays.fill(drawn, true);
		host.time++;
		w.tick(host);
		w.readResources(new Res(host, new Wilds.PlantResources(drawn, albedo)));
		w.plant(new double[] {0.5, 64.0, 0.5}, w.settings);
		boolean bytes = !o.plants.isEmpty();
		for (Wilds.Plant p : o.plants) {
			int s = (int) p.more()[0];
			int sway = p.tint() >>> 24, g = p.ground();
			// (the meadow's grass, plains': 0x91BD59 blended over its neighbours, all plains)
			bytes &= sway == Math.round(Habitat.SPECIES[s].sway() * 255.0f)
					&& (g & 255) == Math.round(0.6f * 0x91 / 255.0f * 255.0f) && (g >>> 8 & 255) == Math.round(0.4f * 0xBD / 255.0f * 255.0f)
					&& (g >>> 16 & 255) == Math.round(0.8f * 0x59 / 255.0f * 255.0f) && (g >>> 24) == 255
					&& p.more()[1] >= 0.0f && p.more()[1] <= (float) Math.PI && p.more()[2] >= 0.0f && p.more()[2] <= 1.0f;
			Habitat.Species sp = Habitat.SPECIES[s];
			bytes &= p.at()[3] >= sp.height() * (1.0f - sp.vary()) - 1e-4f && p.at()[3] <= sp.height() * (1.0f + sp.vary()) + 1e-4f;
		}
		check(bytes, "each plant's bytes as lib.rs made them: its species' sway, its ground (0.6 0.4 0.8) times the grass's tint, "
				+ "its turn, its own number, its height within its species' range");
		// a species whose texture isn't there is left out
		int grass = 0;
		for (Wilds.Plant p : o.plants) {
			grass += p.more()[0] == 0.0f ? 1 : 0;
		}
		boolean[] noGrass = drawn.clone();
		noGrass[0] = false;
		w.readResources(new Res(host, new Wilds.PlantResources(noGrass, albedo)));
		w.plant(new double[] {0.5, 64.0, 0.5}, w.settings);
		boolean none = true;
		for (Wilds.Plant p : o.plants) {
			none &= p.more()[0] != 0.0f;
		}
		check(grass > 0 && none, String.format(Locale.ROOT,
				"short grass's texture missing (a resource pack): its %d tufts left out, %d other plants kept", grass, o.plants.size()));
		check(w.status().contains(o.plants.size() + " plants") && !w.status().contains("not drawn"),
				"/wilds status counts the plants placed, and no longer says Java draws none");
	}

	/** The scan's plants within {@code reach} of {@code anchor} kept at density setting {@code flora} (lib.rs {@code plant}'s test). */
	private static int kept(LibCheck.Stand host, float flora, int[] anchor, float reach) {
		int n = 0;
		for (Scan.ChunkInfo info : host.chunks().values()) {
			for (Scan.Flora f : info.flora) {
				float dx = f.pos[0] - anchor[0], dy = f.pos[1] - anchor[1], dz = f.pos[2] - anchor[2];
				if (f.roll < f.density * flora && dx * dx + dy * dy + dz * dz <= reach * reach) {
					n++;
				}
			}
		}
		return n;
	}

	/** The stand-in with resource packs of its own. */
	private record Res(LibCheck.Stand stand, Wilds.PlantResources resources) implements Wilds.Host {
		@Override public double[] feet() { return stand.feet(); }
		@Override public double[] eye() { return stand.eye(); }
		@Override public float yaw() { return 0.0f; }
		@Override public boolean lowEyes() { return false; }
		@Override public List<Wilds.Seen> entities() { return List.of(); }
		@Override public String block(int x, int y, int z) { return stand.block(x, y, z); }
		@Override public Long gameTime() { return stand.gameTime(); }
		@Override public Long dayTime() { return stand.dayTime(); }
		@Override public float[] weather() { return stand.weather(); }
		@Override public String biome(int x, int y, int z) { return stand.biome(x, y, z); }
		@Override public int waterColor(int x, int y, int z) { return stand.waterColor(x, y, z); }
		@Override public Wilds.Screen screen() { return stand.screen(); }
		@Override public void addParticle(boolean drop, double x, double y, double z, int tint) { }
		@Override public java.util.Optional<String> blockProperty(int x, int y, int z, String property) { return java.util.Optional.empty(); }
		@Override public boolean lookAtTheLand(int[] at, float reach) { return stand.lookAtTheLand(at, reach); }
		@Override public Map<Long, Scan.ChunkInfo> chunks() { return stand.chunks(); }
		@Override public void forgetTheLand() { stand.forgetTheLand(); }
		@Override public Scan.World world() { return stand.world(); }
		@Override public boolean loaded(int x, int z) { return stand.loaded(x, z); }
		@Override public byte[] classes() { return stand.classes(); }
		@Override public byte[] heard() { return stand.heard(); }
		@Override public boolean[] natural() { return stand.natural(); }
		@Override public void readBlocks(horizons.wilds.motes.Leaves.Breeze breeze) { stand.readBlocks(breeze); }
		@Override public void water(boolean map, boolean far, int[] here, float[] wind, boolean stale, float elapsed) { }
		@Override public horizons.wilds.water.Water.WaterMap waterMap() { return stand.waterMap(); }
		@Override public horizons.wilds.water.Water.FarMap farMap() { return null; }
		@Override public String surfaceUnder(int x, int z) { return "grass"; }
		@Override public Wilds.PlantResources plantResources() { return resources; }
	}

	private static final String SHADERS = "assets/wilds/shaders/";

	private static void shaders() throws Exception {
		String vertex = resource(SHADERS + "core/flora.vsh"), light = resource(SHADERS + "core/flora_light.fsh");
		String row = "% " + FloraPass.PER_ROW + ") * " + FloraPass.TEXELS;
		check(vertex.contains(row) && light.contains(row) && vertex.contains("ivec2(plant % " + FloraPass.PER_ROW + ", plant / " + FloraPass.PER_ROW + ")")
						&& light.contains("at_.y * " + FloraPass.PER_ROW + " + at_.x"),
				"the shaders read the plants' texture as FloraPass writes it: " + FloraPass.PER_ROW + " plants a row, " + FloraPass.TEXELS
						+ " texels each; the light a texel a plant, the same rows");
		GlslCompiler compiler;
		try {
			compiler = new GlslCompiler();
		} catch (Throwable t) {
			fail("could not start Minecraft's GlslCompiler (shaderc natives?): " + t);
			return;
		}
		DeviceInfo device = new DeviceInfo("headless check", "none", "none", false, "headless", 1.0f, null,
				new DeviceFeatures(false, false, false, false, false, false, false, false, false), Set.of(),
				new HintsAndWorkarounds(false, false, false, false), null);
		Map<String, String> includes = Map.of("wilds:common.glsl", resource(SHADERS + "include/common.glsl"));
		for (Map<String, String> defs : List.of(Map.<String, String>of(), Map.of("RENDERPEARL_DEPTH_IS_ZERO_TO_ONE", ""))) {
			String depth = defs.isEmpty() ? "depth -1 to 1" : "depth 0 to 1";
			for (String name : new String[] {"flora", "flora_light"}) {
				for (ShaderType type : new ShaderType[] {ShaderType.VERTEX, ShaderType.FRAGMENT}) {
					String file = SHADERS + "core/" + name + (type == ShaderType.VERTEX ? ".vsh" : ".fsh");
					byte[] spv = WaterShaderCheck.compile(compiler, device, "wilds:core/" + name, resource(file), type, defs, includes);
					check(spv != null, name + " " + type.name().toLowerCase() + " compiles (" + depth + ", "
							+ (spv == null ? "failed" : spv.length + " bytes of SPIR-V") + ")");
				}
			}
		}
		compiler.close();
	}
}
