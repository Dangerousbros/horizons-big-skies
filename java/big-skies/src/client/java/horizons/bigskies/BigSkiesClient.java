package horizons.bigskies;

import horizons.bigskies.client.SkiesCommand;
import horizons.bigskies.client.SkiesGlue;
import horizons.bigskies.land.LandFeed;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.command.v2.ClientCommandRegistrationCallback;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.loader.api.FabricLoader;

/**
 * Big Skies' client half: the sky, clouds, fog and rain drawn over the world (skies/mod/src, skies.wgsl,
 * skies/native/post.rs), {@code /skies}, and the weather published for Horizon Wilds
 * ({@link horizons.bigskies.api.BigSkies}). Each player runs their own sky.
 */
public final class BigSkiesClient implements ClientModInitializer {
    @Override
    public void onInitializeClient() {
        boolean ranges = FabricLoader.getInstance().isModLoaded("ranges");
        LandFeed land = ranges ? rangesFeed() : LandFeed.NONE;
        SkiesGlue glue = SkiesGlue.start(land);
        ClientTickEvents.END_CLIENT_TICK.register(glue::tick);
        ClientCommandRegistrationCallback.EVENT.register((dispatcher, context) -> SkiesCommand.register(dispatcher));
        horizons.bigskies.client.SkiesScreen.register();
        if (FabricLoader.getInstance().isModLoaded("distanthorizons")) {
            try {
                horizons.bigskies.client.dh.DhCompat.init();
            } catch (LinkageError e) {
                BigSkiesMod.LOG.warn("[mod big_skies] Distant Horizons' API not as expected; its far land goes unhazed: {}", e.toString());
            }
        }
        BigSkiesMod.LOG.info("[mod big_skies] the sky on (the land from {})", ranges ? "Ranges" : "the biomes");
    }

    private static LandFeed rangesFeed() {
        try {
            return (LandFeed) Class.forName("horizons.bigskies.client.RangesLand").getDeclaredMethod("feed").invoke(null);
        } catch (ReflectiveOperationException | LinkageError e) {
            BigSkiesMod.LOG.warn("[mod big_skies] Ranges' land not read: {}", e.toString());
            return LandFeed.NONE;
        }
    }
}
