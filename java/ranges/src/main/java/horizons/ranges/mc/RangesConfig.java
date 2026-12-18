package horizons.ranges.mc;

import java.io.IOException;
import java.io.Reader;
import java.io.Writer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Properties;
import net.fabricmc.loader.api.FabricLoader;

/**
 * Ranges' settings, {@code config/ranges.properties} (made with its defaults on first start):
 * <ul>
 * <li>{@code default-world-type} = {@code ranges} (Create World starts on Ranges, as Ranges took over Default on
 * Horizon) or {@code vanilla} (Create World starts on vanilla's Default; Ranges is still listed).</li>
 * <li>{@code distant-horizons} = {@code map} (with Distant Horizons installed, its far terrain is drawn from Ranges' map:
 * fast) or {@code full} (DH runs Ranges' own chunk generator far out: exact, much slower).</li>
 * </ul>
 */
public final class RangesConfig {
    private RangesConfig() {}

    private static volatile Properties props;

    static Properties props() {
        Properties p = props;
        if (p != null) return p;
        p = new Properties();
        p.setProperty("default-world-type", "ranges");
        p.setProperty("distant-horizons", "map");
        Path file = FabricLoader.getInstance().getConfigDir().resolve("ranges.properties");
        try {
            if (Files.exists(file)) {
                try (Reader r = Files.newBufferedReader(file)) {
                    p.load(r);
                }
            } else {
                Files.createDirectories(file.getParent());
                try (Writer w = Files.newBufferedWriter(file)) {
                    p.store(w, "Ranges. default-world-type: ranges (Create World starts on Ranges) or vanilla (on vanilla's Default). "
                            + "distant-horizons: map (DH's far terrain from Ranges' map) or full (from Ranges' own generator)");
                }
            }
        } catch (IOException e) {
            RangesMod.LOG.warn("[mod ranges] config/ranges.properties: {}", e.toString());
        }
        props = p;
        return p;
    }

    /** Whether Create World starts on Ranges rather than vanilla's Default. */
    public static boolean rangesByDefault() {
        return !"vanilla".equalsIgnoreCase(props().getProperty("default-world-type", "ranges").trim());
    }

    /** Whether Distant Horizons' far terrain is drawn from Ranges' map rather than its chunk generator. */
    public static boolean distantFromMap() {
        return !"full".equalsIgnoreCase(props().getProperty("distant-horizons", "map").trim());
    }
}
