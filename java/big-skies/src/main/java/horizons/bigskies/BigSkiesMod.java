package horizons.bigskies;

import horizons.bigskies.land.Land;
import horizons.bigskies.net.SkiesNet;
import horizons.bigskies.server.SkiesServer;
import net.fabricmc.api.ModInitializer;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * Big Skies on Fabric, both sides: the channels between its halves, and the server half (skies/native/glue.rs's
 * server side: the world's key, vanilla's weather kept in step with the sky, the climate read for the sky). The sky
 * itself runs on the client ({@code BigSkiesClient}), each player's own.
 */
public final class BigSkiesMod implements ModInitializer {
    public static final String ID = "big_skies";
    public static final Logger LOG = LoggerFactory.getLogger(ID);

    @Override
    public void onInitialize() {
        SkiesNet.register();
        SkiesServer.register();
        horizons.bigskies.server.SkiesConsole.register();
        LOG.info("[mod big_skies] on: the server half (the land from {})", Land.source());
    }
}
