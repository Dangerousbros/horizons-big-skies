package horizons.wilds.env;

/**
 * How far in under the land a place is, 0 under the open sky to 1 in a cave: water there is lit by the light that is
 * there (the game's, as its picture has it), not the sky's and the sun's (water.rs's map, the shaders' {@code cave_now};
 * the foam and the spray, motes.rs). Ports Horizon Wilds {@code mod/api/src/cave.rs}.
 */
public final class Cave {
	private Cave() {
	}

	/**
	 * The height of the top of column x z's highest ground (the sky-holding block), or {@link #UNKNOWN} where nothing
	 * is known of it ({@code None} in Rust: taken as open).
	 */
	@FunctionalInterface
	public interface Top {
		float top(int x, int z);
	}

	/** A {@link Top}'s "nothing known here" ({@code None}). */
	public static final float UNKNOWN = Float.NaN;

	/** How far round a place the land is looked at, in blocks. */
	public static final double REACH = 24.0;
	/** How far out along each way the land is looked at: close together near, where a wall's height matters most. */
	private static final double[] STEPS = {1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 6.5, 8.0, 10.0, 13.0, 16.0, 20.0, REACH};
	/** How many ways round it the land is looked at. */
	private static final int WAYS = 12;

	/**
	 * How far in under the land {@code at} is (a point, in blocks), 0 under the open sky to 1 in a cave. From how much
	 * of the sky's light would reach a flat surface there over the land round it: along each way, the steepest the
	 * land stands over it ({@code top}). Its own column isn't counted: water under a lily pad or a ledge's lip is lit
	 * from round it. Trees don't count (their leaves and logs aren't ground), so a stream under a wood is under the
	 * sky; a gorge open along its length is too, however deep. Down a shaft open to the sky, the less of the sky it
	 * sees, the more it is in a cave: at its foot fully, half way up half.
	 */
	public static float cave(Top top, double[] at) {
		double sky = 0.0;
		for (int w = 0; w < WAYS; w++) {
			// (turned off the block grid a little, so no way runs straight along a row of columns)
			double a = (w + 0.3) * (2.0 * Math.PI) / WAYS;
			double dx = Math.cos(a), dz = Math.sin(a);
			double rise = 0.0;
			for (double d : STEPS) {
				float h = top.top((int) Math.floor(at[0] + dx * d), (int) Math.floor(at[2] + dz * d));
				if (!Float.isNaN(h)) {
					rise = Math.max(rise, ((double) h - at[1]) / d);
				}
				if (rise > 12.0) {
					break;
				}
			}
			// (the light from the sky over a horizon standing `rise` high, on a flat surface: cos² of its angle)
			sky += 1.0 / (1.0 + rise * rise);
		}
		// (a gorge twenty deep and six wide still sees 0.14 of the sky, a shaft three wide half way down 0.07, its foot
		// 0.03: so its foot and the cave beside it are in a cave, its lip and any gorge open along its length aren't)
		float seen = (float) (sky / WAYS);
		return 1.0f - smoothstep(0.03f, 0.12f, seen);
	}

	private static float smoothstep(float a, float b, float x) {
		float t = Math.clamp((x - a) / (b - a), 0.0f, 1.0f);
		return t * t * (3.0f - 2.0f * t);
	}

	/**
	 * A column's cave (at its top) and its foot's (where it falls, the foot of the fall: else the same), as the
	 * shaders read them from one number ({@code cave_of}): each to 31 steps, the foot's times 32.
	 */
	public static float pack(float top, float foot) {
		return Math.round(Math.clamp(top, 0.0f, 1.0f) * 31.0f) + 32.0f * Math.round(Math.clamp(foot, 0.0f, 1.0f) * 31.0f);
	}

	/**
	 * A cave's pool under the land (water the map doesn't take for its own: under the rock, {@code water::covered_at}),
	 * its cave {@code cave} and its block's {@code y}: as {@link #pack}'s, and over 1024 its y (128 under the world's
	 * bottom and up).
	 */
	public static float packPool(float cave, int y) {
		return pack(cave, cave) + 1024.0f * Math.max(y + 128, 1);
	}

	/**
	 * A column of land with no cave's pool found under it, its cave {@code cave} and the y of its ground's top
	 * ({@code ground}: the y of the air over its top block): as {@link #pack}'s, and over 1024 its ground (512 on, so as
	 * never to be a pool's y). Water far under it (a lake, a river deep in a cave) is the cave's.
	 */
	public static float packGround(float cave, int ground) {
		return pack(cave, cave) + 1024.0f * (512 + Math.clamp(ground + 128, 0, 511));
	}

	/** {@link #pack} or {@link #packPool} undone: {top's, foot's}. */
	public static float[] unpack(float v) {
		float m = Math.max(v, 0.0f);
		float r = m - 1024.0f * (float) Math.floor(m / 1024.0f + 0.0001f);
		float foot = (float) Math.floor(r / 32.0f + 0.001f);
		return new float[] {(r - 32.0f * foot) / 31.0f, foot / 31.0f};
	}

	/** {@link #packPool}'s y, if it is one (else null). */
	public static Integer pool(float v) {
		int n = (int) Math.floor(Math.max(v, 0.0f) / 1024.0f + 0.0001f);
		return n > 0 && n < 512 ? n - 128 : null;
	}

	// ---- underground, for the sound: the land's own rock over the head, far enough in from the sky -----------------

	/**
	 * How many blocks of the land's own rock or soil, straight up over the head, make a cave's roof (James, RC2: "a
	 * certain amount of stone above the player"). One or two is a house dug into a bank, or a ledge.
	 */
	public static final int THICK = 4;

	// (the land's, unless it is cut, polished or laid: "stone" is in stone_bricks, "mud" in packed_mud)
	private static final String[] BUILT = {
			"brick", "polished", "slab", "stairs", "_wall", "smooth_stone", "smooth_sandstone", "smooth_red_sandstone",
			"smooth_quartz", "cut_", "chiseled", "tiles", "planks", "glass", "concrete", "wool", "pillar", "lamp", "door",
			"fence", "packed_mud", "redstone_block", "lodestone", "stonecutter", "grindstone", "button", "pressure_plate",
	};
	private static final String[] LAND = {
			"stone", "deepslate", "_ore", "terracotta", "dirt", "clay", "gravel", "sand", "tuff", "calcite", "granite",
			"diorite", "andesite", "netherrack", "basalt", "ice", "snow", "mud", "moss_block", "amethyst", "obsidian",
			"magma_block", "grass_block", "podzol", "mycelium", "nylium", "soul_soil", "bedrock", "raw_", "sculk",
			"infested", "glowstone", "dripstone",
	};

	/**
	 * Whether a block is the land's own (natural rock or soil: stone, deepslate, dirt, sand, ores, ice and the like),
	 * rather than built (planks, glass, bricks, anything polished or cut) or growing (leaves, logs). Only the land's own
	 * roofs a cave: a house's roof, a tree's crown, a glass dome never do.
	 */
	public static boolean natural(String name) {
		int colon = name.lastIndexOf(':');
		String path = colon >= 0 ? name.substring(colon + 1) : name;
		boolean land = false;
		for (String l : LAND) {
			if (path.contains(l)) {
				land = true;
				break;
			}
		}
		if (!land) {
			return false;
		}
		for (String b : BUILT) {
			if (path.contains(b)) {
				return false;
			}
		}
		return true;
	}

	/**
	 * One ray straight up from round the head: how much it roofs a cave, 0 to 1. {@code firstNatural}: the first
	 * block it met that holds the sky off is the land's own (a built one is a house's roof, whatever is over it; leaves
	 * and logs a tree's). {@code natural}: how many of the land's own blocks it met in all, the thicker the more a
	 * cave's ({@link #THICK}).
	 */
	public static float rayCover(boolean firstNatural, int natural) {
		if (!firstNatural) {
			return 0.0f;
		}
		return Math.clamp((natural - 1.0f) / (THICK - 1), 0.0f, 1.0f);
	}

	/**
	 * How much a place is someone's house rather than a cave (0 to 1), from {@code built} (the share of the walls,
	 * floor and roof round the head that are built: planks, glass, a door, a chest; not the land's own) and
	 * {@code fromOpen} (how far in from the open it is, {@link #fromOpen}). James, RC2: no cave's sound "inside a house
	 * carved into a mountain". Near the open only: a mineshaft's or a dungeon's walls are built too, but far under the
	 * land they are a cave's.
	 */
	public static float house(float built, double fromOpen) {
		return smoothstep(0.1f, 0.3f, built) * (1.0f - smoothstep(12.0f, 20.0f, (float) fromOpen));
	}

	/**
	 * Underground for the sound, from {@code sky} ({@link #cave}: how little sky the head sees over the land round
	 * it), {@code cover} (the rays' {@link #rayCover}, weighed: how much of the land's own rock is over it) and
	 * {@code house} ({@link #house}): {under, enclosed}. Under needs thick rock of the land's own over the head, the
	 * sky far off, and no house round it: so under trees, in a house, in a house dug into a hillside, the head is on
	 * the surface. A skylight or a pit's foot leaves most rays roofed, so a cave by one is still a cave (RC4). Enclosed
	 * (the cave's own sound, its echo, its drips) is the rock over the head, as far in under the land as it is, and
	 * never a house's.
	 */
	public static float[] underground(float sky, float cover, float house) {
		float home = 1.0f - house;
		float under = sky * smoothstep(0.3f, 0.7f, cover) * home;
		float enclosed = Math.max(cover * smoothstep(0.0f, 0.5f, sky) * home, under);
		return new float[] {under, enclosed};
	}

	/**
	 * How far in {@code at} is from the open (blocks, up to {@link #REACH}): along the ways round it, the nearest place
	 * where the land ({@code top}, as {@link #cave}'s) stands no higher than the head, so the head's height there is out
	 * under the sky: a cave's mouth, a dug house's door, a pit's floor. Its own column isn't counted.
	 */
	public static double fromOpen(Top top, double[] at) {
		double near = REACH;
		for (int w = 0; w < WAYS; w++) {
			double a = (w + 0.3) * (2.0 * Math.PI) / WAYS;
			double dx = Math.cos(a), dz = Math.sin(a);
			for (double d : STEPS) {
				if (!(d < near)) {
					break;
				}
				float h = top.top((int) Math.floor(at[0] + dx * d), (int) Math.floor(at[2] + dz * d));
				boolean open = Float.isNaN(h) || (double) h <= at[1] + 1.0;
				if (open) {
					near = d;
					break;
				}
			}
		}
		return near;
	}

	/** {@link #packGround}'s ground, if it is one (else null). */
	public static Integer ground(float v) {
		int n = (int) Math.floor(Math.max(v, 0.0f) / 1024.0f + 0.0001f);
		return n >= 512 ? n - 512 - 128 : null;
	}
}
