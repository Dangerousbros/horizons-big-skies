package horizons.ranges.map;

import java.util.Locale;

/**
 * Ranges' plant library and palettes, as tables (port of continents/plants.rs, docs/plants.md). The Rust file is
 * written by ranges/tools/plants.py; here the same tables are frozen as resources under {@code ranges/tables/plants/}
 * and read once (how to bring them over again: java/ranges/TABLES.md).
 */
public final class Plants {
    private Plants() {}

    /** Where a plant grows (Ecology.plantChance). */
    public enum Community {
        ARID, CLIFF, DRY, EDGE, GRASS, MEADOW, RARE, SHADE, WATER
    }

    /** One plant (Rust's tuple): its placed feature (ranges:plant/NAME) and its community. */
    public record Plant(String name, Community community) {}

    /** A biome's palette: indices into PLANTS and the weight of each there. */
    public record Biome(String name, int[] plants, float[] weights) {}

    /** Each plant. */
    public static final Plant[] PLANTS = Trees.rows("plants/plants.tsv").stream()
            .map(r -> new Plant(r[0], Community.valueOf(r[1].toUpperCase(Locale.ROOT))))
            .toArray(Plant[]::new);

    /** Each biome's palette. */
    public static final Biome[] BIOMES = Trees.rows("plants/biomes.tsv").stream().map(r -> {
        String[] pairs = r.length > 1 && !r[1].isEmpty() ? r[1].split(",") : new String[0];
        int[] p = new int[pairs.length];
        float[] w = new float[pairs.length];
        for (int i = 0; i < pairs.length; i++) {
            String[] kv = pairs[i].split(":");
            p[i] = Integer.parseInt(kv[0]);
            w[i] = Float.parseFloat(kv[1]);
        }
        return new Biome(r[0], p, w);
    }).toArray(Biome[]::new);
}
