package horizons.wilds.client;

import horizons.wilds.env.Cave;
import horizons.wilds.scan.Scan;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.world.level.EmptyBlockGetter;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.LiquidBlock;
import net.minecraft.world.level.block.PowderSnowBlock;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.material.Fluid;
import net.minecraft.world.level.material.FluidState;
import net.minecraft.world.level.material.Fluids;

/**
 * Every block state's class by its id (Minecraft's {@code Block.getId}, the index a {@link Scan.World} answers), from
 * what the game says of each: lib.rs {@code classes_of}, {@code heard_classes_of}, {@code lava_of},
 * {@code natural_of}. The tables are made once (the block states are fixed once the game has started) and read from
 * any thread.
 */
public final class BlockClasses {
	private BlockClasses() {
	}

	/** What lib.rs read of each block state from Horizon's {@code BlockStates}. */
	private record Facts(String name, boolean air, Boolean water, boolean lava, int lavaAmount, boolean collides) {
	}

	private static Facts facts(BlockState state) {
		FluidState fluid = state.getFluidState();
		// (by the fluid itself, not its tag: the tags are bound only once a world's data is loaded, and the tables are
		// made once; in 26.4 one fluid is both the source and the running water)
		Fluid type = fluid.getType();
		Boolean water = type == Fluids.WATER ? fluid.isSource() : null;
		boolean lava = type == Fluids.LAVA;
		return new Facts(BuiltInRegistries.BLOCK.getKey(state.getBlock()).toString(), state.isAir(), water, lava,
				lava ? Math.max(fluid.getAmount(), 1) : 0, collides(state));
	}

	/**
	 * Whether anything may collide with a state, as Horizon said it: the game's liquids may (their collision is
	 * contextual: a strider stands on lava, a boat rests on water), and so does a bubble column's water; otherwise its
	 * collision shape with no one in it, and powder snow (no shape without an entity, but a ground).
	 */
	static boolean collides(BlockState state) {
		Block b = state.getBlock();
		if (b instanceof LiquidBlock || b == Blocks.BUBBLE_COLUMN || b instanceof PowderSnowBlock) {
			return true;
		}
		try {
			return !state.getCollisionShape(EmptyBlockGetter.INSTANCE, BlockPos.ZERO).isEmpty();
		} catch (RuntimeException e) {
			// (a shape that wants a real world round it: a block, so it collides)
			return true;
		}
	}

	private static volatile Tables tables;

	/** The four tables of lib.rs, by block state id. */
	public record Tables(byte[] classes, byte[] heard, byte[] lava, boolean[] natural) {
	}

	/** The tables, made the first time they're asked for. */
	public static Tables tables() {
		Tables t = tables;
		if (t == null) {
			synchronized (BlockClasses.class) {
				t = tables;
				if (t == null) {
					t = make();
					tables = t;
				}
			}
		}
		return t;
	}

	private static Tables make() {
		int len = 0;
		for (BlockState state : Block.BLOCK_STATE_REGISTRY) {
			len = Math.max(len, Block.getId(state) + 1);
		}
		byte[] classes = new byte[len], heard = new byte[len], lava = new byte[len];
		boolean[] natural = new boolean[len];
		java.util.Arrays.fill(classes, (byte) Scan.Class.SOLID);
		java.util.Arrays.fill(heard, (byte) Scan.Class.SOLID);
		for (BlockState state : Block.BLOCK_STATE_REGISTRY) {
			int id = Block.getId(state);
			Facts f = facts(state);
			// classes_of: as the game says
			classes[id] = (byte) Scan.classify(f.name(), f.air(), f.water(), f.lava(), f.collides());
			// heard_classes_of: the game's water (which may collide, its collision being contextual) solid, as the
			// mod read it before the waves, when only seagrass and kelp at the surface were water to it
			heard[id] = (byte) (f.water() != null && f.collides()
					? Scan.classify(f.name(), f.air(), null, f.lava(), true)
					: Scan.classify(f.name(), f.air(), f.water(), f.lava(), f.collides()));
			// lava_of: how full (8 a source, 1 to 7 running), 0 for none
			lava[id] = (byte) f.lavaAmount();
			// natural_of: the land's own rock or soil
			natural[id] = f.collides() && Cave.natural(f.name());
		}
		return new Tables(classes, heard, lava, natural);
	}

	/** lib.rs {@code classes_of}. */
	public static byte[] classesOf() {
		return tables().classes();
	}

	/** lib.rs {@code heard_classes_of}. */
	public static byte[] heardClassesOf() {
		return tables().heard();
	}

	/** lib.rs {@code lava_of}. */
	public static byte[] lavaOf() {
		return tables().lava();
	}

	/** lib.rs {@code natural_of}. */
	public static boolean[] naturalOf() {
		return tables().natural();
	}

	/** {@link Scan#classifyWhy} of one state (for {@code /wilds waves status}). */
	public static Scan.Why why(BlockState state) {
		Facts f = facts(state);
		return Scan.classifyWhy(f.name(), f.air(), f.water(), f.lava(), f.collides());
	}
}
