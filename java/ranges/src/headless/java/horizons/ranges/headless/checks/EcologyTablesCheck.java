package horizons.ranges.headless.checks;

import static horizons.ranges.headless.checks.EcologyGolden.f32;

import horizons.ranges.map.Plants;
import horizons.ranges.map.Trees;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * The frozen tree and plant tables (resources ranges/tables/, java/ranges/TABLES.md) against Rust's trees.rs and
 * plants.rs: one hash over every row as loaded, and the library's counts (tests/trees.rs
 * {@code library_matches_its_data}).
 */
public final class EcologyTablesCheck implements Check {
    @Override
    public String name() {
        return "ecology tables";
    }

    /** Rust's Debug name of a one-word enum variant. */
    static String debug(Enum<?> e) {
        String n = e.name().toLowerCase(Locale.ROOT);
        return Character.toUpperCase(n.charAt(0)) + n.substring(1);
    }

    @Override
    public boolean run(List<String> out) throws Exception {
        long[] h = {EcologyGolden.FNV0};
        java.util.function.Consumer<String> put = s -> {
            h[0] = EcologyGolden.fnv(h[0], s);
            h[0] = EcologyGolden.fnv(h[0], "\n");
        };
        for (String w : Trees.WOODS) put.accept(w);
        for (Trees.Form f : Trees.FORMS) put.accept(f.name() + " " + debug(f.kind()) + " " + f.wood() + " " + f.count());
        for (Trees.Biome b : Trees.BIOMES) {
            List<String> f = new ArrayList<>();
            for (int i = 0; i < b.forms().length; i++) f.add(b.forms()[i] + ":" + f32(b.weights()[i]));
            put.accept(b.name() + " " + f32(b.bias()) + " " + String.join(",", f));
        }
        for (Trees.Far f : Trees.FAR)
            put.accept(f.log() + " " + f.leaves() + " " + f.height() + " " + f.variation() + " " + f.radius());
        for (Trees.Landmark l : Trees.LANDMARKS)
            put.accept(l.form() + " " + l.habitat() + " " + l.cell() + " " + l.radius() + " " + f32(l.fill()) + " " + l.per()
                    + " " + l.spacing());
        for (String n : Trees.STOCK) put.accept(n);
        for (Plants.Plant p : Plants.PLANTS) put.accept(p.name() + " " + debug(p.community()));
        for (Plants.Biome b : Plants.BIOMES) {
            List<String> f = new ArrayList<>();
            for (int i = 0; i < b.plants().length; i++) f.add(b.plants()[i] + ":" + f32(b.weights()[i]));
            put.accept(b.name() + " " + String.join(",", f));
        }
        List<String> got = List.of("hash " + EcologyGolden.hex64(h[0]),
                "forms " + Trees.FORMS.length + " plants " + Plants.PLANTS.length + " biomes " + Trees.BIOMES.length + " "
                        + Plants.BIOMES.length);
        return EcologyGolden.compare(name(), "ecology-tables.txt", EcologyGolden.read("ecology-tables.txt"), got, out);
    }
}
