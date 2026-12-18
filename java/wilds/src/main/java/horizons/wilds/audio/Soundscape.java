package horizons.wilds.audio;

import horizons.wilds.env.Env;
import horizons.wilds.env.Habitat.Kind;
import horizons.wilds.env.Rivers;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Consumer;

/**
 * From the place to its sound: the {@link Env} read as the synth's {@link Synth.Scene}. A port of soundscape.rs.
 *
 * <p>Nothing here touches the game.
 */
public final class Soundscape {
	private Soundscape() {
	}

	/**
	 * The soundscape's gain at the player's setting of 100%: the old scale's 20% is this one's 50% (players found the
	 * old default of 70% far too loud, and 20% right).
	 */
	public static final float SOUND_SCALE = 0.4f;
	/** The setting's default (lib.rs {@code Settings}): 50%, the old 20%. */
	public static final float DEFAULT_SOUND = 0.5f;

	/**
	 * The scene of {@code env} at loudness {@code volume} (0 to 1; on Java the game's own Master and Ambient are the
	 * engine's, so not in it), the listener turned {@code yaw} degrees (the game's: 0 faces south, 90 west).
	 */
	public static Synth.Scene scene(Env env, float volume, float yaw) {
		float y = (float) Math.toRadians(yaw);
		// facing south (+z) the right hand is west (-x)
		float[] right = {(float) -Math.cos(y), (float) -Math.sin(y)};
		float bigWater = switch (env.habitat.kind) {
			case BEACH, OCEAN -> 1.0f;
			case RIVER, SWAMP -> 0.5f;
			default -> 0.3f;
		};
		float still = env.water * env.water * (1.0f - env.flowing);
		// (a river wider than a brook near: the block scan's brook and the shore's lapping give way to its own beds)
		float narrow = 1.0f - Math.clamp(env.wide, 0.0f, 1.0f);
		// (the sea in a storm: how stormy, by Big Skies' storm or the game's thunder without it, times how near the open
		// sea is: Ranges' map, the nearer the more, else a beach or the sea itself, the more with water heard about; a
		// lake or a river never. The soundscape hears little of the game's water itself, as it did before the waves:
		// kelp and seagrass, so a beach is by its biome)
		float coast = switch (env.habitat.kind) {
			case BEACH, OCEAN -> 0.7f + 0.3f * env.water;
			default -> 0.0f;
		};
		float mapped = env.sea * env.sea;
		float stormSurf = Math.clamp(Math.max(env.storm, env.thunder), 0.0f, 1.0f) * Math.max(mapped, coast);
		float stormPan = mapped >= coast ? pan(env.seaWay, right) : pan(env.waterDir, right);
		float waterPan = env.farFalls > env.falls ? pan(env.fallsDir, right) : env.waterDir[0] * right[0] + env.waterDir[1] * right[1];
		// (the land's top's own, faded out under it: its wind, its weather, its creatures, and the water Ranges' map says
		// is about, which is the land's top's (its rivers, the sea, its springs). Deep in a cave none of it; by a
		// skylight or a cave's mouth, some. The water the blocks show round the player is heard wherever it is)
		float surface = surface(env.under);
		Synth.Scene s = new Synth.Scene();
		s.master = volume;
		s.wind = env.windSpeed * surface;
		s.gust = env.gust;
		s.leaves = Math.max(env.trees, env.canopy) * surface;
		s.howl = Math.max(env.altitude, 0.8f * env.exposure) * (1.0f - 0.7f * env.trees) * surface;
		s.enclosed = env.enclosed;
		s.roomSize = env.roomSize;
		s.roomOpen = env.roomOpen;
		s.roomHard = env.roomHard;
		s.underwater = env.submerged ? 1.0f : 0.0f;
		s.brook = Math.min(env.water * env.flowing * 1.4f, 1.0f) * narrow;
		// (the falls the blocks show, or the map's out of sight: the louder, so never both; from where the fall heard
		// most is, else where the water is)
		s.falls = Math.max(env.falls, env.farFalls * surface);
		s.fallsBig = env.fallsBig;
		s.fallsClose = env.fallsClose;
		s.fallsPan = env.fallsDir[0] == 0.0f && env.fallsDir[1] == 0.0f ? waterPan : pan(env.fallsDir, right);
		s.shore = still * bigWater * narrow;
		s.waterPan = waterPan;
		s.birds = env.birds() * surface;
		s.crickets = env.crickets() * surface;
		s.cicadas = env.cicadas() * surface;
		s.frogs = env.frogs() * surface;
		s.owls = env.owls() * surface;
		s.drips = env.drips();
		s.temp = env.habitat.temp;
		s.dawn = env.dawn;
		s.dusk = env.dusk;
		s.birdsong = switch (env.habitat.kind) {
			case JUNGLE -> Synth.Birdsong.JUNGLE;
			case TAIGA, SNOWY, PEAKS -> Synth.Birdsong.NORTHERN;
			case BEACH, OCEAN -> Synth.Birdsong.COAST;
			case DESERT, BADLANDS -> Synth.Birdsong.DESERT;
			case SAVANNA -> Synth.Birdsong.SAVANNA;
			case PLAINS, MEADOW -> Synth.Birdsong.OPEN;
			default -> Synth.Birdsong.WOODLAND;
		};
		s.cave = switch (env.habitat.kind) {
			case DRIP_CAVE -> Synth.Cave.DRIP;
			case LUSH_CAVE, DEEP_LUSH -> Synth.Cave.LUSH;
			case DEEP_DARK -> Synth.Cave.DARK;
			case CRYSTAL -> Synth.Cave.CRYSTAL;
			case MUSHROOM_CAVE -> Synth.Cave.MUSHROOM;
			case COPPER -> Synth.Cave.COPPER;
			case ICE_CAVE -> Synth.Cave.ICE;
			case CAVE_RIVER -> Synth.Cave.RIVER;
			case DRY_CAVE -> Synth.Cave.DRY;
			default -> Synth.Cave.PLAIN;
		};
		s.babble = env.babble * surface;
		s.babblePan = pan(env.babbleDir, right);
		s.babbleFar = env.babbleFar;
		s.rush = env.rush * surface;
		s.rushPan = pan(env.rushDir, right);
		s.rushFar = env.rushFar;
		s.river = env.river * surface;
		s.riverPan = pan(env.riverDir, right);
		s.riverFar = env.riverFar;
		s.streamSlow = env.streamSlow;
		// (a river under the rock: its rush, Synth.waterBeds)
		s.caveWater = env.running * Math.clamp(env.under, 0.0f, 1.0f);
		s.surf = env.surf * surface;
		s.surfPan = pan(env.seaDir, right);
		s.stormSurf = stormSurf * surface;
		s.stormPan = stormPan;
		s.springs = env.springs * surface;
		s.springsPan = pan(env.springsDir, right);
		s.ventHiss = env.grateHiss;
		s.ventPan = pan(env.grateDir, right);
		s.ventBurst = env.ventBurst;
		s.slag = env.slag;
		s.slagPan = pan(env.slagDir, right);
		s.geyser = env.geyser * surface;
		s.geyserPan = pan(env.geyserDir, right);
		// (a glacier's ice, out in the open; an ice cavern's, all round)
		s.creak = Math.max(env.ice * (1.0f - env.enclosed) * surface, env.habitat.kind == Kind.ICE_CAVE ? 0.6f * env.enclosed : 0.0f);
		// (rain, not snow: a drop on the canopy over you, or on the bare rock round about)
		s.patterLeaves = env.rain * Math.max(env.canopy, 0.6f * env.trees) * (1.0f - env.snow) * surface;
		s.patterRock = env.rain * (1.0f - env.trees) * (1.0f - env.canopy) * (0.4f + 0.6f * Math.max(env.exposure, env.altitude))
				* (1.0f - env.snow) * surface;
		// (snow on the wind: a hiss and a roar, the harder the more it blows; none of it heard in a cave)
		s.blizzard = env.snow * (0.3f + 0.7f * Math.min(env.windSpeed, 1.0f)) * (1.0f - env.enclosed) * surface;
		s.flight = env.flight;
		s.aloft = env.aloft;
		s.airspeed = env.airspeed;
		s.right = right;
		return s;
	}

	/**
	 * How much of the land's top (its wind, its creatures, its weather) is heard {@code under} the land
	 * ({@code Env.under}): all of it under the sky, a third by a skylight (0.4), a fifth half under, none from 0.7 in. A
	 * cave beside a pit or under a skylight sees some of the sky but is a cave all the same, so the fade starts at once
	 * rather than straight down.
	 */
	public static float surface(float under) {
		return 1.0f - Env.smoothstep(0.0f, 0.7f, under);
	}

	/** Where a sound from {@code dir} (x, z) is for a listener whose right-hand side is {@code right}: -1 left .. 1 right. */
	static float pan(float[] dir, float[] right) {
		return Math.clamp(dir[0] * right[0] + dir[1] * right[1], -1.0f, 1.0f);
	}

	/** A place to listen to without the game: its name, its biome, the hour in ticks, and what else is so there. */
	public record Preview(String name, String biome, long hour, Consumer<Env> tune) {
	}

	private static Preview place(String name, String biome, long hour, Consumer<Env> tune) {
		return new Preview(name, biome, hour, tune);
	}

	public static List<Preview> previews() {
		List<Preview> p = new ArrayList<>();
		p.add(place("forest-dawn", "minecraft:forest", 23_400, e -> {
			e.trees = 0.9f;
			e.canopy = 0.7f;
			e.windSpeed = 0.25f;
		}));
		p.add(place("plains-night", "minecraft:plains", 18_000, e -> e.windSpeed = 0.2f));
		p.add(place("swamp-night", "minecraft:swamp", 16_000, e -> {
			e.water = 0.8f;
			e.trees = 0.4f;
			e.windSpeed = 0.1f;
		}));
		p.add(place("brook", "minecraft:river", 6000, e -> {
			e.water = 0.9f;
			e.flowing = 0.9f;
			e.waterDir = new float[]{1.0f, 0.0f};
			e.windSpeed = 0.15f;
		}));
		p.add(place("shore", "minecraft:beach", 8000, e -> {
			e.water = 1.0f;
			e.waterDir = new float[]{0.0f, 1.0f};
			e.windSpeed = 0.45f;
		}));
		p.add(place("storm-beach", "minecraft:beach", 8000, e -> {
			e.water = 1.0f;
			e.waterDir = new float[]{0.0f, 1.0f};
			e.rain = 1.0f;
			e.thunder = 0.9f;
			e.wetness = 1.0f;
			e.windSpeed = 0.9f;
			e.gust = 0.7f;
		}));
		p.add(place("cave", "minecraft:dripstone_caves", 6000, e -> e.enclosed = 1.0f));
		p.add(place("summit", "minecraft:jagged_peaks", 9000, e -> {
			e.altitude = 1.0f;
			e.windSpeed = 0.85f;
		}));
		p.add(place("jungle-day", "minecraft:jungle", 5000, e -> {
			e.trees = 1.0f;
			e.canopy = 0.9f;
			e.windSpeed = 0.2f;
		}));
		p.add(place("savanna-noon", "minecraft:savanna", 6000, e -> e.windSpeed = 0.3f));
		p.add(place("savanna-dusk", "minecraft:savanna", 12_400, e -> e.windSpeed = 0.25f));
		p.add(place("savanna-night", "minecraft:savanna", 17_000, e -> e.windSpeed = 0.2f));
		p.add(place("desert-noon", "minecraft:desert", 6000, e -> e.windSpeed = 0.35f));
		p.add(place("desert-night", "minecraft:desert", 17_000, e -> e.windSpeed = 0.2f));
		p.add(place("taiga-night", "minecraft:taiga", 17_000, e -> {
			e.trees = 0.9f;
			e.windSpeed = 0.4f;
		}));
		p.add(place("storm-woods", "minecraft:forest", 7000, e -> {
			e.trees = 1.0f;
			e.rain = 1.0f;
			e.thunder = 0.7f;
			e.wetness = 1.0f;
			e.windSpeed = 0.9f;
		}));
		// (the pack's places: Ranges' land and Big Skies' weather read into the env)
		p.add(place("geyser-basin", "minecraft:plains", 7000, e -> {
			e.springs = 0.8f;
			e.springsDir = new float[]{1.0f, 0.0f};
			e.geyser = 0.7f;
			e.geyserDir = new float[]{0.0f, 1.0f};
			e.windSpeed = 0.25f;
		}));
		p.add(place("big-river", "minecraft:forest", 9000, e -> {
			e.trees = 0.6f;
			e.river = 0.8f;
			e.riverDir = new float[]{-1.0f, 0.0f};
			e.windSpeed = 0.2f;
		}));
		p.add(place("cliff-coast", "minecraft:stony_shore", 8000, e -> {
			e.surf = 0.9f;
			e.seaDir = new float[]{0.0f, 1.0f};
			e.exposure = 0.7f;
			e.windSpeed = 0.55f;
		}));
		p.add(place("glacier", "minecraft:snowy_slopes", 9000, e -> {
			e.ice = 1.0f;
			e.exposure = 0.8f;
			e.altitude = 0.8f;
			e.windSpeed = 0.7f;
		}));
		p.add(place("rain-canopy", "minecraft:forest", 7000, e -> {
			e.trees = 1.0f;
			e.canopy = 0.9f;
			e.rain = 0.8f;
			e.wetness = 1.0f;
			e.windSpeed = 0.4f;
		}));
		// the rivers by their size (James's feedback 36), each heard from its bank to the east (rivers.rs): a stream 2
		// blocks of water wide, a river 6 wide, one 20 wide (heard as the blocks show them, vanillaHeard), a still pond
		// (no stream: the blocks show none, and its lapping is the shore's), and a big waterfall 30 blocks high and 8
		// wide, 20 blocks off; and two as Ranges' map gives them on James's seed (20261112): the widest stream round the
		// mouth at 268 326, 13 blocks of water that the map calls 5.9 wide, running 0.6 a second, and the fastest of its
		// 6 to 8.5 wide, 7.9 at 2.23 a second (steep: a gorge)
		p.add(place("river-stream-2", "minecraft:river", 6000, e -> stream(e, Rivers.vanillaHeard(2.0f), 0.9f, 5.0f)));
		p.add(place("river-6", "minecraft:river", 6000, e -> stream(e, Rivers.vanillaHeard(6.0f), 0.9f, 6.0f)));
		p.add(place("river-20", "minecraft:river", 6000, e -> stream(e, Rivers.vanillaHeard(20.0f), 1.0f, 8.0f)));
		p.add(place("river-mouth-13", "minecraft:river", 6000, e -> stream(e, 5.9f, 0.6f, 6.0f)));
		p.add(place("river-fast-gorge", "minecraft:river", 6000, e -> stream(e, 7.9f, 2.23f, 6.0f)));
		p.add(place("river-pond", "minecraft:plains", 6000, e -> {
			e.windSpeed = 0.12f;
			Rivers.Columns pond = Rivers.Columns.painted(40, (x, z) -> (x - 5) * (x - 5) + z * z <= 12 ? Rivers.STILL : Rivers.DRY);
			e.hearStreams(Rivers.streamVoices(Rivers.blockStreams(pond, new float[]{0.5f, 65.6f, 0.5f})), 1.0f);
			// (still water lapping, as the block scan hears it)
			e.water = 0.7f;
			e.waterDir = new float[]{1.0f, 0.0f};
		}));
		p.add(place("river-falls-big", "minecraft:river", 6000, e -> fall(e, Rivers.fallHeard(30.0f, 8.0f, 20.0f, new float[]{1.0f, 0.0f}))));
		// the seed's tallest fall as James stood by it (go.cmd rs-bigfall: 15 blocks from its foot, 16 high and 3.1
		// wide, as the map tells it, with the stream at its foot 9 blocks off, 3.1 wide and fast); and a step of a
		// cascade 5 blocks high and 2 wide, 3 blocks off, as the game's own falling water shows it
		p.add(place("river-bigfall-spot", "minecraft:river", 6000, e -> {
			stream(e, 3.1f, 2.87f, 9.0f);
			fall(e, Rivers.fallHeard(16.0f, 3.1f, 15.0f, new float[]{0.6f, -0.8f}));
		}));
		p.add(place("river-cascade-small", "minecraft:river", 6000, e -> {
			e.windSpeed = 0.12f;
			Rivers.Fall at = Rivers.fallHeard(5.0f, 2.0f, 3.0f, new float[]{1.0f, 0.0f});
			e.falls = at.level();
			e.fallsDir = at.dir().clone();
			e.fallsBig = at.size();
			e.fallsClose = at.close();
		}));
		return p;
	}

	/** A fall of the map heard into {@code e} at once (as the pack's {@code read_land} and {@code hear_water} do); a light wind. */
	static void fall(Env e, Rivers.Fall at) {
		e.windSpeed = 0.12f;
		e.farFalls = at.level();
		e.fallsDir = at.dir().clone();
		e.fallsBig = at.size();
		e.fallsClose = at.close();
	}

	/**
	 * A stream heard {@code width} blocks wide (Ranges' scale, rivers.rs {@code tiers}) running at {@code speed} (blocks
	 * a second), its water {@code distance} blocks to the east, heard into {@code e} at once; a light wind.
	 */
	static void stream(Env e, float width, float speed, float distance) {
		e.windSpeed = 0.12f;
		Rivers.Water water = new Rivers.Water(width, speed, new float[]{1.0f, 0.0f}, distance, 1.0f);
		e.hearStreams(Rivers.streamVoices(List.of(water)), 1.0f);
	}
}
