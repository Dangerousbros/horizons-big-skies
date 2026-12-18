package horizons.bigskies.client;

import horizons.bigskies.land.LandFeed;
import horizons.bigskies.land.ranges.RangesFeed;
import java.util.Optional;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.core.BlockPos;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.block.state.properties.Property;

/** The sky's feed from Ranges, with the client's world for the geysers (loaded only when Ranges is installed). */
public final class RangesLand {
    private RangesLand() {}

    public static LandFeed feed() {
        return new RangesFeed((x, y, z, name) -> {
            ClientLevel l = Minecraft.getInstance().level;
            if (l == null) {
                return Optional.empty();
            }
            BlockPos pos = new BlockPos(x, y, z);
            if (!l.isLoaded(pos)) {
                return Optional.empty();
            }
            BlockState s = l.getBlockState(pos);
            for (Property<?> p : s.getProperties()) {
                if (p.getName().equals(name)) {
                    return Optional.of(value(s, p));
                }
            }
            return Optional.empty();
        });
    }

    private static <T extends Comparable<T>> String value(BlockState s, Property<T> p) {
        return p.getName(s.getValue(p));
    }
}
