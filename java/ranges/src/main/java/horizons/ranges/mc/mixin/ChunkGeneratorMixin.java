package horizons.ranges.mc.mixin;

import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import com.llamalad7.mixinextras.sugar.Local;
import horizons.ranges.mc.StructureSites;
import net.minecraft.core.HolderLookup;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.LevelReader;
import net.minecraft.world.level.chunk.ChunkGenerator;
import net.minecraft.world.level.chunk.ChunkGeneratorStructureState;
import net.minecraft.world.level.levelgen.RandomState;
import net.minecraft.world.level.levelgen.structure.StructureSet;
import net.minecraft.world.level.levelgen.structure.placement.RandomSpreadStructurePlacement;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/**
 * Structure sites (StructureSites): a Ranges generator's structure state is bound to it, and /locate's random-spread
 * search looks at the chunk each cell's start was moved to.
 */
@Mixin(ChunkGenerator.class)
public abstract class ChunkGeneratorMixin {
    @Inject(method = "createState", at = @At("RETURN"))
    private void ranges$bindSites(HolderLookup<StructureSet> structureSets, RandomState randomState, long legacyLevelSeed,
            CallbackInfoReturnable<ChunkGeneratorStructureState> cir) {
        StructureSites.bind((ChunkGenerator) (Object) this, cir.getReturnValue());
    }

    @WrapOperation(
            method = "getNearestGeneratedStructure(Ljava/util/Set;Lnet/minecraft/world/level/LevelReader;Lnet/minecraft/world/level/StructureManager;IIIZJLnet/minecraft/world/level/levelgen/structure/placement/RandomSpreadStructurePlacement;)Lcom/mojang/datafixers/util/Pair;",
            at = @At(value = "INVOKE", target = "Lnet/minecraft/world/level/levelgen/structure/placement/RandomSpreadStructurePlacement;getPotentialStructureChunk(JII)Lnet/minecraft/world/level/ChunkPos;"))
    private static ChunkPos ranges$locateSite(RandomSpreadStructurePlacement placement, long seed, int x, int z,
            Operation<ChunkPos> original, @Local(argsOnly = true) LevelReader level) {
        return StructureSites.locate(level, placement, original.call(placement, seed, x, z));
    }
}
