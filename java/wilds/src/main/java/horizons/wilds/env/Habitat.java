package horizons.wilds.env;

/**
 * What lives where: a biome's name read as a habitat, and the plants that fill the gaps in its ground. Ports Horizon
 * Wilds {@code mod/api/src/habitat.rs}; this class is its {@code Habitat} struct, and the module's free functions
 * ({@link #habitat}, {@link #cover}) are its statics.
 *
 * <p>Nothing here touches the game: the names are vanilla's biome ids (a data pack's or a mod's own biome falls back on
 * the words in its name), so the tables are tested and previewed without it.
 */
public final class Habitat {
	/** The broad kind of place a biome is. */
	public enum Kind {
		PLAINS,
		MEADOW,
		FOREST,
		BIRCH,
		DARK_FOREST,
		TAIGA,
		JUNGLE,
		SWAMP,
		SAVANNA,
		DESERT,
		BADLANDS,
		SNOWY,
		PEAKS,
		BEACH,
		OCEAN,
		RIVER,
		MUSHROOM,
		CHERRY,
		PALE_GARDEN,
		LUSH_CAVE,
		DRIP_CAVE,
		DEEP_DARK,
		/**
		 * Ranges' deep caves ({@code ranges/docs/caves.md}), each with its own sound: a lake of moss and dripleaf under a
		 * skylight or two, a hall of crystals, a forest of giant mushrooms, copper round a trial chamber, ice, and a
		 * river running through its tunnel.
		 */
		DEEP_LUSH,
		CRYSTAL,
		MUSHROOM_CAVE,
		COPPER,
		ICE_CAVE,
		CAVE_RIVER,
		/**
		 * Ranges' desert caves and their oases: dry rock and sand, no drips at all (James, RC3: drips there "feel out
		 * of place"), the desert's own still air closed in.
		 */
		DRY_CAVE,
		NETHER,
		END,
	}

	// ---- the habitat: how warm, wet and wooded it is, and how much of each kind of life it holds (each 0 to 1) ----

	public Kind kind;
	/** 0 frozen, 0.5 temperate, 1 scorching. */
	public float temp;
	public float wet;
	public float birds;
	public float crickets;
	public float cicadas;
	public float frogs;
	public float owls;
	public float pollen;
	public float fireflies;
	public float butterflies;
	/** Heat shimmer over the ground at midday. */
	public float heat;

	private Habitat(Kind kind, float temp, float wet) {
		this.kind = kind;
		this.temp = temp;
		this.wet = wet;
	}

	/** A copy (the Rust struct is {@code Copy}). */
	public Habitat copy() {
		Habitat h = new Habitat(kind, temp, wet);
		h.birds = birds;
		h.crickets = crickets;
		h.cicadas = cicadas;
		h.frogs = frogs;
		h.owls = owls;
		h.pollen = pollen;
		h.fireflies = fireflies;
		h.butterflies = butterflies;
		h.heat = heat;
		return h;
	}

	/** Birds, crickets, cicadas, frogs, owls. */
	private Habitat voices(float birds, float crickets, float cicadas, float frogs, float owls) {
		this.birds = birds;
		this.crickets = crickets;
		this.cicadas = cicadas;
		this.frogs = frogs;
		this.owls = owls;
		return this;
	}

	/** Whether it is a cave's habitat, under the land (the vanilla caves', the deep dark, Ranges' caves). */
	public boolean underground() {
		return switch (kind) {
			case LUSH_CAVE, DRIP_CAVE, DEEP_DARK, DEEP_LUSH, CRYSTAL, MUSHROOM_CAVE, COPPER, ICE_CAVE, CAVE_RIVER, DRY_CAVE -> true;
			default -> false;
		};
	}

	/** Pollen, fireflies, butterflies, heat. */
	private Habitat air(float pollen, float fireflies, float butterflies, float heat) {
		this.pollen = pollen;
		this.fireflies = fireflies;
		this.butterflies = butterflies;
		this.heat = heat;
		return this;
	}

	/** Whether it has weather and a sky worth listening to. */
	public boolean overworld() {
		return kind != Kind.NETHER && kind != Kind.END;
	}

	@Override
	public boolean equals(Object o) {
		return o instanceof Habitat h && h.kind == kind && h.temp == temp && h.wet == wet && h.birds == birds
				&& h.crickets == crickets && h.cicadas == cicadas && h.frogs == frogs && h.owls == owls
				&& h.pollen == pollen && h.fireflies == fireflies && h.butterflies == butterflies && h.heat == heat;
	}

	@Override
	public int hashCode() {
		return kind.hashCode() * 31 + Float.hashCode(temp) * 7 + Float.hashCode(birds);
	}

	@Override
	public String toString() {
		return "Habitat[" + kind + ", temp " + temp + ", wet " + wet + "]";
	}

	/** The habitat of biome {@code name} ({@code minecraft:plains}, a data pack's {@code terralith:alpha_islands}). */
	public static Habitat habitat(String name) {
		int colon = name.lastIndexOf(':');
		String path = colon >= 0 ? name.substring(colon + 1) : name;
		// (the order matters: the more particular words first)
		if (has(path, "nether") || has(path, "basalt") || has(path, "crimson") || has(path, "warped") || has(path, "soul_sand")) {
			return new Habitat(Kind.NETHER, 1.0f, 0.0f).air(0.0f, 0.0f, 0.0f, 0.55f);
		}
		if (has(path, "end_") || path.equals("the_end") || has(path, "_end") || has(path, "the_void")) {
			return new Habitat(Kind.END, 0.3f, 0.0f);
		}
		if (has(path, "deep_dark")) {
			return new Habitat(Kind.DEEP_DARK, 0.4f, 0.3f);
		}
		// (Ranges' deep caves, by the words their biomes' names will have: before the vanilla caves', and before the
		// mushroom fields' and the frozen lands'. Birds in the deep lush cave only, near its skylights: the land's top's
		// creatures are faded out under it, soundscape::scene)
		boolean cave = has(path, "cave") || has(path, "cavern") || has(path, "underground") || has(path, "grotto");
		if (cave && (has(path, "desert") || has(path, "oasis") || has(path, "dune") || has(path, "sand") || has(path, "arid"))) {
			return new Habitat(Kind.DRY_CAVE, 0.9f, 0.1f);
		}
		if (has(path, "deep_lush") || cave && has(path, "lush") && !has(path, "lush_caves")) {
			return new Habitat(Kind.DEEP_LUSH, 0.6f, 1.0f).voices(0.35f, 0.0f, 0.0f, 0.25f, 0.0f).air(0.25f, 0.5f, 0.0f, 0.0f);
		}
		if (has(path, "crystal") || has(path, "amethyst") || has(path, "geode")) {
			return new Habitat(Kind.CRYSTAL, 0.45f, 0.4f);
		}
		if (cave && (has(path, "mushroom") || has(path, "fung") || has(path, "mycel"))) {
			return new Habitat(Kind.MUSHROOM_CAVE, 0.55f, 0.9f);
		}
		if (has(path, "copper")) {
			return new Habitat(Kind.COPPER, 0.45f, 0.4f);
		}
		if (cave && (has(path, "ice") || has(path, "frozen") || has(path, "glacier"))) {
			return new Habitat(Kind.ICE_CAVE, 0.0f, 0.5f);
		}
		if (cave && (has(path, "river") || has(path, "stream"))) {
			return new Habitat(Kind.CAVE_RIVER, 0.45f, 1.0f);
		}
		if (has(path, "lush_caves")) {
			return new Habitat(Kind.LUSH_CAVE, 0.6f, 0.9f).voices(0.0f, 0.0f, 0.0f, 0.25f, 0.0f).air(0.25f, 0.5f, 0.0f, 0.0f);
		}
		if (has(path, "dripstone") || has(path, "cave")) {
			return new Habitat(Kind.DRIP_CAVE, 0.45f, 0.6f);
		}
		if (has(path, "mushroom")) {
			return new Habitat(Kind.MUSHROOM, 0.6f, 0.8f).voices(0.05f, 0.3f, 0.0f, 0.2f, 0.0f).air(0.5f, 0.35f, 0.0f, 0.0f);
		}
		if (has(path, "pale_garden")) {
			// (a place that is quiet on purpose)
			return new Habitat(Kind.PALE_GARDEN, 0.5f, 0.6f).voices(0.0f, 0.0f, 0.0f, 0.0f, 0.1f).air(0.15f, 0.0f, 0.0f, 0.0f);
		}
		if (has(path, "cherry")) {
			return new Habitat(Kind.CHERRY, 0.5f, 0.6f).voices(0.9f, 0.5f, 0.0f, 0.0f, 0.2f).air(0.7f, 0.5f, 0.9f, 0.0f);
		}
		if (has(path, "swamp") || has(path, "mangrove") || has(path, "marsh") || has(path, "bog")) {
			return new Habitat(Kind.SWAMP, 0.7f, 1.0f).voices(0.45f, 0.8f, 0.15f, 1.0f, 0.3f).air(0.35f, 1.0f, 0.25f, 0.0f);
		}
		if (has(path, "jungle") || has(path, "rainforest") || has(path, "tropic")) {
			return new Habitat(Kind.JUNGLE, 0.9f, 0.95f).voices(1.0f, 0.9f, 0.7f, 0.5f, 0.1f).air(0.5f, 0.7f, 0.7f, 0.0f);
		}
		if (has(path, "badlands") || has(path, "mesa")) {
			// (the dry country sounds empty: a bird far off now and then, a few insects; Badlands as the desert)
			return new Habitat(Kind.BADLANDS, 1.0f, 0.0f).voices(0.35f, 0.3f, 0.15f, 0.0f, 0.05f).air(0.2f, 0.0f, 0.0f, 0.9f);
		}
		if (has(path, "desert") || has(path, "dune")) {
			// (its birds are a hawk or crow far off, rarely; no cicadas; a cricket here and there at night)
			return new Habitat(Kind.DESERT, 1.0f, 0.0f).voices(0.35f, 0.25f, 0.0f, 0.0f, 0.05f).air(0.15f, 0.0f, 0.0f, 1.0f);
		}
		if (has(path, "savanna") || has(path, "shrub") || has(path, "steppe")) {
			// (birds through the day, cicadas in bursts in the heat, crickets and a katydid at night)
			return new Habitat(Kind.SAVANNA, 0.9f, 0.2f).voices(0.7f, 0.7f, 0.6f, 0.0f, 0.15f).air(0.5f, 0.15f, 0.3f, 0.6f);
		}
		if (has(path, "frozen_ocean") || has(path, "frozen_river")) {
			return new Habitat(Kind.SNOWY, 0.0f, 0.5f).voices(0.05f, 0.0f, 0.0f, 0.0f, 0.0f);
		}
		if (has(path, "ocean")) {
			float temp = has(path, "warm") ? 0.8f : has(path, "cold") ? 0.3f : 0.5f;
			return new Habitat(Kind.OCEAN, temp, 1.0f).voices(0.15f, 0.0f, 0.0f, 0.0f, 0.0f);
		}
		if (has(path, "river")) {
			return new Habitat(Kind.RIVER, 0.5f, 1.0f).voices(0.6f, 0.5f, 0.0f, 0.45f, 0.15f).air(0.4f, 0.6f, 0.4f, 0.0f);
		}
		if (has(path, "snowy_beach")) {
			return new Habitat(Kind.SNOWY, 0.05f, 0.5f).voices(0.1f, 0.0f, 0.0f, 0.0f, 0.0f);
		}
		if (has(path, "beach") || has(path, "shore") || has(path, "coast")) {
			return new Habitat(Kind.BEACH, 0.6f, 0.7f).voices(0.35f, 0.2f, 0.0f, 0.0f, 0.0f).air(0.15f, 0.1f, 0.1f, 0.25f);
		}
		if (has(path, "peaks") || has(path, "stony") || has(path, "windswept") || has(path, "mountain") || has(path, "alpine")) {
			float temp = has(path, "frozen") || has(path, "jagged") ? 0.0f : 0.25f;
			return new Habitat(Kind.PEAKS, temp, 0.3f).voices(0.2f, 0.05f, 0.0f, 0.0f, 0.05f).air(0.1f, 0.0f, 0.0f, 0.0f);
		}
		if (has(path, "snowy") || has(path, "frozen") || has(path, "ice") || has(path, "grove") || has(path, "tundra")) {
			boolean wooded = has(path, "taiga") || has(path, "grove");
			float birds = wooded ? 0.3f : 0.1f;
			return new Habitat(Kind.SNOWY, 0.05f, 0.4f).voices(birds, 0.0f, 0.0f, 0.0f, wooded ? 0.5f : 0.1f);
		}
		if (has(path, "taiga") || has(path, "pine") || has(path, "spruce") || has(path, "boreal")) {
			return new Habitat(Kind.TAIGA, 0.3f, 0.6f).voices(0.55f, 0.3f, 0.0f, 0.05f, 0.9f).air(0.4f, 0.2f, 0.1f, 0.0f);
		}
		if (has(path, "dark_forest")) {
			return new Habitat(Kind.DARK_FOREST, 0.5f, 0.7f).voices(0.45f, 0.6f, 0.0f, 0.1f, 1.0f).air(0.3f, 0.6f, 0.1f, 0.0f);
		}
		if (has(path, "birch")) {
			return new Habitat(Kind.BIRCH, 0.5f, 0.55f).voices(1.0f, 0.6f, 0.0f, 0.05f, 0.5f).air(0.7f, 0.5f, 0.6f, 0.0f);
		}
		if (has(path, "meadow")) {
			return new Habitat(Kind.MEADOW, 0.4f, 0.6f).voices(0.7f, 0.8f, 0.0f, 0.0f, 0.1f).air(1.0f, 0.4f, 1.0f, 0.0f);
		}
		if (has(path, "forest") || has(path, "wood") || has(path, "grove")) {
			float flowers = has(path, "flower") ? 1.0f : 0.5f;
			return new Habitat(Kind.FOREST, 0.5f, 0.6f).voices(1.0f, 0.7f, 0.05f, 0.1f, 0.7f).air(0.6f, 0.6f, flowers, 0.0f);
		}
		// plains, sunflower plains, and anything not known: open, temperate ground
		return new Habitat(Kind.PLAINS, 0.55f, 0.4f).voices(0.6f, 1.0f, 0.1f, 0.0f, 0.1f).air(0.8f, 0.4f, 0.6f, 0.1f);
	}

	private static boolean has(String path, String word) {
		return path.contains(word);
	}

	// ---- undergrowth --------------------------------------------------------------------------------------------

	/** The ground a plant stands on ({@code Ground as u8} is {@link #ordinal()}). */
	public enum Ground {
		GRASS,
		DIRT,
		PODZOL,
		SAND,
		RED_SAND,
		MOSS,
		MUD,
		MYCELIUM,
		SNOW,
		STONE,
		GRAVEL;

		public static final int COUNT = 11;
		private static final Ground[] ALL = values();

		/** The texture of its top, for its average colour (the light a plant on it is drawn in is read off the ground). */
		public String texture() {
			return switch (this) {
				case GRASS -> "block/grass_block_top";
				case DIRT -> "block/dirt";
				case PODZOL -> "block/podzol_top";
				case SAND -> "block/sand";
				case RED_SAND -> "block/red_sand";
				case MOSS -> "block/moss_block";
				case MUD -> "block/mud";
				case MYCELIUM -> "block/mycelium_top";
				case SNOW -> "block/snow";
				case STONE -> "block/stone";
				case GRAVEL -> "block/gravel";
			};
		}

		/** The ground of index {@code i} (masked as a u8; past the last, the last). */
		public static Ground fromIndex(int i) {
			return ALL[Math.min(i & 0xFF, COUNT - 1)];
		}
	}

	/** How a plant's texture is coloured. */
	public enum Tint {
		NONE,
		/** The biome's grass colour, as short grass and ferns take it. */
		GRASS,
	}

	/**
	 * A plant of the undergrowth: a vanilla texture drawn as two crossed planes, as its block is.
	 *
	 * @param texture the texture, as the player's resource packs give it
	 * @param height its height in blocks at scale 1
	 * @param vary how much smaller or larger one may be
	 * @param sway how far its top bends in the wind (grass more than a bush)
	 */
	public record Species(String texture, Tint tint, float height, float vary, float sway) {
	}

	private static Species plant(String texture, Tint tint, float height, float vary, float sway) {
		return new Species(texture, tint, height, vary, sway);
	}

	public static final int GRASS = 0;
	public static final int FERN = 1;
	public static final int DANDELION = 2;
	public static final int POPPY = 3;
	public static final int AZURE_BLUET = 4;
	public static final int OXEYE_DAISY = 5;
	public static final int CORNFLOWER = 6;
	public static final int ALLIUM = 7;
	public static final int BLUE_ORCHID = 8;
	public static final int LILY_OF_THE_VALLEY = 9;
	public static final int DEAD_BUSH = 10;
	public static final int DRY_GRASS = 11;
	public static final int TALL_DRY_GRASS = 12;
	public static final int BUSH = 13;
	public static final int BROWN_MUSHROOM = 14;
	public static final int RED_MUSHROOM = 15;
	public static final int BERRY_BUSH = 16;
	public static final int RED_TULIP = 17;
	public static final int PINK_TULIP = 18;
	public static final int WHITE_TULIP = 19;
	public static final int ORANGE_TULIP = 20;

	/** Every plant, by its index (the constants above). */
	public static final Species[] SPECIES = {
			plant("block/short_grass", Tint.GRASS, 0.9f, 0.35f, 1.0f),
			plant("block/fern", Tint.GRASS, 0.95f, 0.25f, 0.8f),
			plant("block/dandelion", Tint.NONE, 0.9f, 0.15f, 0.5f),
			plant("block/poppy", Tint.NONE, 0.9f, 0.15f, 0.5f),
			plant("block/azure_bluet", Tint.NONE, 0.9f, 0.15f, 0.5f),
			plant("block/oxeye_daisy", Tint.NONE, 0.95f, 0.15f, 0.5f),
			plant("block/cornflower", Tint.NONE, 0.95f, 0.15f, 0.5f),
			plant("block/allium", Tint.NONE, 0.95f, 0.15f, 0.5f),
			plant("block/blue_orchid", Tint.NONE, 0.9f, 0.15f, 0.5f),
			plant("block/lily_of_the_valley", Tint.NONE, 0.9f, 0.15f, 0.5f),
			plant("block/dead_bush", Tint.NONE, 0.85f, 0.3f, 0.25f),
			plant("block/short_dry_grass", Tint.NONE, 0.9f, 0.3f, 0.9f),
			plant("block/tall_dry_grass", Tint.NONE, 1.0f, 0.2f, 0.9f),
			plant("block/bush", Tint.GRASS, 0.9f, 0.25f, 0.35f),
			plant("block/brown_mushroom", Tint.NONE, 0.8f, 0.3f, 0.0f),
			plant("block/red_mushroom", Tint.NONE, 0.8f, 0.3f, 0.0f),
			plant("block/sweet_berry_bush_stage0", Tint.NONE, 0.9f, 0.2f, 0.3f),
			plant("block/red_tulip", Tint.NONE, 0.9f, 0.15f, 0.5f),
			plant("block/pink_tulip", Tint.NONE, 0.9f, 0.15f, 0.5f),
			plant("block/white_tulip", Tint.NONE, 0.9f, 0.15f, 0.5f),
			plant("block/orange_tulip", Tint.NONE, 0.9f, 0.15f, 0.5f),
	};

	/** One plant of a cover's green, and its share ({@code (u8, f32)} in Rust). */
	public record Share(int species, float share) {
	}

	/**
	 * What grows on a kind of ground in a kind of place: how much of the open ground gets a plant (0 to 1, before the
	 * player's density setting), the plants of its green cover with their shares, and the flowers that come in
	 * patches: how often a patch of ground is a flower patch, and the flowers a patch may be of (one kind a patch).
	 */
	public record Cover(float density, Share[] green, float flowers, int[] patch) {
	}

	private static Share s(int species, float share) {
		return new Share(species, share);
	}

	private static Cover cover(float density, Share[] green, float flowers, int... patch) {
		return new Cover(density, green, flowers, patch);
	}

	private static Share[] green(Share... g) {
		return g;
	}

	private static final Cover BARE = new Cover(0.0f, new Share[0], 0.0f, new int[0]);

	/** The cover of {@code ground} in a {@code kind} of place; under a cave's roof only moss and grass keep theirs (lush caves). */
	public static Cover cover(Kind kind, Ground ground, boolean roofed) {
		if (roofed) {
			return switch (ground) {
				case MOSS -> cover(0.3f, green(s(GRASS, 1.0f), s(FERN, 0.3f)), 0.0f);
				case GRASS -> cover(0.15f, green(s(GRASS, 1.0f)), 0.0f);
				default -> BARE;
			};
		}
		switch (kind) {
			case NETHER, END, DEEP_DARK, DRIP_CAVE, CRYSTAL, COPPER, ICE_CAVE, CAVE_RIVER, DRY_CAVE, OCEAN -> {
				return BARE;
			}
			default -> {
			}
		}
		switch (ground) {
			case SNOW, STONE, GRAVEL:
				return BARE;
			case MOSS:
				return cover(0.3f, green(s(GRASS, 1.0f), s(FERN, 0.4f)), 0.0f);
			case MYCELIUM:
				return cover(0.05f, green(s(BROWN_MUSHROOM, 1.0f), s(RED_MUSHROOM, 0.6f)), 0.0f);
			case SAND, RED_SAND:
				if (kind == Kind.DESERT && ground == Ground.SAND) {
					return cover(0.035f, green(s(DRY_GRASS, 1.0f), s(TALL_DRY_GRASS, 0.35f), s(DEAD_BUSH, 0.25f)), 0.0f);
				}
				if (kind == Kind.BADLANDS) {
					return cover(0.045f, green(s(DRY_GRASS, 1.0f), s(DEAD_BUSH, 0.5f), s(TALL_DRY_GRASS, 0.3f)), 0.0f);
				}
				// dune grass above the tide line
				if (kind == Kind.BEACH && ground == Ground.SAND) {
					return cover(0.03f, green(s(DRY_GRASS, 1.0f)), 0.0f);
				}
				return BARE;
			case MUD:
				if (kind == Kind.SWAMP) {
					return cover(0.06f, green(s(GRASS, 1.0f), s(BROWN_MUSHROOM, 0.2f)), 0.0f);
				}
				return BARE;
			case PODZOL:
				return cover(0.14f, green(s(FERN, 1.0f), s(BROWN_MUSHROOM, 0.12f), s(RED_MUSHROOM, 0.05f), s(BERRY_BUSH, 0.08f)), 0.0f);
			case DIRT:
				if (kind == Kind.SAVANNA || kind == Kind.BADLANDS || kind == Kind.DESERT) {
					return cover(0.05f, green(s(DRY_GRASS, 1.0f)), 0.0f);
				}
				return cover(0.03f, green(s(GRASS, 1.0f)), 0.0f);
			case GRASS:
				break;
		}
		return switch (kind) {
			case PLAINS -> cover(0.3f, green(s(GRASS, 1.0f)), 0.1f, DANDELION, POPPY, AZURE_BLUET, OXEYE_DAISY, CORNFLOWER);
			case MEADOW -> cover(0.4f, green(s(GRASS, 1.0f)), 0.3f, DANDELION, POPPY, AZURE_BLUET, OXEYE_DAISY, CORNFLOWER, ALLIUM);
			case CHERRY -> cover(0.3f, green(s(GRASS, 1.0f)), 0.15f, PINK_TULIP, WHITE_TULIP, AZURE_BLUET);
			case FOREST -> cover(0.24f, green(s(GRASS, 1.0f), s(FERN, 0.2f), s(BUSH, 0.12f)), 0.1f,
					DANDELION, POPPY, LILY_OF_THE_VALLEY, RED_TULIP, ORANGE_TULIP, ALLIUM);
			case BIRCH -> cover(0.26f, green(s(GRASS, 1.0f), s(BUSH, 0.1f)), 0.12f, LILY_OF_THE_VALLEY, DANDELION, OXEYE_DAISY, WHITE_TULIP);
			case DARK_FOREST -> cover(0.16f, green(s(GRASS, 1.0f), s(FERN, 0.4f), s(BROWN_MUSHROOM, 0.12f), s(RED_MUSHROOM, 0.08f)), 0.0f);
			case PALE_GARDEN -> cover(0.1f, green(s(GRASS, 1.0f)), 0.0f);
			case TAIGA -> cover(0.24f, green(s(FERN, 1.0f), s(GRASS, 0.6f), s(BERRY_BUSH, 0.06f)), 0.02f, DANDELION, POPPY);
			case JUNGLE -> cover(0.4f, green(s(GRASS, 1.0f), s(FERN, 0.9f), s(BUSH, 0.25f)), 0.03f, BLUE_ORCHID, ALLIUM);
			case SWAMP -> cover(0.26f, green(s(GRASS, 1.0f), s(FERN, 0.25f), s(BROWN_MUSHROOM, 0.05f)), 0.08f, BLUE_ORCHID);
			case SAVANNA -> cover(0.32f, green(s(GRASS, 1.0f), s(DRY_GRASS, 0.5f), s(TALL_DRY_GRASS, 0.15f)), 0.0f);
			case PEAKS -> cover(0.12f, green(s(GRASS, 1.0f)), 0.03f, AZURE_BLUET);
			case SNOWY -> cover(0.05f, green(s(GRASS, 1.0f)), 0.0f);
			case BEACH, RIVER -> cover(0.22f, green(s(GRASS, 1.0f)), 0.04f, DANDELION);
			case MUSHROOM, BADLANDS, DESERT, LUSH_CAVE, DEEP_LUSH, MUSHROOM_CAVE -> cover(0.2f, green(s(GRASS, 1.0f)), 0.0f);
			// (the bare kinds returned above)
			case NETHER, END, DEEP_DARK, DRIP_CAVE, CRYSTAL, COPPER, ICE_CAVE, CAVE_RIVER, DRY_CAVE, OCEAN -> BARE;
		};
	}
}
