package horizons.ranges.mc.mixin.client;

import horizons.ranges.mc.client.FlowMap;
import net.minecraft.core.BlockPos;
import net.minecraft.world.level.BlockGetter;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.FlowingFluid;
import net.minecraft.world.level.material.FluidState;
import net.minecraft.world.level.material.Fluids;
import net.minecraft.world.phys.Vec3;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/**
 * The rivers drawn running (Q6, flow.rs): a still water source's flow as the fluid renderer reads it, turned
 * downstream where the map's river runs, so its top takes the flowing sprite. Only a mesher's view of the blocks
 * (vanilla's section region or Sodium's slice) is answered: the level's own getFlow (physics, on the server and the
 * client) never is, so the water's shape and its push are vanilla's.
 */
@Mixin(FlowingFluid.class)
abstract class FlowingFluidMixin {
    @Inject(method = "getFlow", at = @At("HEAD"), cancellable = true)
    private void ranges$riverFlow(BlockGetter level, BlockPos pos, FluidState state, CallbackInfoReturnable<Vec3> cir) {
        if (level instanceof Level || FlowMap.get() == null || !state.isSource() || !state.is(Fluids.WATER)) return;
        double[] f = FlowMap.sourceFlow(pos.getX(), pos.getY(), pos.getZ());
        if (f != null) cir.setReturnValue(new Vec3(f[0], 0.0, f[1]));
    }
}
