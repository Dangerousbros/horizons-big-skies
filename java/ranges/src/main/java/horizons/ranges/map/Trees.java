package horizons.ranges.map;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * Ranges' tree library and stands, as tables (port of continents/trees.rs, docs/trees.md). The Rust file is written by
 * ranges/tools/trees.py; here the same tables are frozen as resources under {@code ranges/tables/trees/} and read once
 * (how to bring them over again: java/ranges/TABLES.md).
 */
public final class Trees {
    private Trees() {}

    /** What a form is, which says where the rule lets it grow (Ecology.treeChance). */
    public enum Kind {
        BROKEN, FALLEN, GIANT, KRUMMHOLZ, LANDMARK, MATURE, MUSHROOM, PALM, SHRUB, SNAG, STREAMSIDE, STUMP, SWAMP,
        TALLPINE, THICKET, WINDSWEPT, YOUNG
    }

    /** One form (Rust's tuple): its placed feature, its kind, its wood (an index into WOODS), its candidates a chunk. */
    public record Form(String name, Kind kind, int wood, int count) {}

    /** A biome's grove bias and forms (indices into FORMS, and the weight of each there). */
    public record Biome(String name, float bias, int[] forms, float[] weights) {}

    /** A form as the far terrain draws it: log, leaves, height, height variation, crown radius (0: not drawn). */
    public record Far(String log, String leaves, int height, int variation, int radius) {}

    /**
     * A species (landmark): its form (an index into FORMS), habitat (0 open, 1 grove, 2 old growth, 3 wet, 4 exposed,
     * 5 any), cell (blocks), and patch: radius (chunks), the share of the patch's other chunks kept, trees a chunk, and
     * their spacing (blocks).
     */
    public record Landmark(int form, int habitat, int cell, int radius, float fill, int per, int spacing) {}

    /** The woods (and giant mushrooms), by their leaves. */
    public static final String[] WOODS;
    /** Each form. */
    public static final Form[] FORMS;
    /** Each biome's grove bias and forms. */
    public static final Biome[] BIOMES;
    /** Each form as the far terrain draws it (FORMS' order). */
    public static final Far[] FAR;
    /** The species. */
    public static final Landmark[] LANDMARKS;
    /** Vanilla's tree features (placed) that Ranges places only in the groves, as ranges:stock/NAME. */
    public static final String[] STOCK;

    static {
        WOODS = rows("trees/woods.tsv").stream().map(r -> r[0]).toArray(String[]::new);
        FORMS = rows("trees/forms.tsv").stream()
                .map(r -> new Form(r[0], kind(r[1]), Integer.parseInt(r[2]), Integer.parseInt(r[3])))
                .toArray(Form[]::new);
        BIOMES = rows("trees/biomes.tsv").stream().map(r -> {
            String[] pairs = r.length > 2 && !r[2].isEmpty() ? r[2].split(",") : new String[0];
            int[] f = new int[pairs.length];
            float[] w = new float[pairs.length];
            for (int i = 0; i < pairs.length; i++) {
                String[] p = pairs[i].split(":");
                f[i] = Integer.parseInt(p[0]);
                w[i] = Float.parseFloat(p[1]);
            }
            return new Biome(r[0], Float.parseFloat(r[1]), f, w);
        }).toArray(Biome[]::new);
        FAR = rows("trees/far.tsv").stream()
                .map(r -> new Far(r[0], r[1], Integer.parseInt(r[2]), Integer.parseInt(r[3]), Integer.parseInt(r[4])))
                .toArray(Far[]::new);
        LANDMARKS = rows("trees/landmarks.tsv").stream()
                .map(r -> new Landmark(Integer.parseInt(r[0]), Integer.parseInt(r[1]), Integer.parseInt(r[2]),
                        Integer.parseInt(r[3]), Float.parseFloat(r[4]), Integer.parseInt(r[5]), Integer.parseInt(r[6])))
                .toArray(Landmark[]::new);
        STOCK = rows("trees/stock.tsv").stream().map(r -> r[0]).toArray(String[]::new);
    }

    private static Kind kind(String rust) {
        return Kind.valueOf(rust.toUpperCase(Locale.ROOT));
    }

    /** A table's rows (tab-separated; '#' lines are comments), from {@code /ranges/tables/<path>}. */
    static List<String[]> rows(String path) {
        String at = "/ranges/tables/" + path;
        try (InputStream in = Trees.class.getResourceAsStream(at)) {
            if (in == null) throw new IllegalStateException("Ranges: no table " + at);
            List<String[]> out = new ArrayList<>();
            BufferedReader r = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8));
            for (String line; (line = r.readLine()) != null;) {
                if (line.startsWith("#")) continue;
                if (line.isEmpty() && !path.endsWith("far.tsv")) continue;
                out.add(line.split("\t", -1));
            }
            return out;
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }
}
