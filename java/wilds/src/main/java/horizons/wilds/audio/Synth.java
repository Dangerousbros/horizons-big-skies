package horizons.wilds.audio;

import horizons.wilds.env.Env;

/**
 * The soundscape, all of it recorded ({@link Bank}, {@link Sampler}; the files and their credits in
 * assets/wilds/sounds): looped beds that never repeat the same way (wind, leaves and gusts, a blizzard, a cave's air,
 * brooks and mountain streams, streams babbling, rivers rushing and roaring by their width, falls near, far and big, a
 * shore, surf on rock, hot springs and a geyser, glacier ice, rain on leaves and on rock, a temperate night's crickets,
 * frogs, a desert's still air and its sand on the wind, a savanna's grass in the wind, its day and its dusk, and each
 * place's birds) and one-shots placed round the listener (woodpeckers, crows, gulls, egrets, ducks, larks, owls, a
 * desert's hawk, a savanna's hornbills, guineafowl, spurfowl and weavers, cicadas in bursts, crickets and katydids at
 * night, drips in a cave, ice cracking and calving, a geyser's burst). No bed with voices in it is under 45 s, and
 * insects come in bursts with gaps: a short loop of them is heard at once, and grates. Every layer follows the
 * {@link Scene} the game gives it, so the sound moves with the player: under the trees, out on the ridge, into the
 * cave, without a seam. What's left here is the mix: the layers' levels, the echo of a cave, the muffle under water,
 * and the loudness of it all. A port of synth.rs.
 *
 * <p><b>Per block on Horizon, per tick on Java.</b> The Rust rendered its own stream, a block of 64 frames (1.3 ms) at a
 * time: the scene was followed, the layers' levels set, the calls drawn, then every sample mixed, echoed, muffled and
 * limited. Here the mix is decided once a client tick (20 a second, {@link Audio.Mix#play}) and handed to the engine's
 * voices ({@link Sampler}); the engine reads, resamples, pans, filters and echoes the samples. The scene is followed,
 * the casts and caves blended, the calls drawn and the geyser's onset watched exactly as the Rust did, with the tick's
 * {@code dt} in place of the block's (each follower is {@code 1 - exp(-dt / tau)}, which is the same curve at any
 * step). What changes:
 *
 * <ul>
 *   <li><b>Gains step 20 times a second</b> rather than every 64 frames (Sampler: the engine's mixer smooths each
 *   step), and a call fires on the tick it falls due, up to 50 ms later than the Rust's block. A one-shot's softened
 *   attack (a cave's 3 to 5 ms) is not applied ({@link Sampler.Fire}); the air's low-pass still dulls its click.</li>
 *   <li><b>The echo</b> ({@link Reverb}) is the engine's EFX reverb, not the Rust's combs: what it is sent is the
 *   Rust's send (the layers' own, plus the share of everything a cave adds), folded into each voice's send with the
 *   echo's wet level; the room ({@link Echoing}) glides as the Rust's did and is handed to the engine, its size only
 *   in steps of {@link #ROOM_STEP} (the Rust's fix for the "Shepard's tone": a delay that slides bends the pitch).
 *   The EFX mapping is in {@code horizons.wilds.client.audio.Echo#reverb}.</li>
 *   <li><b>The muffle under water</b> (the Rust's one-pole over the whole mix, 16 kHz in the air to 650 Hz under) is
 *   folded into each voice's air, which the engine's low-pass applies to its direct path and its echo alike.</li>
 *   <li><b>The loudness of it all:</b> the master (with the Rust's 1.6 and its 0.6 under water) scales every voice's
 *   gain. The game's Master and Ambient sliders are the engine's, as {@link Audio} says, so a scene's {@code master}
 *   on Java is the mod's own loudness only. The Rust's soft edge ({@code x / (1 + |x|)}), part of the mix as it was
 *   tuned by ear, took a little off a loud mix (about 0.7 dB at -26 dBFS, 2 dB at -16): the engine mixes linearly, so
 *   the mix estimates its own level each tick from the beds' gains (every bed is normalised to -24 dBFS RMS,
 *   tools/sounds.py) and the echo's, and turns everything down by what the soft edge would have taken from noise of
 *   that level ({@link #softened}). The one-shots are left out of the estimate (brief; their peaks were softened a
 *   little more in Rust than here). The Rust's limiter (only past 0.9 of full scale, which the tuned mix never
 *   reached) works on the voices' gains once a tick, on an estimate of the mix's peak ({@link Limiter}).</li>
 *   <li><b>The engine holds a voice's gain to 1</b> (Audio). At the settings' default nothing comes near it; at 100%
 *   the loudest beds at full (a shore at 1, a gale on a ridge) want up to 1.35 and are held there.</li>
 * </ul>
 *
 * <p>Nothing here touches the game: the voices are {@link Audio.Voices}, the engine's on the client and a stand-in in
 * the headless checks, which listen to it.
 */
public final class Synth implements Audio.Mix {

	/** What the listener stands in, each 0 to 1 unless said. */
	public static final class Scene implements Cloneable {
		/** The loudness of it all (the player's setting, a pause; the game's own volumes are the engine's): 0 is silence. */
		public float master;
		public float wind;
		/** The gust of the moment, from the same wind the plants bend to. */
		public float gust;
		/** Leaves to hiss in the wind. */
		public float leaves;
		/** High, open ground for the wind to moan over. */
		public float howl;
		/** A roof of rock: the open-air layers fall away, and what is left echoes. */
		public float enclosed;
		/**
		 * The space round the listener ({@link Room}), for the echo ({@link Echoing#of}): its size (the mean free path,
		 * blocks; 0 not known), how open to the sky (0 to 1), how hard its walls (1 rock and ice, 0 earth and leaves).
		 */
		public float roomSize;
		public float roomOpen;
		public float roomHard;
		/** The listener's head is under water. */
		public float underwater;
		/** Running water the block scan hears (a brook; a mountain stream on high open ground). */
		public float brook;
		public float falls;
		/**
		 * How big the fall is (0 a cascade, 1 a big one: the big waterfall's bed); how close (0 to 1: its splash heard,
		 * the near bed, however loud); and where (-1 hard left, 1 hard right).
		 */
		public float fallsBig;
		public float fallsClose;
		public float fallsPan;
		public float shore;
		/** Where the water is: -1 hard left, 1 hard right. */
		public float waterPan;
		public float birds;
		public float crickets;
		public float cicadas;
		public float frogs;
		public float owls;
		public float drips;
		/** 0 frozen, 0.5 temperate, 1 scorching: the crickets keep time by it. */
		public float temp;
		/** The hour of the dawn chorus (0 to 1). */
		public float dawn;
		/** The hour of dusk (0 to 1). */
		public float dusk;
		/** Which birds sing here. */
		public Birdsong birdsong = Birdsong.WOODLAND;
		/** What cave it is, for a cave's own sound (by the biome where the player is): heard as much as {@code enclosed}. */
		public Cave cave = Cave.PLAIN;
		/** The listener's right-hand side in the world (x, z), a unit vector: sounds keep their place as the head turns. */
		public float[] right = {0.0f, 0.0f};

		// ---- heard through the pack's other mods (docs/modpack-synergy.md): 0 without them ----
		/**
		 * The streams by their width (rivers.rs: Ranges' map, else what the blocks show): a small stream babbling, a mid
		 * river rushing, a big river's roar (the rush under it), each where it is (-1 left .. 1 right) and how far off (0
		 * at its bank, 1 far: the further the duller); and how slow the water heard most runs (0 fast, 1 still: the
		 * slower the duller).
		 */
		public float babble;
		public float babblePan;
		public float babbleFar;
		public float rush;
		public float rushPan;
		public float rushFar;
		public float river;
		public float riverPan;
		public float riverFar;
		public float streamSlow;
		/** Running water under the rock by how much and how near ({@code Env.running}, 0 out under the sky): its rush. */
		public float caveWater;
		/** Surf booming on a cliffed coast, and where. */
		public float surf;
		public float surfPan;
		/**
		 * The sea in a storm (Big Skies' storm, or the game's thunder), by how stormy and how near the open sea: under
		 * the shore's own bed, and where the sea is.
		 */
		public float stormSurf;
		public float stormPan;
		/** Hot springs and steam vents hissing and bubbling, and where. */
		public float springs;
		public float springsPan;
		/** A copper cave's steam vents hissing ({@code Env.grateHiss}), and where. */
		public float ventHiss;
		public float ventPan;
		/** The vents bursting ({@code Env.ventBurst}, 0 to 1): their hiss the louder and a little higher. */
		public float ventBurst;
		/** Slag (the copper caves' lava, slag.rs) heard, and where: a slow thick bubbling and a soft hiss. */
		public float slag;
		public float slagPan;
		/** A geyser's roar as it plays, and where. */
		public float geyser;
		public float geyserPan;
		/** Glacier ice creaking and cracking. */
		public float creak;
		/** Rain pattering on the leaves overhead, and ticking on bare rock and stone. */
		public float patterLeaves;
		public float patterRock;
		/** Snow driving on the wind (Big Skies' snow). */
		public float blizzard;
		/**
		 * Flying (0 on foot, 1 aloft), how high over the ground (0 near, 1 far above) and how fast through the air (0
		 * still, 1 at 40 blocks a second): the air rushing past by the speed, the place below faded by the height and
		 * dulled under it.
		 */
		public float flight;
		public float aloft;
		public float airspeed;

		/** A copy (the Rust struct is {@code Copy}). */
		public Scene copy() {
			try {
				Scene s = (Scene) super.clone();
				s.right = right.clone();
				return s;
			} catch (CloneNotSupportedException e) {
				throw new AssertionError(e);
			}
		}
	}

	/**
	 * What a cave sounds like: its air (the room tone, deeper the bigger and emptier), its drips (how high they ring,
	 * how often, how much they echo), and its own sounds besides (mud bubbling, the ice cracking, a groan in the rock).
	 */
	public enum Cave {
		/** A cave with no biome of its own. */
		PLAIN,
		/** Dripstone: drips everywhere. */
		DRIP,
		/** Lush caves, vanilla's and Ranges' deep lush lake: soft, quick drips on leaves, the air muffled. */
		LUSH,
		/** The deep dark: near silence, the air low and vast, a drip now and then echoing a long way. */
		DARK,
		/** Ranges' crystal halls: drips ringing high off the crystals, long echoes. */
		CRYSTAL,
		/** Ranges' giant mushrooms: low, soft drips, mud bubbling. */
		MUSHROOM,
		/** Ranges' copper round a trial chamber: the air a little lower, a groan in the rock now and then. */
		COPPER,
		/** Ranges' ice caverns: the ice creaking and cracking, high cold drips. */
		ICE,
		/** Ranges' cave rivers: the river's own water (the block scan's) over a quieter air. */
		RIVER,
		/**
		 * Ranges' desert caves and oases: no drips at all, and not the caves' room tone either (cave_air has drips of
		 * its own in it, some 20 a minute); the desert's still air instead, closed in and lower (DRY_AIR).
		 */
		DRY,
	}

	static final int CAVES = 10;

	/** A dry cave's room tone: the desert's still air (desert_still, no drips in it) as loud as 0.75 of a plain cave's air. */
	static final float DRY_AIR = 0.75f;

	/**
	 * A cave's sound ({@link Cave}): its air's loudness and pitch; its single drips' pitch, how much rarer (over 1) or
	 * more often (under 1), and their echo; its drip beds (a cave's drips all round, on leaves, soft); mud bubbling; a
	 * crystal ringing; metal groaning and dripping.
	 */
	record CaveMix(float air, float airPitch, float dripPitch, float dripEvery, float dripSend, float dripsBed, float lush,
			float soft, float mud, float crystal, float metal) {
	}

	private static CaveMix mix(float air, float airPitch, float dripPitch, float dripEvery, float dripSend, float[] beds, float mud,
			float crystal, float metal) {
		return new CaveMix(air, airPitch, dripPitch, dripEvery, dripSend, beds[0], beds[1], beds[2], mud, crystal, metal);
	}

	static final CaveMix[] CAVE_MIX = {
			//   air  pitch  drip  every  echo   beds: drips lush soft   mud  crystal metal
			mix(1.0f, 1.0f, 1.0f, 1.0f, 0.6f, new float[]{0.3f, 0.0f, 0.0f}, 0.0f, 0.0f, 0.0f), // Plain
			mix(1.0f, 1.0f, 1.0f, 0.75f, 0.6f, new float[]{0.85f, 0.0f, 0.0f}, 0.0f, 0.0f, 0.0f), // Drip
			mix(0.75f, 1.0f, 1.12f, 0.7f, 0.4f, new float[]{0.15f, 0.8f, 0.0f}, 0.0f, 0.0f, 0.0f), // Lush
			mix(0.55f, 0.72f, 0.85f, 2.5f, 0.9f, new float[]{0.08f, 0.0f, 0.0f}, 0.0f, 0.0f, 0.0f), // Dark
			mix(0.9f, 1.08f, 1.6f, 0.9f, 0.95f, new float[]{0.45f, 0.0f, 0.0f}, 0.0f, 1.0f, 0.0f), // Crystal
			mix(0.8f, 0.92f, 0.78f, 0.8f, 0.5f, new float[]{0.1f, 0.0f, 0.8f}, 0.35f, 0.0f, 0.0f), // Mushroom
			// (James, RC3: "a tad too loud": its room tone, drips bed and metal 0.6 of what they were, -4.4 dB)
			mix(0.6f, 0.85f, 0.95f, 1.3f, 0.6f, new float[]{0.18f, 0.0f, 0.0f}, 0.0f, 0.0f, 0.6f), // Copper
			mix(0.9f, 1.05f, 1.2f, 1.4f, 0.7f, new float[]{0.2f, 0.0f, 0.0f}, 0.0f, 0.0f, 0.0f), // Ice
			mix(0.6f, 1.0f, 1.0f, 1.6f, 0.6f, new float[]{0.2f, 0.0f, 0.0f}, 0.0f, 0.0f, 0.0f), // River
			// (no cave air and no drips: its room tone is the desert's still air, DRY_AIR)
			mix(0.0f, 1.0f, 1.0f, 1.0f, 0.6f, new float[]{0.0f, 0.0f, 0.0f}, 0.0f, 0.0f, 0.0f), // Dry
	};

	/** The cast of birds a place has. */
	public enum Birdsong {
		/** Tits, warblers, thrushes, a cuckoo now and then. */
		WOODLAND,
		/** Sparrows and larks. */
		OPEN,
		/** Crows, and little else. */
		NORTHERN,
		/** Whoops and long trills. */
		JUNGLE,
		/** Gulls. */
		COAST,
		/** Next to nothing: the still air, sand on the wind, a hawk or a crow far off now and then, a cricket at night. */
		DESERT,
		/**
		 * Grass in the wind, hornbills, guineafowl, spurfowl and weavers through the day, a chorus at dusk and dawn,
		 * cicadas in the heat in bursts, crickets and a katydid at night.
		 */
		SAVANNA,
	}

	/** The combs' lengths in a room of scale 1 (ms; Schroeder and Moorer's, as Freeverb has them): a small cave's. */
	public static final float[] COMBS_MS = {25.3f, 26.9f, 29.0f, 30.7f, 32.2f, 33.8f, 35.3f, 36.7f};
	/** The longest a room scales them (a great cavern's). */
	public static final float SCALE_MAX = 2.6f;
	/** The longest the first reflection waits (s). */
	public static final float PRE_MAX = 0.07f;

	/**
	 * The echo's room, as heard: how long its combs are (1 a small cave's, {@link #COMBS_MS}), how long its tail rings
	 * (s, to -60 dB), how much treble each pass soaks up, how long the first reflection waits (s).
	 */
	public record Echoing(float scale, float ring, float dark, float pre) {
		/**
		 * From the space round the listener ({@code Scene.room*}, {@link Room}): the bigger the longer its combs and the
		 * longer it rings (a tunnel about half a second, a hall a second and a half, a great cavern near four); rock and
		 * ice ringing on, earth, moss and snow soaking it up sooner and duller; the more open to the sky, the less of a
		 * room (out on the land, a third of a second). With no room known ({@code roomSize} 0), as the echo ever was: by
		 * {@code enclosed}.
		 */
		public static Echoing of(Scene now) {
			if (now.roomSize <= 0.0f) {
				return new Echoing(1.0f, lerp(0.5f, 1.5f, now.enclosed), 0.28f, 0.0f);
			}
			float size = Math.clamp(now.roomSize, 1.0f, 96.0f);
			float hard = Math.clamp(now.roomHard, 0.0f, 1.0f);
			float closed = Math.min(0.15f + 0.075f * size, 4.2f) * lerp(0.55f, 1.0f, hard);
			float ring = lerp(closed, 0.35f, smooth(0.0f, 0.4f, now.roomOpen));
			return new Echoing(
					Math.clamp(0.55f + size / 26.0f, 0.7f, SCALE_MAX),
					ring,
					lerp(0.55f, 0.2f, hard),
					Math.min(size / 343.0f * 0.5f, PRE_MAX) * (1.0f - smooth(0.0f, 0.4f, now.roomOpen)));
		}
	}

	/**
	 * How far the room may drift from the size the engine's reverb is at before it is set again ({@link Reverb#glide}).
	 */
	public static final float ROOM_STEP = 0.08f;
	/**
	 * How long the Rust's old combs and new crossed over when the size was set again (s). On Java the engine's reverb
	 * fades its own delay lines when they change; kept for the record.
	 */
	public static final float ROOM_FADE = 1.0f;

	/**
	 * The echo's room as heard, gliding (over two and a half seconds: from a tunnel into a great cavern, the tail opens
	 * out without a step), and handed to the engine's reverb ({@link Audio.Voices#room}).
	 *
	 * <p>The Rust's combs' lengths never moved while they rang: a delay that changes inside a loop bends the pitch of
	 * everything going round it a little more each time, so a river's rush in a cavern, the room measured afresh as the
	 * player walks, came out as tones forever sliding up or down (James at the deep cave river, RC2: "a weird whirring
	 * Shepard's tone"). So here, as there, the size handed on follows the room in sets: when the room has drifted
	 * {@link #ROOM_STEP} from the size the reverb is at, it is set to the new one (the Rust crossed a second set of
	 * combs over {@link #ROOM_FADE}; the engine fades its own lines). How long it rings, how dark and the first
	 * reflection's wait follow smoothly, as they bend nothing. The Rust's comb DSP itself is not ported: the headless
	 * checks have a model of it.
	 */
	public static final class Reverb {
		/** The room as heard now, gliding to the one given. */
		private Echoing now = new Echoing(1.0f, 0.5f, 0.28f, 0.0f);
		/** The size the reverb is at (the room's scale it was set at). */
		private float set = 1.0f;
		/** What the engine was last given (null: nothing yet). */
		private float[] given;

		public Echoing now() {
			return now;
		}

		/** The size the engine's reverb is at. */
		public float set() {
			return set;
		}

		/** Starts at {@code room} at once (the checks). */
		public void at(Echoing room) {
			now = room;
			set = room.scale();
		}

		/** Glide toward {@code to} over {@code dt} seconds (once a tick). */
		public void glide(Echoing to, float dt) {
			float k = 1.0f - (float) Math.exp(-dt / 2.5f);
			Echoing n = now;
			now = new Echoing(
					n.scale() + (to.scale() - n.scale()) * k,
					n.ring() + (to.ring() - n.ring()) * k,
					n.dark() + (to.dark() - n.dark()) * k,
					n.pre() + (to.pre() - n.pre()) * k);
			// (the room has drifted from the reverb's size: it is set at the new size)
			if (Math.abs(now.scale() / set - 1.0f) > ROOM_STEP) {
				set = now.scale();
			}
		}

		/** Hands the room to the engine when it has changed enough to hear (a size set, 2% of ring, a little dark or wait). */
		void hand(Audio.Voices out) {
			float[] g = given;
			if (g == null || g[0] != set || Math.abs(now.ring() / g[1] - 1.0f) > 0.02f || Math.abs(now.dark() - g[2]) > 0.01f
					|| Math.abs(now.pre() - g[3]) > 0.002f) {
				given = new float[]{set, now.ring(), now.dark(), now.pre()};
				out.room(set, now.ring(), now.dark(), now.pre());
			}
		}

		/** The engine is to be given the room again (its voices were let go). */
		void forget() {
			given = null;
		}
	}

	// ---- the recorded layers ----------------------------------------------------------------------------------------

	/** The beds, by the file each loops (assets/wilds/sounds). */
	public static final String[] BEDS = {
			"wind_alpine", "snow_blizzard", "falls_near", "falls_far", "river_roar", "surf_rocky", "rain_leaves", "rain_rock",
			"spring_hiss", "spring_bubbles", "mud_bubbles", "geyser_roar", "ice_fractures", "crickets", "jungle_night",
			"frogs_marsh", "desert_still", "jungle_day", "taiga_quiet", "steppe_quiet", "leaves_wind", "gusts_trees",
			"cave_air", "brook", "mountain_stream", "shore_lapping", "sand_hiss", "songbirds", "dawn_chorus", "savanna_grass",
			"savanna_day", "savanna_dusk",
			// (flying: the air rushing past, the wind's bed again higher by the speed, and the snow's hiss as the air's edge)
			"wind_alpine", "snow_blizzard",
			// (the sea in a storm, under the shore)
			"surf_storm",
			// (the streams by their width: a small one babbling, a mid river rushing; a big waterfall)
			"river_babble", "river_rush", "falls_big",
			// (the caves': drips all round in a big cave, drips on leaves in a lush one, soft drips under the giant
			// mushrooms, a river running through the rock)
			"cave_drips", "lush_drips", "soft_drips", "cave_river",
	};
	static final int WIND = 0;
	static final int BLIZZARD = 1;
	static final int FALLS_NEAR = 2;
	static final int FALLS_FAR = 3;
	/** A big river's roar. */
	static final int RIVER = 4;
	static final int SURF = 5;
	static final int RAIN_LEAVES = 6;
	static final int RAIN_ROCK = 7;
	static final int SPRING_HISS = 8;
	static final int SPRING_BUBBLES = 9;
	static final int MUD = 10;
	static final int GEYSER = 11;
	static final int ICE = 12;
	static final int CRICKETS = 13;
	static final int JUNGLE_NIGHT = 14;
	static final int FROGS = 15;
	static final int DESERT_STILL = 16;
	static final int JUNGLE_DAY = 17;
	static final int TAIGA = 18;
	static final int STEPPE = 19;
	static final int LEAVES = 20;
	static final int GUSTS = 21;
	static final int CAVE = 22;
	static final int BROOK = 23;
	static final int STREAM = 24;
	static final int SHORE = 25;
	static final int SAND = 26;
	static final int SONGBIRDS = 27;
	static final int DAWN = 28;
	static final int GRASS = 29;
	static final int SAVANNA_DAY = 30;
	static final int SAVANNA_DUSK = 31;
	static final int AIR_RUSH = 32;
	static final int AIR_HISS = 33;
	static final int STORM_SURF = 34;
	static final int BABBLE = 35;
	static final int RUSH = 36;
	static final int CAVE_DRIPS = 38;
	static final int LUSH_DRIPS = 39;
	static final int SOFT_DRIPS = 40;
	static final int CAVE_RIVER = 41;
	static final int FALLS_BIG = 37;

	/**
	 * The one-shots, by the takes each picks from ({@code gull} is {@code gull_1} .. {@code gull_7}, {@code gull_big_*}
	 * and {@code gull_harbour_*}, {@code crow} the crow and {@code crow_call_*}, {@code drip} {@code drip_a_*} and
	 * {@code drip_b_*}, {@code cicada} {@code cicada_*} and {@code cicada_b_*}, {@code hornbill} {@code hornbill_*} and
	 * {@code hornbill_b}).
	 */
	public static final String[] POOLS = {
			"calving", "blowhole", "woodpecker", "crow", "egret", "gull", "duck", "owl", "drip", "crack", "lark", "hawk",
			"desert_bird", "hornbill", "guineafowl", "spurfowl", "weaver", "cicada", "chirp", "katydid", "serengeti",
			// (the caves': a crystal ringing, metal groaning and dripping round the copper)
			"crystal", "metal",
	};
	static final int CALVING = 0;
	static final int BLOWHOLE = 1;
	static final int WOODPECKER = 2;
	static final int CROW = 3;
	static final int EGRET = 4;
	static final int GULL = 5;
	static final int DUCK = 6;
	static final int OWL = 7;
	static final int DRIP = 8;
	static final int CRACK = 9;
	static final int LARK = 10;
	static final int HAWK = 11;
	static final int DESERT_BIRD = 12;
	static final int HORNBILL = 13;
	static final int GUINEAFOWL = 14;
	static final int SPURFOWL = 15;
	static final int WEAVER = 16;
	static final int CICADA = 17;
	static final int CHIRP = 18;
	static final int KATYDID = 19;
	static final int SERENGETI = 20;
	static final int CRYSTAL = 21;
	static final int METAL = 22;

	/**
	 * A strong wind held down: 1 up to a fresh breeze ({@code wind} 0.35, about 6 m/s), easing to
	 * {@link Gain#STRONG_FLOOR} by 0.85 (about 15 m/s; a gale is 1). The same curve on flying's airspeed (1 at FULL_SPEED).
	 */
	public static float strong(float x) {
		return 1.0f - (1.0f - Gain.STRONG_FLOOR) * Env.smoothstep(0.35f, 0.85f, x);
	}

	/**
	 * The level each recorded layer plays at, full: the files are all one loudness (tools/sounds.py), so these are the
	 * mix, set to the generated layers' balance they replaced (the loudness check prints where each lands).
	 */
	public static final class Gain {
		private Gain() {
		}

		public static final float WIND = 1.72f;
		public static final float MOAN = 0.5f;
		public static final float LEAVES = 0.36f;
		public static final float GUSTS = 0.36f;
		public static final float BLIZZARD = 0.9f;
		/** Flying: the rush at full speed about a gale's wind on the ground, the hiss over it. */
		public static final float AIR_RUSH = 1.3f;
		public static final float AIR_HISS = 0.55f;
		/**
		 * How far a strong wind's beds (and flying's rush at speed) are held under the level above: James found the wind
		 * loud at 15 m/s (2026-12-03). 0.52 is -5.7 dB at 15 m/s and a gale, nothing in a light breeze ({@link #strong}).
		 */
		public static final float STRONG_FLOOR = 0.52f;
		public static final float CAVE = 0.32f;
		public static final float FALLS = 1.06f;
		/** A big waterfall up close: a little over the falls'. */
		public static final float FALLS_BIG = 1.25f;
		public static final float BROOK = 0.7f;
		/**
		 * The streams by their width (rivers.rs): a small one babbling as a brook does, a mid river's rush, a big river's
		 * roar about a waterfall's (the rush 6 dB under it).
		 */
		public static final float BABBLE = 0.7f;
		public static final float RUSH = 1.0f;
		public static final float ROAR = 1.3f;
		public static final float SHORE = 2.1f;
		public static final float SURF = 1.06f;
		/**
		 * The sea in a storm at its height, on the beach: a storm on the beach a little above a windy one, never harsh
		 * (the loudness check).
		 */
		public static final float STORM_SURF = 0.85f;
		public static final float RAIN_LEAVES = 0.14f;
		public static final float RAIN_ROCK = 0.09f;
		public static final float SPRING_HISS = 0.46f;
		/**
		 * A copper cave's steam vents, one at hand: about as loud as the cave's own sound round it (its room tone and its
		 * metal), one 27 blocks off far under it. (RC3: down 0.6 with the cave's own beds, -4.4 dB: {@code CAVE_MIX})
		 */
		public static final float VENT_HISS = 0.51f;
		public static final float SPRING_BUBBLES = 0.39f;
		public static final float MUD = 0.22f;
		/**
		 * Slag at hand ({@code Scene.slag} 1): the mud's bubbling pitched down to a slow thick glop, and a soft hiss over
		 * it, both under a copper cave's vents.
		 */
		public static final float SLAG = 0.3f;
		public static final float SLAG_HISS = 0.1f;
		/**
		 * How much louder a vent bursting hisses (James 1.0: "more dramatic"): twice, +6 dB, at its height; and the
		 * geyser's roar, higher, as its rush (by how much the vent is heard: only near it is it loud). Between bursts the
		 * vents are as they were.
		 */
		public static final float VENT_BURST = 1.0f;
		public static final float VENT_ROAR = 0.85f;
		public static final float GEYSER = 0.7f;
		public static final float BURST = 0.8f;
		public static final float ICE = 0.08f;
		public static final float CALVING = 0.5f;
		public static final float CRACK = 0.3f;
		public static final float CRICKETS = 0.25f;
		/**
		 * A burst of cicadas, a cricket's chirping, a katydid (one-shots, each as loud at its peak as the old beds were
		 * all the time, so a burst stands out a little and then is gone).
		 */
		public static final float CICADAS = 0.5f;
		public static final float CHIRPS = 0.35f;
		public static final float KATYDID = 0.3f;
		/** A night on the Serengeti, now and then (a whole recording, far off). */
		public static final float SERENGETI = 0.16f;
		public static final float FROGS = 0.13f;
		public static final float SONGBIRDS = 0.15f;
		/** Open country's larks and sparrows (one-shots now). */
		public static final float LARKS = 0.55f;
		public static final float STEPPE = 0.075f;
		public static final float TAIGA = 0.06f;
		public static final float JUNGLE = 0.25f;
		/** The desert's still air, and its sand hissing in the wind. */
		public static final float DESERT_STILL = 0.07f;
		public static final float SAND = 0.42f;
		/** The savanna's dry grass in the wind, its day, its dusk and dawn. */
		public static final float GRASS = 0.4f;
		public static final float SAVANNA_DAY = 0.12f;
		public static final float SAVANNA_DUSK = 0.14f;
		/** A hawk or crow over the desert: far off, so the more of it at the source. */
		public static final float HAWK = 0.8f;
		public static final float CALLS = 0.45f;
		/** (a crow is loud and near: less of it) */
		public static final float CROWS = 0.4f;
		public static final float OWLS = 0.31f;
		public static final float DRIPS = 0.09f;
		/** The caves' drip beds (a cave's drips all round, on leaves, soft under the mushrooms): under the cave's air. */
		public static final float CAVE_DRIPS = 0.2f;
		/** A river running through a cave, heard over the block scan's brook (the same water: the brook gives way to it). */
		public static final float CAVE_RIVER = 0.42f;
		/**
		 * A river under the rock: its rush (the mid river's bed) and its roar where much runs close, of the open river's
		 * (the rock round it holds it in: as loud as a mid river at its bank, the roar under).
		 */
		public static final float CAVE_RUSH = 0.9f;
		public static final float CAVE_ROAR = 0.45f;
		/** A crystal ringing, metal groaning round copper: now and then, far off and echoing. */
		public static final float CRYSTAL = 0.09f;
		public static final float METAL = 0.12f;
	}

	/** One sound's takes, and the last played (never the same twice running). */
	static final class Pool {
		final int[] ids = new int[16];
		int n;
		int last;

		/** A take, or -1 for none (the Rust's None). */
		int pick(Sampler.Dice dice) {
			switch (n) {
				case 0:
					return -1;
				case 1:
					return ids[0];
				default:
					// (u32 % u32, as the Rust)
					int k = Integer.remainderUnsigned(dice.next(), n - 1);
					if (k >= last) {
						k++;
					}
					last = k;
					return ids[k];
			}
		}
	}

	/**
	 * A geyser's eruption as heard: when its level climbs fast for its size it's going up, and when the climb levels out
	 * the column is up, which is when the burst plays (at any distance: it's the climb that counts, not the level).
	 */
	static final class Onset {
		float last;
		boolean rising;
		/** Seconds before another burst may play. */
		float hold;
	}

	/**
	 * The one-shots that come and go on their own: which pool, how much of it the place has, the wait between (s, at
	 * full), how far off (blocks) and the distance its loudness halves at, its gain, and its echo send; its takes' pitch
	 * (1 as recorded; each take a little either way of it); how far to one side it is ever heard (1 all the way; a
	 * cave's sounds less: {@link Sampler.Place.Within}), and its attack softened over this long (s; 0 as recorded).
	 */
	static final class Call {
		int pool;
		float level;
		float every0, every1;
		float far0 = 8.0f, far1 = 50.0f;
		float half = 20.0f;
		float gain;
		float send;
		float pitch = 1.0f;
		float width = 1.0f;
		float attack;

		Call far(float a, float b) {
			far0 = a;
			far1 = b;
			return this;
		}

		Call half(float h) {
			half = h;
			return this;
		}

		Call send(float s) {
			send = s;
			return this;
		}

		Call pitch(float p) {
			pitch = p;
			return this;
		}

		Call width(float w) {
			width = w;
			return this;
		}

		Call attack(float a) {
			attack = a;
			return this;
		}
	}

	static final int CALLS = 24;

	/** How far to one side a cave's one-shots are heard ({@link Sampler.Place.Within}): one ear at most 1.6 times the other. */
	public static final float CAVE_WIDTH = 0.35f;
	/**
	 * A cave's drip beds (and its room tone, and the mushrooms' mud) are one place, the same in both ears, not a wide
	 * bed's two heads, one an ear (each drip in them was in one ear alone): the room's echo spreads them round.
	 */
	static final boolean CAVE_WIDE = false;

	/** What a bed plays at, as the Rust's {@code Play} before the mix's own loudness (mutable, for its {@code ..} updates). */
	static final class P {
		float l, r;
		boolean wide = true;
		float air;
		float send;
		float pitch = 1.0f;

		P(float l, float r, boolean wide, float air, float send, float pitch) {
			this.l = l;
			this.r = r;
			this.wide = wide;
			this.air = air;
			this.send = send;
			this.pitch = pitch;
		}

		P pitch(float p) {
			pitch = p;
			return this;
		}

		P send(float s) {
			send = s;
			return this;
		}

		P wide(boolean w) {
			wide = w;
			return this;
		}
	}

	/** Every bed normalised to this RMS (-24 dBFS, tools/sounds.py): the mix's estimate of its own level. */
	public static final float BED_RMS = 0.0631f;

	/** The recordings and how they play. */
	static final class Sampled {
		final Sampler.Dice dice;
		/** Each bed's clip and each pool's takes, found once. */
		boolean found;
		final int[] beds = new int[BEDS.length];
		final Pool[] pools = new Pool[POOLS.length];
		final Sampler.Bed[] playing = new Sampler.Bed[BEDS.length];
		final Sampler.Shots shots = new Sampler.Shots();
		/** The recordings' fade-in (0 to 1 over two seconds). */
		float ready;
		/** Each bird cast's share ({@link Birdsong}'s order), following the place over a couple of seconds. */
		final float[] cast = new float[7];
		/** Each cave's share of the cave's sound now, gliding to the one the listener is in. */
		final float[] caves = new float[CAVES];
		/** Seconds to each call's next. */
		final float[] wait = new float[CALLS];
		final Onset geyser = new Onset();
		/** The geyser bursts played (for the checks). */
		int bursts;
		/** The soft edge's share this tick (for the checks). */
		float soft = 1.0f;

		Sampled() {
			dice = new Sampler.Dice(0x2545_F491);
			// (the caves' own, added after the rest: their first waits not drawn, so the others' are as ever)
			for (int k = 0; k < CALLS; k++) {
				wait[k] = k < 21 ? dice.range(0.5f, 2.5f) : 2.0f;
			}
			for (int i = 0; i < pools.length; i++) {
				pools[i] = new Pool();
			}
			for (int i = 0; i < playing.length; i++) {
				playing[i] = new Sampler.Bed();
			}
			caves[Cave.PLAIN.ordinal()] = 1.0f;
		}

		void release(Audio.Voices out) {
			for (Sampler.Bed b : playing) {
				b.release(out);
			}
			shots.release(out);
		}

		/**
		 * One tick: {@code master} the loudness of it all (the Rust's {@code master * 1.6}, less under water),
		 * {@code wet} the echo's level, {@code muffle} the cutoff of the last low-pass (Hz).
		 */
		void block(Scene now, float dt, Audio.Voices out, float master, float wet, float muffle) {
			Bank bank = Bank.ready();
			if (!found) {
				found = true;
				for (int i = 0; i < BEDS.length; i++) {
					Integer id = bank.find(BEDS[i]);
					beds[i] = id == null ? -1 : id;
				}
				for (int i = 0; i < POOLS.length; i++) {
					Pool pool = pools[i];
					for (int id : bank.takes(POOLS[i])) {
						if (pool.n >= pool.ids.length) {
							break;
						}
						pool.ids[pool.n++] = id;
					}
					pool.last = pool.n;
				}
			}
			ready = Math.min(ready + dt / 2.0f, 1.0f);
			float fadeIn = ready * ready * (3.0f - 2.0f * ready);
			float open = 1.0f - now.enclosed;
			float echo = 0.2f * now.enclosed;
			float follow = 1.0f - (float) Math.exp(-dt / 2.0f);
			int castNow = now.birdsong.ordinal();
			for (int i = 0; i < cast.length; i++) {
				cast[i] += ((i == castNow ? 1.0f : 0.0f) - cast[i]) * follow;
			}
			float woods = cast[0], openCountry = cast[1], northern = cast[2], jungle = cast[3], coast = cast[4], desert = cast[5],
					savanna = cast[6];
			for (int i = 0; i < caves.length; i++) {
				caves[i] += ((i == now.cave.ordinal() ? 1.0f : 0.0f) - caves[i]) * follow;
			}
			float total = 0.0f;
			for (float w : caves) {
				total += w;
			}
			total = Math.max(total, 1e-3f);
			float[] b = new float[11];
			for (int i = 0; i < CAVES; i++) {
				CaveMix m = CAVE_MIX[i];
				float w = caves[i];
				b[0] += w * m.air();
				b[1] += w * m.airPitch();
				b[2] += w * m.dripPitch();
				b[3] += w * m.dripEvery();
				b[4] += w * m.dripSend();
				b[5] += w * m.dripsBed();
				b[6] += w * m.lush();
				b[7] += w * m.soft();
				b[8] += w * m.mud();
				b[9] += w * m.crystal();
				b[10] += w * m.metal();
			}
			for (int i = 0; i < b.length; i++) {
				b[i] /= total;
			}
			CaveMix cave = new CaveMix(b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10]);
			// (how much of the cave's sound is a dry cave's: its own room tone, and none of the drips)
			float dryCave = caves[Cave.DRY.ordinal()] / total;
			// (the dry country's own insects are one-shots: no chorus bed there)
			float dry = desert + savanna;

			// ---- the beds: how loud each is now, and from where
			P[] plays = new P[BEDS.length];
			for (int i = 0; i < plays.length; i++) {
				plays[i] = new P(0.0f, 0.0f, true, 0.0f, 0.0f, 1.0f);
			}
			// wind: its roar (and moan on a ridge), the leaves in it and the gusts through them, snow driving on it
			float gust = now.gust;
			// (the roar, the gusts through the trees and the dry country's hiss, held down in a strong wind)
			float tame = strong(now.wind);
			float wind = tame * ((float) Math.pow(now.wind, 1.5) * (0.3f + 0.7f * gust) * Gain.WIND
					+ now.howl * now.wind * now.wind * gust * Gain.MOAN);
			plays[WIND] = around(wind * (0.25f + 0.75f * open), fadeIn, echo).pitch(0.94f + 0.12f * gust);
			float leaves = now.leaves * (float) Math.pow(now.wind, 1.2) * open;
			// (the dry country: sand hissing over the desert, the savanna's tall dry grass, each in the wind and the
			// gusts; the desert's still air under it all, so it is never quite silent)
			float breeze = tame * (float) Math.pow(now.wind, 1.2) * (0.35f + 0.65f * gust) * open;
			plays[SAND] = around(breeze * desert * Gain.SAND, fadeIn, echo).pitch(0.96f + 0.08f * gust);
			plays[GRASS] = around((0.15f + breeze) * savanna * Gain.GRASS, fadeIn, echo).pitch(0.97f + 0.06f * gust);
			// (and a desert's cave: the same still air, closed in, lower and echoing, in place of the caves' room tone)
			float stillOpen = desert * open * Gain.DESERT_STILL, stillCave = now.enclosed * dryCave * DRY_AIR * Gain.CAVE;
			float stillIn = stillCave / Math.max(stillOpen + stillCave, 1e-6f);
			plays[DESERT_STILL] = around(stillOpen + stillCave, fadeIn, echo).send(0.3f * stillIn).pitch(1.0f - 0.12f * stillIn)
					.wide(stillIn < 0.5f || CAVE_WIDE);
			plays[LEAVES] = around(leaves * (0.3f + 0.7f * (1.0f - gust * gust)) * Gain.LEAVES, fadeIn, echo);
			plays[GUSTS] = around(tame * leaves * gust * gust * Gain.GUSTS, fadeIn, echo);
			plays[BLIZZARD] = around(now.blizzard * Gain.BLIZZARD * (0.25f + 0.75f * open), fadeIn, echo).pitch(0.96f + 0.08f * gust);
			// a cave's own air, the more of it the deeper in
			// (its room tone has drips and ticks of its own in it: one place, as the drip beds', CAVE_WIDE)
			plays[CAVE] = around(now.enclosed * Gain.CAVE * cave.air(), fadeIn, echo).send(0.3f).pitch(cave.airPitch()).wide(CAVE_WIDE);
			// its drips all round, by how wet and closed in it is (Env.drips): a cave's, on leaves, soft
			// (each drip in both ears: CAVE_WIDE)
			// (none in a dry cave, however wet the scene says it is)
			float drips = now.drips * (1.0f - dryCave);
			plays[CAVE_DRIPS] = around(drips * now.enclosed * cave.dripsBed() * Gain.CAVE_DRIPS, fadeIn, echo).send(cave.dripSend()).wide(CAVE_WIDE);
			plays[LUSH_DRIPS] = around(drips * now.enclosed * cave.lush() * Gain.CAVE_DRIPS, fadeIn, echo).send(0.35f).wide(CAVE_WIDE);
			plays[SOFT_DRIPS] = around(drips * now.enclosed * cave.soft() * Gain.CAVE_DRIPS, fadeIn, echo).send(0.4f).wide(CAVE_WIDE);
			// water: the block scan's brook (a mountain stream on high open ground), the streams by their width, falls
			// near, far and big, a shore lapping (waterBeds)
			float waterOpen = 0.35f + 0.65f * open;
			WaterBeds water = waterBeds(now);
			float close = echo + 0.2f * now.enclosed;
			plays[BROOK] = wet(water.brook, close, fadeIn);
			plays[CAVE_RIVER] = wet(water.cave, close + 0.2f, fadeIn);
			plays[STREAM] = wet(water.stream, close, fadeIn);
			plays[BABBLE] = wet(water.babble, close, fadeIn);
			plays[RUSH] = wet(water.rush, echo, fadeIn);
			plays[RIVER] = wet(water.roar, echo, fadeIn);
			plays[FALLS_NEAR] = wet(water.fallsNear, echo, fadeIn);
			plays[FALLS_FAR] = wet(water.fallsFar, echo, fadeIn);
			plays[FALLS_BIG] = wet(water.fallsBig, echo, fadeIn);
			plays[SHORE] = wet(water.shore, echo, fadeIn);
			// (the sea in a storm, swelling in under the shore's lapping as the storm builds; the shore's own bed as ever)
			plays[STORM_SURF] = from(now.stormSurf * Gain.STORM_SURF * waterOpen, now.stormPan, Math.max(now.stormSurf, 0.4f), fadeIn, echo);
			plays[SURF] = from(now.surf * Gain.SURF * (0.45f + 0.55f * open), now.surfPan, now.surf, fadeIn, echo);
			plays[RAIN_LEAVES] = around(now.patterLeaves * Gain.RAIN_LEAVES * open, fadeIn, echo);
			plays[RAIN_ROCK] = around(now.patterRock * Gain.RAIN_ROCK * open, fadeIn, echo);
			float hot = now.springs * (0.5f + 0.5f * open);
			// (or a copper cave's steam vents, the louder: the same hiss through a grate, from where the vents are but
			// never in one ear alone, echoing round the cave)
			float vents = now.ventHiss * Gain.VENT_HISS * (1.0f + Gain.VENT_BURST * now.ventBurst);
			// (and slag's soft hiss, lower, where no vent or spring is louder)
			float slagHiss = now.slag * Gain.SLAG_HISS;
			if (vents > hot * Gain.SPRING_HISS && vents >= slagHiss) {
				plays[SPRING_HISS] = from(vents, now.ventPan * CAVE_WIDTH, now.ventHiss, fadeIn, echo).send(echo + 0.45f).pitch(1.0f + 0.06f * now.ventBurst);
			} else if (slagHiss > hot * Gain.SPRING_HISS) {
				plays[SPRING_HISS] = from(slagHiss, now.slagPan * CAVE_WIDTH, now.slag, fadeIn, echo).send(echo + 0.35f).pitch(0.8f);
			} else {
				plays[SPRING_HISS] = from(hot * Gain.SPRING_HISS, now.springsPan, now.springs, fadeIn, echo);
			}
			plays[SPRING_BUBBLES] = from(hot * Gain.SPRING_BUBBLES, now.springsPan, now.springs, fadeIn, echo);
			// (and in a cave of giant mushrooms, all round, softly)
			float mudCave = now.enclosed * cave.mud();
			plays[MUD] = mudCave > hot ? around(mudCave * Gain.MUD, fadeIn, echo).wide(CAVE_WIDE) : from(hot * Gain.MUD, now.springsPan, now.springs, fadeIn, echo);
			// (or slag's, the louder: the same bubbling slowed to a thick molten glop, from where the slag is)
			float slag = now.slag * Gain.SLAG;
			if (slag > Math.max(mudCave, hot) * Gain.MUD) {
				plays[MUD] = from(slag, now.slagPan * CAVE_WIDTH, now.slag, fadeIn, echo).send(echo + 0.3f).pitch(0.62f);
			}
			plays[GEYSER] = from(now.geyser * Gain.GEYSER * (0.45f + 0.55f * open), now.geyserPan, Math.max(now.geyser, 0.3f), fadeIn, echo);
			// (a vent bursting: the geyser's roar, higher and thinner, rushing up out of the grate, from where it is)
			float roar = now.ventHiss * now.ventBurst * Gain.VENT_ROAR;
			if (roar > now.geyser * Gain.GEYSER) {
				plays[GEYSER] = from(roar, now.ventPan * CAVE_WIDTH, now.ventHiss, fadeIn, echo).send(echo + 0.45f).pitch(1.25f);
			}
			plays[ICE] = around(now.creak * Gain.ICE, fadeIn, echo);
			// insects: crickets keep time by the warmth (a warm night's chirp is quicker, and a little higher); the
			// jungle has its own night; cicadas in the heat of the day
			float crickets = now.crickets * Gain.CRICKETS * open;
			plays[CRICKETS] = around(crickets * Math.max(1.0f - jungle - dry, 0.0f), fadeIn, echo).pitch(0.88f + 0.24f * now.temp);
			plays[JUNGLE_NIGHT] = around(crickets * jungle, fadeIn, echo);
			plays[FROGS] = around(now.frogs * Gain.FROGS * open, fadeIn, echo);
			// birds, by the place's cast: woodland songbirds (a dawn chorus at dawn), a steppe's quiet under open
			// country's larks (calls, below), the taiga's quiet, the jungle's day, the savanna's day and its chorus at
			// dusk and dawn; gulls over the water and the desert's few birds are calls only
			float birds = now.birds * open;
			plays[SONGBIRDS] = around(birds * woods * (1.0f - now.dawn) * Gain.SONGBIRDS, fadeIn, echo);
			plays[DAWN] = around(birds * woods * now.dawn * Gain.SONGBIRDS, fadeIn, echo);
			plays[STEPPE] = around(birds * Gain.STEPPE * openCountry, fadeIn, echo);
			plays[TAIGA] = around(birds * Gain.TAIGA * northern, fadeIn, echo);
			plays[JUNGLE_DAY] = around(birds * Gain.JUNGLE * jungle, fadeIn, echo);
			float twilight = Math.max(now.dawn, now.dusk);
			plays[SAVANNA_DAY] = around(birds * savanna * (1.0f - twilight) * Gain.SAVANNA_DAY, fadeIn, echo);
			plays[SAVANNA_DUSK] = around(birds * savanna * twilight * Gain.SAVANNA_DUSK, fadeIn, echo);
			// flying: the place below fades with the height and is dulled under the air rushing past, which grows with
			// the speed (a little of it hovering high up)
			float[] bd = aloft(now);
			float below = bd[0], dull = bd[1];
			for (int k = 0; k < plays.length; k++) {
				if (k != WIND && k != BLIZZARD) {
					plays[k].l *= below;
					plays[k].r *= below;
					plays[k].air = dulled(plays[k].air, dull);
				}
			}
			float flying = now.flight * Math.max(open, 0.3f);
			flying = flying * strong(now.airspeed);
			float rush = flying * (0.15f + 0.85f * (float) Math.pow(now.airspeed, 1.3)) * Gain.AIR_RUSH;
			plays[AIR_RUSH] = around(rush, fadeIn, echo).send(0.0f).pitch(0.85f + 0.4f * now.airspeed);
			float hiss = flying * now.airspeed * now.airspeed * Gain.AIR_HISS;
			plays[AIR_HISS] = around(hiss, fadeIn, echo).send(0.0f).pitch(1.05f + 0.25f * now.airspeed);

			// ---- on Java: the loudness of it all, the echo's sends and the muffle, onto each bed's voices
			float enc = now.enclosed;
			soft = softened(level(plays, master, wet, enc, ECHO.ringOf(now)));
			float all = master * soft;
			for (int k = 0; k < plays.length; k++) {
				if (beds[k] < 0) {
					continue;
				}
				P p = plays[k];
				// (the echo heard what each ear had, times its send and a cave's share of everything: per voice, its
				// own share of that; a wide bed's heads one an ear, a bed from somewhere both ears through one voice)
				float l = p.l * all, r = p.r * all;
				float into = p.wide ? 1.0f : sendShare(l, r);
				float send = Math.clamp(into * (p.send + 0.15f * enc) * wet, 0.0f, 1.0f);
				Sampler.Play play = new Sampler.Play(l, r, p.wide, dulled(p.air, muffle), send, p.pitch);
				playing[k].add(bank.clips[beds[k]], dt, play, dice, out);
			}

			// ---- the one-shots: the place's calls, owls, drips in a cave, the ice cracking and calving
			float woodsEcho = Math.min(0.1f + 0.25f * now.leaves, 0.35f);
			Call[] calls = {
					call(WOODPECKER, birds * woods, 14.0f, 40.0f, Gain.CALLS, woodsEcho),
					call(CROW, birds * northern, 7.0f, 22.0f, Gain.CROWS, woodsEcho),
					call(GULL, birds * coast, 1.5f, 6.0f, Gain.CALLS, woodsEcho),
					call(EGRET, birds * coast, 25.0f, 70.0f, Gain.CALLS, woodsEcho),
					// (ducks on still water inland)
					call(DUCK, birds * now.shore * (1.0f - coast), 10.0f, 30.0f, Gain.CALLS, woodsEcho),
					call(OWL, now.owls * open, 12.0f, 40.0f, Gain.OWLS, woodsEcho).far(14.0f, 50.0f),
					inCave(call(DRIP, now.drips * (1.0f - dryCave), 0.8f * cave.dripEvery(), 4.0f * cave.dripEvery(), Gain.DRIPS, woodsEcho)
							.far(6.0f, 24.0f).half(12.0f).send(cave.dripSend() + 0.15f).pitch(cave.dripPitch())),
					call(CRACK, now.creak, 5.0f, 18.0f, Gain.CRACK, woodsEcho).far(5.0f, 40.0f).half(25.0f).send(0.3f + 0.4f * now.enclosed)
							.width(lerp(1.0f, CAVE_WIDTH, now.enclosed)).attack(0.003f * now.enclosed),
					// (a glacier calving is out in the open)
					call(CALVING, now.creak * open, 25.0f, 70.0f, Gain.CALVING, woodsEcho).far(80.0f, 300.0f).half(150.0f).send(0.4f),
					// open country's larks and sparrows, here and there
					call(LARK, birds * openCountry, 3.0f, 12.0f, Gain.LARKS, woodsEcho),
					// the desert: a hawk or a crow far off, rarely; a few birds at first light
					call(HAWK, birds * desert, 60.0f, 160.0f, Gain.HAWK, woodsEcho).far(60.0f, 200.0f).half(70.0f).send(0.0f),
					call(CROW, birds * desert, 80.0f, 200.0f, Gain.HAWK, woodsEcho).far(50.0f, 180.0f).half(70.0f).send(0.0f),
					call(DESERT_BIRD, birds * desert * now.dawn, 25.0f, 60.0f, Gain.CALLS, woodsEcho).far(25.0f, 90.0f).half(40.0f).send(0.0f),
					// the savanna's birds through the day, each on its own time
					call(HORNBILL, birds * savanna, 20.0f, 60.0f, Gain.CALLS, woodsEcho).far(20.0f, 90.0f).half(40.0f),
					call(GUINEAFOWL, birds * savanna, 25.0f, 80.0f, Gain.CALLS, woodsEcho).far(15.0f, 70.0f).half(35.0f),
					call(SPURFOWL, birds * savanna, 30.0f, 90.0f, Gain.CALLS, woodsEcho).far(15.0f, 60.0f).half(30.0f),
					call(WEAVER, birds * savanna * (1.0f - 0.6f * now.dusk), 12.0f, 40.0f, Gain.CALLS, woodsEcho).far(10.0f, 40.0f).half(25.0f),
					// insects in bursts with gaps: cicadas in the heat (wherever the place has them), a cricket's chirping
					// and a katydid at night in the dry country (the temperate night's crickets are a bed), and now and
					// then a whole night on the Serengeti
					call(CICADA, now.cicadas * open, 10.0f, 35.0f, Gain.CICADAS, woodsEcho).far(6.0f, 35.0f).half(20.0f).send(0.0f),
					call(CHIRP, now.crickets * dry * open, 4.0f, 14.0f, Gain.CHIRPS, woodsEcho).far(4.0f, 25.0f).half(12.0f).send(0.0f),
					call(KATYDID, now.crickets * savanna * open, 20.0f, 60.0f, Gain.KATYDID, woodsEcho).far(5.0f, 30.0f).half(15.0f).send(0.0f),
					call(SERENGETI, now.crickets * savanna * open, 90.0f, 240.0f, Gain.SERENGETI, woodsEcho).far(30.0f, 60.0f).half(40.0f).send(0.0f),
					// the caves': a crystal ringing (and now and then a fifth up), metal groaning and dripping round copper
					inCave(call(CRYSTAL, now.enclosed * cave.crystal(), 6.0f, 20.0f, Gain.CRYSTAL, woodsEcho).far(6.0f, 30.0f).half(15.0f).send(0.95f)),
					inCave(call(CRYSTAL, now.enclosed * cave.crystal(), 15.0f, 45.0f, Gain.CRYSTAL, woodsEcho).far(6.0f, 30.0f).half(15.0f).send(0.95f).pitch(1.5f)),
					inCave(call(METAL, now.enclosed * cave.metal(), 8.0f, 28.0f, Gain.METAL, woodsEcho).far(10.0f, 40.0f).half(20.0f).send(0.8f)),
			};
			for (int k = 0; k < calls.length; k++) {
				Call c = calls[k];
				if (c.level < 0.01f) {
					continue;
				}
				wait[k] -= dt;
				if (wait[k] > 0.0f) {
					continue;
				}
				wait[k] = dice.range(c.every0, c.every1) / Math.max(c.level, 0.3f);
				int clip = pools[c.pool].pick(dice);
				if (clip < 0) {
					continue;
				}
				// (somewhere round about: further is quieter and duller)
				float angle = dice.unit() * (float) (2.0 * Math.PI);
				float distance = dice.range(c.far0, c.far1);
				float reach = 1.0f / (1.0f + (distance / c.half) * (distance / c.half));
				float pitch = dice.range(0.93f, 1.07f) * c.pitch;
				// (plus or minus 3 dB)
				float gain = c.gain * Math.min(c.level, 1.0f) * (float) Math.sqrt(reach) * dice.range(0.71f, 1.41f) * fadeIn * below;
				float[] dir = {(float) Math.cos(angle), (float) Math.sin(angle)};
				Sampler.Place place = c.width < 1.0f ? new Sampler.Place.Within(dir[0], dir[1], c.width) : new Sampler.Place.World(dir[0], dir[1]);
				fire(bank, place, clip, pitch, gain, dulled(air(reach), dull), c.send + echo, c.attack, now.right, all, wet, enc, muffle);
			}
			// ---- a geyser's burst as its column goes up
			float g = now.geyser;
			Onset onset = geyser;
			onset.hold -= dt;
			float climb = (g - onset.last) / dt / Math.max(g, 0.02f);
			if (!onset.rising && g > 0.005f && climb > 1.0f) {
				onset.rising = true;
			}
			if (onset.rising && climb < 0.3f) {
				onset.rising = false;
				if (onset.hold <= 0.0f) {
					onset.hold = 10.0f;
					int clip = pools[BLOWHOLE].pick(dice);
					if (clip >= 0) {
						float pitch = dice.range(0.92f, 1.04f);
						float gain = g * Gain.BURST * (0.45f + 0.55f * open) * fadeIn * below;
						fire(bank, new Sampler.Place.Pan(now.geyserPan), clip, pitch, gain, dulled(air(Math.max(g, 0.3f)), dull), echo, 0.0f,
								now.right, all, wet, enc, muffle);
						bursts++;
					}
				}
			}
			onset.last = g;
			shots.add(bank.clips, now.right, open, dt, out);
		}

		/** A one-shot fired, with the mix's loudness, the echo's send (its own and a cave's share) and the muffle on it. */
		private void fire(Bank bank, Sampler.Place place, int clip, float pitch, float gain, float air, float send, float attack,
				float[] right, float all, float wet, float enc, float muffle) {
			float[] lr = switch (place) {
				case Sampler.Place.World w -> Sampler.ears(new float[]{w.x(), w.z()}, right);
				case Sampler.Place.Pan p -> Sampler.ears(new float[]{p.pan(), 0.0f}, new float[]{1.0f, 0.0f});
				case Sampler.Place.Within w -> {
					float side = Math.clamp(w.x() * right[0] + w.z() * right[1], -1.0f, 1.0f) * Math.clamp(w.width(), 0.0f, 1.0f);
					yield Sampler.ears(new float[]{side, 0.0f}, new float[]{1.0f, 0.0f});
				}
			};
			// (the shot's voice is heard at its gain, both ears together: the echo had its send and a cave's share of
			// each ear; where it is as it fires, which is near enough as the head turns)
			float s = Math.clamp((send + 0.15f * enc * (lr[0] + lr[1])) * wet, 0.0f, 1.0f);
			shots.fire(bank.clips, new Sampler.Fire(clip, pitch, gain * all, place, dulled(air, muffle), s, attack));
		}
	}

	private static Call call(int pool, float level, float e0, float e1, float gain, float send) {
		Call c = new Call();
		c.pool = pool;
		c.level = level;
		c.every0 = e0;
		c.every1 = e1;
		c.gain = gain;
		c.send = send;
		return c;
	}

	/** A cave's sounds, far off round about in it, echoing: never in one ear alone, never a click (James: the lush cave's
	 * drips "so stereo its like its popping in your ear"). */
	private static Call inCave(Call c) {
		return c.width(CAVE_WIDTH).attack(0.005f);
	}

	private static P around(float g, float fadeIn, float echo) {
		return new P(g * fadeIn, g * fadeIn, true, 0.0f, echo, 1.0f);
	}

	/** From somewhere: {@code level} is how much of it reaches here, so the lower, the further and the duller. */
	private static P from(float g, float pan, float level, float fadeIn, float echo) {
		float[] lr = Sampler.ears(new float[]{pan, 0.0f}, new float[]{1.0f, 0.0f});
		return new P(g * lr[0] * fadeIn, g * lr[1] * fadeIn, false, air(level), echo, 1.0f);
	}

	private static P wet(Wet w, float send, float fadeIn) {
		float[] lr = Sampler.ears(new float[]{w.pan, 0.0f}, new float[]{1.0f, 0.0f});
		return new P(w.gain * lr[0] * fadeIn, w.gain * lr[1] * fadeIn, false, w.air, send, 1.0f);
	}

	/** The air between ({@link Sampler#air}). */
	private static float air(float level) {
		return Sampler.air(level);
	}

	/**
	 * The share of a voice heard {@code l} and {@code r} in each ear that the Rust's echo heard (both ears' worth, the
	 * voice's gain being their {@code hypot}): 1 hard to one side, sqrt 2 ahead.
	 */
	static float sendShare(float l, float r) {
		float h = (float) Math.hypot(l, r);
		return h > 1e-9f ? (l + r) / h : (float) Math.sqrt(2.0);
	}

	// ---- the soft edge, estimated -----------------------------------------------------------------------------------

	/** The Rust's echo (its combs' mean length at scale 1, s), for the estimate of its loudness. */
	private static final class EchoLevel {
		final float meanComb;

		EchoLevel() {
			float s = 0.0f;
			for (float ms : COMBS_MS) {
				s += ms;
			}
			meanComb = s / COMBS_MS.length / 1000.0f;
		}

		/** The ring of the room as heard now (s), and its combs' scale: {ring, scale}. */
		float[] ringOf(Scene now) {
			Echoing e = Echoing.of(now);
			return new float[]{e.ring(), e.scale()};
		}

		/** How much of an impulse's energy the Rust's echo gave back in each ear (8 combs each an eighth, all-passes keep it). */
		float energy(float ring, float scale) {
			float seconds = meanComb * scale;
			float g = Math.min((float) Math.pow(10.0, -3.0 * seconds / Math.max(ring, 0.05f)), 0.97f);
			return 0.125f / (1.0f - g * g);
		}
	}

	private static final EchoLevel ECHO = new EchoLevel();

	/**
	 * The mix's own level (RMS in an ear, before the soft edge) as the Rust would have had it: each bed at its file's
	 * loudness ({@link #BED_RMS}) and gains, and the echo's tail of what it was sent.
	 */
	static float level(P[] plays, float master, float wet, float enc, float[] room) {
		double left = 0.0, right = 0.0, into = 0.0;
		for (P p : plays) {
			float l = p.l * master, r = p.r * master;
			if (l <= 0.0f && r <= 0.0f) {
				continue;
			}
			left += (double) l * l;
			right += (double) r * r;
			float share = p.send + 0.15f * enc;
			// (a wide bed's two heads are two sounds; a bed from somewhere is one, both ears)
			into += p.wide ? (double) l * l * share * share + (double) r * r * share * share : (double) (l + r) * (l + r) * share * share;
		}
		double tail = into * ECHO.energy(room[0], room[1]) * wet * wet;
		double ms = 0.5 * (left + right) + tail;
		return (float) Math.sqrt(ms) * BED_RMS;
	}

	private static final float SOFT_STEP = 0.005f;
	private static final float[] SOFT = softTable();

	private static float[] softTable() {
		float[] t = new float[801];
		t[0] = 1.0f;
		for (int i = 1; i < t.length; i++) {
			double sigma = i * SOFT_STEP;
			// (E[soft(x)^2] for x ~ N(0, sigma^2): Simpson's rule over 0..7 sigma, both sides alike)
			int n = 280;
			double h = 7.0 / n, sum = 0.0;
			for (int k = 0; k <= n; k++) {
				double u = k * h;
				double x = sigma * u;
				double y = x / (1.0 + x);
				double f = y * y * Math.exp(-0.5 * u * u);
				sum += f * (k == 0 || k == n ? 1 : k % 2 == 1 ? 4 : 2);
			}
			double e = 2.0 * sum * h / 3.0 / Math.sqrt(2.0 * Math.PI);
			t[i] = (float) (Math.sqrt(e) / sigma);
		}
		return t;
	}

	/**
	 * What the Rust's soft edge ({@code x / (1 + |x|)}) left of noise of RMS {@code sigma}, as a gain: 1 for a quiet
	 * mix, 0.92 at -26 dBFS, 0.79 at -16.
	 */
	public static float softened(float sigma) {
		float i = Math.max(sigma, 0.0f) / SOFT_STEP;
		if (i >= SOFT.length - 1) {
			return SOFT[SOFT.length - 1];
		}
		int k = (int) i;
		float f = i - k;
		return SOFT[k] + (SOFT[k + 1] - SOFT[k]) * f;
	}

	// ---- the limiter ------------------------------------------------------------------------------------------------

	/**
	 * The limiter, there only near full scale: the mix as it was tuned (its soft edge included, {@link #softened}) is
	 * left as it is until it would pass LIMIT_OUT of full scale, and only then is the mix turned down, on that very
	 * tick, held down while the peak lasts (LIMIT_HOLD) and let back up over LIMIT_RELEASE. So nothing that peaks under
	 * LIMIT_OUT changes, and nothing is ever estimated over it.
	 */
	public static final float LIMIT_OUT = 0.9f;
	/**
	 * What goes into the Rust's soft edge to come out at LIMIT_OUT. (On Java the soft edge is a gain on the whole mix,
	 * already in the voices' gains: the limiter works on what comes out, so it holds that to LIMIT_OUT itself.)
	 */
	public static final float LIMIT = LIMIT_OUT / (1.0f - LIMIT_OUT);
	public static final float LIMIT_HOLD = 0.003f;
	public static final float LIMIT_RELEASE = 0.35f;
	/**
	 * How far over its RMS the mix's estimate puts its peak: the loudest a second of noise reaches (about 4.8 times its
	 * RMS at 48 kHz; 4.5 measured enough, LimiterCheck, against the real recordings' mix).
	 */
	public static final float NOISE_PEAK = 4.5f;

	/**
	 * synth.rs's limiter on the engine's voices. The Rust limited its own stream a sample at a time; on Java the engine
	 * (OpenAL) mixes, and there is no stream to read. So the limiter works at the mix's own rate, once a tick, on what it
	 * hands the engine: it stands between the soundscape and the engine's voices, keeps the tick's gains back, estimates
	 * the peak they make together and, only if that would pass LIMIT_OUT, turns every voice down by the same share
	 * before they go on.
	 *
	 * <ul>
	 *   <li><b>The estimate</b> (the louder ear), the mix as the engine plays it: each voice's level in that ear (its
	 *   gain, held to 1 as the engine holds it, its pan at equal power as the engine pans it, and its recording's RMS,
	 *   {@link BankPeaks}) summed as powers, with the echo's tail of what
	 *   the voices have sent it (as {@link #level} has it, ringing on as the room rings); that is the mix's RMS, and the
	 *   mix of many unrelated recordings peaks as noise does, {@link #NOISE_PEAK} times it. On top of it, as a power,
	 *   the one voice whose own loudest sample is loudest in that ear: a mix of one sound (a shore at hand, a gull) peaks
	 *   at that sound's peak.</li>
	 *   <li><b>The law</b>, the Rust's: over LIMIT_OUT, down to just LIMIT_OUT on that tick (the share of every gain
	 *   that lands the estimate there); held there for LIMIT_HOLD
	 *   (a tick here, the shortest step); then back up with the Rust's release ({@code 1 - exp(-dt / LIMIT_RELEASE)}
	 *   of the way a tick, the same curve as its per-frame one).</li>
	 * </ul>
	 *
	 * <p>What differs from Rust's: it acts on an estimate, not on the samples, and at most 20 times a second, so a peak
	 * that comes and goes inside a tick is judged by the recordings' measured levels, not seen as it happens. The
	 * headless check (LimiterCheck) holds the estimate against the peak heard, second by second, in a dozen places: at
	 * or over it in the open air, under it in a cave's echo (where the mix is far from LIMIT_OUT).
	 */
	public static final class Limiter implements Audio.Voices {
		/** A voice the limiter knows: its recording's peak and RMS, and the tick it was last heard of. */
		private static final class Known {
			final float peak, rms;
			long tick;

			Known(float peak, float rms, long tick) {
				this.peak = peak;
				this.rms = rms;
				this.tick = tick;
			}
		}

		/** A gain the soundscape set this tick, kept back until the tick's estimate is made. */
		private static final class Pending {
			long voice;
			float gain, pitch, pan, air, send;
			boolean dropped;
		}

		private Audio.Voices out;
		private final java.util.HashMap<Long, Known> known = new java.util.HashMap<>();
		private final java.util.ArrayList<Pending> pending = new java.util.ArrayList<>();
		private int nPending;
		private long tick;
		/** The limiter's gain now (1: nothing taken off). */
		private float limit = 1.0f;
		/** The lowest gain a recent peak asked for, and for how many ticks more it holds (LIMIT_HOLD). */
		private float hold = 1.0f;
		private int holdFor;
		private final int holdFrames;
		/** The checks' only: no limiter at all, to show it changes nothing below LIMIT_OUT. */
		private boolean unlimited;
		/** The tick's estimate of the mix's peak, before the limiter and as it goes out. */
		private float estimate, limited;
		/** Its two parts: the mix's RMS (the louder ear's, with the echo) and the loudest voice's own peak. */
		private float rms, spike;
		/** The echo's tail (its power in an ear), ringing on from tick to tick, and what the tick sent it. */
		private float echoed, sent;

		/** The limiter for ticks of {@code dt} seconds (the hold, LIMIT_HOLD, rounded up to one at least). */
		public Limiter(float dt) {
			holdFrames = Math.max((int) Math.ceil(LIMIT_HOLD / dt), 1);
		}

		/** The tick begins, its voices going to {@code out}. */
		void begin(Audio.Voices out) {
			this.out = out;
			tick++;
			nPending = 0;
		}

		/**
		 * The mix's peak estimated with every voice at {@code l} of its gain, as the engine plays it (each voice held to
		 * 1): the echo's tail carried on from before ({@code carried}) and what this tick sends it ({@code into}, of the
		 * room's {@code energy}). Leaves its parts in {@link #rms}, {@link #spike} and {@link #sent}.
		 */
		private float estimateAt(float l, float carried, float into) {
			double left = 0.0, right = 0.0, s2 = 0.0, loudest = 0.0;
			for (int i = 0; i < nPending; i++) {
				Pending p = pending.get(i);
				Known k = known.get(p.voice);
				if (p.dropped || k == null) {
					continue;
				}
				float gain = Math.clamp(p.gain * l, 0.0f, 1.0f);
				float angle = (Math.clamp(p.pan, -1.0f, 1.0f) + 1.0f) * (float) Math.PI * 0.25f;
				double cl = Math.cos(angle), cr = Math.sin(angle);
				double q = gain * k.rms;
				left += q * q * cl * cl;
				right += q * q * cr * cr;
				double s = q * Math.clamp(p.send, 0.0f, 1.0f);
				s2 += s * s;
				loudest = Math.max(loudest, gain * k.peak * Math.max(cl, cr));
			}
			sent = (float) s2;
			rms = (float) Math.sqrt(Math.max(left, right) + carried + s2 * into);
			spike = (float) loudest;
			return (float) Math.hypot(NOISE_PEAK * rms, spike);
		}

		/** The tick's gains are all set: the estimate, the law, and every gain on to the engine. */
		void end(float dt, float ring, float scale) {
			// (the echo's tail as the room keeps it: what was sent before rings on, falling 60 dB over the ring)
			float fall = (float) Math.pow(10.0, -6.0 * dt / Math.max(ring, 0.05f));
			float carried = echoed * fall;
			float into = ECHO.energy(ring, scale) * (1.0f - fall);
			float peak = estimateAt(1.0f, carried, into);
			if (!Float.isFinite(peak)) {
				// (never a broken gain held for good)
				limit = 1.0f;
				hold = 1.0f;
				holdFor = 0;
				echoed = 0.0f;
				carried = 0.0f;
				peak = 0.0f;
			}
			estimate = peak;
			// (on the tick the mix would pass LIMIT_OUT, down to just LIMIT_OUT; held there while the peak lasts, then
			// back up slowly. The Rust's LIMIT / peak; here the gain that lands the estimate at LIMIT_OUT, found by halving,
			// as the engine's hold of each voice to 1 makes the estimate no straight line in it)
			float want = 1.0f;
			if (peak > LIMIT_OUT) {
				float lo = 0.0f, hi = 1.0f;
				for (int i = 0; i < 24; i++) {
					float mid = 0.5f * (lo + hi);
					if (estimateAt(mid, carried, into) > LIMIT_OUT) {
						hi = mid;
					} else {
						lo = mid;
					}
				}
				want = lo;
			}
			if (want <= hold || holdFor == 0) {
				hold = want;
				holdFor = holdFrames;
			} else {
				holdFor--;
			}
			if (hold < limit) {
				limit = hold;
			} else {
				limit += (hold - limit) * (1.0f - (float) Math.exp(-dt / LIMIT_RELEASE));
			}
			if (unlimited) {
				limit = 1.0f;
			}
			limited = estimateAt(limit, carried, into);
			echoed = carried + sent * into;
			for (int i = 0; i < nPending; i++) {
				Pending p = pending.get(i);
				if (!p.dropped) {
					out.set(p.voice, p.gain * limit, p.pitch, p.pan, p.air, p.send);
				}
			}
			nPending = 0;
			// (voices played to their end are never stopped: forgotten once a tick goes by without them)
			known.values().removeIf(k -> k.tick < tick - 1);
		}

		/** Every voice let go: nothing known, the gain back at 1. */
		void forget() {
			known.clear();
			echoed = 0.0f;
			nPending = 0;
			limit = 1.0f;
			hold = 1.0f;
			holdFor = 0;
			estimate = 0.0f;
			limited = 0.0f;
		}

		/** The limiter's gain now (1: nothing taken off). */
		public float limit() {
			return limit;
		}

		/** The tick's estimate of the mix's peak before the limiter. */
		public float estimate() {
			return estimate;
		}

		/** The estimate's parts this tick, as the mix goes out: {its RMS, the loudest voice's own peak}. */
		public float[] parts() {
			return new float[]{rms, spike};
		}

		/** The tick's estimate of the mix's peak as it goes out. */
		public float limited() {
			return limited;
		}

		/** The checks' only: no limiter at all. */
		public void unlimited(boolean unlimited) {
			this.unlimited = unlimited;
		}

		/** A recording's loudest sample (1, full scale, when not known: the estimate errs loud). */
		static float peakOf(Bank.Clip clip) {
			BankPeaks.Peak[] t = BankPeaks.PEAKS;
			if (clip.id >= 0 && clip.id < t.length && t[clip.id].name().equals(clip.name)) {
				return t[clip.id].peak();
			}
			return 1.0f;
		}

		static float rmsOf(Bank.Clip clip) {
			BankPeaks.Peak[] t = BankPeaks.PEAKS;
			if (clip.id >= 0 && clip.id < t.length && t[clip.id].name().equals(clip.name)) {
				return t[clip.id].rms();
			}
			return 1.0f;
		}

		@Override
		public long start(Bank.Clip clip, double at) {
			long v = out.start(clip, at);
			if (v != Audio.NONE) {
				known.put(v, new Known(peakOf(clip), rmsOf(clip), tick));
			}
			return v;
		}

		@Override
		public void set(long voice, float gain, float pitch, float pan, float air, float send) {
			Known k = known.get(voice);
			if (k == null) {
				// (not one of the tick's: straight on)
				out.set(voice, gain * limit, pitch, pan, air, send);
				return;
			}
			k.tick = tick;
			if (nPending == pending.size()) {
				pending.add(new Pending());
			}
			Pending p = pending.get(nPending++);
			p.voice = voice;
			p.gain = gain;
			p.pitch = pitch;
			p.pan = pan;
			p.air = air;
			p.send = send;
			p.dropped = false;
		}

		@Override
		public void stop(long voice) {
			for (int i = 0; i < nPending; i++) {
				Pending p = pending.get(i);
				if (p.voice == voice) {
					p.dropped = true;
				}
			}
			known.remove(voice);
			out.stop(voice);
		}

		@Override
		public boolean playing(long voice) {
			return out.playing(voice);
		}

		@Override
		public double heard(long voice) {
			return out.heard(voice);
		}

		@Override
		public void room(float scale, float ring, float dark, float pre) {
			out.room(scale, ring, dark, pre);
		}

		@Override
		public void stopAll() {
			forget();
			out.stopAll();
		}
	}

	// ---- the water's beds -------------------------------------------------------------------------------------------

	/** What a water bed plays at: its gain, where it is (-1 left .. 1 right) and the air's cutoff (Hz; 0 for none). */
	public static final class Wet {
		public final float gain;
		public final float pan;
		public final float air;

		public Wet(float gain, float pan, float air) {
			this.gain = gain;
			this.pan = pan;
			this.air = air;
		}

		@Override
		public String toString() {
			return String.format(java.util.Locale.ROOT, "Wet{gain %.3f, pan %.2f, air %.0f}", gain, pan, air);
		}
	}

	/** The water's beds as the scene has them (before the recordings' fade-in and flying). */
	public static final class WaterBeds {
		/** The block scan's brook, and its mountain stream on high open ground. */
		public Wet brook, stream;
		/**
		 * The block scan's running water under a roof of rock: a river running through a cave (the brook giving way to
		 * it, the further in the more).
		 */
		public Wet cave;
		/** The streams by their width: a small one babbling, a mid river rushing, a big river's roar. */
		public Wet babble, rush, roar;
		/** Falls near, far off, and big (by the fall's size, crossing at equal power from the other two). */
		public Wet fallsNear, fallsFar, fallsBig;
		public Wet shore;

		@Override
		public String toString() {
			return "WaterBeds{brook " + brook + ", stream " + stream + ", cave " + cave + ", babble " + babble + ", rush " + rush + ", roar "
					+ roar + ", falls near " + fallsNear + ", far " + fallsFar + ", big " + fallsBig + ", shore " + shore + "}";
		}
	}

	/**
	 * How bright running water so slow sounds (0 fast to 1 still): its beds' low-pass, 18 kHz fast to 3 kHz still, a
	 * stream at a walking pace still fairly bright (11 kHz half way).
	 */
	static float runningAir(float slow) {
		float s = Math.clamp(slow, 0.0f, 1.0f);
		return 18_000.0f * (float) Math.pow(3_000.0f / 18_000.0f, s * s);
	}

	private static Wet louder(Wet a, Wet b) {
		float gain = (float) Math.sqrt(a.gain * a.gain + b.gain * b.gain);
		Wet w = a.gain >= b.gain ? a : b;
		return new Wet(gain, w.pan, w.air);
	}

	/**
	 * The water's beds: the block scan's brook (a mountain stream on high ground), each stream bed by its level (the
	 * width's share is in it: rivers.rs) and dulled by how far off it is and how slow the water heard most runs, the
	 * falls near and far crossing to the big waterfall's bed by the fall's size, and the shore's lapping.
	 */
	public static WaterBeds waterBeds(Scene now) {
		float open = 1.0f - now.enclosed;
		float waterOpen = 0.35f + 0.65f * open;
		float brook = (float) Math.pow(now.brook, 1.25) * Gain.BROOK * waterOpen;
		float high = smooth(0.3f, 0.7f, now.howl);
		float under = smooth(0.4f, 0.9f, now.enclosed);
		float caved = (float) Math.pow(now.brook, 1.25) * Gain.CAVE_RIVER * under;
		brook = brook * (1.0f - under);
		// (and its rush: a river's body under the rock, by how much runs near and how near (Env.running), a roar under it
		// where much runs close: James, "the underground river has no rush")
		Wet caveRush = new Wet(Gain.RUSH * Gain.CAVE_RUSH * under * (float) Math.sqrt(smooth(0.02f, 0.6f, now.caveWater)), now.waterPan * 0.7f, 0.0f);
		Wet caveRoar = new Wet(Gain.ROAR * Gain.CAVE_ROAR * under * smooth(0.35f, 1.0f, now.caveWater), now.waterPan * 0.7f, air(0.6f));
		float bright = runningAir(now.streamSlow);
		float falls = (float) Math.pow(now.falls, 1.1) * Gain.FALLS * waterOpen;
		// (the near bed's splash for a loud fall, and for any fall close by: a cascade at hand splashes)
		float near = Math.max(smooth(0.25f, 0.7f, now.falls), Math.clamp(now.fallsClose, 0.0f, 1.0f));
		float big = Math.clamp(now.fallsBig, 0.0f, 1.0f);
		float other = (float) Math.sqrt(1.0f - big);
		big = (float) Math.sqrt(big);
		WaterBeds w = new WaterBeds();
		w.brook = new Wet(brook * (1.0f - high), now.waterPan, 0.0f);
		w.stream = new Wet(brook * high, now.waterPan, 0.0f);
		w.cave = new Wet(caved, now.waterPan, 0.0f);
		w.babble = stream(now.babble, Gain.BABBLE * waterOpen, now.babblePan, now.babbleFar, bright);
		w.rush = louder(stream(now.rush, Gain.RUSH * waterOpen, now.rushPan, now.rushFar, bright), caveRush);
		w.roar = louder(stream(now.river, Gain.ROAR * (0.4f + 0.6f * open), now.riverPan, now.riverFar, bright), caveRoar);
		w.fallsNear = new Wet(falls * near * other, now.fallsPan, 0.0f);
		w.fallsFar = new Wet(falls * (1.0f - near) * other, now.fallsPan, air(now.falls));
		w.fallsBig = new Wet(falls * big * Gain.FALLS_BIG / Gain.FALLS, now.fallsPan, air(Math.max(now.falls, near)));
		w.shore = new Wet(now.shore * Gain.SHORE * waterOpen, now.waterPan, air(Math.max(now.shore, 0.5f)));
		return w;
	}

	private static Wet stream(float level, float g, float pan, float far, float bright) {
		return new Wet(level * g, pan, Math.min(air(1.0f - far), bright));
	}

	/**
	 * Flying, how much of the place below is heard (1 on foot, fading with the height to none far above) and the treble
	 * it keeps (Hz; 0 on foot, none taken): dulled under the rush even low down. {below, dull}.
	 */
	static float[] aloft(Scene now) {
		float below = lerp(1.0f, (1.0f - now.aloft) * (1.0f - now.aloft), now.flight);
		float dull = now.flight > 0.01f ? lerp(18_000.0f, 900.0f, now.flight * (0.45f + 0.55f * now.aloft)) : 0.0f;
		return new float[]{below, dull};
	}

	/** A sound's treble cut ({@code Play.air}, 0 for none) with another cut on it. */
	static float dulled(float air, float dull) {
		if (air > 0.0f && dull > 0.0f) {
			return Math.min(air, dull);
		}
		if (dull > 0.0f) {
			return dull;
		}
		return air;
	}

	static float smooth(float a, float b, float x) {
		float t = Math.clamp((x - a) / (b - a), 0.0f, 1.0f);
		return t * t * (3.0f - 2.0f * t);
	}

	static float lerp(float a, float b, float t) {
		return a + (b - a) * t;
	}

	// ---- the synth --------------------------------------------------------------------------------------------------

	/** The scene as heard: it follows the scene given over a moment, so nothing steps. */
	private final Scene now;
	/** The scene given, to head for. */
	private Scene scene;
	private final Reverb echo = new Reverb();
	private final Sampled sampled = new Sampled();
	/** The limiter on the voices, for ticks of 50 ms (the client's: {@code ClientAudio}). */
	private final Limiter limiter = new Limiter(0.05f);
	/** The checks' only: no echo, the sounds as placed ({@code a_caves_drips_are_never_in_one_ear}). */
	private boolean dry;
	private boolean silent = true;

	public Synth() {
		now = new Scene();
		now.right = new float[]{1.0f, 0.0f};
		scene = now.copy();
	}

	/** The scene to head for from now on (the game's thread, before the tick's mix). */
	public void set(Scene scene) {
		this.scene = scene.copy();
	}

	/** The scene as heard now. */
	public Scene now() {
		return now;
	}

	/** The echo's room. */
	public Reverb echo() {
		return echo;
	}

	/** The geyser's bursts played so far (the checks). */
	public int bursts() {
		return sampled.bursts;
	}

	/** What the soft edge's estimate took off this tick, as a gain (the checks). */
	public float soft() {
		return sampled.soft;
	}

	/** The limiter (its gain, its estimates; the checks' {@code unlimited}). */
	public Limiter limiter() {
		return limiter;
	}

	/** The checks' only: no echo at all. */
	public void dry(boolean dry) {
		this.dry = dry;
	}

	private void follow(Scene to, float dt) {
		float k = 1.0f - (float) Math.exp(-dt / 0.35f);
		Scene n = now;
		// (a room first known is heard at once: not grown from nothing)
		if (n.roomSize <= 0.0f) {
			n.roomSize = to.roomSize;
			n.roomOpen = to.roomOpen;
			n.roomHard = to.roomHard;
		}
		n.wind += (to.wind - n.wind) * k;
		n.leaves += (to.leaves - n.leaves) * k;
		n.howl += (to.howl - n.howl) * k;
		n.enclosed += (to.enclosed - n.enclosed) * k;
		n.roomSize += (to.roomSize - n.roomSize) * k;
		n.roomOpen += (to.roomOpen - n.roomOpen) * k;
		n.roomHard += (to.roomHard - n.roomHard) * k;
		n.brook += (to.brook - n.brook) * k;
		n.falls += (to.falls - n.falls) * k;
		n.fallsBig += (to.fallsBig - n.fallsBig) * k;
		n.fallsClose += (to.fallsClose - n.fallsClose) * k;
		n.fallsPan += (to.fallsPan - n.fallsPan) * k;
		n.shore += (to.shore - n.shore) * k;
		n.waterPan += (to.waterPan - n.waterPan) * k;
		n.birds += (to.birds - n.birds) * k;
		n.crickets += (to.crickets - n.crickets) * k;
		n.cicadas += (to.cicadas - n.cicadas) * k;
		n.frogs += (to.frogs - n.frogs) * k;
		n.owls += (to.owls - n.owls) * k;
		n.drips += (to.drips - n.drips) * k;
		n.temp += (to.temp - n.temp) * k;
		n.dawn += (to.dawn - n.dawn) * k;
		n.dusk += (to.dusk - n.dusk) * k;
		n.babble += (to.babble - n.babble) * k;
		n.babblePan += (to.babblePan - n.babblePan) * k;
		n.babbleFar += (to.babbleFar - n.babbleFar) * k;
		n.rush += (to.rush - n.rush) * k;
		n.rushPan += (to.rushPan - n.rushPan) * k;
		n.rushFar += (to.rushFar - n.rushFar) * k;
		n.river += (to.river - n.river) * k;
		n.riverPan += (to.riverPan - n.riverPan) * k;
		n.riverFar += (to.riverFar - n.riverFar) * k;
		n.streamSlow += (to.streamSlow - n.streamSlow) * k;
		n.caveWater += (to.caveWater - n.caveWater) * k;
		n.surf += (to.surf - n.surf) * k;
		n.surfPan += (to.surfPan - n.surfPan) * k;
		n.stormSurf += (to.stormSurf - n.stormSurf) * k;
		n.stormPan += (to.stormPan - n.stormPan) * k;
		n.springs += (to.springs - n.springs) * k;
		n.springsPan += (to.springsPan - n.springsPan) * k;
		n.ventHiss += (to.ventHiss - n.ventHiss) * k;
		n.ventPan += (to.ventPan - n.ventPan) * k;
		n.slag += (to.slag - n.slag) * k;
		n.slagPan += (to.slagPan - n.slagPan) * k;
		n.geyserPan += (to.geyserPan - n.geyserPan) * k;
		n.creak += (to.creak - n.creak) * k;
		n.patterLeaves += (to.patterLeaves - n.patterLeaves) * k;
		n.patterRock += (to.patterRock - n.patterRock) * k;
		n.blizzard += (to.blizzard - n.blizzard) * k;
		n.flight += (to.flight - n.flight) * k;
		n.aloft += (to.aloft - n.aloft) * k;
		n.airspeed += (to.airspeed - n.airspeed) * k;
		// (quicker: a pause, a dive, a gust)
		float quick = 1.0f - (float) Math.exp(-dt / 0.08f);
		n.master += (to.master - n.master) * quick;
		n.underwater += (to.underwater - n.underwater) * quick;
		n.gust += (to.gust - n.gust) * quick;
		n.geyser += (to.geyser - n.geyser) * quick;
		n.ventBurst += (to.ventBurst - n.ventBurst) * quick;
		n.birdsong = to.birdsong;
		n.cave = to.cave;
		n.right = to.right.clone();
	}

	/** One tick of {@code dt} seconds: the scene followed, and every layer's voices started, set and let go on {@code out}. */
	@Override
	public void play(float dt, Audio.Voices out) {
		if (dt <= 0.0f) {
			return;
		}
		Scene to = scene;
		follow(to, dt);
		if (now.master < 0.0005f && to.master <= 0.0f) {
			// silent: nothing to work out, every voice let go
			if (!silent) {
				sampled.release(out);
				limiter.forget();
				echo.forget();
				silent = true;
			}
			return;
		}
		silent = false;
		// ---- the echo, the last low-pass, and the loudness of it all
		float wet = dry ? 0.0f : 0.12f + 0.55f * now.enclosed;
		echo.glide(Echoing.of(now), dt);
		echo.hand(out);
		float muffle = lerp(16_000.0f, 650.0f, now.underwater);
		float master = now.master * lerp(1.0f, 0.6f, now.underwater) * 1.6f;
		// ---- every layer: the recordings, through the limiter
		limiter.begin(out);
		sampled.block(now, dt, limiter, master, wet, muffle);
		float[] room = ECHO.ringOf(now);
		limiter.end(dt, room[0], room[1]);
	}
}
