package horizons.ranges.mc.mixin;

import horizons.ranges.mc.StructureSites;
import net.minecraft.world.level.chunk.ChunkGeneratorStructureState;
import net.minecraft.world.level.levelgen.structure.placement.RandomSpreadStructurePlacement;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** Structure sites (StructureSites): in a Ranges world, a set's start goes to the chunk its cell's choice names. */
@Mixin(RandomSpreadStructurePlacement.class)
public abstract class RandomSpreadStructurePlacementMixin {
    @Inject(method = "isPlacementChunk", at = @At("HEAD"), cancellable = true)
    private void ranges$site(ChunkGeneratorStructureState state, int cx, int cz, CallbackInfoReturnable<Boolean> cir) {
        Boolean here = StructureSites.isPlacementChunk(state, (RandomSpreadStructurePlacement) (Object) this, cx, cz);
        if (here != null) cir.setReturnValue(here);
    }
}
