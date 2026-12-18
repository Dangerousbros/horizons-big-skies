package horizons.wilds.motes;

import horizons.wilds.WindMath;
import horizons.wilds.env.Env;
import horizons.wilds.scan.Scan;
import java.util.ArrayList;
import java.util.List;

/**
 * Leaves torn off the trees and carried downwind, fluttering and lifted in the gusts (the leaves of "Wind in plants"):
 * the mod's own, drawn with the game's own leaf sprites ({@code particle/leaf_*}, {@code cherry_*},
 * {@code pale_oak_*}, the poplars': the sheet's leaf cells, {@code SpriteSheet}), tinted as the game tints them. They
 * ride the air of {@link WindMath.Air}, the same field of gusts the plants sway in.
 *
 * <p>Ports the leaves half of Horizon Wilds {@code mod/api/src/wind.rs} ({@code Leaf}, {@code Source},
 * {@code Falling}, {@code Leaves}, {@code Breeze}); its air and gust field are {@link WindMath} and
 * {@code horizons.wilds.Wind}. The class is the Rust's {@code Leaves}; {@link Breeze} is lib.rs's keeper of it. The
 * game's leaf sprites for the sheet ({@code Breeze::read_art}) are read by the client's {@code SpriteSheet}.
 *
 * <p>Nothing here touches the game.
 */
public final class Leaves {
	/** Which leaves a tree sheds (the game's own falling leaves, by block). */
	public enum Leaf {
		/** Not a leaf that falls (spruce, or not leaves). */
		NONE,
		/** A green leaf tinted as the block is (the biome's foliage, birch's, azalea's). */
		TINTED,
		/** Cherry petals. */
		CHERRY,
		PALE_OAK,
		RED_POPLAR,
		ORANGE_POPLAR,
		YELLOW_POPLAR;

		/** What a leaf block sheds, by its name ({@code minecraft:oak_leaves}). */
		public static Leaf of(String name) {
			int colon = name.lastIndexOf(':');
			String path = colon >= 0 ? name.substring(colon + 1) : name;
			return switch (path) {
				case "oak_leaves", "birch_leaves", "jungle_leaves", "acacia_leaves", "dark_oak_leaves", "mangrove_leaves",
						"azalea_leaves", "flowering_azalea_leaves" -> TINTED;
				case "cherry_leaves" -> CHERRY;
				case "pale_oak_leaves" -> PALE_OAK;
				case "red_poplar_leaves" -> RED_POPLAR;
				case "orange_poplar_leaves" -> ORANGE_POPLAR;
				case "yellow_poplar_leaves" -> YELLOW_POPLAR;
				default -> NONE;
			};
		}

		static Leaf fromU8(int v) {
			return v >= 1 && v <= 6 ? values()[v] : NONE;
		}

		/** How readily it lets go, against the game's own chances (cherry sheds ten times an oak's). */
		float shedding() {
			return switch (this) {
				case NONE -> 0.0f;
				case CHERRY -> 4.0f;
				case PALE_OAK -> 1.5f;
				default -> 1.0f;
			};
		}

		/** Its first cell of the motes' sheet ({@link Sprites.Leaf}), and how many. */
		float[] cells() {
			return switch (this) {
				case NONE, TINTED -> new float[] {Sprites.Leaf.TINTED, Sprites.Leaf.TINTED_N};
				case CHERRY -> new float[] {Sprites.Leaf.CHERRY, Sprites.Leaf.CHERRY_N};
				case PALE_OAK -> new float[] {Sprites.Leaf.PALE_OAK, 1};
				case RED_POPLAR -> new float[] {Sprites.Leaf.RED_POPLAR, 1};
				case ORANGE_POPLAR -> new float[] {Sprites.Leaf.ORANGE_POPLAR, 1};
				case YELLOW_POPLAR -> new float[] {Sprites.Leaf.YELLOW_POPLAR, 1};
			};
		}
	}

	/** Where leaves may let go: open air under a leaf block, with its kind ({@code Leaf.ordinal()}) and its tint (0xRRGGBB, for {@code TINTED}). */
	public record Source(int[] at, int leaf, int tint) {
	}

	private static final class Falling {
		double[] pos;
		float[] vel;
		float age;
		float life;
		/** Lying on the ground since (seconds of its age), or not yet (NaN). */
		float landed = Float.NaN;
		Leaf leaf;
		float cell;
		float[] color;
		float size;
		/** Its turn in the picture, how fast it turns, and the phase and rate of its flutter (it turns edge on and back). */
		float roll;
		float spin;
		float flip;
		float flipRate;
		float seed;

		boolean isLanded() {
			return !Float.isNaN(landed);
		}
	}

	/** The most leaves in the air (and lying) at once. */
	public static final int MAX_LEAVES = 420;
	static final float RADIUS = 40.0f;

	private final List<Falling> list = new ArrayList<>(MAX_LEAVES);
	private int rng = 0x1EAF_5EED;
	private float owed;

	public Leaves() {
	}

	public int len() {
		return list.size();
	}

	public void clear() {
		list.clear();
		owed = 0.0f;
	}

	private float unit() {
		rng ^= rng << 13;
		rng ^= rng >>> 17;
		rng ^= rng << 5;
		return (float) (rng >>> 8) / 16_777_216.0f;
	}

	/**
	 * How many leaves a second let go from {@code sources} leaf undersides (each standing for many) in this air: a few
	 * in still air (the game's own leaves fall then, and these barely add to them), more and more as the wind rises,
	 * and in bursts as the gusts strike.
	 */
	public static float rate(WindMath.Air air, int sources) {
		float s = air.strength();
		return sources * (0.004f + 0.32f * (float) Math.pow(Env.smoothstep(0.1f, 0.9f, s), 1.4f) * (0.5f + 0.9f * air.gust()));
	}

	/**
	 * A step of {@code dt} seconds round the camera {@code eye}: leaves let go from {@code sources}, ride the air and
	 * land. {@code amount} is the motes' setting.
	 */
	public void step(float dt, double[] eye, WindMath.Air air, List<Source> sources, float amount, Motes.Terrain terrain) {
		dt = Math.clamp(dt, 0.0f, 0.1f);
		float s = air.strength();
		int kept = 0;
		for (int i = 0; i < list.size(); i++) {
			Falling f = list.get(i);
			if (fall(f, dt, eye, air, s, terrain)) {
				list.set(kept++, f);
			}
		}
		list.subList(kept, list.size()).clear();

		int cap = (int) (MAX_LEAVES * Math.clamp(amount, 0.0f, 1.5f) / 1.5f);
		if (sources.isEmpty() || cap == 0) {
			owed = 0.0f;
			return;
		}
		owed += rate(air, sources.size()) * Math.clamp(amount, 0.0f, 2.0f) * dt;
		int tries = 0;
		while (owed >= 1.0f && tries < 32) {
			tries++;
			owed -= 1.0f;
			if (list.size() >= cap) {
				continue;
			}
			Source src = sources.get((int) (unit() * sources.size()) % sources.size());
			Leaf leaf = Leaf.fromU8(src.leaf());
			if (leaf == Leaf.NONE) {
				continue;
			}
			// (each kind as readily as it lets go; and where a gust is, now, more)
			double x = src.at()[0] + (double) unit(), y = src.at()[1] + 0.95, z = src.at()[2] + (double) unit();
			float here = air.gustAt(x, z);
			float keep = leaf.shedding() / 4.0f * (0.35f + 0.65f * Math.min(here + 1.0f - Env.smoothstep(0.1f, 0.5f, s), 1.0f));
			if (unit() > Math.min(keep, 1.0f)) {
				continue;
			}
			if ((x - eye[0]) * (x - eye[0]) + (y - eye[1]) * (y - eye[1]) + (z - eye[2]) * (z - eye[2]) > (double) (RADIUS * RADIUS)) {
				continue;
			}
			float[] cells = leaf.cells();
			int n = (int) cells[1];
			float cell = cells[0] + Math.min((float) Math.floor(unit() * n), n - 1.0f);
			float[] color;
			if (leaf == Leaf.TINTED) {
				int c = src.tint();
				color = new float[] {((c >> 16) & 255) / 255.0f, ((c >> 8) & 255) / 255.0f, (c & 255) / 255.0f};
			} else {
				color = new float[] {1.0f, 1.0f, 1.0f};
			}
			// the game's own sizes: a cherry petal a little smaller, the rest 0.1 or 0.15 blocks
			float size = leaf == Leaf.CHERRY ? 0.1f : unit() < 0.5f ? 0.12f : 0.17f;
			float seed = unit();
			float spin = (unit() < 0.5f ? -1.0f : 1.0f) * (0.5f + 1.5f * unit());
			float flipRate = 2.2f + 2.5f * unit();
			float roll = unit() * Motes.TAU;
			float life = 9.0f + 7.0f * unit();
			Falling f = new Falling();
			f.pos = new double[] {x, y - 0.02, z};
			f.vel = new float[] {0.0f, -0.2f, 0.0f};
			f.life = life;
			f.leaf = leaf;
			f.cell = cell;
			f.color = color;
			f.size = size;
			f.roll = roll;
			f.spin = spin;
			f.flip = seed * 6.0f;
			f.flipRate = flipRate;
			f.seed = seed;
			list.add(f);
		}
		owed = Math.min(owed, 4.0f);
	}

	/** One leaf's step: whether it is kept. */
	private static boolean fall(Falling f, float dt, double[] eye, WindMath.Air air, float s, Motes.Terrain terrain) {
		f.age += dt;
		if (f.isLanded()) {
			// (lying: turned over by a strong gust now and then, else still, fading)
			return !(f.age - f.landed > 3.0f + 3.0f * f.seed);
		}
		float[] wind = air.velocityAt(f.pos[0], f.pos[1], f.pos[2]);
		// a leaf falls slowly (it glides as a plate), swinging side to side as it falls; in still air nearly straight
		// down
		float t = f.age;
		float swing = Motes.sin(t * f.flipRate * 0.5f + f.seed * 6.0f);
		float[] across = {-air.dirZ(), air.dirX()};
		float calm = 1.0f - Env.smoothstep(0.05f, 0.35f, s);
		float[] wander = {Motes.cos(f.seed * 13.0f), Motes.sin(f.seed * 13.0f)};
		float sway = 0.28f + 0.5f * s;
		float[] side = {
				across[0] * swing * sway * (1.0f - calm) + wander[0] * swing * 0.22f * calm,
				across[1] * swing * sway * (1.0f - calm) + wander[1] * swing * 0.22f * calm,
		};
		// (it rides the air at most at the air's own speed, and catches up with it over a second or so)
		// (and a leaf in a strong gust is held up by it, as a plate is in fast air: it sinks the slower)
		float held = 1.0f - 0.6f * s * air.gustAt(f.pos[0], f.pos[2]);
		float fall = (0.95f + 0.35f * f.seed - 0.25f * Math.abs(swing)) * held;
		float[] target = {wind[0] + side[0], wind[1] - fall, wind[2] + side[1]};
		float k = Math.min(dt * (f.leaf == Leaf.CHERRY ? 2.4f : 1.7f), 1.0f);
		for (int i = 0; i < 3; i++) {
			f.vel[i] += (target[i] - f.vel[i]) * k;
		}
		f.roll += f.spin * dt * (1.0f + 2.0f * s);
		f.flip += f.flipRate * dt * (1.0f + 1.5f * s);
		for (int i = 0; i < 3; i++) {
			f.pos[i] += f.vel[i] * dt;
		}
		// landing on the ground (or the water)
		Motes.Column col = terrain.column((int) Math.floor(f.pos[0]), (int) Math.floor(f.pos[2]));
		if (col != null) {
			double top = col.groundTop() + 1.0;
			if (f.pos[1] <= top + 0.02 && f.pos[1] > top - 1.5) {
				f.pos[1] = top + 0.02;
				f.landed = f.age;
				f.vel = new float[3];
			}
		}
		float dx = (float) (f.pos[0] - eye[0]), dy = (float) (f.pos[1] - eye[1]), dz = (float) (f.pos[2] - eye[2]);
		return f.age < f.life && dx * dx + dy * dy + dz * dz < (RADIUS + 6.0f) * (RADIUS + 6.0f);
	}

	/** The leaves as sprites, added to {@code out}. */
	public void draw(double[] eye, List<Motes.Drawn> out) {
		for (Falling f : list) {
			float dx = (float) (f.pos[0] - eye[0]), dy = (float) (f.pos[1] - eye[1]), dz = (float) (f.pos[2] - eye[2]);
			float dist = (float) Math.sqrt(dx * dx + dy * dy + dz * dz);
			float far = 1.0f - Math.clamp((dist - RADIUS * 0.7f) / (RADIUS * 0.3f), 0.0f, 1.0f);
			float near = Env.smoothstep(0.3f, 0.9f, dist);
			float fadeIn = Math.min(f.age / 0.25f, 1.0f);
			float fadeOut = f.isLanded()
					? 1.0f - Env.smoothstep(2.0f + 3.0f * f.seed, 3.0f + 3.0f * f.seed, f.age - f.landed)
					: Math.clamp((f.life - f.age) / 1.0f, 0.0f, 1.0f);
			float alpha = fadeIn * fadeOut * far * near;
			if (alpha <= 0.01f) {
				continue;
			}
			// (fluttering: seen edge on and back, never quite to nothing; landed, lying flat on the ground)
			float flat = f.isLanded() ? 1.0f : -(0.25f + 0.75f * Math.abs(Motes.cos(f.flip)));
			out.add(new Motes.Drawn(f.pos.clone(), f.size, f.cell, new float[] {f.color[0], f.color[1], f.color[2], alpha},
					Motes.Light.LEAF, f.roll, flat));
		}
	}

	/** A leaf in the air: where it is, and how fast it goes. */
	public record Airborne(double[] pos, float[] vel) {
	}

	/** The leaves in the air (for the checks). */
	public List<Airborne> airborne() {
		List<Airborne> out = new ArrayList<>();
		for (Falling f : list) {
			if (!f.isLanded()) {
				out.add(new Airborne(f.pos.clone(), f.vel.clone()));
			}
		}
		return out;
	}

	// ---- the whole of it, as lib.rs keeps it

	/**
	 * The wind in plants as the mod keeps it from frame to frame: the leaves in the air, how far the gusts have
	 * travelled, what each block state sheds (wind.rs {@code Breeze}).
	 */
	public static final class Breeze {
		public final Leaves leaves = new Leaves();
		public float travel;
		/** Big Skies' wind is the wind (else the game's weather says how hard it blows). */
		public boolean sky;
		/** Each block state's leaf ({@code Leaf.ordinal()}) and the colour it is tinted whatever the biome (0: the biome's). */
		private int[] leafOf = new int[0];
		private int[] fixedOf = new int[0];
		private final List<Source> sources = new ArrayList<>();
		/** Seconds until the sources are gathered again. */
		private float gatherIn;

		/** A block state's id and its block's name ({@code minecraft:oak_leaves}). */
		public record Named(int id, String name) {
		}

		/** What each block state sheds, from its name ({@code names}: state id and block name, {@code len} states in all). */
		public void readBlocks(int len, Iterable<Named> names) {
			leafOf = new int[len];
			fixedOf = new int[len];
			for (Named n : names) {
				Leaf leaf = Leaf.of(n.name());
				int colon = n.name().lastIndexOf(':');
				String path = colon >= 0 ? n.name().substring(colon + 1) : n.name();
				int fixed = switch (path) {
					case "birch_leaves" -> 0x80_A7_55;
					case "azalea_leaves", "flowering_azalea_leaves" -> 0x70_92_2D;
					default -> 0;
				};
				if (n.id() >= 0 && n.id() < len) {
					leafOf[n.id()] = leaf.ordinal();
					fixedOf[n.id()] = fixed;
				}
			}
		}

		/** Whether {@link #readBlocks} has been told the block states. */
		public boolean hasBlocks() {
			return leafOf.length > 0;
		}

		public void clear() {
			leaves.clear();
			sources.clear();
			gatherIn = 0.0f;
		}

		/** The air this frame, the gusts moved on by {@code dt}, {@code seconds} the frame's clock. */
		public WindMath.Air air(Env env, float dt, float seconds) {
			WindMath.Air air = WindMath.Air.of(env, sky);
			travel = (travel + WindMath.gustSpeed(air.strength()) * dt) % WindMath.TRAVEL_WRAP;
			return air.at(travel, seconds);
		}

		/** A step of the leaves round {@code eye}: from the leaves of {@code chunks} (the scan's), gathered again twice a second. */
		public void step(float dt, double[] eye, WindMath.Air air, float amount, Iterable<Scan.ChunkInfo> chunks, Motes.Terrain terrain) {
			gatherIn -= dt;
			if (gatherIn <= 0.0f) {
				gatherIn = 0.5f;
				sources.clear();
				int cx = (int) Math.floor(eye[0]) >> 4, cz = (int) Math.floor(eye[2]) >> 4;
				for (Scan.ChunkInfo info : chunks) {
					if (Math.abs(info.pos[0] - cx) > 2 || Math.abs(info.pos[1] - cz) > 2) {
						continue;
					}
					for (Scan.WindLeaf w : info.windLeaves) {
						int[] at = w.pos();
						// (none from leaves under the land: an azalea's in a lush cave, out of the wind)
						Motes.Column c = terrain.column(at[0], at[2]);
						if (c != null && c.groundTop() > at[1] + 1) {
							continue;
						}
						int state = w.state();
						int leaf = state >= 0 && state < leafOf.length ? leafOf[state] : 0;
						int fixed = state >= 0 && state < fixedOf.length ? fixedOf[state] : 0;
						if (leaf != Leaf.NONE.ordinal()) {
							sources.add(new Source(at, leaf, fixed != 0 ? fixed : w.foliage()));
						}
					}
				}
			}
			leaves.step(dt, eye, air, sources, amount, terrain);
		}

		/** The sources gathered last (for the checks and the gametest). */
		public int sources() {
			return sources.size();
		}
	}
}
