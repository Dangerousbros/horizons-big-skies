package horizons.wilds.land;

import net.fabricmc.loader.api.FabricLoader;

/** Which of the pack's other mods are installed. Never names their classes. */
final class Pack {
    static final boolean RANGES = present("ranges"), SKIES = present("big_skies");

    private Pack() {}

    private static boolean present(String mod) {
        try {
            return FabricLoader.getInstance().isModLoaded(mod);
        } catch (Throwable t) {
            return false; // no loader (a headless check): as if absent
        }
    }
}
