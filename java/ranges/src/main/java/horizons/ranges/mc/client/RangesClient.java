package horizons.ranges.mc.client;

import horizons.ranges.api.MapRanges;
import horizons.ranges.mc.Hello;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayNetworking;

/** Ranges on the client: the senses read from the map of the world the server says it plays ({@link Hello}). */
public final class RangesClient implements ClientModInitializer {
    @Override
    public void onInitializeClient() {
        ClientPlayNetworking.registerGlobalReceiver(Hello.TYPE, (hello, context) -> {
            if (hello.ranges()) MapRanges.start(hello.seed());
            else MapRanges.stop();
            RiverCurrent.seed(hello.ranges() ? hello.seed() : null);
        });
        ClientPlayConnectionEvents.DISCONNECT.register((handler, client) -> {
            MapRanges.stop();
            RiverCurrent.seed(null);
        });
        RiverCurrent.register();
    }
}
