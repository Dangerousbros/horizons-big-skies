package horizons.ranges.mc.mixin;

import horizons.ranges.mc.StructureSites;
import net.minecraft.world.level.chunk.ChunkGeneratorStructureState;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Unique;

/** A structure state carries its Ranges binding (StructureSites.bind); null in a vanilla world. */
@Mixin(ChunkGeneratorStructureState.class)
public abstract class ChunkGeneratorStructureStateMixin implements StructureSites.Bound {
    @Unique
    private volatile StructureSites.Binding ranges$binding;

    @Override
    public StructureSites.Binding ranges$sites() {
        return ranges$binding;
    }

    @Override
    public void ranges$sites(StructureSites.Binding binding) {
        ranges$binding = binding;
    }
}
