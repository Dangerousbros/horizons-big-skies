package horizons.wilds.client.mixin;

import horizons.wilds.client.WildsClient;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.core.BlockPos;
import net.minecraft.world.level.block.state.BlockState;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * Which of the client's chunks were written to: Horizon's {@code client_chunks_changed}, which lib.rs asked of the
 * host so that the land scan reads a changed chunk again and the water's maps are made again over it (a stream
 * running down its bed, a block placed or broken). Every block the client's world sets that it tells the renderer of
 * passes through {@code ClientLevel.sendBlockUpdated} (the server's updates, single and by section, and the player's
 * own).
 *
 * <p>Depends on: {@code ClientLevel.sendBlockUpdated(BlockPos, BlockState, BlockState, int)}.
 */
@Mixin(ClientLevel.class)
abstract class ClientLevelMixin {
	@Inject(method = "sendBlockUpdated", at = @At("HEAD"))
	private void wilds$blockChanged(BlockPos pos, BlockState old, BlockState now, int flags, CallbackInfo ci) {
		WildsClient.blockChanged(pos.getX() >> 4, pos.getZ() >> 4);
	}
}
