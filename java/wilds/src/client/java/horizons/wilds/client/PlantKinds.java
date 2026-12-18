package horizons.wilds.client;

import horizons.wilds.WindMath;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.BushBlock;
import net.minecraft.world.level.block.CropBlock;
import net.minecraft.world.level.block.DoublePlantBlock;
import net.minecraft.world.level.block.DryVegetationBlock;
import net.minecraft.world.level.block.FireflyBushBlock;
import net.minecraft.world.level.block.FlowerBlock;
import net.minecraft.world.level.block.LeavesBlock;
import net.minecraft.world.level.block.SaplingBlock;
import net.minecraft.world.level.block.ShortDryGrassBlock;
import net.minecraft.world.level.block.StemBlock;
import net.minecraft.world.level.block.SweetBerryBushBlock;
import net.minecraft.world.level.block.TallDryGrassBlock;
import net.minecraft.world.level.block.TallGrassBlock;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.block.state.properties.DoubleBlockHalf;

/**
 * What sways, decided when Sodium builds a chunk's mesh: the bits OR'd into the quad's material byte (bits 3-5 the
 * kind, bits 6-7 the stiffness). Sodium uses only bits 0-2 (mipmaps and alpha cutoff); the vertex shader reads the
 * rest (wind.glsl).
 *
 * <p>Vanilla blocks only, by their classes: short grass and ferns, flowers, saplings, dry grass and bushes, crops,
 * two-block plants (tall grass, large fern, sunflower, lilac, rose bush, peony) and leaves. Flat things (flower beds,
 * leaf litter, lily pads) are left alone: their top and foot are not the sprite's top and bottom.
 */
public final class PlantKinds {
	public static final int SHIFT_KIND = 3;
	public static final int SHIFT_STIFF = 6;

	private PlantKinds() {
	}

	/** The extra material bits for a block, 0 for anything that doesn't sway. Called on chunk-build threads. */
	public static int bits(BlockState state) {
		if (state == null) {
			return 0;
		}
		Block b = state.getBlock();
		if (b instanceof LeavesBlock) {
			return pack(WindMath.KIND_LEAVES, 1);
		}
		// (how far each bends is Horizon's undergrowth's, habitat.rs Species.sway, by wind.glsl's stiffness: 0 grass 1,
		// 1 a fern 0.8, 2 a flower 0.5, 3 a bush, a berry bush, a dead bush or a sapling 0.3)
		if (b instanceof DoublePlantBlock) {
			boolean upper = state.hasProperty(DoublePlantBlock.HALF) && state.getValue(DoublePlantBlock.HALF) == DoubleBlockHalf.UPPER;
			int stiff = b == Blocks.LARGE_FERN ? 1 : b == Blocks.TALL_GRASS ? 0 : 2;
			return pack(upper ? WindMath.KIND_TALL_UPPER : WindMath.KIND_TALL_LOWER, stiff);
		}
		if (b == Blocks.FERN) {
			return pack(WindMath.KIND_PLANT, 1);
		}
		if (b instanceof TallGrassBlock || b instanceof ShortDryGrassBlock || b instanceof TallDryGrassBlock) {
			return pack(WindMath.KIND_PLANT, 0);
		}
		if (b instanceof FlowerBlock) {
			return pack(WindMath.KIND_PLANT, 2);
		}
		if (b instanceof CropBlock || b instanceof StemBlock) {
			return pack(WindMath.KIND_PLANT, 3);
		}
		if (b instanceof SaplingBlock || b instanceof SweetBerryBushBlock || b instanceof BushBlock
				|| b instanceof FireflyBushBlock || b instanceof DryVegetationBlock) {
			return pack(WindMath.KIND_PLANT, 3);
		}
		return 0;
	}

	static int pack(int kind, int stiff) {
		return (kind << SHIFT_KIND) | (stiff << SHIFT_STIFF);
	}
}
