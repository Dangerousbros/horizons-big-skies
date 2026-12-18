package horizons.wilds;

import horizons.wilds.audio.Room;
import horizons.wilds.audio.Soundscape;
import horizons.wilds.audio.Synth;
import horizons.wilds.env.Cave;
import horizons.wilds.env.Env;
import horizons.wilds.env.Flight;
import horizons.wilds.env.Habitat;
import horizons.wilds.env.Rivers;
import horizons.wilds.land.Land;
import horizons.wilds.land.Senses;
import horizons.wilds.land.Sky;
import horizons.wilds.motes.BeachFinds;
import horizons.wilds.motes.Leaves;
import horizons.wilds.motes.Motes;
import horizons.wilds.motes.Volcano;
import horizons.wilds.scan.Scan;
import horizons.wilds.water.Water;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Optional;
import java.util.function.BiConsumer;
import java.util.function.Function;

/**
 * Horizon Wilds: the life between the landmarks (lib.rs). One reading of the place the player stands in, an
 * {@link Env}, drives everything: the soundscape, the motes, the water and the shaders. No blocks, items or rules are
 * added: everything is seen and heard on this client only.
 *
 * <ul>
 *   <li>{@link #tick} reads the place (the biome voted round about, the hour, the weather, Big Skies' sky and Ranges'
 *   map when they are there, the land round the player from the worker's scan of the client's chunks) into the env,
 *   gives the soundscape its scene, and lets the game's leaves and drops fall;</li>
 *   <li>{@link #frame} moves the motes and the wind's leaves, keeps the water's maps coming, and fills {@link #out},
 *   what the renderer draws this frame.</li>
 * </ul>
 *
 * <p>This class names no client class: it reaches the game through {@link Host} (Horizon's {@code Host}), which the
 * client glue ({@code horizons.wilds.client.WildsClient}) implements.
 *
 * <p>The undergrowth ({@link #plant}) is placed here from the scan's {@code flora}, as lib.rs placed it, and drawn by
 * {@code client.render.FloraPass}. Of {@code read_resources}, only what the undergrowth needs is read again when the
 * resource packs change ({@link Host#plantResources}: which plants' textures there are, each ground's colour); the
 * block states are fixed once the game has started (see {@code BlockClasses}).
 *
 * <p>Not ported (Java has no use for them): the settings page ({@code settings}, {@code settings_click}: Java's mods
 * have no such page; {@code /wilds} commands do it); the shader packs' {@code shader_params}; the watch.
 */
public final class Wilds {
	public static final String ID = "wilds";
	public static final String NAME = "Horizon Wilds";
	public static final String COMMAND = "wilds";
	/** Ticks between looks at the land. */
	public static final int LOOK_EVERY = 10;
	/** The most plants of the undergrowth drawn (lib.rs {@code MAX_PLANTS}). */
	public static final int MAX_PLANTS = 24_000;

	// ---- the player's settings ----------------------------------------------------------------------------------------

	/** The player's settings (lib.rs {@code Settings}). */
	public static final class Settings {
		public boolean on = true;
		/**
		 * The soundscape's loudness, 0 to 1 (times {@link Soundscape#SOUND_SCALE}: kept as {@code sound}, a new key,
		 * so a loudness saved on the old scale as {@code volume} isn't read on this one).
		 */
		public float volume = Soundscape.DEFAULT_SOUND;
		/** How many motes, and how thick the undergrowth: 0 none, 1 as made, 2 twice that. */
		public float motes = 1.0f;
		public float flora = 1.0f;
		/** How far the undergrowth reaches, in blocks. */
		public float reach = 48.0f;
		/**
		 * The water drawn moving: waves on the sea and lakes breaking on the shore, ripples and foam on running water.
		 * Off, the game's own water is left as it is, with the motes' light foam on it.
		 */
		public boolean waves = true;
		/** The water's own look: deep and dark over open sea, clear in the shallows, white where it runs fast. */
		public boolean look = true;
		/** The wind in plants: the plants swaying in the gusts, leaves carried downwind, the motes riding the gusts. */
		public boolean wind = true;
		/** What the sea leaves on its beaches: shells, starfish, pebbles, driftwood and wrack. */
		public boolean beach = true;

		public Settings copy() {
			Settings s = new Settings();
			s.on = on;
			s.volume = volume;
			s.motes = motes;
			s.flora = flora;
			s.reach = reach;
			s.waves = waves;
			s.look = look;
			s.wind = wind;
			s.beach = beach;
			return s;
		}

		@Override
		public boolean equals(Object o) {
			return o instanceof Settings s && on == s.on && volume == s.volume && motes == s.motes && flora == s.flora && reach == s.reach
					&& waves == s.waves && look == s.look && wind == s.wind && beach == s.beach;
		}

		@Override
		public int hashCode() {
			return java.util.Objects.hash(on, volume, motes, flora, reach, waves, look, wind, beach);
		}

		/** The settings as saved ({@code setting(key)}: the saved value, or null), each held to its range. */
		public static Settings load(Function<String, String> setting) {
			Settings d = new Settings(), s = new Settings();
			s.on = flag(setting, "on", d.on);
			s.volume = number(setting, "sound", d.volume, 1.0f);
			s.motes = number(setting, "motes", d.motes, 2.0f);
			s.flora = number(setting, "flora", d.flora, Scan.MAX_DENSITY);
			s.reach = Math.max(number(setting, "reach", d.reach, 96.0f), 16.0f);
			s.waves = flag(setting, "waves", d.waves);
			s.look = flag(setting, "look", d.look);
			s.wind = flag(setting, "wind", d.wind);
			s.beach = flag(setting, "beach", d.beach);
			return s;
		}

		private static float number(Function<String, String> setting, String key, float fallback, float max) {
			String v = setting.apply(key);
			if (v == null) {
				return fallback;
			}
			try {
				float f = Float.parseFloat(v.trim());
				return Float.isFinite(f) ? Math.clamp(f, 0.0f, max) : fallback;
			} catch (NumberFormatException e) {
				return fallback;
			}
		}

		private static boolean flag(Function<String, String> setting, String key, boolean fallback) {
			String v = setting.apply(key);
			return v == null ? fallback : !v.trim().equals("off");
		}

		public void save(BiConsumer<String, String> set) {
			set.accept("on", flag(on));
			set.accept("sound", Float.toString(volume));
			set.accept("motes", Float.toString(motes));
			set.accept("flora", Float.toString(flora));
			set.accept("reach", Float.toString(reach));
			set.accept("waves", flag(waves));
			set.accept("look", flag(look));
			set.accept("wind", flag(wind));
			set.accept("beach", flag(beach));
		}

		private static String flag(boolean on) {
			return on ? "on" : "off";
		}
	}

	/** The setting's steps: a tenth each, from silence to full. */
	public static final float SOUND_STEP = 0.1f;

	/** The sound setting a step louder ({@code dir} 1) or quieter (-1), held between silence and full. */
	public static float stepSound(float v, float dir) {
		return Math.clamp(Math.round(v / SOUND_STEP) + dir, 0.0f, 1.0f / SOUND_STEP) * SOUND_STEP;
	}

	public static String amount(float v) {
		if (v <= 0.0f) {
			return "None";
		} else if (v < 0.75f) {
			return "Sparse";
		} else if (v < 1.25f) {
			return "Normal";
		}
		return "Lush";
	}

	public static float nextAmount(float v) {
		if (v <= 0.0f) {
			return 0.5f;
		} else if (v < 0.75f) {
			return 1.0f;
		} else if (v < 1.25f) {
			return 1.75f;
		}
		return 0.0f;
	}

	// ---- the game, as Wilds reads it ----------------------------------------------------------------------------------

	/** What is on screen over the world (lib.rs {@code NativeScreenKind}, as far as the sound cares). */
	public enum Screen { PLAYING, CHAT, OTHER }

	/** Something in the world near the player: what it is (its type's id) and where it stands. */
	public record Seen(String kind, double[] position) {
	}

	/**
	 * The game, for {@link #tick} and {@link #frame} (Horizon's {@code Host}, as far as lib.rs used it). Called on the
	 * client's thread only.
	 */
	public interface Host {
		/** The player's feet, or null (no world shown, no player). */
		double[] feet();

		/** The camera's place (the eye, or a third-person camera's). */
		double[] eye();

		/** The player's yaw (degrees, Minecraft's). */
		float yaw();

		/** The eyes low over the feet (an elytra's flight, swimming, crawling). */
		boolean lowEyes();

		/** The entities round about (lib.rs's {@code client_entities}), for {@link #riding}. */
		List<Seen> entities();

		/** The block's name at x y z (its registry id), "" where nothing is loaded. */
		String block(int x, int y, int z);

		/** The world's clock (ticks) and the hour (the overworld's day time), or null where there is none. */
		Long gameTime();

		Long dayTime();

		/** The game's own rain and thunder, 0 to 1. */
		float[] weather();

		/** The biome's name at x y z, or null where nothing is loaded. */
		String biome(int x, int y, int z);

		/** The biome's water colour at x y z (0xRRGGBB), or -1 where nothing is loaded. */
		int waterColor(int x, int y, int z);

		/** What is on screen over the world. */
		Screen screen();

		/** The game's own particle: a drop of water ({@code drop}) or a leaf of colour {@code tint} (0xRRGGBB). */
		void addParticle(boolean drop, double x, double y, double z, int tint);

		/** A block property of the client's world, for the geysers' watch (Ranges'). */
		Optional<String> blockProperty(int x, int y, int z, String property);

		// the land: the worker's scan of the client's chunks (lib.rs `look_at_the_land`, `Job`, `worker`)

		/**
		 * Takes the worker's answers, and gives it the chunks round {@code at} (a block) within {@code reach} that are
		 * new or have changed. True when new readings came in (the water to be mapped again).
		 */
		boolean lookAtTheLand(int[] at, float reach);

		/** The chunks read, by chunk x (high half) and z (low half), as {@code ChunkPos.pack}. */
		Map<Long, Scan.ChunkInfo> chunks();

		/**
		 * Whether chunks were read or dropped since this was last asked (lib.rs set {@code plants_stale} as it took the
		 * worker's answers): the undergrowth is to be placed again.
		 */
		default boolean takePlantsStale() {
			return false;
		}

		/**
		 * What the resource packs say the undergrowth needs (lib.rs {@code read_resources}'s plant layers and ground
		 * albedo), or null while the game has none to say (the stand-ins kept: every plant drawn, every ground mid grey).
		 * Asked every tick: return the same object until the resources change.
		 */
		default PlantResources plantResources() {
			return null;
		}

		/** Forgets the land read (another level). */
		void forgetTheLand();

		/** The client's loaded blocks (read straight, on the client's thread), and whether column x z is loaded. */
		Scan.World world();

		boolean loaded(int x, int z);

		/**
		 * lib.rs {@code classes_of}, {@code heard_classes_of}, {@code natural_of}: each block state's class, its class as
		 * the soundscape hears it, and its being the land's own.
		 */
		byte[] classes();

		byte[] heard();

		boolean[] natural();

		/** Each block state's name, for the wind's leaves ({@link Leaves.Breeze#readBlocks}), once. */
		void readBlocks(Leaves.Breeze breeze);

		// the water's maps, made on threads of their own (lib.rs `frame`'s water and far water steps)

		/**
		 * Takes a map made since, and starts the next when due: the map round {@code here} for the waves, the look
		 * and the finds ({@code map}), the far map for the look past it ({@code far}); {@code stale}: the land has
		 * changed since the last. Null {@code here}: none wanted, both dropped.
		 */
		void water(boolean map, boolean far, int[] here, float[] wind, boolean stale, float elapsed);

		/** The newest water map (null: none yet, or none wanted), and the far map. */
		Water.WaterMap waterMap();

		Water.FarMap farMap();

		/**
		 * The slag round the player in the overworld's caves (lib.rs {@code frame}'s slag step, slag.rs), made when
		 * {@code wanted} round {@code here} (a block); how much of it is heard from {@code eye} and the way to it
		 * {heard, x, z}, or null for none (slag.rs; drawn by {@code client.render.SlagPass}).
		 */
		default float[] slag(boolean wanted, int[] here, double[] eye, float elapsed) {
			return null;
		}

		/** The land's own top here, in words: lib.rs {@code column_under}'s first part (the block, its fluid, its class). */
		String surfaceUnder(int x, int z);
	}

	/**
	 * What the resource packs say of the undergrowth: whether each of {@link Habitat#SPECIES}' textures is there to draw
	 * (lib.rs {@code layers}: a plant whose texture isn't is left out rather than drawn wrong), and each ground's colour
	 * in plain light, {@link Habitat.Ground}'s order, rgb 0 to 1 (lib.rs {@code albedo}: its top's texture averaged).
	 */
	public record PlantResources(boolean[] drawn, float[][] albedo) {
	}

	/**
	 * A plant as the undergrowth's shader takes it (render.rs {@code Plant}, flora.vsh's): the middle of its foot from
	 * the anchor and its height in blocks ({@code at}); its tint and how far it bends in the wind, four bytes
	 * ({@code tint}, r | g << 8 | b << 16 | a << 24, as the [u8; 4]); its ground in plain light, likewise
	 * ({@code ground}); and {@code more}: its species ({@link Habitat#SPECIES}; render.rs had the texture's layer, the
	 * client finds the sprite by the species), its turn about the vertical in radians, a number of its own 0 to 1, 0.
	 */
	public record Plant(float[] at, int tint, int ground, float[] more) {
	}

	/** What the renderer draws this frame (lib.rs's side of render.rs {@code FRAME}). */
	public static final class Out {
		/** Nothing is drawn while this is false (the mod is off, no world is shown). */
		public boolean on;
		public float seconds;
		public int[] noiseAnchor;
		public float[] caveTint = new float[4];
		/** The way the wind blows (x, z), how hard, the gust of the moment. */
		public float[] wind = {1.0f, 0.0f, 0.0f, 0.0f};
		public boolean breezeOn;
		public float travel;
		public float[] sun = {0.0f, 1.0f, 0.0f, 1.0f};
		public double[] player = new double[3];
		/** How far the undergrowth reaches, in blocks (nearer in fog). */
		public float reach;
		/** The undergrowth, placed from {@code anchor} (a block): a new list, and a new version, when placed again. */
		public List<Plant> plants = List.of();
		public long plantsVersion;
		public int[] anchor = new int[3];
		public boolean waves = true;
		public boolean look = true;
		public boolean overworld = true;
		public Water.WaterMap water;
		public Water.FarMap far;
		/** What moves the water (render.rs {@code Sea}): wind x, z, speed, storm; the swell; the fall's foot and how hard; its pool. */
		public float[] seaWind = {1.0f, 0.0f, 0.0f, 0.0f};
		public float swell;
		public double[] fall = new double[4];
		public float pool;
		public boolean under;
		public float underBy;
		public float rain;
		public float cover;
		/** The motes, the wind's leaves and the beach's finds as drawn this frame. */
		public List<Motes.Drawn> motes = new ArrayList<>();
	}

	// ---- the mod's state ----------------------------------------------------------------------------------------------

	public Settings settings = new Settings();
	public Env env = new Env();
	/** Whether the wilds are running: the mod is on and a world is shown. */
	public boolean running;
	public long ticks;
	/** The world's clock at the last tick, and how many ticks it has stood still (a paused game). */
	private long gameTime;
	public int stopped;
	public final Motes motes = new Motes();
	private List<Motes.Drawn> drawn = new ArrayList<>();
	/** The wind in plants: the leaves in the air, the gusts (wind.rs). */
	public final Leaves.Breeze breeze = new Leaves.Breeze();
	/** The soundscape's synth, which the game's sound engine plays. */
	public final Synth synth = new Synth();
	/** The clock the water and the motes move by: taken back by hours only when no one would see a jump. */
	public float seconds;
	public int[] noiseAnchor;
	public float[] caveTint = new float[4];
	/** How long since the land was last looked over for a volcano's crater. */
	private float volcanoAge = Float.MAX_VALUE;
	/**
	 * The nearest volcano Ranges tells of (its crater's middle, how wide, whether active), {@link #NO_VOLCANO} if none
	 * is near; null without Ranges' senses, when the land is looked over instead.
	 */
	private Crater sensedVolcano;
	private boolean volcanoLava;
	private double[] volcanoChecked;
	/** The newest thunder heard (Big Skies' clock), and how near the sea is (Ranges: for its fog). */
	private double heardAt;
	private float nearSea;
	/** The streams heard: Ranges' map's while it is read (null: none), else the blocks'; and the fall heard most of each. */
	private Rivers.Voices mapStreams;
	private Rivers.Fall mapFall = Rivers.Fall.NONE;
	/** A river under the rock the caves' senses tell of: its running water heard, and the way to it. */
	private Rivers.Running caveRiver = new Rivers.Running(0.0f, new float[2]);
	private Rivers.Voices blockStreams = new Rivers.Voices();
	/** The game's running water's columns within the motes' reach as last read ({@code sense}), for the foam without Ranges. */
	private int blockRunning;
	private Rivers.Fall blockFall = Rivers.Fall.NONE;
	/** Ranges' current by the world's column, from every one of its senses heard, and the senses heard last. */
	public final Motes.Currents currents = new Motes.Currents();
	private Senses sensesHeard;
	private long rng = 0x853C_49E6_748F_EA9BL;
	/** Flying (high or fast), and the biome heard, by a vote held a few seconds. */
	public Flight flight = new Flight();
	private boolean riding;
	private Flight.Biomes biomes = new Flight.Biomes();
	private Habitat habitatTo;
	/** The land read again since the water map was last asked for (lib.rs {@code water_stale}). */
	private boolean waterStale = true;
	/** The water map the frame has, its far map, and whether the land under them... (lib.rs {@code water}, {@code far}). */
	private Water.WaterMap water;
	/** What the renderer draws this frame. */
	public final Out out = new Out();
	/**
	 * Java only, for the gametests: a fog (0 to 1) set in place of Big Skies' (none without it), or negative for the
	 * sky's own. Applied each tick after the sky is read.
	 */
	public static volatile float fogSet = -1.0f;
		/** The undergrowth as last given to the renderer (lib.rs {@code plants_stale}, {@code plants_anchor}...). */
	private boolean plantsStale = true;
	private int[] plantsAnchor = new int[3];
	private long plantsVersion;
	private int plantsCount;
	/** The settings the undergrowth was last placed with (lib.rs marked it stale as a command changed them). */
	private Settings plantedWith;
	/** What the resource packs said of the plants, and the stand-ins until they say (lib.rs {@code layers}, {@code albedo}). */
	private PlantResources resources;
	private boolean[] drawnSpecies = all(Habitat.SPECIES.length);
	private float[][] albedo = grey(Habitat.Ground.COUNT);

	private static boolean[] all(int n) {
		boolean[] b = new boolean[n];
		java.util.Arrays.fill(b, true);
		return b;
	}

	private static float[][] grey(int n) {
		float[][] a = new float[n][];
		for (int i = 0; i < n; i++) {
			a[i] = new float[] {0.5f, 0.5f, 0.5f};
		}
		return a;
	}

	/** A volcano's crater: its middle, its width, whether lava stands in it. */
	private record Crater(double[] at, float size, boolean active) {
	}

	private static final Crater NO_VOLCANO = new Crater(null, 0.0f, false);

	private float unit() {
		rng ^= rng << 13;
		rng ^= rng >>> 7;
		rng ^= rng << 17;
		return (float) (rng >>> 40) / 16_777_216.0f;
	}

	/** The land as the motes see it: the client's chunks as read, and how the water runs (Ranges' current, as heard). */
	public final Motes.Terrain land = new Motes.Terrain() {
		@Override
		public float[] flow(double x, double z) {
			// (a point off the stream on its dry bank doesn't outvote the stream: only one on water, or one unread)
			return currents.at(x, z, (px, pz) -> {
				Motes.Column c = column(px, pz);
				return c == null || c.water();
			});
		}

		@Override
		public Integer bed(int x, int z) {
			Scan.ChunkInfo info = chunk(x >> 4, z >> 4);
			if (info == null) {
				return null;
			}
			short y = info.bed[info.column(x, z)];
			return y == Scan.NO_Y ? null : (int) y;
		}

		@Override
		public Motes.Column column(int x, int z) {
			Scan.ChunkInfo info = chunk(x >> 4, z >> 4);
			if (info == null) {
				return null;
			}
			int c = info.column(x, z);
			if (info.groundTop[c] == Scan.NO_Y) {
				return null;
			}
			return new Motes.Column(info.groundTop[c], info.ground[c] & 0xFF, (info.flags[c] & Scan.COLUMN_WATER) != 0,
					(info.flags[c] & Scan.COLUMN_FLOWING) != 0);
		}
	};

	private Host host;

	private Scan.ChunkInfo chunk(int cx, int cz) {
		return host == null ? null : host.chunks().get(pack(cx, cz));
	}

	/** A chunk's key, as {@code ChunkPos.pack}. */
	public static long pack(int cx, int cz) {
		return (long) cx & 0xFFFFFFFFL | ((long) cz & 0xFFFFFFFFL) << 32;
	}

	/** Stops everything seen and heard (the mod turned off, the world left). */
	public void rest() {
		if (!running) {
			return;
		}
		running = false;
		synth.set(new Synth.Scene());
		out.on = false;
		out.motes = new ArrayList<>();
	}

	/** Forgets the land (another level, another world). */
	public void forget() {
		if (host != null) {
			host.forgetTheLand();
			host.water(false, false, null, null, false, 0.0f);
			host.slag(false, null, null, 0.0f);
		}
		motes.clear();
		breeze.clear();
		// The currents heard in the world left go too: kept, a vanilla world or another seed would get that world's
		// rivers at the same columns. (lib.rs's forget keeps them, which is the same fault on Horizon.)
		currents.clear();
		sensesHeard = null;
		plantsStale = true;
		water = null;
		waterStale = true;
		out.water = null;
		out.far = null;
		env = new Env();
		flight = new Flight();
		biomes = new Flight.Biomes();
		habitatTo = null;
	}

	/** Whether the player rides something: a boat, a minecart, a horse... near where it sits (lib.rs {@code riding}). */
	public static boolean riding(List<Seen> entities, double[] feet) {
		final String[] ridden = {"boat", "raft", "minecart", "horse", "donkey", "mule", "camel", "llama", "pig", "strider", "nautilus", "ghast"};
		for (Seen e : entities) {
			double dx = e.position()[0] - feet[0], dy = feet[1] - e.position()[1], dz = e.position()[2] - feet[2];
			if (dx * dx + dz * dz < 1.5 * 1.5 && dy >= -0.5 && dy < 4.5) {
				// (by the id's path: "minecraft" itself has "raft" in it, which would make every entity a raft)
				String kind = e.kind().substring(e.kind().indexOf(':') + 1);
				for (String k : ridden) {
					if (kind.contains(k)) {
						return true;
					}
				}
			}
		}
		return false;
	}

	/** On a ladder, a vine or scaffolding (climbing, not flying): lib.rs {@code climbing}. */
	public static boolean climbing(String block) {
		return block.contains("ladder") || block.contains("vine") || block.contains("scaffolding");
	}

	/**
	 * The rivers under the rock Ranges' caves' senses tell of near the place, as {@link Rivers.Water} ({@code from}: the
	 * way and the distance to a point). lib.rs {@code cave_rivers}.
	 */
	static List<Rivers.Water> caveRivers(Senses s, From from) {
		List<Rivers.Water> out = new ArrayList<>();
		for (Senses.RiverPoint p : s.caveRivers()) {
			Way w = from.from(p.x(), p.y(), p.z());
			out.add(new Rivers.Water(p.width(), p.speed(), w.dir(), w.distance(), 4.0f));
		}
		return out;
	}

	/** The way (x z, a unit vector) and the distance to a point. */
	record Way(float[] dir, float distance) {
	}

	@FunctionalInterface
	interface From {
		Way from(float x, float y, float z);
	}

	/**
	 * The water's clock and the block its patterns are measured from, taken back (the clock by hours, the block to the
	 * nearest 1024 below the map's corner) only when no one sees the water's look jump for it: with the game paused or
	 * no water near ({@code unseen}), once the clock has passed an hour or the map has gone 1024 blocks from the block;
	 * or, if that moment never comes, past four hours or 8192 blocks, before the numbers grow too coarse for the
	 * patterns. lib.rs {@code rebase_unseen}: {seconds, the anchor (null: none)}.
	 */
	public record Rebased(float seconds, int[] anchor) {
	}

	public static Rebased rebaseUnseen(float seconds, int[] anchor, int[] origin, boolean unseen) {
		float s = (seconds >= 3600.0f && unseen) || seconds >= 14_400.0f ? seconds % 3600.0f : seconds;
		if (origin == null) {
			return new Rebased(s, anchor);
		}
		int[] snapped = {Math.floorDiv(origin[0], 1024) * 1024, Math.floorDiv(origin[1], 1024) * 1024};
		int[] a;
		if (anchor != null) {
			int gone = Math.max(Math.abs(origin[0] - anchor[0]), Math.abs(origin[1] - anchor[1]));
			a = (gone >= 1024 + 256 && unseen) || gone >= 8192 ? snapped : anchor;
		} else {
			a = snapped;
		}
		return new Rebased(s, a);
	}

	// ---- the sky and the land of the pack -----------------------------------------------------------------------------

	/**
	 * Big Skies' weather into the env: snow falling, the storm, the fog round the player (the sea fog only near the
	 * sea), and a near thunderclap of those it played, which hushes the birds and the insects a while. The thunder
	 * itself is the sky's to play. (lib.rs {@code read_sky}; called with null without Big Skies, as on Horizon with its
	 * sky off.)
	 */
	public void readSky(Sky.Weather w) {
		Env e = env;
		e.startle = Math.max(e.startle - 1.0f / 160.0f, 0.0f);
		if (w == null) {
			e.snow = 0.0f;
			e.storm = 0.0f;
			e.fog = 0.0f;
			e.cover = e.rain * 0.9f;
			return;
		}
		float k = 0.05f;
		e.cover += (Math.max(Math.clamp(w.cover(), 0.0f, 1.0f), e.rain * 0.9f) - e.cover) * k;
		float snowing = w.snow() * Env.smoothstep(0.04f, 0.3f, w.rain());
		e.snow += (snowing - e.snow) * k;
		e.storm += (w.storm() - e.storm) * k;
		e.fog += (Math.clamp(Math.max(w.fog(), w.seaFog() * nearSea), 0.0f, 1.0f) - e.fog) * k;
		if (w.seconds() + 5.0 < heardAt) {
			// (the sky started again: a new world)
			heardAt = 0.0;
		}
		for (Sky.Thunder h : w.thunder()) {
			if (h.at() > heardAt) {
				heardAt = h.at();
				float near = Math.clamp(1.0f - h.distance() / 2500.0f, 0.0f, 1.0f);
				e.startle = Math.max(e.startle, near * Math.clamp(h.loudness(), 0.4f, 1.0f));
			}
		}
	}

	/**
	 * What Ranges' map says round the player into the env: the big water out of sight but within earshot (a river by
	 * its size, a waterfall by its drop, surf where the coast is cliff), the hot ground (springs and vents hissing, a
	 * geyser roaring as the game's own geyser block erupts), the glacier ice, how the ground stands, how arid the
	 * country is, still water; and the foam, the white water and the breakers the motes show. lib.rs {@code read_land};
	 * {@code s} null off a Continents world, or without Ranges, or outside the overworld.
	 */
	public void readLand(Senses s, double[] eye, double seconds, Land.BlockProperty blocks) {
		Env e = env;
		final float k = 0.1f;
		if (s == null) {
			e.sea *= 1.0f - k;
			// (Java only: without Ranges' flow, the foam the game's own running water within the motes' reach shows,
			// as the blocks read it, `sense`: a little for a trickle, all of it for 40 columns. On Horizon Ranges was
			// always there; on Java it may not be)
			e.foam += (Math.min(blockRunning / 40.0f, 1.0f) - e.foam) * k;
			e.white *= 1.0f - k;
			e.breakers *= 1.0f - k;
			e.farFalls *= 1.0f - k;
			e.surf *= 1.0f - k;
			e.springs *= 1.0f - k;
			e.geyser *= 1.0f - k;
			e.ice *= 1.0f - k;
			e.exposure *= 1.0f - k;
			e.arid *= 1.0f - k;
			e.salt *= 1.0f - k;
			e.still *= 1.0f - k;
			// (the streams the blocks show are heard instead: `hearWater`)
			mapStreams = null;
			mapFall = Rivers.Fall.NONE;
			caveRiver = new Rivers.Running(0.0f, new float[2]);
			nearSea = 0.0f;
			sensedVolcano = null;
			return;
		}
		From from = (x, y, z) -> {
			float dx = x - (float) eye[0], dz = z - (float) eye[2];
			float flat = Math.max((float) Math.sqrt(dx * dx + dz * dz), 1e-3f);
			float dy = y - (float) eye[1];
			return new Way(new float[] {dx / flat, dz / flat}, (float) Math.sqrt(flat * flat + dy * dy));
		};
		// every stream of the map, by its size and its current: babbling, rushing, roaring (the map's points are on a
		// lattice 8 blocks apart)
		List<Rivers.Water> streams = new ArrayList<>();
		for (Senses.Stream st : s.streams()) {
			Way w = from.from(st.x(), st.y(), st.z());
			streams.add(new Rivers.Water(st.width(), st.speed(), w.dir(), w.distance(), 8.0f));
		}
		mapStreams = Rivers.streamVoices(streams);
		// (the fall heard most, from the middle of its plunge)
		Rivers.Fall fall = Rivers.Fall.NONE;
		for (Senses.Fall f : s.falls()) {
			Way w = from.from(f.x(), f.y() + 0.5f * f.drop(), f.z());
			Rivers.Fall heard = Rivers.fallHeard(f.drop(), f.width(), w.distance(), w.dir());
			if (heard.level() > fall.level()) {
				fall = heard;
			}
		}
		mapFall = fall;
		caveRiver = Rivers.runningHeard(caveRivers(s, from));
		float springs = 0.0f, geyser = 0.0f, salt = 0.0f;
		float[] springsDir = new float[2], geyserDir = new float[2];
		float ventRank = Float.MAX_VALUE;
		double[] ventAt = null;
		float ventSize = 0.0f;
		boolean ventColumn = false;
		for (Senses.Vent v : s.vents()) {
			Way w = from.from(v.x(), v.y(), v.z());
			float d = w.distance();
			if (v.site() == 2) {
				salt = Math.max(salt, 1.0f / (1.0f + (d / 150.0f) * (d / 150.0f)));
			}
			float hiss;
			switch (v.kind()) {
				case GEYSER -> {
					float g = Land.geyser(v, seconds, blocks);
					float roar = g / (1.0f + (d / 45.0f) * (d / 45.0f));
					if (roar > geyser) {
						geyser = roar;
						geyserDir = w.dir();
					}
					// (its pool simmers between eruptions)
					hiss = 0.45f;
				}
				case SPRING, STEAM -> hiss = v.site() == 2 ? 0.1f : 1.0f;
				default -> hiss = 0.5f;
			}
			float r = d / (6.0f + Math.min(v.size(), 30.0f));
			float heard = hiss / (1.0f + r * r);
			if (heard > springs) {
				springs = heard;
				springsDir = w.dir();
			}
			// (the steam's vent: the nearest hot pool, a spring's or a geyser's, before a steam vent or a fissure in the
			// rock beside it, which would have the spring's steam rise off the rock)
			float rank = d + (v.kind() == Senses.Kind.STEAM || v.kind() == Senses.Kind.FISSURE ? 24.0f : 0.0f);
			if (v.site() != 2 && d < 80.0f && (ventAt == null || rank < ventRank)) {
				// (a tall column only off a geyser's pool or a big spring's; the rest have their haze alone)
				boolean column = switch (v.kind()) {
					case GEYSER -> true;
					case SPRING -> v.size() >= Env.COLUMN_POOL;
					default -> false;
				};
				ventRank = rank;
				ventAt = new double[] {v.x(), v.y(), v.z()};
				ventSize = v.size();
				ventColumn = column;
			}
		}
		float toSea = s.toSea();
		float surf = s.cliffs() / (1.0f + (toSea / 35.0f) * (toSea / 35.0f)) * (0.55f + 0.45f * e.windSpeed);
		e.farFalls += (Math.min(fall.level(), 1.0f) - e.farFalls) * k;
		e.surf += (Math.min(surf, 1.0f) - e.surf) * k;
		turn(e.seaDir, s.seaDir(), surf, k);
		e.springs += (Math.min(springs, 1.0f) - e.springs) * k;
		turn(e.springsDir, springsDir, springs, k);
		// (a geyser's roar comes up in a second, not over several)
		e.geyser += (Math.min(geyser, 1.0f) - e.geyser) * 0.35f;
		turn(e.geyserDir, geyserDir, geyser, k);
		if (ventAt != null) {
			e.vent = ventAt;
			e.ventSize = ventSize;
			e.ventColumn = ventColumn;
		} else {
			e.ventSize = 0.0f;
			e.ventColumn = false;
		}
		// (the nearest volcano Ranges tells of, as far as its smoke is seen: its crater, and its lava if it is active)
		Senses.Volcano nearest = null;
		for (Senses.Volcano v : s.volcanoes()) {
			if (v.distance() < Motes.SMOKE_RADIUS && (nearest == null || v.distance() < nearest.distance())) {
				nearest = v;
			}
		}
		if (nearest == null) {
			sensedVolcano = NO_VOLCANO;
		} else {
			float y = nearest.active() ? nearest.lava() - 0.1f : nearest.rim() - 1.5f;
			sensedVolcano = new Crater(new double[] {nearest.x(), y, nearest.z()}, 2.0f * nearest.crater(), nearest.active());
		}
		e.ice += ((s.onIce() ? 1.0f : s.ice()) - e.ice) * k;
		e.exposure += (s.exposure() - e.exposure) * k;
		e.arid += ((s.aridity() > 0.0f ? Math.clamp(s.aridity() / 0.3f, 0.0f, 1.0f) : 0.0f) - e.arid) * k;
		e.salt += (salt - e.salt) * k;
		e.still += (s.still() - e.still) * k;
		nearSea = 1.0f / (1.0f + (toSea / 300.0f) * (toSea / 300.0f));
		// (the sea in sight, for its swell and its whitecaps, and the way to it)
		e.sea += (1.0f / (1.0f + (toSea / 60.0f) * (toSea / 60.0f)) - e.sea) * k;
		if (s.seaDir()[0] != 0.0f || s.seaDir()[1] != 0.0f) {
			e.seaWay = s.seaDir().clone();
		}

		// foam on the water: a stream's, the more of its water within reach and the rougher it runs; white water at the
		// foot of the map's nearest fall, by its drop; surf where the waves break on a shore
		float foam = 0.0f;
		double reach = Motes.RADIUS;
		List<float[]> points = s.flowPoints();
		int n = Senses.FLOW_N, step = Senses.FLOW_STEP;
		for (int i = 0; i < points.size(); i++) {
			float[] p = points.get(i);
			if (p == null) {
				continue;
			}
			double x = s.flowCorner()[0] + (i % n) * step, z = s.flowCorner()[1] + (i / n) * step;
			if (Math.hypot(x - eye[0], z - eye[2]) <= reach) {
				// (a calm stream shows a little foam, a rough one a lot)
				foam += 0.2f + 0.8f * p[2];
			}
		}
		e.foam += (Math.min(foam / 10.0f, 1.0f) - e.foam) * k;
		Senses.Fall near = null;
		float nearD = Float.MAX_VALUE;
		for (Senses.Fall f : s.falls()) {
			float d = from.from(f.x(), f.y(), f.z()).distance();
			if (d < 48.0f && d < nearD) {
				near = f;
				nearD = d;
			}
		}
		if (near != null) {
			e.white += (Env.smoothstep(3.0f, 25.0f, near.drop()) * (0.5f + 0.5f * Math.min(near.width() / 6.0f, 1.0f)) - e.white) * k;
			e.fallAt = new double[] {near.x(), near.y(), near.z()};
			e.fallWidth = Math.max(near.width(), 1.0f);
		} else {
			e.white += (0.0f - e.white) * k;
			e.fallWidth = 0.0f;
		}
		float breakers = (0.3f + 0.7f * s.cliffs()) / (1.0f + (toSea / 24.0f) * (toSea / 24.0f)) * (0.45f + 0.55f * Math.min(e.windSpeed, 1.0f));
		e.breakers += (Math.min(breakers, 1.0f) - e.breakers) * k;
		if (sensesHeard != s) {
			currents.hear(s.flowCorner(), step, n, points);
			sensesHeard = s;
		}
	}

	private static void turn(float[] now, float[] to, float w, float k) {
		if (w > 0.01f) {
			now[0] += (to[0] - now[0]) * k;
			now[1] += (to[1] - now[1]) * k;
		}
	}

	// ---- the place round the head -------------------------------------------------------------------------------------

	/**
	 * Reads what is round the player's head at {@code eye} into the env's slower parts: the canopy and the rock
	 * overhead, the leaves and the water within earshot, the room for the echo. lib.rs {@code sense}.
	 */
	public void sense(Host host, double[] eye) {
		Scan.World world = host.world();
		// (as the soundscape always heard it: `heard_classes_of`)
		byte[] classes = host.heard();
		boolean[] natural = host.natural();
		int[] head = {(int) Math.floor(eye[0]), (int) Math.floor(eye[1]), (int) Math.floor(eye[2])};
		// straight up from nine points round the head: leaves, a roof, or sky? And a roof, how much of the land's own
		// rock over it (a cave's) or none (a house's: its first block built): `Cave.rayCover`
		float canopy = 0.0f, cover = 0.0f, weight = 0.0f;
		for (int dz = -3; dz <= 3; dz += 3) {
			for (int dx = -3; dx <= 3; dx += 3) {
				int x = head[0] + dx, z = head[2] + dz;
				int top = Math.min(world.top(x, z), head[1] + 48);
				float w = dx == 0 && dz == 0 ? 3.0f : 1.0f;
				weight += w;
				Boolean first = null;
				int rock = 0;
				for (int y = head[1] + 1; y < top; y++) {
					int id = world.block(x, y, z);
					int c = Scan.classOf(classes, id);
					if (first == null) {
						if (Scan.Class.isLeaves(c) || c == Scan.Class.LOG) {
							canopy += w;
							break;
						}
						if (c < Scan.Class.SOLID) {
							continue;
						}
						first = naturalAt(natural, id);
						if (!first) {
							break;
						}
					}
					if (c >= Scan.Class.SOLID && naturalAt(natural, id)) {
						rock++;
						if (rock >= Cave.THICK) {
							break;
						}
					}
				}
				cover += w * Cave.rayCover(first != null && first, rock);
			}
		}
		float leaves = 0.0f, water = 0.0f, flowing = 0.0f, falling = 0.0f;
		float[] toward = new float[2];
		int[] centre = {head[0] >> 4, head[2] >> 4};
		// (the game's own water, as the waves see it, for the streams and falls the blocks show: rivers.rs)
		Rivers.Columns cols = new Rivers.Columns(new int[] {(centre[0] - 2) * 16, (centre[1] - 2) * 16}, 80);
		Rivers.Fall blockFall = Rivers.Fall.NONE;
		// (water under a roof, a cave's, heard as much as the head is under the land: below)
		float caveWater = 0.0f, caveFlowing = 0.0f;
		float[] caveToward = new float[2];
		// (a copper cave's steam vents: their hiss, and the nearest few for the steam)
		float hiss = 0.0f;
		float[] hissToward = new float[2];
		List<double[]> grates = new ArrayList<>();
		Map<Long, Scan.ChunkInfo> chunks = host.chunks();
		for (int dz = -2; dz <= 2; dz++) {
			for (int dx = -2; dx <= 2; dx++) {
				Scan.ChunkInfo info = chunks.get(pack(centre[0] + dx, centre[1] + dz));
				if (info == null) {
					continue;
				}
				for (int c = 0; c < 256; c++) {
					int k = ((dz + 2) * 16 + c / 16) * 80 + (dx + 2) * 16 + c % 16;
					byte flags = info.flags[c];
					cols.water[k] = (flags & Scan.COLUMN_WATER) == 0 ? Rivers.DRY : (flags & Scan.COLUMN_FLOWING) == 0 ? Rivers.STILL : Rivers.RUNNING;
					cols.top[k] = info.groundTop[c];
				}
				// (the game's own falls: running water falling under running water, the loudest heard; the map's own
				// are heard out of sight, `readLand`)
				if (info.dropCount > 0) {
					float fx = info.dropCenter[0] - (float) eye[0], fy = info.dropCenter[1] - (float) eye[1], fz = info.dropCenter[2] - (float) eye[2];
					float d = (float) Math.sqrt(fx * fx + fy * fy + fz * fz);
					float flat = Math.max((float) Math.sqrt(fx * fx + fz * fz), 1e-3f);
					Rivers.Fall f = Rivers.blockFall(info.dropCount, info.dropTallest, d, new float[] {fx / flat, fz / flat});
					if (f != null && f.level() > blockFall.level()) {
						blockFall = f;
					}
				}
				// (the middle of the chunk for its leaves, the middle of its water for its water)
				float mx = (info.pos[0] * 16 + 8) - (float) eye[0], mz = (info.pos[1] * 16 + 8) - (float) eye[2];
				float d = (float) Math.sqrt(mx * mx + mz * mz);
				leaves += info.leafCount / (1.0f + (d / 18.0f) * (d / 18.0f));
				if (info.waterCount + info.fallingCount > 0) {
					float fx = info.waterCenter[0] - (float) eye[0], fy = info.waterCenter[1] - (float) eye[1], fz = info.waterCenter[2] - (float) eye[2];
					float heard = Env.heard((float) Math.sqrt(fx * fx + fy * fy + fz * fz));
					float amount = info.waterCount * heard;
					water += amount;
					flowing += info.flowingCount * heard;
					falling += info.fallingCount * heard;
					float flat = Math.max((float) Math.sqrt(fx * fx + fz * fz), 0.001f);
					toward[0] += fx / flat * amount;
					toward[1] += fz / flat * amount;
				}
				if (info.caveWaterCount > 0) {
					float[] cc = info.caveWaterCenter;
					float fx = cc[0] - (float) eye[0], fy = cc[1] - (float) eye[1], fz = cc[2] - (float) eye[2];
					float heard = Env.heard((float) Math.sqrt(fx * fx + fy * fy + fz * fz));
					float amount = info.caveWaterCount * heard;
					caveWater += amount;
					caveFlowing += info.caveFlowingCount * heard;
					float flat = Math.max((float) Math.sqrt(fx * fx + fz * fz), 0.001f);
					caveToward[0] += fx / flat * amount;
					caveToward[1] += fz / flat * amount;
				}
				for (int[] v : info.vents) {
					float fx = v[0] + 0.5f - (float) eye[0], fy = v[1] + 1.0f - (float) eye[1], fz = v[2] + 0.5f - (float) eye[2];
					float vd = (float) Math.sqrt(fx * fx + fy * fy + fz * fz);
					float heard = Env.ventHeard(vd);
					hiss += heard;
					float flat = Math.max((float) Math.sqrt(fx * fx + fz * fz), 0.001f);
					hissToward[0] += fx / flat * heard;
					hissToward[1] += fz / flat * heard;
					grates.add(new double[] {vd, v[0], v[1], v[2]});
				}
			}
		}
		// how far under the land: the sky seen from the head over the land's tops round about (the scan's), as the
		// water in a cave is lit (`Cave.cave`); and under only with the land's own rock thick over the head
		Cave.Top land = (x, z) -> {
			Scan.ChunkInfo info = chunks.get(pack(x >> 4, z >> 4));
			if (info == null) {
				return Cave.UNKNOWN;
			}
			short top = info.skyTop[info.column(x, z)];
			return top == Scan.NO_Y ? Cave.UNKNOWN : top + 1.0f;
		};
		// (the land's own tops for it: the ground's, not a tree's crown, which `land`'s sky top is)
		Cave.Top ground = (x, z) -> {
			Scan.ChunkInfo info = chunks.get(pack(x >> 4, z >> 4));
			if (info == null) {
				return Cave.UNKNOWN;
			}
			short top = info.groundTop[info.column(x, z)];
			return top == Scan.NO_Y ? Cave.UNKNOWN : top + 1.0f;
		};
		// (what is round the head, near: the land's own rock, or someone's house; rays out to the first thing each meets,
		// leaves passed over)
		int built = 0, met = 0;
		for (int ddx = -1; ddx <= 1; ddx++) {
			for (int ddy = -1; ddy <= 1; ddy++) {
				for (int ddz = -1; ddz <= 1; ddz++) {
					if (ddx == 0 && ddy == 0 && ddz == 0) {
						continue;
					}
					double n = Math.sqrt(ddx * ddx + ddy * ddy + ddz * ddz);
					for (int step = 1; step <= 12; step++) {
						double t = step * 0.5 / n;
						int px = (int) Math.floor(eye[0] + ddx * t), py = (int) Math.floor(eye[1] + ddy * t), pz = (int) Math.floor(eye[2] + ddz * t);
						int id = world.block(px, py, pz);
						int c = Scan.classOf(classes, id);
						if (c == Scan.Class.LOG || c >= Scan.Class.SOLID) {
							met++;
							if (!(naturalAt(natural, id) || c == Scan.Class.GRATE || c == Scan.Class.MAGMA)) {
								built++;
							}
							break;
						}
					}
				}
			}
		}
		float builtShare = met == 0 ? 0.0f : (float) built / met;
		float house = Cave.house(builtShare, Cave.fromOpen(ground, eye));
		float[] uu = Cave.underground(Cave.cave(ground, eye), cover / weight, house);
		float under = uu[0], enclosed = uu[1];
		// (a cave's water, as much as the head is under the land: none heard through the land from its top)
		water += caveWater * under;
		flowing += caveFlowing * under;
		toward[0] += caveToward[0] * under;
		toward[1] += caveToward[1] * under;
		// (and a river under the rock the caves' senses tell of, its still water drawn running: `caveRivers`)
		float river = caveRiver.blocks();
		water += river * under;
		flowing += river * under;
		toward[0] += caveRiver.toward()[0] * under;
		toward[1] += caveRiver.toward()[1] * under;
		// the space round the head, for the echo: rays through the blocks loaded (room.rs)
		Room.Blocks blockAt = (x, y, z) -> host.loaded(x, z) ? Scan.classOf(classes, world.block(x, y, z)) : Room.NOT_LOADED;
		Room room = Room.measure(blockAt, land, eye);
		final float k = 0.2f;
		Env e = env;
		if (e.roomSize <= 0.0f) {
			e.roomSize = room.size;
			e.roomOpen = room.open;
			e.roomHard = room.hard;
		}
		e.roomSize += (room.size - e.roomSize) * 0.5f;
		e.roomOpen += (room.open - e.roomOpen) * 0.5f;
		e.roomHard += (room.hard - e.roomHard) * 0.5f;
		e.canopy += (canopy / weight - e.canopy) * k;
		// (going under, quickly, so the birds and the wind don't follow the player into a cave; coming out as slowly)
		e.under += (under - e.under) * (under > e.under ? 0.5f : k);
		e.enclosed += (enclosed - e.enclosed) * (enclosed > e.enclosed ? 0.5f : k);
		e.trees += (Math.min(leaves / 1500.0f, 1.0f) - e.trees) * k;
		e.water += (Math.min(water / 45.0f, 1.0f) - e.water) * k;
		e.flowing += ((water > 0.5f ? Math.min(flowing / water, 1.0f) : 0.0f) - e.flowing) * k;
		e.running += (Math.min(flowing / Env.RUNNING, 1.0f) - e.running) * k;
		// (falling water: the soundscape's own, or the game's as the waves see it)
		e.falls += (Math.min(Math.max(falling / 30.0f, blockFall.level()), 1.0f) - e.falls) * k;
		// (water all round is in no one direction: the pull toward it is how one-sided it is)
		float pull = (float) Math.sqrt(toward[0] * toward[0] + toward[1] * toward[1]);
		float tx = water > 0.5f ? toward[0] / Math.max(water, pull) : 0.0f, tz = water > 0.5f ? toward[1] / Math.max(water, pull) : 0.0f;
		e.waterDir = new float[] {e.waterDir[0] + (tx - e.waterDir[0]) * k, e.waterDir[1] + (tz - e.waterDir[1]) * k};
		e.submerged = Scan.Class.isWater(Scan.classOf(classes, world.block(head[0], head[1], head[2])));
		e.grateHiss += (Math.min(hiss, 1.0f) - e.grateHiss) * k;
		if (hiss > 0.01f) {
			float p = Math.max((float) Math.sqrt(hissToward[0] * hissToward[0] + hissToward[1] * hissToward[1]), 1e-3f);
			e.grateDir = new float[] {e.grateDir[0] + (hissToward[0] / p - e.grateDir[0]) * k, e.grateDir[1] + (hissToward[1] / p - e.grateDir[1]) * k};
		}
		grates.sort((a, b) -> Double.compare(a[0], b[0]));
		e.grateCount = Math.min(grates.size(), 4);
		for (int i = 0; i < e.grateCount; i++) {
			double[] g = grates.get(i);
			e.grates[i] = new double[] {g[1], g[2], g[3]};
		}
		// the streams the blocks show, heard where Ranges' map isn't read (`hearWater`); never on the coast, which keeps
		// the sound James approved (the sea is no river anyway: too wide)
		boolean coast = e.habitat.kind == Habitat.Kind.BEACH || e.habitat.kind == Habitat.Kind.OCEAN;
		float[] eyeF = {(float) eye[0], (float) eye[1], (float) eye[2]};
		int running = 0;
		double r2 = Motes.RADIUS * Motes.RADIUS;
		for (int k2 = 0; k2 < cols.water.length; k2++) {
			if (cols.water[k2] == Rivers.RUNNING) {
				double dx = cols.origin[0] + k2 % cols.side + 0.5 - eye[0], dz = cols.origin[1] + k2 / cols.side + 0.5 - eye[2];
				running += dx * dx + dz * dz <= r2 ? 1 : 0;
			}
		}
		this.blockRunning = running;
		this.blockStreams = coast || mapStreams != null ? new Rivers.Voices() : Rivers.streamVoices(Rivers.blockStreams(cols, eyeF));
		this.blockFall = blockFall;
	}

	private static boolean naturalAt(boolean[] natural, int id) {
		return id >= 0 && id < natural.length && natural[id];
	}

	/**
	 * The streams heard into the env, each tick: Ranges' map's while it is read, else what the blocks show; and how
	 * big, how close and where the fall heard most is (the map's out of sight, or the blocks'). lib.rs {@code hear_water}.
	 */
	public void hearWater() {
		final float k = 0.1f;
		Rivers.Voices voices = mapStreams != null ? mapStreams : blockStreams;
		Env e = env;
		e.hearStreams(voices, k);
		Rivers.Fall fall = e.farFalls > e.falls ? mapFall : blockFall;
		e.fallsBig += (fall.size() - e.fallsBig) * k;
		e.fallsClose += (fall.close() - e.fallsClose) * k;
		if (fall.level() > 0.01f) {
			e.fallsDir[0] += (fall.dir()[0] - e.fallsDir[0]) * k;
			e.fallsDir[1] += (fall.dir()[1] - e.fallsDir[1]) * k;
		}
	}

	/**
	 * What the resource packs say of the plants, when it changes (lib.rs {@code read_resources}'s plant layers and
	 * ground albedo): every plant is placed again with it.
	 */
	public void readResources(Host host) {
		PlantResources r = host.plantResources();
		if (r == null || r == resources) {
			return;
		}
		resources = r;
		for (int i = 0; i < drawnSpecies.length && i < r.drawn().length; i++) {
			drawnSpecies[i] = r.drawn()[i];
		}
		for (int g = 0; g < albedo.length && g < r.albedo().length; g++) {
			if (r.albedo()[g] != null) {
				albedo[g] = r.albedo()[g].clone();
			}
		}
		plantsStale = true;
	}

	/** The plants placed last time (lib.rs {@code plants_count}). */
	public int plantsCount() {
		return plantsCount;
	}

	/** The undergrowth within reach of {@code feet}, for the renderer, when the land or the player has moved enough (lib.rs {@code plant}). */
	public void plant(double[] feet, Settings settings) {
		int[] here = {(int) Math.floor(feet[0]), (int) Math.floor(feet[1]), (int) Math.floor(feet[2])};
		int moved = Math.max(Math.abs(here[0] - plantsAnchor[0]), Math.max(Math.abs(here[1] - plantsAnchor[1]), Math.abs(here[2] - plantsAnchor[2])));
		// (Java: the settings changed since, as lib.rs's command marked the plants stale)
		if (!settings.equals(plantedWith)) {
			plantsStale = true;
		}
		if (!plantsStale && moved < 6) {
			return;
		}
		plantsStale = false;
		plantsAnchor = here;
		plantedWith = settings.copy();
		// (a little past where they are drawn, so a few steps don't show the edge before the next planting)
		float reach = settings.reach + 8.0f;
		List<Plant> plants = new ArrayList<>();
		if (settings.flora > 0.0f && host != null) {
			for (Scan.ChunkInfo info : host.chunks().values()) {
				// (chunks wholly out of reach)
				float mx = info.pos[0] * 16 + 8 - here[0], mz = info.pos[1] * 16 + 8 - here[2];
				if (Math.abs(mx) > reach + 12.0f || Math.abs(mz) > reach + 12.0f) {
					continue;
				}
				for (Scan.Flora f : info.flora) {
					if (!drawnSpecies[f.species]) {
						continue;
					}
					if (f.roll >= f.density * settings.flora) {
						continue;
					}
					float dx = f.pos[0] - here[0], dy = f.pos[1] - here[1], dz = f.pos[2] - here[2];
					if (dx * dx + dy * dy + dz * dz > reach * reach) {
						continue;
					}
					Habitat.Species species = Habitat.SPECIES[f.species];
					// four numbers of its own, 0 to 1, from the plant's seed
					int seed = f.seed;
					java.util.function.IntToDoubleFunction n = shift -> ((seed >>> shift) & 255) / 255.0;
					float[] tint = rgb(f.tint), ground = rgb(f.groundTint);
					float[] a = albedo[Math.min(f.ground, Habitat.Ground.COUNT - 1)];
					float n0 = (float) n.applyAsDouble(0), n8 = (float) n.applyAsDouble(8), n16 = (float) n.applyAsDouble(16);
					float n24 = (float) n.applyAsDouble(24), n4 = (float) n.applyAsDouble(4);
					plants.add(new Plant(
							new float[] {dx + 0.5f + (n0 - 0.5f) * 0.56f, dy, dz + 0.5f + (n8 - 0.5f) * 0.56f,
									species.height() * (1.0f + species.vary() * (n16 * 2.0f - 1.0f))},
							bytes(tint[0], tint[1], tint[2], species.sway()),
							bytes(a[0] * ground[0], a[1] * ground[1], a[2] * ground[2], 1.0f),
							new float[] {f.species, n24 * (float) Math.PI, n4, 0.0f}));
				}
			}
		}
		if (plants.size() > MAX_PLANTS) {
			plants = new ArrayList<>(plants.subList(0, MAX_PLANTS));
		}
		plantsCount = plants.size();
		plantsVersion++;
		out.plants = plants;
		out.plantsVersion = plantsVersion;
		out.anchor = here;
	}

	/** 0xRRGGBB as rgb, 0 to 1 (lib.rs {@code rgb}). */
	static float[] rgb(int c) {
		return new float[] {((c >> 16) & 255) / 255.0f, ((c >> 8) & 255) / 255.0f, (c & 255) / 255.0f};
	}

	/** Four values 0 to 1 as bytes, r | g << 8 | b << 16 | a << 24 (a [u8; 4] in Rust). */
	static int bytes(float r, float g, float b, float a) {
		return b(r) | b(g) << 8 | b(b) << 16 | b(a) << 24;
	}

	private static int b(float v) {
		return Math.round(Math.clamp(v, 0.0f, 1.0f) * 255.0f);
	}

	/**
	 * Leaves let go in a gust, and drops fall from wet leaves after rain: the game's own particles, where the scan found
	 * leaves over open air. With the wind in plants on, the leaves are the wind's own, and only the drops fall here.
	 * lib.rs {@code shed}.
	 */
	public void shed(Host host, double[] eye, float amount, boolean wind) {
		Env e = env;
		float gusts = wind ? 0.0f : e.windSpeed * e.gust * 1.4f * amount;
		float drops = e.rain < 0.5f ? e.wetness * 0.5f * amount : 0.0f;
		for (int k = 0; k < 2; k++) {
			float chance = k == 0 ? gusts : drops;
			boolean drop = k == 1;
			if (chance <= 0.0f || unit() >= chance) {
				continue;
			}
			// one of the chunks round the player, then one of its leaves
			int px = ((int) Math.floor(eye[0]) >> 4) + (int) (unit() * 3.0f) - 1;
			int pz = ((int) Math.floor(eye[2]) >> 4) + (int) (unit() * 3.0f) - 1;
			Scan.ChunkInfo info = host.chunks().get(pack(px, pz));
			if (info == null || info.leaves.isEmpty()) {
				continue;
			}
			Scan.LeafSpot spot = info.leaves.get((int) (unit() * info.leaves.size()) % info.leaves.size());
			double x = spot.pos()[0] + (double) unit(), y = spot.pos()[1] + 0.92, z = spot.pos()[2] + (double) unit();
			if ((x - eye[0]) * (x - eye[0]) + (y - eye[1]) * (y - eye[1]) + (z - eye[2]) * (z - eye[2]) > 30.0 * 30.0) {
				continue;
			}
			host.addParticle(drop, x, y, z, spot.tint());
		}
	}

	// ---- the tick ---------------------------------------------------------------------------------------------------

	/** A place's weight in the biome's vote. */
	private static final float[][] RING = new float[9][];

	static {
		for (int k = 0; k < 9; k++) {
			if (k == 0) {
				RING[k] = new float[] {0.0f, 0.0f, 2.0f};
			} else {
				double a = (k - 1) * Math.PI / 4.0;
				RING[k] = new float[] {(float) Math.cos(a), (float) Math.sin(a), 1.0f};
			}
		}
	}

	/** Each client tick (lib.rs {@code tick}). */
	public void tick(Host host) {
		this.host = host;
		Settings s = settings;
		double[] feet = host.feet();
		if (feet == null || !s.on) {
			rest();
			return;
		}
		if (!running) {
			running = true;
			plantsStale = true;
		}
		ticks++;
		host.readBlocks(breeze);
		readResources(host);

		// the hour and the weather
		Long day = host.dayTime();
		long gt = host.gameTime() == null ? 0L : host.gameTime();
		stopped = gt == gameTime ? stopped + 1 : 0;
		gameTime = gt;
		double[] eye = host.eye();
		int[] block = {(int) Math.floor(feet[0]), (int) Math.floor(eye[1]), (int) Math.floor(feet[2])};
		// flying: high over the ground (its top under the feet, as the scan read it) or fast
		Integer ground = null;
		Scan.ChunkInfo under = host.chunks().get(pack(block[0] >> 4, block[2] >> 4));
		if (under != null) {
			short top = under.skyTop[under.column(block[0], block[2])];
			ground = top == Scan.NO_Y ? null : (int) top;
		}
		// real flight only: an elytra by the eyes' height, creative flight by the motion; riding and climbing never
		// (looked for only while in the air, the riding every half second)
		boolean lowEyes = host.lowEyes();
		boolean aloft = flight.floating() || flight.inFlight() || lowEyes;
		if (!aloft) {
			riding = false;
		} else if (ticks % 10 == 0) {
			riding = riding(host.entities(), feet);
		}
		boolean held = aloft && (riding || climbing(host.block((int) Math.floor(feet[0]), (int) Math.floor(feet[1]), (int) Math.floor(feet[2]))));
		boolean teleported = flight.tick(feet, ground, new Flight.Cues(lowEyes, held));
		// the biome heard: a vote of the land round about every half second, held a few seconds before it changes (a
		// teleport, a new world: at once); the place's amounts glide to it
		if (ticks % 10 == 1 || teleported || habitatTo == null) {
			double r = Flight.ring(flight.height);
			// (deep in a cave, the cave's own biome where the player is: not the land's over its roof)
			int y = env.under > 0.5f ? block[1] : ground == null ? block[1] : Math.max(ground, block[1] - 256);
			List<Flight.Vote> samples = new ArrayList<>(9);
			for (float[] p : RING) {
				String b = host.biome((int) Math.floor(feet[0] + p[0] * r), y, (int) Math.floor(feet[2] + p[1] * r));
				if (b != null) {
					samples.add(new Flight.Vote(b, p[2]));
				}
			}
			// (deep in a cave, its biome's water colour, for the cave's water: render.rs `Frame::cave_tint`)
			int rgb = env.under > 0.5f ? host.waterColor(block[0], block[1], block[2]) : -1;
			caveTint = rgb < 0 ? new float[4] : new float[] {(rgb >> 16 & 0xFF) / 255.0f, (rgb >> 8 & 0xFF) / 255.0f, (rgb & 0xFF) / 255.0f, 1.0f};
			boolean atOnce = teleported || habitatTo == null;
			String name = biomes.vote(samples, 0.5f, atOnce);
			if (name != null) {
				Habitat h = Habitat.habitat(name);
				if (atOnce) {
					env.habitat = h.copy();
				}
				habitatTo = h;
			}
		}
		if (habitatTo != null) {
			Flight.glide(env.habitat, habitatTo);
		}
		boolean sky = env.habitat.overworld();
		float[] parts = sky ? Env.dayParts(day == null ? 6000L : day) : new float[3];
		float[] weather = host.weather();
		float rain = weather[0], thunder = weather[1];
		// (in the pack, the sky's own weather: what falls here, and the storm)
		Sky.Weather w = Sky.weather().orElse(null);
		if (w != null) {
			rain = w.rain() * (1.0f - w.snow());
			thunder = w.storm();
		}
		// (it doesn't rain on a desert, and what falls on the cold country is snow, which only hushes)
		rain = switch (env.habitat.kind) {
			case DESERT, BADLANDS, SAVANNA -> 0.0f;
			default -> env.habitat.temp < 0.15f ? rain * 0.5f : rain;
		};
		float altitude = Math.clamp(((float) feet[1] - 90.0f) / 130.0f, 0.0f, 1.0f);
		float[] wind = Env.wind(gt / 20.0, rain, thunder, altitude);
		float gust = wind[3];
		float[] dir = {wind[0], wind[1]};
		float speed = wind[2];
		// (in the pack, the wind the clouds move on; the gusts stay this mod's)
		if (w != null) {
			float[] sw = Env.skyWind(new float[] {w.windX(), w.windZ()}, w.windSpeed(), altitude, env.exposure);
			dir = new float[] {sw[0], sw[1]};
			speed = sw[2];
		}
		// (the wind in plants blows as hard as Big Skies says; without it, as the game's weather says)
		breeze.sky = w != null;
		// (Java: a wind set by hand, `/wilds wind <degrees> <strength>` or a test, blows in place of the weather's)
		if (Wind.overridden()) {
			WindMath.Air set = Wind.setAir();
			dir = new float[] {set.dirX(), set.dirZ()};
			speed = set.strength();
			breeze.sky = true;
		}
		Env e = env;
		e.sun = parts[0];
		e.dawn = parts[1];
		e.dusk = parts[2];
		e.sunDir = Env.sunDir(day == null ? 6000L : day);
		e.rain += (rain - e.rain) * 0.05f;
		e.thunder += (thunder - e.thunder) * 0.05f;
		// wet at once in the rain, dry three minutes after it
		e.wetness = e.rain > e.wetness ? e.rain : Math.max(e.wetness - 1.0f / 3600.0f, e.rain);
		e.wind = dir;
		e.gust = gust;
		e.altitude = altitude;
		e.flight = flight.flight;
		e.aloft = flight.aloft();
		e.airspeed = flight.airspeed();
		e.windSpeed = sky ? speed : 0.0f;
		// (the map is the overworld's: in the Nether or the End its sea and rivers at the same x z aren't there)
		Senses senses = e.habitat.overworld() ? Land.senses(eye[0], eye[2]).orElse(null) : null;
		readLand(senses, eye, gt / 20.0, host::blockProperty);
		readSky(w);
		if (fogSet >= 0.0f) {
			env.fog = Math.min(fogSet, 1.0f);
		}

		// the land
		if (ticks % LOOK_EVERY == 1) {
			if (host.lookAtTheLand(block, s.reach)) {
				waterStale = true;
			}
			if (host.takePlantsStale()) {
				plantsStale = true;
			}
			sense(host, eye);
		}
		hearWater();
		plant(feet, s);
		if (stopped == 0) {
			shed(host, eye, Math.min(s.motes, 1.5f), s.wind);
		}

		// the sound (the game's Master and Ambient volumes are the sound engine's to apply: ClientAudio)
		Screen screen = host.screen();
		// (a paused game is silent; a screen over a running one only turns it down)
		float heard = stopped > 10 ? 0.0f : screen == Screen.PLAYING || screen == Screen.CHAT ? 1.0f : 0.6f;
		float volume = s.volume * Soundscape.SOUND_SCALE * heard;
		synth.set(Soundscape.scene(env, volume, host.yaw()));
	}

	// ---- the frame --------------------------------------------------------------------------------------------------

	/**
	 * Each frame, before Wilds' passes (lib.rs {@code frame}): {@code elapsed} seconds since the last, the camera at
	 * {@code camera} looking {@code yaw} and {@code pitch} (degrees). Fills {@link #out}.
	 */
	public void frame(Host host, float elapsed, double[] camera, float yaw, float pitch) {
		this.host = host;
		if (!running) {
			return;
		}
		double[] player = host.feet();
		if (player == null) {
			rest();
			return;
		}
		Settings s = settings;
		// (a paused game holds still)
		float dt = stopped > 10 ? 0.0f : Math.min(elapsed, 0.1f);
		seconds += dt;
		// (the vents' bursts, by a clock of their own that never jumps: heard and seen)
		env.clock += dt;
		float[] bursts = Env.ventBursts(env, camera);
		env.ventBurst = bursts[0];
		env.ventBursting = bursts[1];
		boolean wet = water != null && water.wet;
		Rebased r = rebaseUnseen(seconds, noiseAnchor, water == null ? null : water.origin, stopped > 10 || !wet);
		seconds = r.seconds();
		noiseAnchor = r.anchor();
		double ry = Math.toRadians(yaw), rp = Math.toRadians(pitch);
		float[] look = {(float) (-Math.sin(ry) * Math.cos(rp)), (float) -Math.sin(rp), (float) (Math.cos(ry) * Math.cos(rp))};
		env.waves = s.waves;
		// the wind in plants: the air the motes ride, and the leaves it tears off the trees
		WindMath.Air air = s.wind ? breeze.air(env, dt, seconds) : null;
		env.air = air;
		if (air != null) {
			breeze.step(dt, camera, air, s.motes, host.chunks().values(), land);
		} else if (breeze.leaves.len() > 0) {
			breeze.clear();
		}
		// (the plants' sway in the game's own chunks follows the same air: Wind, the shader's)
		Wind.follow(air != null ? air : WindMath.Air.of(env, breeze.sky));
		// (a fall the water map shows near, the game's own falling water, where Ranges' map has none nearer: its spray,
		// its mist and its pool's boil as Ranges' falls have them)
		if (water != null && (s.waves || s.look)) {
			Water.MapFall near = null;
			double nearD = Double.MAX_VALUE;
			for (Water.MapFall f : water.falls) {
				if (f.drop() < 2.0f) {
					continue;
				}
				double d = Math.hypot(f.foot()[0] - camera[0], f.foot()[2] - camera[2]);
				if (d < 40.0 && d < nearD) {
					near = f;
					nearD = d;
				}
			}
			if (near != null && (env.fallWidth <= 0.0f || nearD + 4.0 < Math.hypot(env.fallAt[0] - camera[0], env.fallAt[2] - camera[2]))) {
				env.fallAt = new double[] {near.foot()[0], near.foot()[1], near.foot()[2]};
				env.fallWidth = Math.max(near.width(), 1.0f);
				env.white = Env.fallWhite(near.drop(), near.width());
			}
		}
		// (a volcano's crater round the player, its smoke and embers the motes': the one Ranges tells of, or without
		// Ranges' senses, one found in the land, looked for every few seconds)
		volcanoAge += Math.min(elapsed, 1.0f);
		if (sensedVolcano != null) {
			// (only an active one, and only once lava is seen in its crater in the land as loaded)
			Crater active = sensedVolcano.active() ? sensedVolcano : null;
			double[] at = active == null ? null : active.at();
			if (volcanoAge > 3.0f || !java.util.Arrays.equals(at, volcanoChecked)) {
				volcanoAge = 0.0f;
				volcanoChecked = at;
				volcanoLava = active != null && Boolean.TRUE.equals(Volcano.lavaIn(land, active.at(), 0.5f * active.size()));
			}
			if (active != null && volcanoLava) {
				env.volcano = active.at();
				env.volcanoSize = active.size();
				env.volcanoActive = true;
			} else {
				env.volcano = new double[3];
				env.volcanoSize = 0.0f;
				env.volcanoActive = false;
			}
		} else if (volcanoAge > 3.0f) {
			volcanoAge = 0.0f;
			Volcano.Crater c = Volcano.find(land, camera);
			env.volcano = c != null ? c.at() : new double[3];
			env.volcanoSize = c != null ? c.size() : 0.0f;
			env.volcanoActive = c != null;
		}
		motes.step(dt, camera, look, env, s.motes, land);
		// the water round the player, for the waves, the look and the beach's finds: made again, on a thread of its
		// own, when the land has changed, the player has gone a way or the wind has turned; and the water out to the
		// render distance, coarsely, for the look past the map (the Host's water steps)
		int[] here = {(int) Math.floor(player[0]), (int) Math.floor(player[2])};
		boolean wantMap = s.waves || s.look || s.beach;
		host.water(wantMap, s.look, wantMap || s.look ? here : null, env.wind.clone(), waterStale, elapsed);
		waterStale = false;
		water = host.waterMap();
		Water.FarMap far = host.farMap();
		// (and the slag round the player, in the overworld's caves: none outside the overworld, none with the look off;
		// heard, the slag bubbling, from where it is)
		boolean overworld = (habitatTo != null ? habitatTo : env.habitat).overworld();
		int[] slagAt = {here[0], (int) Math.floor(player[1] + 1.62), here[1]};
		float[] slag = host.slag(s.look && overworld && env.under > 0.3f, slagAt, camera, elapsed);
		float slagHeard = slag == null ? 0.0f : slag[0];
		env.slag += (slagHeard - env.slag) * 0.1f;
		if (slagHeard > 0.01f) {
			env.slagDir = new float[] {slag[1], slag[2]};
		}
		drawn.clear();
		motes.draw(camera, env, drawn);
		if (s.wind) {
			breeze.leaves.draw(camera, drawn);
		}
		if (s.beach && water != null) {
			BeachFinds.draw(water.finds, camera, drawn);
		}
		// (in fog the far motes fade into it: Big Skies' fog, `readSky`)
		float fog = env.fog;
		if (fog > 0.01f) {
			for (Motes.Drawn d : drawn) {
				double ox = d.pos[0] - camera[0], oy = d.pos[1] - camera[1], oz = d.pos[2] - camera[2];
				float farOff = Math.min((float) Math.sqrt(ox * ox + oy * oy + oz * oz) / Motes.RADIUS, 1.0f);
				d.color[3] *= 1.0f - 0.7f * fog * farOff;
			}
		}
		Env v = env;
		Out o = out;
		o.on = true;
		List<Motes.Drawn> swap = o.motes;
		o.motes = drawn;
		drawn = swap;
		o.seconds = seconds;
		o.noiseAnchor = noiseAnchor;
		o.caveTint = caveTint;
		o.wind = v.air != null ? new float[] {v.air.dirX(), v.air.dirZ(), v.air.strength(), v.air.gust()}
				: new float[] {v.wind[0], v.wind[1], v.windSpeed, v.gust};
		o.breezeOn = v.air != null;
		o.travel = breeze.travel;
		o.sun = new float[] {v.sunDir[0], v.sunDir[1], v.sunDir[2], v.sun};
		o.player = player.clone();
		// (and the undergrowth, nearer)
		o.reach = s.reach * (1.0f - 0.55f * Math.clamp(v.fog, 0.0f, 1.0f));
		o.waves = s.waves;
		o.look = s.look;
		// (the water's drawing is the overworld's: by where the biome is going, at once on a portal's far side)
		o.overworld = overworld;
		o.water = wantMap ? water : null;
		o.far = s.look ? far : null;
		// what moves the water: the wind and the storm, the sea near (Ranges'), the fall near; and the camera under
		// the water, where none is drawn
		Float underBy = null;
		if (water != null) {
			float[][] at = water.at((int) Math.floor(camera[0]), (int) Math.floor(camera[2]));
			if (at != null && (at[1][3] == Water.Kind.STILL || at[1][3] == Water.Kind.RUNNING) && (float) camera[1] < at[0][0]
					&& (float) camera[1] > at[0][0] - 64.0f) {
				underBy = at[0][0] - (float) camera[1];
			}
		}
		float falling = v.fallWidth > 0.0f ? v.white : 0.0f;
		o.seaWind = new float[] {v.wind[0], v.wind[1], v.windSpeed, Math.min(v.thunder + 0.4f * v.rain, 1.0f)};
		o.swell = v.sea;
		o.fall = new double[] {v.fallAt[0], v.fallAt[1], v.fallAt[2], falling};
		o.pool = v.fallWidth * 0.6f + 1.0f;
		o.under = underBy != null;
		o.underBy = underBy == null ? 0.0f : underBy;
		o.rain = v.rain * (1.0f - v.snow);
		o.cover = Math.max(v.cover, v.rain * 0.9f);
	}

	// ---- the words ----------------------------------------------------------------------------------------------------

	/** {@code /wilds status} (lib.rs {@code status}). */
	public String status() {
		Env e = env;
		Settings s = settings;
		return String.format(Locale.ROOT,
				"%s: wind %.0f%%, %d plants, %d motes, canopy %.0f%%, roof %.0f%%, water %.0f%%; sound %.0f%%, motes %s, undergrowth %s; "
						+ "land from %s, sky from %s",
				e.habitat.kind, e.windSpeed * 100.0f, plantsCount, motes.len(), e.canopy * 100.0f, e.enclosed * 100.0f, e.water * 100.0f,
				s.volume * 100.0f, amount(s.motes).toLowerCase(Locale.ROOT), amount(s.flora).toLowerCase(Locale.ROOT),
				Land.source(), Sky.source());
	}

	/**
	 * {@code /wilds waves status} (lib.rs {@code waves_status}): each step from the land to the picture, so what stops
	 * the waves shows. {@code map} the map's columns in words ({@code WaterMaps.describe}), {@code drawing} the
	 * renderer's side.
	 */
	public String wavesStatus(Host host, String map, String drawing) {
		double[] player = out.player;
		return String.format(Locale.ROOT, "Wilds waves %s (mod %s): %s; %s; wind %.0f%%, under water %s; %s", settings.waves ? "on" : "off",
				running ? "running" : "resting", columnUnder(host, player), map, out.seaWind[2] * 100.0f, out.under, drawing);
	}

	/**
	 * The column under {@code at} (the player) as the water map reads it: the first block down that isn't air, the
	 * ground the map takes from the column, and what the map made of it. lib.rs {@code column_under}.
	 */
	public String columnUnder(Host host, double[] at) {
		int x = (int) Math.floor(at[0]), z = (int) Math.floor(at[2]);
		if (!host.loaded(x, z)) {
			return "column " + x + " " + z + " under the player: its chunk isn't loaded";
		}
		String surface = host.surfaceUnder(x, z);
		Scan.ColumnRead r = Scan.columnAt(host.world(), host.classes(), x, z);
		String read = r == null ? "no ground"
				: "ground " + Scan.Class.label(r.ground()) + " at y " + r.groundTop() + (r.bed() == null ? "" : " over a bed at y " + r.bed());
		String onMap = water == null ? null : water.describe(x, z);
		return "column " + x + " " + z + " under the player: top " + surface + "; read as " + read + "; on the map "
				+ (onMap == null ? "off the map" : onMap);
	}
}
