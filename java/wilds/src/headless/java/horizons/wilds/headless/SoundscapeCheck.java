package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;

import horizons.wilds.audio.Soundscape;
import horizons.wilds.audio.Synth;
import horizons.wilds.env.Cave;
import horizons.wilds.env.Env;
import horizons.wilds.env.Habitat;
import java.util.Locale;
import java.util.function.Consumer;

/** soundscape.rs's tests (Soundscape): from the place to its scene. */
final class SoundscapeCheck {
	private SoundscapeCheck() {
	}

	static void run() {
		waterToTheWestIsOnTheLeftWhenFacingNorth();
		theSeaStormsOnlyInAStormByTheSea();
		underTheLandTheLandIsNotHeard();
		byAPitOrASkylightACaveIsACave();
		aPlaceGetsItsOwnBirds();
	}

	static Env env(Consumer<Env> f) {
		Env e = new Env();
		f.accept(e);
		return e;
	}

	static Env with(Env base, Consumer<Env> f) {
		Env e = base.copy();
		f.accept(e);
		return e;
	}

	private static Synth.Scene at(Env e) {
		return Soundscape.scene(e, 1.0f, 0.0f);
	}

	private static void waterToTheWestIsOnTheLeftWhenFacingNorth() {
		// (yaw 180 faces north; west is -x)
		Env e = env(x -> {
			x.water = 1.0f;
			x.waterDir = new float[]{-1.0f, 0.0f};
		});
		check(Soundscape.scene(e, 1.0f, 180.0f).waterPan < -0.99f && Soundscape.scene(e, 1.0f, 0.0f).waterPan > 0.99f,
				"water to the west is on the left facing north, on the right facing south");
	}

	/**
	 * The sea in a storm is heard only in a storm and only by the open sea: on a beach or by Ranges' sea, by how stormy
	 * (Big Skies' storm or the game's thunder) and how near; never on a lake, a river or inland, and never in fair
	 * weather. The shore's own bed is the same with it or without.
	 */
	private static void theSeaStormsOnlyInAStormByTheSea() {
		Env beach = env(x -> {
			x.habitat = Habitat.habitat("minecraft:beach");
			x.water = 1.0f;
			x.waterDir = new float[]{0.0f, 1.0f};
		});
		check(at(beach).stormSurf == 0.0f, "fair weather: no storm's sea");
		Synth.Scene thunder = at(with(beach, x -> x.thunder = 0.8f));
		check(Math.abs(thunder.stormSurf - 0.8f) < 1e-6f, "the game's thunder: " + thunder.stormSurf);
		check(thunder.shore == at(beach).shore, "the shore's own bed unchanged by the storm");
		check(Math.abs(at(with(beach, x -> x.storm = 0.6f)).stormSurf - 0.6f) < 1e-6f, "Big Skies' storm");
		// (a beach with none of the game's water heard: still the sea's, a little less)
		float dry = at(with(beach, x -> {
			x.thunder = 0.8f;
			x.water = 0.0f;
		})).stormSurf;
		check(dry > 0.5f && dry < thunder.stormSurf, "a beach by its biome: " + dry);
		// a lake, a river, the woods: none
		boolean none = true;
		for (String biome : new String[]{"minecraft:river", "minecraft:swamp", "minecraft:forest"}) {
			none &= at(with(beach, x -> {
				x.habitat = Habitat.habitat(biome);
				x.thunder = 1.0f;
				x.storm = 1.0f;
			})).stormSurf == 0.0f;
		}
		check(none, "no storm's sea on a river, a swamp or in the woods");
		// Ranges' sea: heard from inland by how near, from its way (to the south, facing south: ahead)
		java.util.function.Function<Float, Float> near = sea -> at(env(x -> {
			x.habitat = Habitat.habitat("minecraft:plains");
			x.thunder = 1.0f;
			x.sea = sea;
			x.seaWay = new float[]{0.0f, 1.0f};
		})).stormSurf;
		check(near.apply(1.0f) > 0.99f && near.apply(0.5f) < 0.3f && near.apply(0.0f) == 0.0f, "Ranges' sea by how near");
		Synth.Scene west = at(env(x -> {
			x.habitat = Habitat.habitat("minecraft:plains");
			x.thunder = 1.0f;
			x.sea = 1.0f;
			x.seaWay = new float[]{-1.0f, 0.0f};
		}));
		check(west.stormPan > 0.99f, "facing south, the west is on the right: " + west.stormPan);
	}

	/**
	 * James (the caves' playtest): birds chirping in a cave, the land's top's sounds carried on under it. Deep in a cave
	 * ({@code Env.under} 1) none of the land's top is heard: its wind, birds and insects, its rivers and sea, its rain;
	 * the water the blocks show round the player still is. By a skylight, some of it. Each cave its own sound, by its
	 * biome; birds under the land only in the deep lush cave, by its skylights.
	 */
	private static void underTheLandTheLandIsNotHeard() {
		Env day = env(x -> {
			x.habitat = Habitat.habitat("minecraft:forest");
			x.sun = 1.0f;
			x.windSpeed = 0.7f;
			x.trees = 0.9f;
			x.rain = 0.5f;
			x.babble = 0.8f;
			x.river = 0.6f;
			x.surf = 0.5f;
			x.water = 0.7f;
			x.flowing = 1.0f;
		});
		Synth.Scene open = at(day);
		check(open.birds > 0.1f && open.wind > 0.5f && open.river > 0.5f && open.patterLeaves > 0.1f, "the land's top heard under the sky");
		Synth.Scene deep = at(with(day, x -> {
			x.under = 1.0f;
			x.enclosed = 1.0f;
		}));
		check(deep.birds == 0.0f && deep.crickets == 0.0f && deep.wind == 0.0f && deep.leaves == 0.0f && deep.babble == 0.0f
				&& deep.river == 0.0f && deep.surf == 0.0f && Math.max(deep.patterLeaves, deep.patterRock) == 0.0f,
				"deep in a cave: no birds, crickets, wind, leaves, streams, surf or rain");
		check(deep.brook > 0.5f, "a cave's own stream, the blocks': " + deep.brook);
		Synth.Scene skylight = at(with(day, x -> x.under = 0.4f));
		check(skylight.wind > 0.3f * open.wind && skylight.wind < open.wind, "by a skylight, some of the wind");
		// each cave its own
		String[][] kinds = {
				{"minecraft:dripstone_caves", "DRIP"}, {"minecraft:lush_caves", "LUSH"}, {"minecraft:deep_dark", "DARK"},
				{"ranges:deep_lush_caves", "LUSH"}, {"ranges:crystal_caves", "CRYSTAL"}, {"ranges:mushroom_caves", "MUSHROOM"},
				{"ranges:copper_caves", "COPPER"}, {"ranges:ice_caves", "ICE"}, {"ranges:ice_caverns", "ICE"},
				{"ranges:cave_river", "RIVER"}, {"ranges:desert_caves", "DRY"}, {"ranges:oasis_caves", "DRY"}, {"minecraft:plains", "PLAIN"},
		};
		StringBuilder wrong = new StringBuilder();
		for (String[] k : kinds) {
			if (cave(k[0]).cave != Synth.Cave.valueOf(k[1])) {
				wrong.append(k[0]).append(' ');
			}
		}
		check(wrong.isEmpty(), "each cave biome its own cave's sound " + wrong);
		check(cave("ranges:ice_caverns").creak > 0.5f, "the ice cracking all round in an ice cavern");
		check(cave("minecraft:deep_dark").drips < cave("minecraft:dripstone_caves").drips, "the deep dark drips less than dripstone");
		check(cave("ranges:desert_caves").drips == 0.0f && cave("ranges:oasis_caves").drips == 0.0f,
				"no drips in the desert's caves or its oases (James, RC3)");
		// birds under the land: only the deep lush cave's, only by its skylights, and never in a vanilla cave
		java.util.function.Function<Float, Float> lush = under -> at(env(x -> {
			x.habitat = Habitat.habitat("ranges:deep_lush_caves");
			x.sun = 1.0f;
			x.under = under;
			x.enclosed = 0.5f;
		})).birds;
		check(lush.apply(0.3f) > 0.0f && lush.apply(1.0f) == 0.0f, "birds under the deep lush cave's skylight, none deep in");
		float vanilla = at(env(x -> {
			x.habitat = Habitat.habitat("minecraft:lush_caves");
			x.sun = 1.0f;
			x.under = 0.3f;
			x.enclosed = 0.5f;
		})).birds;
		check(vanilla == 0.0f, "no birds in a vanilla lush cave");
	}

	private static Synth.Scene cave(String biome) {
		return at(env(x -> {
			x.habitat = Habitat.habitat(biome);
			x.under = 1.0f;
			x.enclosed = 1.0f;
		}));
	}

	private static float[] underground(Cave.Top land, double[] p, float roof) {
		return Cave.underground(Cave.cave(land, p), roof, 0.0f);
	}

	private static void byAPitOrASkylightACaveIsACave() {
		// the land's top at 90; a pit thirty wide and thirty deep (its floor at 60) and a tunnel off its foot going east
		// under the land; the head as Cave.cave sees it (enclosed: a roof over the head in the tunnel)
		Cave.Top pit = (x, z) -> x >= -15 && x < 15 && z >= -15 && z < 15 ? 60.0f : 90.0f;
		Env day = env(x -> {
			x.habitat = Habitat.habitat("minecraft:forest");
			x.sun = 1.0f;
			x.windSpeed = 0.7f;
			x.trees = 0.9f;
			x.rain = 0.3f;
		});
		float[] u = underground(pit, new double[]{0.5, 61.6, 0.5}, 0.0f);
		Synth.Scene floor = at(with(day, x -> {
			x.under = u[0];
			x.enclosed = u[1];
		}));
		check(floor.birds > 0.1f && floor.wind > 0.3f, "the pit's floor is under the sky");
		boolean quiet = true;
		StringBuilder at = new StringBuilder();
		for (double px : new double[]{17.5, 19.5, 23.5}) {
			float[] v = underground(pit, new double[]{px, 61.6, 0.5}, 1.0f);
			Synth.Scene s = at(with(day, x -> {
				x.under = v[0];
				x.enclosed = v[1];
			}));
			float rain = Math.max(s.patterLeaves, s.patterRock);
			boolean ok = s.birds < 0.02f && s.wind < 0.05f && s.leaves < 0.05f && rain < 0.02f;
			quiet &= ok;
			at.append(String.format(Locale.ROOT, " %.1f: under %.2f", px, v[0]));
		}
		check(quiet, "in the tunnel off the pit's foot, the land's top is not heard:" + at);
		// half under the land (a cave's mouth on the pit, a skylight's edge): mostly quiet already
		check(Soundscape.surface(0.5f) < 0.25f && Soundscape.surface(0.7f) == 0.0f && Soundscape.surface(0.0f) == 1.0f, "the land's top fades with how far under");
		Synth.Scene half = at(with(day, x -> {
			x.under = 0.5f;
			x.enclosed = 0.5f;
		}));
		check(half.wind < 0.25f * floor.wind && half.birds < 0.1f, "half under the land, mostly quiet");
		// a deep lush cave's chamber, its roof at 80 over a floor at 60, with a skylight twelve wide: under it some
		// birds and some wind (it is the cave's own skylit garden), five blocks in under the roof none
		Cave.Top skylit = (x, z) -> x >= -6 && x < 6 && z >= -6 && z < 6 ? 60.0f : 80.0f;
		Env lush = with(day, x -> x.habitat = Habitat.habitat("ranges:deep_lush_caves"));
		float[] b = underground(skylit, new double[]{0.5, 61.6, 0.5}, 0.0f);
		Synth.Scene below = at(with(lush, x -> {
			x.under = b[0];
			x.enclosed = Math.max(b[1], 0.5f);
		}));
		check(below.birds > 0.0f && below.wind > 0.05f, "under the skylight some birds and wind (under " + b[0] + ")");
		float[] in = underground(skylit, new double[]{10.5, 61.6, 0.5}, 1.0f);
		Synth.Scene inside = at(with(lush, x -> {
			x.under = in[0];
			x.enclosed = Math.max(in[1], 0.5f);
		}));
		check(inside.birds == 0.0f && inside.wind < 0.02f, "five in under the roof none (under " + in[0] + ")");
	}

	private static void aPlaceGetsItsOwnBirds() {
		String[][] places = {
				{"minecraft:jungle", "JUNGLE"}, {"minecraft:taiga", "NORTHERN"}, {"minecraft:beach", "COAST"}, {"minecraft:plains", "OPEN"},
				{"minecraft:desert", "DESERT"}, {"minecraft:badlands", "DESERT"}, {"minecraft:savanna", "SAVANNA"}, {"minecraft:forest", "WOODLAND"},
		};
		StringBuilder wrong = new StringBuilder();
		for (String[] p : places) {
			if (at(env(x -> x.habitat = Habitat.habitat(p[0]))).birdsong != Synth.Birdsong.valueOf(p[1])) {
				wrong.append(p[0]).append(' ');
			}
		}
		check(wrong.isEmpty(), "a place gets its own birds " + wrong);
	}
}
