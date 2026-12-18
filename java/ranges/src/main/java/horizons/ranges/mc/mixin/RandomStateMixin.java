package horizons.ranges.mc.mixin;

import horizons.ranges.mc.RangesChunkGenerator;
import net.minecraft.world.level.chunk.ChunkGenerator;
import net.minecraft.world.level.levelgen.RandomState;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyVariable;

/**
 * {@code RandomState.createForGenerator} builds the noise router only for a {@code NoiseBasedChunkGenerator}: for the
 * Ranges generator it is given the vanilla generator Ranges runs inside, so the router is the one its noise settings
 * make (vanilla's density functions with the map's fields). Any other generator passes untouched.
 */
@Mixin(RandomState.class)
abstract class RandomStateMixin {
    @ModifyVariable(method = "createForGenerator", at = @At("HEAD"), argsOnly = true)
    private static ChunkGenerator ranges$noiseInside(ChunkGenerator generator) {
        return generator instanceof RangesChunkGenerator r ? r.noise() : generator;
    }
}
