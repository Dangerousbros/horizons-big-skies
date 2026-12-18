package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;
import static horizons.wilds.headless.HeadlessCheck.say;

import horizons.wilds.client.BlockClasses;
import horizons.wilds.scan.Scan.Class;
import net.minecraft.SharedConstants;
import net.minecraft.server.Bootstrap;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.block.state.properties.BlockStateProperties;
import net.minecraft.world.level.material.Fluids;

/**
 * lib.rs's block tables made from Minecraft 26.4's real block states (the vanilla registries bootstrapped, no game):
 * what Horizon's host said of a state (its water, lava, collision) read the same way from Java's.
 */
final class BlockClassesCheck {
	private BlockClassesCheck() {
	}

	static int cls(byte[] t, BlockState s) {
		return t[Block.getId(s)] & 0xFF;
	}

	static void run() {
		SharedConstants.tryDetectVersion();
		Bootstrap.bootStrap();
		BlockClasses.Tables t = BlockClasses.tables();
		say("  " + t.classes().length + " block states classed");
		byte[] c = t.classes(), h = t.heard();
		BlockState flowing = Fluids.WATER.getFlowing(4).createLegacyBlock();
		check(cls(c, Blocks.AIR.defaultBlockState()) == Class.AIR && cls(c, Blocks.WATER.defaultBlockState()) == Class.WATER
						&& cls(c, flowing) == Class.FLOWING && cls(c, Blocks.SEAGRASS.defaultBlockState()) == Class.WATER
						&& cls(c, Blocks.KELP_PLANT.defaultBlockState()) == Class.WATER
						&& cls(c, Blocks.BUBBLE_COLUMN.defaultBlockState()) == Class.WATER
						&& cls(c, Blocks.OAK_STAIRS.defaultBlockState().setValue(BlockStateProperties.WATERLOGGED, true)) == Class.WATER
						&& cls(c, Blocks.OAK_STAIRS.defaultBlockState()) == Class.SOLID,
				"the scan's classes: water, running water, seagrass, kelp, a bubble column and a waterlogged stair are water");
		check(cls(h, Blocks.WATER.defaultBlockState()) == Class.SOLID && cls(h, Blocks.SEAGRASS.defaultBlockState()) == Class.WATER
						&& cls(h, Blocks.OAK_STAIRS.defaultBlockState().setValue(BlockStateProperties.WATERLOGGED, true)) == Class.SOLID,
				"the heard classes: the game's water solid, seagrass water, a waterlogged stair its own block (lib.rs heard_classes_of)");
		check(cls(c, Blocks.LAVA.defaultBlockState()) == Class.LAVA && t.lava()[Block.getId(Blocks.LAVA.defaultBlockState())] == 8
						&& t.lava()[Block.getId(Blocks.STONE.defaultBlockState())] == 0,
				"lava is lava, a source 8 full (lib.rs lava_of)");
		check(cls(c, Blocks.GRASS_BLOCK.defaultBlockState()) == Class.GROUND && cls(c, Blocks.SHORT_GRASS.defaultBlockState()) == Class.PLANT
						&& cls(c, Blocks.POPPY.defaultBlockState()) == Class.FLOWER && cls(c, Blocks.OAK_LEAVES.defaultBlockState()) == Class.LEAVES
						&& cls(c, Blocks.OAK_LOG.defaultBlockState()) == Class.LOG && cls(c, Blocks.MAGMA_BLOCK.defaultBlockState()) == Class.MAGMA
						&& cls(c, net.minecraft.core.registries.BuiltInRegistries.BLOCK.getValue(net.minecraft.resources.Identifier.withDefaultNamespace("waxed_oxidized_copper_grate")).defaultBlockState()) == Class.GRATE
						&& cls(c, Blocks.POWDER_SNOW.defaultBlockState()) == Class.GROUND + 8
						&& cls(c, Blocks.TORCH.defaultBlockState()) == Class.PLANT && cls(c, Blocks.SNOW.defaultBlockState()) == Class.PLANT,
				"grounds, plants, flowers, leaves, logs, magma, a vent's grate, powder snow; a torch and a snow layer are plants");
		boolean[] n = t.natural();
		check(n[Block.getId(Blocks.STONE.defaultBlockState())] && n[Block.getId(Blocks.DEEPSLATE.defaultBlockState())]
						&& !n[Block.getId(Blocks.OAK_PLANKS.defaultBlockState())] && !n[Block.getId(Blocks.STONE_BRICKS.defaultBlockState())]
						&& !n[Block.getId(Blocks.WATER.defaultBlockState())] && !n[Block.getId(Blocks.SNOW.defaultBlockState())],
				"the land's own rock is natural, built blocks and water and a snow layer aren't (lib.rs natural_of)");
	}
}
