package horizons.ranges.headless.checks;

import horizons.ranges.map.Column;
import horizons.ranges.map.Sites;
import horizons.ranges.map.Sites.Choice;
import horizons.ranges.map.Sites.Kind;
import horizons.ranges.map.Sites.Site;
import horizons.ranges.map.World;
import java.io.BufferedReader;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * Structure sites (Sites, port of continents/sites.rs) against the Rust: the golden {@code goldens/sites-choices.txt}
 * from {@code java/ranges/rust-probe/sites} (mode {@code base}). For two seeds and the seven kinds, over the placement
 * cells within 1600 blocks of the origin: vanilla's chunk, the choice (keep / move / drop), the measures of the ground
 * at vanilla's chunk and at the chosen one, the preview's tally per kind, {@code judge} at points off the chunk grid,
 * the kinds' names, and a hash of vanilla's placement over 80 x 80 cells per set.
 *
 * <p>Both sides read the map's column without the landforms ({@code World.baseAtMap} at the column's map point), which
 * the Java has now; once the landforms are ported the probe's {@code full} mode makes a golden for the full column
 * (see the probe's README). Line by line, as text: floats as floor(v * 1024).
 */
public final class SitesChoiceCheck implements Check {
    static final long[] SEEDS = {20261112L, 7932L};
    static final int HALF = 1600;

    @Override
    public String name() {
        return "sites";
    }

    /** The map's columns without the landforms, kept (the check reads each many times). */
    static Sites.Columns baseColumns(World world) {
        Map<Long, Column> kept = new HashMap<>();
        return (x, z) -> kept.computeIfAbsent(((long) x << 32) | (z & 0xffffffffL), k -> {
            double[] p = world.mapPoint(x, z);
            return world.baseAtMap(p[0], p[1]);
        });
    }

    static long q(float v) {
        return (long) Math.floor((double) v * 1024.0);
    }

    static String siteLine(Site s) {
        return q(s.mean) + " " + q(s.spread) + " " + q(s.slope) + " " + q(s.steepest) + " " + q(s.toWater) + " "
                + (s.stream ? 1 : 0) + " " + (s.wet ? 1 : 0) + " " + q(s.edge) + " " + q(s.hollow);
    }

    /** The probe's lines, made by the Java. */
    static List<String> lines() {
        List<String> s = new ArrayList<>();
        s.add("mode base");
        for (Sites.SpreadSet set : Sites.SETS)
            s.add("set " + set.kind().id() + " " + set.salt() + " " + set.spacing() + " " + set.separation());
        for (long seed : SEEDS) {
            Sites.Columns world = baseColumns(World.of(seed));
            s.add("seed " + seed);
            for (Sites.SpreadSet set : Sites.SETS) {
                Kind kind = set.kind();
                Sites.Rule rule = kind.rule();
                int spacing = set.spacing();
                int cells = Math.max(HALF * 2 / (spacing * 16), 1) + 1;
                int g0 = Math.floorDiv(-HALF, spacing * 16);
                int kept = 0, moved = 0, dropped = 0;
                for (int gz = g0; gz < g0 + cells; gz++) {
                    for (int gx = g0; gx < g0 + cells; gx++) {
                        int[] v = Sites.potentialChunk(seed, set.salt(), spacing, set.separation(), gx, gz);
                        int[] cell = {gx * spacing, gz * spacing};
                        Choice choice = Sites.choose(world, kind, cell, spacing - set.separation(), v);
                        String what;
                        if (choice instanceof Choice.Keep) {
                            kept++;
                            what = "keep";
                        } else if (choice instanceof Choice.Move m) {
                            moved++;
                            what = "move " + m.x() + " " + m.z();
                        } else {
                            dropped++;
                            what = "drop";
                        }
                        s.add("cell " + kind.id() + " " + gx + " " + gz + " vanilla " + v[0] + " " + v[1] + " " + what);
                        int[] c = Sites.centre(v);
                        Site before = Sites.survey(world, c[0], c[1], rule.radius());
                        s.add("site " + kind.id() + " " + c[0] + " " + c[1] + " " + (Sites.passes(before, rule) ? 1 : 0) + " "
                                + siteLine(before));
                        if (choice instanceof Choice.Move m) {
                            int[] a = Sites.centre(new int[] {m.x(), m.z()});
                            Site after = Sites.survey(world, a[0], a[1], rule.radius());
                            s.add("site " + kind.id() + " " + a[0] + " " + a[1] + " " + (Sites.passes(after, rule) ? 1 : 0) + " "
                                    + siteLine(after));
                        }
                    }
                }
                s.add("tally " + kind.id() + " " + seed + " kept " + kept + " moved " + moved + " dropped " + dropped);
                for (int i = 0; i < 8; i++) {
                    int x = -1500 + i * 397, z = 1400 - i * 353;
                    Sites.Judged j = Sites.judge(world, kind, x, z);
                    s.add("judge " + kind.id() + " " + x + " " + z + " " + (j.good() ? 1 : 0) + " " + siteLine(j.site()));
                }
            }
        }
        for (Kind kind : Kind.ALL) s.add("kind " + kind.id());
        for (String name : new String[] {"minecraft:villages", "minecraft:pillager_outposts", "minecraft:desert_pyramids",
                "minecraft:jungle_temples", "minecraft:igloos", "minecraft:swamp_huts", "minecraft:abandoned_camp",
                "minecraft:strongholds", "minecraft:mineshafts"}) {
            Kind k = Kind.ofSet(name);
            s.add("of_set " + name + " " + (k == null ? "none" : k.id()));
        }
        for (String name : new String[] {"minecraft:village_taiga", "village_plains", "minecraft:pillager_outpost",
                "minecraft:desert_pyramid", "minecraft:jungle_pyramid", "minecraft:igloo", "minecraft:swamp_hut",
                "minecraft:abandoned_camp_taiga", "minecraft:stronghold", "minecraft:trail_ruins"}) {
            Kind k = Kind.ofStructure(name);
            s.add("of_structure " + name + " " + (k == null ? "none" : k.id()));
        }
        long h = 0xcbf29ce484222325L;
        for (Sites.SpreadSet set : Sites.SETS) {
            for (int gz = -40; gz < 40; gz++) {
                for (int gx = -40; gx < 40; gx++) {
                    int[] p = Sites.potentialChunk(SEEDS[0], set.salt(), set.spacing(), set.separation(), gx, gz);
                    for (int v : p) {
                        for (int b = 0; b < 4; b++) {
                            h ^= (v >>> (8 * b)) & 0xff;
                            h *= 0x100000001b3L;
                        }
                    }
                }
            }
        }
        s.add(String.format("potential %016x", h));
        return s;
    }

    static List<String> golden(String name) throws Exception {
        List<String> g = new ArrayList<>();
        try (InputStream in = SitesChoiceCheck.class.getResourceAsStream("/goldens/" + name)) {
            if (in == null) throw new IllegalStateException("no golden " + name);
            BufferedReader r = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8));
            for (String line; (line = r.readLine()) != null; ) {
                if (!line.isBlank() && !line.startsWith("#")) g.add(line.strip());
            }
        }
        return g;
    }

    @Override
    public boolean run(List<String> out) throws Exception {
        List<String> want = golden("sites-choices.txt");
        List<String> got = lines();
        int differ = 0, choices = 0, choicesDiffer = 0;
        int n = Math.max(want.size(), got.size());
        for (int i = 0; i < n; i++) {
            String w = i < want.size() ? want.get(i) : "(none)", g = i < got.size() ? got.get(i) : "(none)";
            if (w.startsWith("cell ")) choices++;
            if (!w.equals(g)) {
                differ++;
                if (w.startsWith("cell ")) choicesDiffer++;
                if (differ <= 8) out.add("  sites: line " + (i + 1) + "\n    rust: " + w + "\n    java: " + g);
            }
        }
        out.add(String.format("  sites: %d lines (%d placement cells, %d choices differ), %d differ", want.size(), choices,
                choicesDiffer, differ));
        return differ == 0 && want.size() == got.size();
    }
}
