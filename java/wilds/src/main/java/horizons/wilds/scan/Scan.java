package horizons.wilds.scan;

import horizons.wilds.env.Habitat;
import horizons.wilds.env.Habitat.Ground;
import horizons.wilds.env.Habitat.Tint;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * Reading the land: one pass down every column of a chunk finds where the undergrowth stands, where leaves hang over
 * open air, where water meets a bank, and how high the ground and the canopy are. It runs on a worker thread over a
 * snapshot of the client's chunks, so the game's own thread never waits for it. Ports Horizon Wilds
 * {@code mod/api/src/scan.rs}.
 *
 * <p>Nothing here touches the game: the world is an interface ({@link World}) and the blocks are classes
 * ({@link Class}), so it is tested without it. A block state is its id (Minecraft's {@code Block.getId}); a table of
 * classes is a {@code byte[]} by state id, each a u8 (read it masked, {@code & 0xFF}).
 */
public final class Scan {
	private Scan() {
	}

	/** What a block is, as far as the wilds care ({@code scan::class}). Each is a u8. */
	public static final class Class {
		private Class() {
		}

		public static final int AIR = 0;
		public static final int WATER = 1;
		/** Water that runs (a brook, a fall). */
		public static final int FLOWING = 2;
		public static final int LAVA = 3;
		/** Leaves tinted with the biome's foliage colour. */
		public static final int LEAVES = 4;
		public static final int LEAVES_SPRUCE = 5;
		public static final int LEAVES_BIRCH = 6;
		/** Leaves with a colour or particles of their own (cherry, azalea, pale oak). */
		public static final int LEAVES_OTHER = 7;
		public static final int LOG = 8;
		/** Anything without collision that isn't a flower: grass, ferns, a layer of snow, torches. */
		public static final int PLANT = 9;
		public static final int FLOWER = 10;
		public static final int SOLID = 11;
		/**
		 * An aged (exposed, weathered or oxidized) waxed copper grate: with magma under it and air over it, a copper
		 * cave's steam vent (Ranges' deep caves, machine.rs; a trial chamber's grates are unaged, under tuff). Solid.
		 */
		public static final int GRATE = 12;
		public static final int MAGMA = 13;
		/** A ground a plant can stand on: {@code GROUND + Ground.ordinal()}. */
		public static final int GROUND = 16;

		public static boolean isLeaves(int c) {
			return c >= LEAVES && c <= LEAVES_OTHER;
		}

		public static boolean isWater(int c) {
			return c == WATER || c == FLOWING;
		}

		/** It holds the sky off: neither air nor something growing. */
		public static boolean isGround(int c) {
			return c >= SOLID || isWater(c) || c == LAVA;
		}

		/** The class in words, for {@code /wilds waves status}. */
		public static String label(int c) {
			return switch (c) {
				case AIR -> "air";
				case WATER -> "still water";
				case FLOWING -> "running water";
				case LAVA -> "lava";
				case LEAVES, LEAVES_SPRUCE, LEAVES_BIRCH, LEAVES_OTHER -> "leaves";
				case LOG -> "log";
				case PLANT -> "plant";
				case FLOWER -> "flower";
				case SOLID -> "solid";
				case GRATE -> "aged waxed copper grate";
				case MAGMA -> "magma";
				default -> c >= GROUND ? "ground (" + Ground.fromIndex(c - GROUND) + ")" : "class " + c;
			};
		}
	}

	/**
	 * The class of a block state from what the game says of it: its name ({@code minecraft:oak_leaves}), whether it is
	 * air, the water in it ({@code TRUE} for a source, {@code FALSE} running, null none), whether it is lava, and
	 * whether anything can collide with it.
	 */
	public static int classify(String name, boolean air, Boolean water, boolean lava, boolean collides) {
		return classifyWhy(name, air, water, lava, collides).cls();
	}

	/** A class, and why the block has it. */
	public record Why(int cls, String why) {
	}

	private static final String[] FLOWERS = {
			"dandelion", "poppy", "blue_orchid", "allium", "azure_bluet", "oxeye_daisy", "cornflower", "lily_of_the_valley",
			"sunflower", "lilac", "rose_bush", "peony", "torchflower", "pink_petals", "wildflowers", "open_eyeblossom",
			"cactus_flower",
	};

	/** {@link #classify}, and why the block has that class (for {@code /wilds waves status}). */
	public static Why classifyWhy(String name, boolean air, Boolean water, boolean lava, boolean collides) {
		if (air) {
			return new Why(Class.AIR, "air");
		}
		int colon = name.lastIndexOf(':');
		String path = colon >= 0 ? name.substring(colon + 1) : name;
		if (lava) {
			return new Why(Class.LAVA, "lava");
		}
		if (water != null) {
			int cls = water ? Class.WATER : Class.FLOWING;
			// Water itself, whatever the game says of its collision: a liquid's is contextual (a strider stands on lava,
			// a boat rests on water), so the game counts every water state as one that may collide.
			if (path.equals("water") || path.equals("bubble_column")) {
				return new Why(cls, "water itself");
			}
			// (seagrass and kelp are their water; so is a waterlogged stair, slab, fence or wreck's timber to the water:
			// the game draws its water's surface in it, level with the water round it. The soundscape hears a
			// waterlogged block as its own block: lib.rs heard_classes_of)
			if (!collides) {
				return new Why(cls, "water fills it and nothing collides with it (seagrass, kelp)");
			}
			return new Why(cls, "waterlogged: the game's water fills it");
		}
		if (path.endsWith("_leaves")) {
			int cls = switch (path) {
				case "spruce_leaves" -> Class.LEAVES_SPRUCE;
				case "birch_leaves" -> Class.LEAVES_BIRCH;
				case "cherry_leaves", "azalea_leaves", "flowering_azalea_leaves", "pale_oak_leaves" -> Class.LEAVES_OTHER;
				default -> Class.LEAVES;
			};
			return new Why(cls, "named leaves");
		}
		if (path.endsWith("_log") || path.endsWith("_wood") || path.endsWith("_stem") || path.equals("mangrove_roots")) {
			return new Why(Class.LOG, "named a log, wood or stem");
		}
		if (!collides) {
			return Arrays.asList(FLOWERS).contains(path) || path.endsWith("_tulip")
					? new Why(Class.FLOWER, "nothing collides with it, and it is a flower")
					: new Why(Class.PLANT, "nothing collides with it");
		}
		if (path.equals("waxed_exposed_copper_grate") || path.equals("waxed_weathered_copper_grate")
				|| path.equals("waxed_oxidized_copper_grate")) {
			return new Why(Class.GRATE, "an aged waxed copper grate (a steam vent's, over magma)");
		}
		if (path.equals("magma_block")) {
			return new Why(Class.MAGMA, "magma");
		}
		Ground ground = switch (path) {
			case "grass_block" -> Ground.GRASS;
			case "dirt", "coarse_dirt", "rooted_dirt" -> Ground.DIRT;
			case "podzol" -> Ground.PODZOL;
			case "sand" -> Ground.SAND;
			case "red_sand" -> Ground.RED_SAND;
			case "moss_block" -> Ground.MOSS;
			case "mud" -> Ground.MUD;
			case "mycelium" -> Ground.MYCELIUM;
			case "snow_block", "powder_snow" -> Ground.SNOW;
			case "stone", "andesite", "diorite", "granite", "deepslate", "tuff", "calcite" -> Ground.STONE;
			case "gravel" -> Ground.GRAVEL;
			default -> null;
		};
		if (ground == null) {
			return new Why(Class.SOLID, "it may collide, and is none of the grounds");
		}
		return new Why(Class.GROUND + ground.ordinal(), "a ground plants stand on");
	}

	/** The world a scan reads: a snapshot of the client's chunks. Read from a worker thread. */
	public interface World {
		/** The block state at x y z, as an index into the classes (Minecraft's block state id; 0 is air). */
		int block(int x, int y, int z);

		/** The biome at x y z, as an id (the biome registry's), or {@link #NO_BIOME} where none is known. */
		int biome(int x, int y, int z);

		/** One above the highest block of the column's chunk that may not be air. */
		int top(int x, int z);

		/** The world's lowest y. */
		int bottom();

		/** {@code World::biome}'s {@code None}. */
		int NO_BIOME = -1;

		default int block(int[] pos) {
			return block(pos[0], pos[1], pos[2]);
		}

		default int biome(int[] pos) {
			return biome(pos[0], pos[1], pos[2]);
		}

		default int top(int[] column) {
			return top(column[0], column[1]);
		}
	}

	/** The class of a block state by a table ({@code classes.get(id).unwrap_or(SOLID)}). */
	public static int classOf(byte[] classes, int state) {
		return state >= 0 && state < classes.length ? classes[state] & 0xFF : Class.SOLID;
	}

	/**
	 * One column as {@link #scanChunk} reads its ground: the top block that holds the sky off, and under water the
	 * bed: the first block under the water that is neither water nor air (null on land, or past the world's bottom),
	 * and its class.
	 */
	public record ColumnRead(int groundTop, int ground, boolean water, boolean flowing, Integer bed, int bedGround) {
	}

	/**
	 * Column x z read on its own, as {@link #scanChunk} reads it: null where its chunk is all air or isn't loaded (its
	 * top is the world's bottom), or nothing in it holds the sky off.
	 */
	public static ColumnRead columnAt(World world, byte[] classes, int x, int z) {
		int bottom = world.bottom(), top = world.top(x, z);
		for (int y = top - 1; y >= bottom; y--) {
			int c = classOf(classes, world.block(x, y, z));
			if (Class.isGround(c)) {
				boolean water = Class.isWater(c);
				Integer bed = null;
				int bedGround = Class.SOLID;
				if (water) {
					for (int below = y - 1; below >= bottom; below--) {
						int b = classOf(classes, world.block(x, below, z));
						if (b != Class.AIR && !Class.isWater(b)) {
							bed = below;
							bedGround = b;
							break;
						}
					}
				}
				return new ColumnRead(y, c, water, c == Class.FLOWING, bed, bedGround);
			}
		}
		return null;
	}

	/** {@link #columnAt} with the column as {@code [x, z]}. */
	public static ColumnRead columnAt(World world, byte[] classes, int[] column) {
		return columnAt(world, classes, column[0], column[1]);
	}

	/** A biome as a scan needs it: its habitat, and the colours (0xRRGGBB) the terrain is tinted there. */
	public record BiomeFacts(Habitat habitat, int grass, int foliage) {
	}

	/** Each biome's facts, by its id and the column ({@code &mut dyn FnMut(u16, [i32; 2]) -> BiomeFacts}). */
	@FunctionalInterface
	public interface Biomes {
		BiomeFacts facts(int biome, int x, int z);
	}

	/** A plant of the undergrowth, where the scan put it. */
	public static final class Flora {
		/** The block it stands in (the air above its ground). */
		public final int[] pos;
		public final int species;
		public final int ground;
		/** Under a cave's roof. */
		public final boolean roofed;
		/** The plant's own tint, and its ground's (white for ground that takes none), 0xRRGGBB. */
		public int tint;
		public int groundTint;
		/** Kept when {@code roll} is under the cover's density times the player's setting. */
		public final float roll;
		public final float density;
		public final int seed;

		public Flora(int[] pos, int species, int ground, boolean roofed, int tint, int groundTint, float roll, float density, int seed) {
			this.pos = pos;
			this.species = species;
			this.ground = ground;
			this.roofed = roofed;
			this.tint = tint;
			this.groundTint = groundTint;
			this.roll = roll;
			this.density = density;
			this.seed = seed;
		}

		@Override
		public boolean equals(Object o) {
			return o instanceof Flora f && Arrays.equals(f.pos, pos) && f.species == species && f.ground == ground
					&& f.roofed == roofed && f.tint == tint && f.groundTint == groundTint && f.roll == roll
					&& f.density == density && f.seed == seed;
		}

		@Override
		public int hashCode() {
			return Arrays.hashCode(pos) * 31 + species * 7 + seed;
		}

		@Override
		public String toString() {
			return "Flora" + Arrays.toString(pos) + " species " + species;
		}
	}

	/** Open air under leaves, with the leaves' colour: where a leaf lets go or a drop falls. */
	public record LeafSpot(int[] pos, int tint) {
	}

	/** The open air under any leaves, the leaf block's state, and the biome's foliage colour there (for the wind). */
	public record WindLeaf(int[] pos, int state, int foliage) {
	}

	/** Water against a bank, and whether it runs. */
	public record WaterEdge(int[] pos, boolean flowing) {
	}

	public static final short NO_Y = Short.MIN_VALUE;
	/** The column's ground is water. */
	public static final int COLUMN_WATER = 1;
	/** Leaves or branches hang over the column's ground. */
	public static final int COLUMN_CANOPY = 2;
	/** The column's water is running water (the game's flowing water, not a source). */
	public static final int COLUMN_FLOWING = 4;

	/** What one chunk holds for the wilds. Columns row by row (z then x): {@link #column}. */
	public static final class ChunkInfo {
		public final int[] pos;
		/** Each column's highest block that isn't air ({@link #NO_Y} for none). */
		public final short[] skyTop = new short[256];
		/** Each column's highest block that holds the sky off (not leaves, logs or plants): the ground, or water. */
		public final short[] groundTop = new short[256];
		/** The class of each column's ground (a u8). */
		public final byte[] ground = new byte[256];
		/** Under a column of water, the top of what its water stands on ({@link #NO_Y} for none, or no water). */
		public final short[] bed = new short[256];
		/** {@link #COLUMN_WATER}, {@link #COLUMN_CANOPY}, {@link #COLUMN_FLOWING}. */
		public final byte[] flags = new byte[256];
		public final List<Flora> flora = new ArrayList<>();
		/** Open air under leaves, with the leaves' colour: where a leaf lets go or a drop falls. */
		public final List<LeafSpot> leaves = new ArrayList<>();
		/** The same for the wind (wind.rs), every kind of leaves. */
		public final List<WindLeaf> windLeaves = new ArrayList<>();
		/** Water against a bank, and whether it runs. */
		public final List<WaterEdge> waterEdges = new ArrayList<>();
		public final List<int[]> flowers = new ArrayList<>();
		public int leafCount;
		/** Columns whose surface is water; of them, those where it runs; and water falling through the air. */
		public int waterCount;
		public int flowingCount;
		public int fallingCount;
		/**
		 * The game's own falling water, as the waves see it ({@code classes}, not {@code heard}): running water under
		 * running water in a column's top water, and the middle of it; and the tallest run of it in one column, blocks
		 * (the falls heard close by: rivers.rs {@code block_fall}).
		 */
		public int dropCount;
		public final float[] dropCenter = new float[3];
		public int dropTallest;
		/** The mean position of the open water's surface, for where its sound comes from. */
		public final float[] waterCenter = new float[3];
		/**
		 * Water under a roof (a cave's): the columns whose water has air over it and rock over that, of them those
		 * where it runs, and the middle of it (the soundscape's river under the rock: lib.rs {@code sense}).
		 */
		public int caveWaterCount;
		public int caveFlowingCount;
		public final float[] caveWaterCenter = new float[3];
		/** Steam vents: an aged waxed copper grate with magma under it and air over it, the grate's block, a few at most. */
		public final List<int[]> vents = new ArrayList<>();

		public ChunkInfo(int[] pos) {
			this.pos = pos;
			Arrays.fill(skyTop, NO_Y);
			Arrays.fill(groundTop, NO_Y);
			Arrays.fill(bed, NO_Y);
		}

		public int column(int x, int z) {
			return (z & 15) * 16 + (x & 15);
		}
	}

	/** The most the density setting multiplies a cover's density by: plants past it aren't kept by the scan. */
	public static final float MAX_DENSITY = 2.0f;
	private static final int MAX_LEAVES = 32;
	private static final int MAX_WIND_LEAVES = 48;
	private static final int MAX_EDGES = 24;
	private static final int MAX_VENTS = 8;
	private static final int MAX_FLOWERS = 16;
	/** Open ground a column may have, one above another (the surface, then cave floors). */
	private static final int MAX_SURFACES = 4;

	/** A hash of a block and a seed (u32 maths, as Java's int wraps). */
	public static int hash3(int x, int y, int z, int seed) {
		int h = seed ^ 0x9E3779B9;
		for (int v : new int[] {x, y, z}) {
			h ^= v * 0x85EBCA6B;
			h = Integer.rotateLeft(h, 13) * 0xC2B2AE35;
		}
		h ^= h >>> 16;
		h *= 0x7FEB352D;
		h ^= h >>> 15;
		h *= 0x846CA68B;
		return h ^ (h >>> 16);
	}

	static float unit(int h) {
		return (h >>> 8) / (float) (1 << 24);
	}

	/** Smooth noise over the plane, 0 to 1, one feature every {@code scale} blocks. */
	public static float field(int x, int z, float scale, int seed) {
		float fx = x / scale, fz = z / scale;
		float x0 = (float) Math.floor(fx), z0 = (float) Math.floor(fz);
		float tx = fx - x0, tz = fz - z0;
		float sx = tx * tx * (3.0f - 2.0f * tx), sz = tz * tz * (3.0f - 2.0f * tz);
		int ix = (int) x0, iz = (int) z0;
		float a00 = unit(hash3(ix, 0, iz, seed)), a10 = unit(hash3(ix + 1, 0, iz, seed));
		float a01 = unit(hash3(ix, 0, iz + 1, seed)), a11 = unit(hash3(ix + 1, 0, iz + 1, seed));
		float a = a00 + (a10 - a00) * sx;
		float b = a01 + (a11 - a01) * sx;
		return a + (b - a) * sz;
	}

	/** Index k of a fair sample of {@code seen} so far ({@code h % seen} as u32). */
	private static int sample(int h, int seen) {
		return Integer.remainderUnsigned(h, seen);
	}

	/**
	 * Scans chunk {@code chunk} (x z) of {@code world}. {@code classes} gives each block state's class and
	 * {@code biome} each biome's facts.
	 *
	 * <p>{@code heard} is the classes the soundscape hears the water by ({@code waterCount} and the rest): the coast and
	 * the rivers sound as they did before the waves, when the game's water was solid to the mod and only seagrass and
	 * kelp at the surface were water. The scan's own tables are {@code classes}.
	 */
	public static ChunkInfo scanChunk(World world, byte[] classes, byte[] heard, int[] chunk, Biomes biome, int seed) {
		ChunkInfo info = new ChunkInfo(new int[] {chunk[0], chunk[1]});
		int x0 = chunk[0] * 16, z0 = chunk[1] * 16;
		int bottom = world.bottom();
		int top = world.top(x0, z0);
		int leavesSeen = 0, edgesSeen = 0, flowersSeen = 0;
		int windSeen = 0;
		double[] waterSum = new double[3];
		double[] dropSum = new double[3];
		double[] caveSum = new double[3];
		for (int dz = 0; dz < 16; dz++) {
			for (int dx = 0; dx < 16; dx++) {
				int x = x0 + dx, z = z0 + dz;
				int column = dz * 16 + dx;
				// what is over the block being read: 0 open sky, 1 leaves or branches, 2 a roof
				int over = 0;
				int above1 = Class.AIR, above2 = Class.AIR;
				int surfaces = 0;
				// (in the column's top water, from its surface down; and how far its water has fallen so far)
				boolean topWater = false;
				int falling = 0;
				for (int y = top - 1; y >= bottom; y--) {
					int c = classOf(classes, world.block(x, y, z));
					if (c == Class.AIR) {
						if (Class.isLeaves(above1) && above1 != Class.LEAVES_SPRUCE) {
							// (for the wind: the open air under any leaves that fall, a fair sample of them)
							windSeen++;
							int h = hash3(x, y, z, seed ^ 0x3BD);
							int k = info.windLeaves.size() < MAX_WIND_LEAVES ? info.windLeaves.size() : sample(h, windSeen);
							if (k < MAX_WIND_LEAVES) {
								int b = world.biome(x, y, z);
								int foliage = b == World.NO_BIOME ? 0x48B518 : biome.facts(b, x, z).foliage();
								WindLeaf entry = new WindLeaf(new int[] {x, y, z}, world.block(x, y + 1, z), foliage);
								if (k == info.windLeaves.size()) {
									info.windLeaves.add(entry);
								} else {
									info.windLeaves.set(k, entry);
								}
							}
						}
						if (Class.isLeaves(above1) && above1 != Class.LEAVES_OTHER) {
							// (two more blocks of air under it: room to fall)
							if (classOf(classes, world.block(x, y - 1, z)) == Class.AIR && classOf(classes, world.block(x, y - 2, z)) == Class.AIR) {
								leavesSeen++;
								int h = hash3(x, y, z, seed ^ 0x1EAF);
								int slot;
								if (info.leaves.size() < MAX_LEAVES) {
									info.leaves.add(null);
									slot = info.leaves.size() - 1;
								} else {
									// (a fair sample of all of them)
									int k = sample(h, leavesSeen);
									slot = k < MAX_LEAVES ? k : -1;
								}
								if (slot >= 0) {
									int tint = switch (above1) {
										case Class.LEAVES_SPRUCE -> 0x619961;
										case Class.LEAVES_BIRCH -> 0x80A755;
										default -> {
											int b = world.biome(x, y, z);
											yield b == World.NO_BIOME ? 0x48B518 : biome.facts(b, x, z).foliage();
										}
									};
									info.leaves.set(slot, new LeafSpot(new int[] {x, y, z}, tint));
								}
							}
						}
						above2 = above1;
						above1 = c;
						continue;
					}
					if (info.skyTop[column] == NO_Y) {
						info.skyTop[column] = (short) y;
					}
					if (Class.isLeaves(c)) {
						info.leafCount++;
					}
					if (c == Class.FLOWER) {
						flowersSeen++;
						if (info.flowers.size() < MAX_FLOWERS) {
							info.flowers.add(new int[] {x, y, z});
						} else {
							int k = sample(hash3(x, y, z, seed ^ 0xF10), flowersSeen);
							if (k < MAX_FLOWERS) {
								info.flowers.set(k, new int[] {x, y, z});
							}
						}
					}
					if (!Class.isWater(c) && (info.flags[column] & COLUMN_WATER) != 0 && info.bed[column] == NO_Y) {
						info.bed[column] = (short) y;
					}
					// (water under a roof, its surface: a cave's pool or river)
					if (Class.isWater(c) && above1 == Class.AIR && over == 2) {
						info.caveWaterCount++;
						if (c == Class.FLOWING) {
							info.caveFlowingCount++;
						}
						caveSum[0] += x + 0.5;
						caveSum[1] += y + 1.0;
						caveSum[2] += z + 0.5;
					}
					// (a vent's top grate: over none to two more aged grates, its chimney (Ranges RC3, caves.md 11), over
					// magma; the steam rises from the top)
					if (c == Class.GRATE && above1 == Class.AIR && info.vents.size() < MAX_VENTS) {
						int under = -1;
						for (int d = 1; d <= 3; d++) {
							int u = classOf(classes, world.block(x, y - d, z));
							if (u != Class.GRATE) {
								under = u;
								break;
							}
						}
						if (under == Class.MAGMA) {
							info.vents.add(new int[] {x, y, z});
						}
					}
					if (Class.isWater(c)) {
						if (topWater && c == Class.FLOWING && above1 == Class.FLOWING) {
							info.dropCount++;
							dropSum[0] += x + 0.5;
							dropSum[1] += y + 0.5;
							dropSum[2] += z + 0.5;
							falling++;
							info.dropTallest = Math.max(info.dropTallest, falling);
						} else {
							falling = 0;
						}
					} else {
						topWater = false;
						falling = 0;
					}
					if (Class.isGround(c) && info.groundTop[column] == NO_Y) {
						info.groundTop[column] = (short) y;
						info.ground[column] = (byte) c;
						if (Class.isWater(c)) {
							info.flags[column] |= COLUMN_WATER;
							topWater = true;
						}
						if (c == Class.FLOWING) {
							info.flags[column] |= COLUMN_FLOWING;
						}
						if (over >= 1) {
							info.flags[column] |= COLUMN_CANOPY;
						}
					}
					if (Class.isWater(c) && above1 == Class.AIR) {
						boolean bank = classOf(classes, world.block(x + 1, y, z)) >= Class.SOLID
								|| classOf(classes, world.block(x - 1, y, z)) >= Class.SOLID
								|| classOf(classes, world.block(x, y, z + 1)) >= Class.SOLID
								|| classOf(classes, world.block(x, y, z - 1)) >= Class.SOLID;
						if (bank) {
							edgesSeen++;
							WaterEdge edge = new WaterEdge(new int[] {x, y, z}, c == Class.FLOWING);
							if (info.waterEdges.size() < MAX_EDGES) {
								info.waterEdges.add(edge);
							} else {
								int k = sample(hash3(x, y, z, seed ^ 0xED6E), edgesSeen);
								if (k < MAX_EDGES) {
									info.waterEdges.set(k, edge);
								}
							}
						}
					}
					if (c >= Class.GROUND && above1 == Class.AIR && above2 == Class.AIR && surfaces < MAX_SURFACES) {
						surfaces++;
						Ground ground = Ground.fromIndex(c - Class.GROUND);
						int b = world.biome(x, y + 1, z);
						if (b != World.NO_BIOME) {
							BiomeFacts facts = biome.facts(b, x, z);
							Flora flora = grow(x, y + 1, z, ground, over == 2, facts, seed);
							if (flora != null) {
								// (the grass colour blended over the blocks round it, as the game blends the grass
								// beside it: the biome's own would stand out wherever two biomes meet)
								if (flora.tint == facts.grass() || flora.groundTint == facts.grass()) {
									int[] sum = new int[3];
									for (int bz = -2; bz <= 2; bz += 2) {
										for (int bx = -2; bx <= 2; bx += 2) {
											int g;
											if (bx == 0 && bz == 0) {
												g = facts.grass();
											} else {
												int nb = world.biome(x + bx, y + 1, z + bz);
												g = nb == World.NO_BIOME ? facts.grass() : biome.facts(nb, x + bx, z + bz).grass();
											}
											for (int k = 0; k < 3; k++) {
												sum[k] += (g >>> (16 - 8 * k)) & 255;
											}
										}
									}
									int blended = ((sum[0] + 4) / 9) << 16 | ((sum[1] + 4) / 9) << 8 | (sum[2] + 4) / 9;
									if (flora.tint == facts.grass()) {
										flora.tint = blended;
									}
									if (flora.groundTint == facts.grass()) {
										flora.groundTint = blended;
									}
								}
								info.flora.add(flora);
							}
						}
					}
					over = Math.max(over, Class.isLeaves(c) || c == Class.LOG ? 1 : c == Class.PLANT || c == Class.FLOWER ? 0 : 2);
					above2 = above1;
					above1 = c;
				}
				// the water the soundscape hears: the first water down from the sky (under nothing but leaves and
				// plants), as `heard` has it
				int hover = 0, habove1 = Class.AIR;
				for (int y = top - 1; y >= bottom; y--) {
					int c = classOf(heard, world.block(x, y, z));
					if (c == Class.AIR) {
						habove1 = c;
						continue;
					}
					if (Class.isWater(c)) {
						if (habove1 == Class.AIR) {
							info.waterCount++;
							if (c == Class.FLOWING) {
								info.flowingCount++;
							}
							waterSum[0] += x + 0.5;
							waterSum[1] += y + 1.0;
							waterSum[2] += z + 0.5;
						} else if (c == Class.FLOWING && habove1 == Class.FLOWING) {
							// (running water with running water over it and air beside it: a fall)
							info.fallingCount++;
						}
					}
					hover = Math.max(hover, Class.isLeaves(c) || c == Class.LOG ? 1 : c == Class.PLANT || c == Class.FLOWER ? 0 : 2);
					if (hover == 2) {
						break;
					}
					habove1 = c;
				}
			}
		}
		if (info.waterCount > 0) {
			mean(waterSum, info.waterCount, info.waterCenter);
		}
		if (info.caveWaterCount > 0) {
			mean(caveSum, info.caveWaterCount, info.caveWaterCenter);
		}
		if (info.dropCount > 0) {
			mean(dropSum, info.dropCount, info.dropCenter);
		}
		return info;
	}

	private static void mean(double[] sum, int n, float[] out) {
		for (int i = 0; i < 3; i++) {
			out[i] = (float) (sum[i] / n);
		}
	}

	/** The plant, if any (else null), of the open ground under block x y z. */
	static Flora grow(int x, int y, int z, Ground ground, boolean roofed, BiomeFacts facts, int seed) {
		Habitat.Cover cover = Habitat.cover(facts.habitat().kind, ground, roofed);
		if (cover.density() <= 0.0f) {
			return null;
		}
		// thick here and thin there, over a few dozen blocks
		float density = Math.min(cover.density() * (0.45f + 1.1f * field(x, z, 23.0f, seed ^ 0xD3)), 0.95f);
		int h = hash3(x, y, z, seed);
		float roll = unit(h);
		if (roll >= density * MAX_DENSITY) {
			return null;
		}
		float pick = unit(hash3(x, y, z, seed ^ 0x51EC));
		// flowers come in patches, each of one kind, with green between them
		float patch = field(x, z, 9.0f, seed ^ 0xF107);
		int species;
		if (cover.patch().length > 0 && patch > 1.0f - cover.flowers() * 0.9f && pick < 0.4f) {
			int which = hash3(Math.floorDiv(x, 18), 0, Math.floorDiv(z, 18), seed ^ 0xBEE);
			species = cover.patch()[Integer.remainderUnsigned(which, cover.patch().length)];
		} else {
			float total = 0.0f;
			for (Habitat.Share g : cover.green()) {
				total += g.share();
			}
			float at = unit(hash3(x, y, z, seed ^ 0x6EE)) * total;
			int chosen = cover.green()[0].species();
			for (Habitat.Share g : cover.green()) {
				chosen = g.species();
				if (at < g.share()) {
					break;
				}
				at -= g.share();
			}
			species = chosen;
		}
		boolean grassGround = ground == Ground.GRASS;
		int tint = Habitat.SPECIES[species].tint() == Tint.GRASS ? facts.grass() : 0xFFFFFF;
		return new Flora(new int[] {x, y, z}, species, ground.ordinal(), roofed, tint, grassGround ? facts.grass() : 0xFFFFFF,
				roll, density, h);
	}
}
