package horizons.ranges.mc.mixin;

import horizons.ranges.mc.Features;
import net.minecraft.core.BlockPos;
import net.minecraft.util.RandomSource;
import net.minecraft.world.level.levelgen.placement.BiomeFilter;
import net.minecraft.world.level.levelgen.placement.PlacementContext;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/**
 * The head of vanilla's biome filter (hooks/feature_terrain.rs on Horizon): in a Ranges world, Ranges' rules on the map
 * decide its own features and keep vanilla's out of the water ({@link Features#shouldPlace}); everywhere else, and for
 * every feature Ranges leaves alone, vanilla's own check runs.
 */
@Mixin(BiomeFilter.class)
abstract class BiomeFilterMixin {
    @Inject(method = "shouldPlace", at = @At("HEAD"), cancellable = true)
    private void ranges$rules(PlacementContext context, RandomSource random, BlockPos pos, CallbackInfoReturnable<Boolean> cir) {
        Boolean ok = Features.shouldPlace(context, pos);
        if (ok != null) cir.setReturnValue(ok);
    }
}
