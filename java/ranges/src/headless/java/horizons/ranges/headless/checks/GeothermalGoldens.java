package horizons.ranges.headless.checks;

import horizons.ranges.api.Hot;
import horizons.ranges.map.Column;
import horizons.ranges.map.Geothermal;
import horizons.ranges.map.Placed;
import horizons.ranges.map.Senses;
import horizons.ranges.map.World;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.TreeSet;
import java.util.function.Supplier;
import java.util.zip.GZIPInputStream;

/**
 * The geothermal area's goldens (java/ranges/rust-probe/geothermal, README.md), shared by its checks: the cells
 * covered, and the Rust map's columns at every point the sites read.
 *
 * <p>The sites are read from the map's full columns (with the landforms, which this tree doesn't have yet), so the
 * checks run them on Rust's own columns: {@code goldens/geothermal-columns.txt.gz}, every point the Rust sites of the
 * covered cells read (as {@code peaks::without(world.column)}). A point missing from it is a failure (the Java read a
 * column the Rust didn't); {@link #main} lists the points to dump, for the regeneration loop in the README.
 */
public final class GeothermalGoldens {
    private GeothermalGoldens() {}

    static final long SEED = 20261112L;

    /** A golden's lines (comments and blanks dropped). */
    static List<String> lines(String name) throws IOException {
        InputStream in = GeothermalGoldens.class.getResourceAsStream("/goldens/" + name);
        if (in == null) throw new IOException("no golden /goldens/" + name);
        if (name.endsWith(".gz")) in = new GZIPInputStream(in);
        List<String> out = new ArrayList<>();
        try (BufferedReader r = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8))) {
            for (String l; (l = r.readLine()) != null; )
                if (!l.isBlank() && !l.startsWith("#")) out.add(l);
        }
        return out;
    }

    record Cell(boolean lone, int cx, int cz) {
        String label() {
            return (lone ? "lone " : "site ") + cx + " " + cz;
        }
    }

    static List<Cell> cells() throws IOException {
        List<Cell> out = new ArrayList<>();
        for (String l : lines("geothermal-cells.txt")) {
            String[] w = l.trim().split("\\s+");
            out.add(new Cell(w[0].equals("lone"), Integer.parseInt(w[1]), Integer.parseInt(w[2])));
        }
        return out;
    }

    /** One dumped column: the Column, and what Rust's senses made of it. */
    record Dumped(Column c, float aridity, int cls, float wetness, float seaLevel, float vanilla, float snowLine) {}

    static float f32(String hex) {
        return Float.intBitsToFloat(Integer.parseUnsignedInt(hex, 16));
    }

    static double f64(String hex) {
        return Double.longBitsToDouble(Long.parseUnsignedLong(hex, 16));
    }

    static String h64(double v) {
        return String.format("%016x", Double.doubleToRawLongBits(v));
    }

    static String h32(float v) {
        return String.format("%08x", Float.floatToRawIntBits(v));
    }

    static long key(int x, int z) {
        return ((long) x << 32) | (z & 0xffffffffL);
    }

    private static Map<Long, Dumped> table;

    /** The Rust columns (empty if the golden isn't there yet). */
    static synchronized Map<Long, Dumped> table() throws IOException {
        if (table != null) return table;
        Map<Long, Dumped> t = new HashMap<>();
        List<String> ls;
        try {
            ls = lines("geothermal-columns.txt.gz");
        } catch (IOException e) {
            ls = List.of();
        }
        for (String l : ls) {
            String[] w = l.split(" ");
            Column c = new Column();
            int x = Integer.parseInt(w[0]), z = Integer.parseInt(w[1]);
            c.ground = f32(w[2]);
            c.water = f32(w[3]);
            c.slope = f32(w[4]);
            c.toWater = f32(w[5]);
            c.toSea = f32(w[6]);
            c.temperature = f32(w[7]);
            c.humidity = f32(w[8]);
            c.tier = f32(w[9]);
            c.dryT = f32(w[10]);
            c.dryH = f32(w[11]);
            c.isle = Boolean.parseBoolean(w[12]);
            t.put(key(x, z), new Dumped(c, f32(w[13]), Integer.parseInt(w[14]), f32(w[15]), f32(w[16]), f32(w[17]),
                    f32(w[18])));
        }
        table = t;
        return t;
    }

    /** The points read that the table lacks (filled by {@link #onRust}). */
    static final TreeSet<Long> MISSING = new TreeSet<>();

    /** {@code f} with the sites reading Rust's columns (a missing one: the Java's own, and noted in MISSING). */
    static <T> T onRust(World world, Supplier<T> f) throws IOException {
        Map<Long, Dumped> t = table();
        return Geothermal.withColumns((x, z) -> {
            Dumped d = t.get(key(x, z));
            if (d != null) return d.c;
            synchronized (MISSING) {
                MISSING.add(key(x, z));
            }
            return world.column(x, z);
        }, f);
    }

    static String camel(String upper) {
        StringBuilder b = new StringBuilder();
        for (String part : upper.split("_"))
            b.append(part.charAt(0)).append(part.substring(1).toLowerCase(Locale.ROOT));
        return b.toString();
    }

    /** A site as the probe dumps it (`sites`). */
    static void dumpSite(List<String> o, Geothermal.Site s) {
        o.add(String.join(" ", "at", s.kind.name().replace(' ', '_'), h64(s.x), h64(s.z), h64(s.r), h64(s.ground),
                String.valueOf(s.lone), String.valueOf(s.mudShore), h64(s.axisX), h64(s.axisZ), h64(s.stretch),
                h64(s.fan[0]), h64(s.fan[1]), h64(s.fan[2])));
        StringBuilder kit = new StringBuilder("kit ");
        for (int i = 0; i < s.kit.size(); i++) kit.append(i > 0 ? " " : "").append(s.kit.get(i).replace(' ', '_'));
        o.add(kit.toString());
        for (Geothermal.Pool p : s.pools)
            o.add(String.join(" ", "pool", h64(p.x()), h64(p.z()), h64(p.r()), String.valueOf(p.depth()),
                    String.valueOf(p.level()), String.valueOf(p.hot()), camel(p.form().name()), String.valueOf(p.group()),
                    String.valueOf(p.continuous()), h64(p.axisX()), h64(p.axisZ()), h64(p.stretch())));
        for (Geothermal.Fissure f : s.fissures)
            o.add(String.join(" ", "fissure", h64(f.ax()), h64(f.az()), h64(f.bx()), h64(f.bz()), String.valueOf(f.level())));
        for (double[] v : s.steam) o.add(String.join(" ", "steam", h64(v[0]), h64(v[1])));
        for (Geothermal.ZoneAt q : s.zones)
            o.add(String.join(" ", "zone", h64(q.x()), h64(q.z()), h64(q.r()), camel(q.zone().name())));
        for (Geothermal.Channel c : s.channels)
            o.add(String.join(" ", "channel", h64(c.ax()), h64(c.az()), h64(c.bx()), h64(c.bz())));
        for (Geothermal.Pillar p : s.pillars)
            o.add(String.join(" ", "pillar", h64(p.x()), h64(p.z()), h64(p.r()), String.valueOf(p.h())));
        for (Geothermal.Snag n : s.snags) o.add(String.join(" ", "snag", h64(n.x()), h64(n.z()), String.valueOf(n.h()), n.log()));
        for (Geothermal.Spot p : s.spots) o.add(String.join(" ", "spot", h64(p.x()), h64(p.z()), h64(p.r())));
    }

    static Geothermal.Site siteOf(World world, Cell c) {
        return c.lone ? Geothermal.lone(world, c.cx, c.cz) : Geothermal.site(world, c.cx, c.cz);
    }

    /** The probe's `sites` output, from the Java. */
    static List<String> sites(World world, List<Cell> cells) {
        List<String> o = new ArrayList<>();
        for (Cell c : cells) {
            o.add(c.label());
            Geothermal.Site s = siteOf(world, c);
            if (s == null) o.add("none");
            else dumpSite(o, s);
            o.add("end");
        }
        return o;
    }

    static final long FNV0 = 0xcbf2_9ce4_8422_2325L;

    static long fnv(long h, byte[] bytes) {
        for (byte b : bytes) {
            h ^= b & 0xFF;
            h *= 0x0100_0000_01b3L;
        }
        return h;
    }

    static long fnvInt(long h, int v) {
        for (int i = 0; i < 4; i++) {
            h ^= (v >>> (8 * i)) & 0xFF;
            h *= 0x0100_0000_01b3L;
        }
        return h;
    }

    static long fnvLong(long h, long v) {
        for (int i = 0; i < 8; i++) {
            h ^= (v >>> (8 * i)) & 0xFF;
            h *= 0x0100_0000_01b3L;
        }
        return h;
    }

    /** The probe's made-up ground: {top block, sulfur 0/1} and the distance to water in {@code toWater[0]}. */
    static int[] groundAt(int base, int x, int z, float[] toWater) {
        long k = ((long) x * 73_856_093L) ^ ((long) z * 19_349_663L);
        k = k ^ (k >>> 29);
        int h = (int) Long.remainderUnsigned(k, 9) - 4;
        toWater[0] = (float) Long.remainderUnsigned(k >>> 8, 40) + 0.5f;
        boolean sulfur = ((k >>> 16) & 3) == 0;
        return new int[] {base + h, sulfur ? 1 : 0};
    }

    /** The probe's `plans` line for a site: hash and block count of its column plans on the made-up ground. */
    static String plans(long seed, Cell c, Geothermal.Site s) {
        int r = (int) (s.r * 1.4) + 2;
        int base = (int) Math.floor(s.ground);
        long h = FNV0;
        long n = 0;
        float[] tw = new float[1];
        for (int z = (int) s.z - r; z <= (int) s.z + r; z++)
            for (int x = (int) s.x - r; x <= (int) s.x + r; x++) {
                int[] g = groundAt(base, x, z, tw);
                List<Placed> plan = Geothermal.column(seed, s, x, z, g[0], g[1] == 1, tw[0]);
                h = fnvInt(h, plan.size());
                for (Placed p : plan) {
                    h = fnvInt(h, p.y());
                    h = fnv(h, p.block().getBytes(StandardCharsets.UTF_8));
                    h = fnv(h, new byte[] {0});
                    n++;
                }
            }
        return String.format("%s %016x %d", c.label(), h, n);
    }

    /** A distance quantised to 1/1024, as the probe's `q` (it passes through hypot and the noise's sin and cos). */
    static long q(double v) {
        return (long) horizons.ranges.map.Ops.round(v * 1024.0);
    }

    /** The probe's `places` lines for a site (see main.rs). */
    static List<String> places(World world, Cell c, Geothermal.Site s) {
        long seed = world.seed();
        List<String> o = new ArrayList<>();
        int r = (int) (s.r * 1.4) + 30;
        long h = FNV0;
        int kept = 0;
        for (int z = (int) s.z - r; z <= (int) s.z + r; z += 3)
            for (int x = (int) s.x - r; x <= (int) s.x + r; x += 3) {
                double fx = x, fz = z;
                Geothermal.Kind k = Geothermal.at(world, x, z);
                h = fnv(h, (k == null ? "none" : k.name()).getBytes(StandardCharsets.UTF_8));
                h = fnvLong(h, q(Geothermal.reach(seed, s, fx, fz)));
                h = fnvLong(h, q(Geothermal.edge(seed, s, fx, fz)));
                boolean t = Geothermal.treeKept(world, x, z);
                kept += t ? 1 : 0;
                h = fnv(h, new byte[] {(byte) (t ? 1 : 0)});
                for (Geothermal.Pool p : s.pools) h = fnvLong(h, q(Geothermal.poolOut(seed, p, fx, fz)));
            }
        o.add(String.format("%s %016x %d", c.label(), h, kept));
        if (c.lone) return o;
        int[][] asks = {{200, 1000}, {0, 600}};
        for (int[] a : asks)
            for (Hot v : Senses.ventsNear(world, (int) s.x + a[0], (int) s.z, a[1]))
                o.add(String.join(" ", "vent", String.valueOf(a[0]), h32(v.x()), h32(v.y()), h32(v.z()),
                        camel(v.vent().name()), h32(v.size()), String.valueOf(v.site()), String.valueOf(v.steady())));
        return o;
    }

    /**
     * Compares {@code got} with the golden {@code want} line by line; reports the first few differences. A vent
     * line's y is skipped for a steam vent (the full column's ground, with the landforms).
     */
    static boolean same(String what, List<String> want, List<String> got, List<String> out) {
        return same(what, want, got, out, false);
    }

    /** Lines differing only in last bits of a double (atan2's, Rust's against Java's), counted here. */
    static int nearly;

    /**
     * As above; {@code nearly}: a double (16 hex digits) may differ from Rust's by a relative 1e-12 (a libm function's
     * last bit: the Dead Sea lake's axis goes through atan2), counted in {@link #nearly}.
     */
    static boolean same(String what, List<String> want, List<String> got, List<String> out, boolean nearly) {
        int bad = 0;
        for (int i = 0; i < Math.max(want.size(), got.size()); i++) {
            String w = i < want.size() ? want.get(i) : "(none)", g = i < got.size() ? got.get(i) : "(none)";
            if (w.equals(g) || steamOnly(w, g)) continue;
            if (nearly && near(w, g)) {
                GeothermalGoldens.nearly++;
                continue;
            }
            if (bad++ < 6) out.add(String.format("  %s line %d:%n    Rust: %s%n    Java: %s", what, i + 1, w, g));
        }
        if (bad > 0) out.add(String.format("  %s: %d of %d lines differ", what, bad, want.size()));
        return bad == 0;
    }

    private static boolean near(String w, String g) {
        String[] a = w.split(" "), b = g.split(" ");
        if (a.length != b.length) return false;
        for (int i = 0; i < a.length; i++) {
            if (a[i].equals(b[i])) continue;
            if (a[i].length() != 16 || b[i].length() != 16 || !a[i].matches("[0-9a-f]+") || !b[i].matches("[0-9a-f]+"))
                return false;
            double x = f64(a[i]), y = f64(b[i]);
            if (!(Math.abs(x - y) <= 1e-12 * Math.max(1.0, Math.abs(x)))) return false;
        }
        return true;
    }

    private static boolean steamOnly(String w, String g) {
        if (!w.startsWith("vent ") || !g.startsWith("vent ")) return false;
        String[] a = w.split(" "), b = g.split(" ");
        if (a.length != b.length || !a[5].equals("Steam")) return false;
        for (int i = 0; i < a.length; i++) if (i != 3 && !a[i].equals(b[i])) return false;
        return true;
    }

    /** Whether the table held every column read; reports how many it lacked. */
    static boolean noneMissing(List<String> out) {
        synchronized (MISSING) {
            if (MISSING.isEmpty()) return true;
            out.add("  " + MISSING.size() + " columns read that geothermal-columns.txt.gz lacks: regenerate it "
                    + "(rust-probe/geothermal/README.md)");
            return false;
        }
    }

    /**
     * The regeneration loop's Java half: runs every geothermal check's reads on the table there is and writes every
     * point read (the table's and the missing) to args[0], for the probe's {@code columns}. Prints how many were
     * missing (0: the table is complete).
     */
    public static void main(String[] args) throws Exception {
        World world = World.of(SEED);
        List<Cell> cells = cells();
        onRust(world, () -> {
            sites(world, cells);
            for (Cell c : cells) {
                Geothermal.Site s = siteOf(world, c);
                if (s != null) places(world, c, s);
            }
            return null;
        });
        TreeSet<Long> all = new TreeSet<>(table().keySet());
        all.addAll(MISSING);
        StringBuilder b = new StringBuilder();
        for (long k : all) b.append((int) (k >> 32)).append(' ').append((int) k).append('\n');
        Files.writeString(Path.of(args[0]), b.toString());
        System.out.println("missing " + MISSING.size() + " of " + all.size());
    }
}
