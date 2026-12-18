package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;
import static horizons.wilds.headless.HeadlessCheck.say;

import horizons.wilds.Wilds;
import horizons.wilds.env.Cave;
import horizons.wilds.env.Habitat;
import horizons.wilds.land.Senses;
import horizons.wilds.land.Sky;
import horizons.wilds.motes.Leaves;
import horizons.wilds.motes.Motes;
import horizons.wilds.scan.Scan;
import horizons.wilds.water.Water;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Optional;

/**
 * lib.rs's tests ({@code rebase_tests}), and what else of lib.rs can be checked without the game: the settings kept
 * and read back, riding and climbing, Big Skies' fog fading the far motes, Ranges' senses heard, and the whole of it,
 * the tick and the frame, run over a made-up land through a stand-in {@link Wilds.Host}.
 */
final class LibCheck {
	private LibCheck() {
	}

	static void run() {
		theWatersClockAndPatternsAreTakenBackOnlyWhenNoOneSeesThemJump();
		settings();
		ridingAndClimbing();
		fog();
		rangesSenses();
		aMinuteInAMeadow();
	}

	private static boolean same(Wilds.Rebased r, float seconds, int[] anchor) {
		return r.seconds() == seconds && Arrays.equals(r.anchor(), anchor);
	}

	/** lib.rs {@code rebase_tests}: the same five cases, the same numbers. */
	private static void theWatersClockAndPatternsAreTakenBackOnlyWhenNoOneSeesThemJump() {
		// a first map: measured from the 1024 below its corner, as before
		check(same(Wilds.rebaseUnseen(10.0f, null, new int[] {1500, -30}, false), 10.0f, new int[] {1024, -1024}),
				"a first map: measured from the 1024 below its corner");
		// past the hour and 1024 blocks on, with water in sight: nothing jumps
		check(same(Wilds.rebaseUnseen(3700.0f, new int[] {1024, -1024}, new int[] {2400, -30}, false), 3700.0f, new int[] {1024, -1024}),
				"past the hour and 1024 blocks on, with water in sight: nothing jumps");
		// the same with none in sight: both taken back
		check(same(Wilds.rebaseUnseen(3700.0f, new int[] {1024, -1024}, new int[] {2400, -30}, true), 100.0f, new int[] {2048, -1024}),
				"the same with none in sight: both taken back");
		// never unseen: taken back anyway before the numbers grow too coarse
		check(same(Wilds.rebaseUnseen(14_400.5f, new int[] {0, 0}, new int[] {8200, 0}, false), 0.5f, new int[] {8192, 0}),
				"never unseen: taken back anyway before the numbers grow too coarse");
		// no map: the block kept
		check(same(Wilds.rebaseUnseen(5.0f, new int[] {0, 0}, null, true), 5.0f, new int[] {0, 0}), "no map: the block kept");
	}

	private static void settings() {
		Wilds.Settings d = new Wilds.Settings();
		check(d.on && d.volume == 0.5f && d.motes == 1.0f && d.flora == 1.0f && d.reach == 48.0f && d.waves && d.look && d.wind && d.beach,
				"the settings as made: on, sound 50%, motes and undergrowth as made, reach 48, waves, look, wind and beach on");
		Map<String, String> saved = new HashMap<>();
		Wilds.Settings s = d.copy();
		s.volume = 0.3f;
		s.waves = false;
		s.reach = 64.0f;
		s.save(saved::put);
		Wilds.Settings back = Wilds.Settings.load(saved::get);
		check(back.equals(s), "saved and read back, the same (" + saved + ")");
		Map<String, String> odd = Map.of("sound", "2.5", "reach", "4", "motes", "NaN", "on", "off", "beach", "yes", "flora", "x");
		Wilds.Settings held = Wilds.Settings.load(odd::get);
		check(held.volume == 1.0f && held.reach == 16.0f && held.motes == 1.0f && !held.on && held.beach && held.flora == 1.0f,
				"what is read is held to its range: sound to full, reach to 16 at least, nonsense to the default, anything but off on");
		check(Math.abs(Wilds.stepSound(0.5f, 1.0f) - 0.6f) < 1e-6f && Wilds.stepSound(1.0f, 1.0f) == 1.0f && Wilds.stepSound(0.04f, -1.0f) == 0.0f,
				"the sound a tenth a step, held between silence and full");
		check(Wilds.amount(0.0f).equals("None") && Wilds.amount(0.5f).equals("Sparse") && Wilds.amount(1.0f).equals("Normal")
				&& Wilds.amount(2.0f).equals("Lush") && Wilds.nextAmount(1.75f) == 0.0f && Wilds.nextAmount(0.0f) == 0.5f,
				"the amounts in words, and round again");
	}

	private static void ridingAndClimbing() {
		double[] feet = {10.5, 64.0, 10.5};
		check(Wilds.riding(List.of(new Wilds.Seen("minecraft:oak_boat", new double[] {10.6, 63.6, 10.4})), feet),
				"in a boat: riding");
		check(!Wilds.riding(List.of(new Wilds.Seen("minecraft:oak_boat", new double[] {14.0, 63.6, 10.4}),
				new Wilds.Seen("minecraft:zombie", new double[] {10.5, 64.0, 10.5})), feet), "a boat four blocks off, a zombie at the feet: not riding");
		check(Wilds.climbing("minecraft:ladder") && Wilds.climbing("minecraft:cave_vines") && !Wilds.climbing("minecraft:air"),
				"on a ladder or a vine: climbing");
	}

	/**
	 * Big Skies' fog (docs/modpack-synergy.md, "Fog fades the near detail"): lib.rs {@code read_sky} eases the env's fog
	 * to the sky's (the sea fog as much as the sea is near), and {@code frame} fades the far motes by it and draws the
	 * undergrowth less far.
	 */
	private static void fog() {
		Wilds w = new Wilds();
		Sky.Weather thick = new Sky.Weather(1.0f, 0.0f, 4.0f, 0.0f, 0.0f, 0.0f, 0.4f, 0.8f, 0.0f, List.of(), 10.0);
		for (int i = 0; i < 200; i++) {
			w.readSky(thick);
		}
		float fog = w.env.fog;
		check(Math.abs(fog - 0.8f) < 0.01f, String.format(Locale.ROOT, "the sky's valley fog of 0.8: the env's eases to it (%.3f)", fog));
		Wilds seaOnly = new Wilds();
		Sky.Weather sea = new Sky.Weather(1.0f, 0.0f, 4.0f, 0.0f, 0.0f, 0.0f, 0.4f, 0.0f, 0.9f, List.of(), 10.0);
		for (int i = 0; i < 200; i++) {
			seaOnly.readSky(sea);
		}
		check(seaOnly.env.fog < 0.01f, "the sea fog, with no sea near: none");
		for (int i = 0; i < 200; i++) {
			w.readSky(null);
		}
		check(w.env.fog == 0.0f, "Big Skies gone (or its sky off): no fog at all");
		// the frame: the far motes faded, the undergrowth's reach shortened
		Stand host = new Stand();
		Wilds m = new Wilds();
		for (int i = 0; i < 400; i++) {
			host.time++;
			m.tick(host);
			m.frame(host, 0.05f, host.eye(), 0.0f, 0.0f);
		}
		m.settings.wind = false;
		// (the same motes drawn, the clock held, clear and in a fog of 0.8: matched by where they are)
		Map<String, Float> clear = alphas(m, host, 0.0f), foggy = alphas(m, host, 0.8f);
		int near = 0, far = 0, nearOk = 0, farOk = 0;
		for (Map.Entry<String, Float> e : clear.entrySet()) {
			Float f = foggy.get(e.getKey());
			if (f == null || e.getValue() <= 0.0f) {
				continue;
			}
			double d = Double.parseDouble(e.getKey().split(" ")[0]);
			float want = 1.0f - 0.7f * 0.8f * (float) Math.min(d / Motes.RADIUS, 1.0);
			if (d < 4.0) {
				near++;
				nearOk += Math.abs(f / e.getValue() - want) < 0.01f ? 1 : 0;
			} else if (d > Motes.RADIUS * 0.8) {
				far++;
				farOk += Math.abs(f / e.getValue() - want) < 0.01f ? 1 : 0;
			}
		}
		check(near + far > 0 && nearOk == near && farOk == far, String.format(Locale.ROOT,
				"fog: each mote faded by 1 - 0.7 fog times how far toward the motes' edge it is (%d near, %d far, of %d drawn)", near, far, clear.size()));
		check(Math.abs(m.out.reach - 48.0f * (1.0f - 0.55f * 0.8f)) < 0.01f, "fog: the undergrowth drawn less far (reach times 1 - 0.55 fog)");
	}

	/** Each mote drawn ("distance x y z"): its alpha, after a frame with the clock held in fog {@code fog}. */
	private static Map<String, Float> alphas(Wilds m, Stand host, float fog) {
		m.env.fog = fog;
		double[] eye = host.eye();
		m.frame(host, 0.0f, eye, 0.0f, 0.0f);
		Map<String, Float> out = new HashMap<>();
		for (Motes.Drawn d : m.out.motes) {
			double dx = d.pos[0] - eye[0], dy = d.pos[1] - eye[1], dz = d.pos[2] - eye[2];
			out.put(Math.sqrt(dx * dx + dy * dy + dz * dz) + " " + d.pos[0] + " " + d.pos[1] + " " + d.pos[2], d.color[3]);
		}
		return out;
	}

	/** Ranges' senses heard (lib.rs {@code read_land}): the sea and its cliffs, a stream, a fall, a volcano; and none. */
	private static void rangesSenses() {
		Wilds w = new Wilds();
		w.env.windSpeed = 0.6f;
		List<float[]> flow = new ArrayList<>();
		for (int i = 0; i < Senses.FLOW_N * Senses.FLOW_N; i++) {
			int x = i % Senses.FLOW_N;
			flow.add(x == 10 ? new float[] {0.0f, 1.2f, 0.8f} : null);
		}
		Senses s = new Senses(0.4f, 20.0f, new float[] {0.0f, 1.0f}, 1.0f, 0.2f, -0.1f, 0.0f, false,
				List.of(new Senses.Stream(10.0f, 64.0f, 0.0f, 1.5f, 12.0f)), List.of(new Senses.Fall(0.0f, 60.0f, 30.0f, 20.0f, 6.0f)),
				List.of(), List.of(new Senses.Volcano(200.0f, 0.0f, 30.0f, 180.0f, 170.0f, 200.0f)), List.of(),
				new int[] {-40, -40}, flow);
		double[] eye = {0.5, 65.6, 0.5};
		for (int i = 0; i < 100; i++) {
			w.readLand(s, eye, 10.0, (x, y, z, p) -> Optional.empty());
			w.hearWater();
		}
		check(w.env.sea > 0.85f && w.env.surf > 0.3f && w.env.breakers > 0.4f,
				String.format(Locale.ROOT, "the sea 20 blocks off, a cliffed coast: the sea in sight %.2f, surf %.2f, breakers %.2f", w.env.sea, w.env.surf, w.env.breakers));
		check(w.env.foam > 0.5f, String.format(Locale.ROOT, "a rough stream's water within reach: foam %.2f", w.env.foam));
		check(w.env.fallWidth == 6.0f && w.env.white > 0.3f, String.format(Locale.ROOT, "a fall of 20 within 48: its white water %.2f", w.env.white));
		check(w.env.river + w.env.rush + w.env.babble > 0.1f && w.env.farFalls > 0.2f,
				String.format(Locale.ROOT, "the stream and the fall heard (river %.2f, rush %.2f, babble %.2f; far falls %.2f)", w.env.river, w.env.rush,
						w.env.babble, w.env.farFalls));
		check(w.env.exposure > 0.39f && w.env.still > 0.19f && w.env.arid == 0.0f, "how the ground stands, still water near, not arid");
		for (int i = 0; i < 100; i++) {
			w.readLand(null, eye, 10.0, (x, y, z, p) -> Optional.empty());
			w.hearWater();
		}
		check(w.env.sea < 0.01f && w.env.surf < 0.01f && w.env.foam < 0.01f, "off the map (another world, the Nether): all of it dies away");
	}

	/**
	 * The whole of lib.rs over a made-up meadow by a pond (the stand-in host's): a minute of ticks and frames, by day
	 * and then paused. Nothing may throw; the place, the sound and the motes must come out as a meadow's.
	 */
	private static void aMinuteInAMeadow() {
		Stand host = new Stand();
		Wilds w = new Wilds();
		for (int i = 0; i < 1200; i++) {
			host.time++;
			w.tick(host);
			for (int f = 0; f < 3; f++) {
				w.frame(host, 1.0f / 60.0f, host.eye(), 30.0f, 10.0f);
			}
		}
		check(w.running && w.out.on, "running, and drawing");
		check(w.env.habitat.kind == Habitat.Kind.PLAINS, "the meadow heard as plains (" + w.env.habitat.kind + ")");
		check(host.looked > 0 && host.chunks.size() == 25, "the land looked at, its 25 chunks read (" + host.chunks.size() + ")");
		check(w.env.water > 0.05f && w.env.under < 0.05f && w.env.canopy < 0.05f,
				String.format(Locale.ROOT, "the pond heard (water %.2f), in the open (under %.2f, canopy %.2f)", w.env.water, w.env.under, w.env.canopy));
		check(w.synth.now() != null && w.motes.len() > 0, "the soundscape given its scene; " + w.motes.len() + " motes alive");
		check(w.out.motes.size() > 0 && w.out.water == host.map, w.out.motes.size() + " drawn; the water's map handed to the renderer");
		check(host.mapAsked && host.stale, "the water map asked for, told the land changed");
		check(w.status().contains("PLAINS") && w.status().contains(w.plantsCount() + " plants") && w.plantsCount() > 0, "the status: " + w.status());
		// paused: the world's clock stands still
		for (int i = 0; i < 20; i++) {
			w.tick(host);
		}
		float before = w.seconds;
		w.frame(host, 0.05f, host.eye(), 0.0f, 0.0f);
		check(w.stopped > 10 && w.seconds == before, "paused: the clock holds, nothing moves");
		// the mod off: everything rests
		w.settings.on = false;
		w.tick(host);
		check(!w.running && !w.out.on && w.out.motes.isEmpty(), "off: at rest, nothing drawn");
	}

	/**
	 * A stand-in for the game: a flat meadow of grass at y 63 with a pond (water at y 63, x 4 to 12, z 4 to 12) by the
	 * player standing at 0.5 64 0.5, noon, clear; its chunks read by the real scan; no map of the water made (a
	 * made-up one handed back).
	 */
	static final class Stand implements Wilds.Host {
		final ScanCheck.Flat world = new ScanCheck.Flat(1);
		final byte[] classes = ScanCheck.classes();
		final Map<Long, Scan.ChunkInfo> chunks = new HashMap<>();
		final Water.WaterMap map = new Water.WaterMap();
		long time = 6000;
		int looked;
		boolean mapAsked, stale;

		Stand() {
			for (int x = 4; x <= 12; x++) {
				for (int z = 4; z <= 12; z++) {
					world.put(x, 63, z, 2);
				}
			}
		}

		@Override
		public double[] feet() {
			return new double[] {0.5, 64.0, 0.5};
		}

		@Override
		public double[] eye() {
			return new double[] {0.5, 65.62, 0.5};
		}

		@Override
		public float yaw() {
			return 0.0f;
		}

		@Override
		public boolean lowEyes() {
			return false;
		}

		@Override
		public List<Wilds.Seen> entities() {
			return List.of();
		}

		@Override
		public String block(int x, int y, int z) {
			return "minecraft:air";
		}

		@Override
		public Long gameTime() {
			return time;
		}

		@Override
		public Long dayTime() {
			return 6000L;
		}

		@Override
		public float[] weather() {
			return new float[2];
		}

		@Override
		public String biome(int x, int y, int z) {
			return "minecraft:plains";
		}

		@Override
		public int waterColor(int x, int y, int z) {
			return 0x3F76E4;
		}

		@Override
		public Wilds.Screen screen() {
			return Wilds.Screen.PLAYING;
		}

		@Override
		public void addParticle(boolean drop, double x, double y, double z, int tint) {
		}

		@Override
		public Optional<String> blockProperty(int x, int y, int z, String property) {
			return Optional.empty();
		}

		@Override
		public boolean lookAtTheLand(int[] at, float reach) {
			looked++;
			boolean read = false;
			for (int cz = (at[2] >> 4) - 2; cz <= (at[2] >> 4) + 2; cz++) {
				for (int cx = (at[0] >> 4) - 2; cx <= (at[0] >> 4) + 2; cx++) {
					long k = Wilds.pack(cx, cz);
					if (!chunks.containsKey(k)) {
						chunks.put(k, Scan.scanChunk(world, classes, classes, new int[] {cx, cz}, ScanCheck::plains, 7));
						read = true;
					}
				}
			}
			return read;
		}

		@Override
		public Map<Long, Scan.ChunkInfo> chunks() {
			return chunks;
		}

		@Override
		public void forgetTheLand() {
			chunks.clear();
		}

		@Override
		public Scan.World world() {
			return world;
		}

		@Override
		public boolean loaded(int x, int z) {
			return Math.abs(x) < 64 && Math.abs(z) < 64;
		}

		@Override
		public byte[] classes() {
			return classes;
		}

		@Override
		public byte[] heard() {
			return classes;
		}

		@Override
		public boolean[] natural() {
			boolean[] n = new boolean[classes.length];
			n[1] = true;
			n[4] = true;
			return n;
		}

		@Override
		public void readBlocks(Leaves.Breeze breeze) {
			if (!breeze.hasBlocks()) {
				breeze.readBlocks(classes.length, List.of(new Leaves.Breeze.Named(3, "minecraft:oak_leaves")));
			}
		}

		@Override
		public void water(boolean map, boolean far, int[] here, float[] wind, boolean stale, float elapsed) {
			mapAsked |= map;
			this.stale |= stale;
		}

		@Override
		public Water.WaterMap waterMap() {
			return map;
		}

		@Override
		public Water.FarMap farMap() {
			return null;
		}

		@Override
		public String surfaceUnder(int x, int z) {
			return "grass";
		}
	}

	static {
		// (Cave is used by the stand-in's land through Wilds; named so a change of its API shows here)
		Cave.Top unused = (x, z) -> Cave.UNKNOWN;
	}
}
