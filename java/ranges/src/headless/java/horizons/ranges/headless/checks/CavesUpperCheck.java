package horizons.ranges.headless.checks;

import horizons.ranges.map.Column;
import horizons.ranges.map.Ops;
import horizons.ranges.map.Placed;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.Biome;
import horizons.ranges.map.caves.Caves;
import horizons.ranges.map.caves.upper.Upper;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;

/**
 * The caves-upper area against Rust: does what the Rust probe (java/ranges/rust-probe/caves-upper) did over the same
 * synthetic chunks, on the game's map (the landforms on; the port's own World, Ecology, Glaciers, Peaks and
 * Geothermal, as the game reads them), and compares every line it wrote: the blocks fill_chunk set and poured,
 * decorate's plan, the cave biome bands, volcano_solid, entrance, block, sites_near and sense, a chunk at a time.
 */
public final class CavesUpperCheck implements Check {

    static final long SEED = 20261112L;
    static final int MIN_Y = -64, MAX_Y = 320;
    private static final long S = 0x5EEDCA7EL;

    /** FNV-1a 64 over little-endian bytes, as the probe's {@code Fnv}. */
    static final class Fnv {
        long h = 0xcbf29ce484222325L;

        void b(int x) {
            h ^= x & 0xFF;
            h *= 0x100000001b3L;
        }

        void i(int v) {
            b(v);
            b(v >>> 8);
            b(v >>> 16);
            b(v >>> 24);
        }

        void l(long v) {
            i((int) v);
            i((int) (v >>> 32));
        }

        void f(float v) {
            i(Float.floatToRawIntBits(v));
        }

        void d(double v) {
            l(Double.doubleToRawLongBits(v));
        }

        void s(String v) {
            for (byte x : v.getBytes(StandardCharsets.UTF_8)) b(x);
            b(0xFF);
        }

        void kind(Caves.Kind k) {
            i(k.tag);
            i(k.deep);
        }

        String hex() {
            return String.format("%016x", h);
        }
    }

    /** The synthetic ground (the probe's {@code base}). */
    static String base(Column c, int x, int y, int z) {
        int g = (int) Math.floor(c.ground);
        if (y > g) return c.water > Column.DRY && (float) y < c.water ? "minecraft:water" : "minecraft:air";
        long p = Ops.mix4(S, x >> 2, y >> 2, z >> 2);
        if (y < g - 6 && Long.remainderUnsigned(p, 19) == 0) {
            return y < 10 && Long.remainderUnsigned(p, 38) == 0 ? "minecraft:water" : "minecraft:air";
        }
        if (g > 190 && y > g - 3) return "minecraft:packed_ice";
        long h = Ops.mix4(S ^ 1, x, y, z);
        if (Long.remainderUnsigned(h, 61) == 0) return "minecraft:iron_ore";
        if (y < 0) return "minecraft:deepslate";
        if (y == g) return "minecraft:grass_block";
        return "minecraft:stone";
    }

    /** The blocks the fill has set over the synthetic ground. */
    static final class Blocks {
        final World world;
        final HashMap<Long, String> set = new HashMap<>();

        Blocks(World world) {
            this.world = world;
        }

        static long key(int x, int y, int z) {
            return ((long) (x & 0x3FFFFFF) << 38) | ((long) (z & 0x3FFFFFF) << 12) | (y & 0xFFF);
        }

        Caves.Cell at(int x, int y, int z) {
            String b = set.get(key(x, y, z));
            if (b != null) return Caves.cell(b);
            return Caves.cell(base(world.cachedColumn(x, z), x, y, z));
        }
    }

    // ---- the run -------------------------------------------------------------------------------------------------

    private static int[] boxes(int x0, int z0, boolean first) {
        return first ? new int[] {x0 + 4, 30, z0 + 4, x0 + 9, 75, z0 + 9} : new int[0];
    }

    /** Positions in Rust's tuple order (x, then y, then z). */
    private static final java.util.Comparator<int[]> BY_POSITION =
            java.util.Comparator.<int[]>comparingInt(p -> p[0]).thenComparingInt(p -> p[1]).thenComparingInt(p -> p[2]);

    /**
     * Fills one chunk and hashes what it left, as the probe does: every block set (the last name set there) by position,
     * then every pour by position. The outcome, not the order of the calls (Rust's deep tier settles in a HashMap's order).
     */
    private static String fill(World world, Blocks blocks, int x0, int z0, boolean first) {
        int[] n = new int[2];
        java.util.TreeMap<int[], String> left = new java.util.TreeMap<>(BY_POSITION);
        List<int[]> poured = new ArrayList<>();
        Caves.Chunk chunk = new Caves.Chunk(x0, z0, MIN_Y, MAX_Y, blocks::at, (x, y, z, b) -> {
            left.put(new int[] {x, y, z}, b);
            blocks.set.put(Blocks.key(x, y, z), b);
            n[0]++;
        }, (x, y, z) -> {
            poured.add(new int[] {x, y, z});
            n[1]++;
        }, boxes(x0, z0, first));
        Caves.fillChunk(world, chunk);
        Fnv h = new Fnv();
        for (var e : left.entrySet()) {
            h.b(1);
            for (int v : e.getKey()) h.i(v);
            h.s(e.getValue());
        }
        poured.sort(BY_POSITION);
        for (int[] p : poured) {
            h.b(2);
            for (int v : p) h.i(v);
        }
        return "fill " + x0 + " " + z0 + " " + n[0] + " " + n[1] + " " + h.hex();
    }

    /** The lines of one case, as the probe wrote them; the fill's time (ns) into {@code fillNs[0]}. */
    static List<String> runCase(World world, int cx, int cz, int count, long[] fillNs) {
        List<String> lines = new ArrayList<>();
        List<int[]> chunks = new ArrayList<>();
        for (int j = 0; j < count; j++) for (int i = 0; i < count; i++) chunks.add(new int[] {(cx + i) * 16, (cz + j) * 16});
        Blocks blocks = new Blocks(world);
        long t0 = System.nanoTime();
        for (int k = 0; k < chunks.size(); k++) lines.add(fill(world, blocks, chunks.get(k)[0], chunks.get(k)[1], k == 0));
        fillNs[0] = System.nanoTime() - t0;
        for (int[] ch : chunks) {
            List<Placed> plan = Caves.decorate(world, ch[0], ch[1], blocks::at);
            Fnv h = new Fnv();
            for (Placed p : plan) {
                h.i(p.x());
                h.i(p.y());
                h.i(p.z());
                h.s(p.block());
            }
            lines.add("decorate " + ch[0] + " " + ch[1] + " " + plan.size() + " " + h.hex());
        }
        for (int[] ch : chunks) {
            int x0 = ch[0], z0 = ch[1];
            Fnv hb = new Fnv(), hv = new Fnv(), he = new Fnv();
            int held = 0;
            for (int dz = 0; dz < 16; dz++) {
                for (int dx = 0; dx < 16; dx++) {
                    int x = x0 + dx, z = z0 + dz;
                    Column c = Caves.column(world, x, z);
                    Biome.Bands b = Biome.bands(world, x, z, c);
                    hb.b(b.isEmpty() ? 1 : 0);
                    for (int y = MIN_Y; y < MAX_Y; y += 2) {
                        float code = b.code(c, y);
                        if (Float.isNaN(code)) {
                            hb.i(-1);
                        } else {
                            held++;
                            hb.f(code);
                        }
                    }
                    hv.d(Upper.volcanoSolid(c));
                    he.b(Upper.entrance(world, x, z) ? 1 : 0);
                }
            }
            lines.add("bands " + x0 + " " + z0 + " " + held + " " + hb.hex());
            lines.add("solid " + x0 + " " + z0 + " " + hv.hex());
            lines.add("entrance " + x0 + " " + z0 + " " + he.hex());
            Fnv hk = new Fnv();
            int found = 0;
            for (int dz = 0; dz < 16; dz += 4) {
                for (int dx = 0; dx < 16; dx += 4) {
                    for (int y = MIN_Y; y < MAX_Y; y += 3) {
                        Caves.Block blk = Caves.block(world, x0 + dx, y, z0 + dz);
                        if (blk == null) {
                            hk.i(-1);
                        } else {
                            found++;
                            hk.s(blk.block());
                            hk.kind(blk.kind());
                        }
                    }
                }
            }
            lines.add("block " + x0 + " " + z0 + " " + found + " " + hk.hex());
            List<Caves.Site> sites = Caves.sitesNear(world, x0 + 8, z0 + 8, 96);
            Fnv hs = new Fnv();
            for (Caves.Site s : sites) {
                hs.kind(s.kind());
                for (int v : new int[] {s.minX(), s.minY(), s.minZ(), s.maxX(), s.maxY(), s.maxZ()}) hs.i(v);
            }
            lines.add("sites " + x0 + " " + z0 + " " + sites.size() + " " + hs.hex());
            Caves.Sense sense = Caves.sense(world, x0 + 8, z0 + 8);
            Fnv hn = new Fnv();
            for (Caves.Lake l : sense.lakes) {
                hn.f(l.x());
                hn.f(l.y());
                hn.f(l.z());
                hn.f(l.reach());
            }
            hn.b(0xA1);
            for (Caves.Fall f : sense.falls) {
                hn.f(f.x());
                hn.f(f.y());
                hn.f(f.z());
                hn.f(f.drop());
            }
            hn.b(0xA2);
            for (Caves.Opening o : sense.openings) {
                hn.f(o.x());
                hn.f(o.y());
                hn.f(o.z());
                hn.f(o.size());
                hn.f(o.fx());
                hn.f(o.fy());
                hn.f(o.fz());
            }
            hn.b(0xA3);
            for (Caves.River r : sense.rivers) {
                hn.f(r.x());
                hn.f(r.y());
                hn.f(r.z());
                hn.f(r.width());
                hn.f(r.speed());
            }
            int n = sense.lakes.size() + sense.falls.size() + sense.openings.size() + sense.rivers.size();
            lines.add("sense " + x0 + " " + z0 + " " + n + " " + hn.hex());
        }
        Fnv hc = new Fnv();
        for (Biome.Named b : Biome.caveBiomes()) {
            hc.s(b.name());
            hc.f(b.code());
        }
        for (int y = -80; y < 40; y++) {
            double[] w = Caves.tierWeight(y);
            hc.d(w[0]);
            hc.d(w[1]);
        }
        lines.add("table " + hc.hex());
        return lines;
    }

    /**
     * Every block the fill sets and pours in a case's chunks, a line each, as the probe's {@code dump} prints them (to
     * bisect a fill hash that differs).
     */
    public static List<String> dump(int cx, int cz, int count) {
        World world = World.of(SEED);
        Blocks blocks = new Blocks(world);
        List<String> lines = new ArrayList<>();
        int k = 0;
        for (int j = 0; j < count; j++) {
            for (int i = 0; i < count; i++) {
                int x0 = (cx + i) * 16, z0 = (cz + j) * 16;
                List<String> mine = new ArrayList<>();
                Caves.Chunk chunk = new Caves.Chunk(x0, z0, MIN_Y, MAX_Y, blocks::at, (x, y, z, b) -> {
                    mine.add("set " + x + " " + y + " " + z + " " + b);
                    blocks.set.put(Blocks.key(x, y, z), b);
                }, (x, y, z) -> mine.add("pour " + x + " " + y + " " + z), boxes(x0, z0, k++ == 0));
                Caves.fillChunk(world, chunk);
                lines.add("chunk " + x0 + " " + z0);
                lines.addAll(mine);
            }
        }
        return lines;
    }

    /** Times the fill over a case's chunks again, warm (ms a chunk). */
    static double warmFill(World world, int cx, int cz, int count, int rounds) {
        long best = Long.MAX_VALUE;
        for (int r = 0; r < rounds; r++) {
            Blocks blocks = new Blocks(world);
            long t0 = System.nanoTime();
            int k = 0;
            for (int j = 0; j < count; j++) for (int i = 0; i < count; i++) fill(world, blocks, (cx + i) * 16, (cz + j) * 16, k++ == 0);
            best = Math.min(best, System.nanoTime() - t0);
        }
        return best / 1e6 / (count * count);
    }

    @Override
    public String name() {
        return "caves-upper";
    }

    /** The probe's golden against the port, the caves reading the port's own areas (Caves.DIRECT). */
    @Override
    public boolean run(List<String> out) throws IOException {
        String name = name();
        List<String> want;
        try (InputStream in = CavesUpperCheck.class.getResourceAsStream("/goldens/" + name + ".txt")) {
            if (in == null) {
                out.add(name + ": no golden /goldens/" + name + ".txt");
                return false;
            }
            want = new String(in.readAllBytes(), StandardCharsets.UTF_8).lines().filter(l -> !l.isBlank() && !l.startsWith("#")).toList();
        }
        // the tiers the probe ran (RANGES_CAVES): "caves all", or "caves deep" for the upper tier alone
        String tiers = want.isEmpty() ? "" : want.get(0);
        if (!tiers.startsWith("caves ")) throw new IOException(name + ": the golden has no caves line");
        String off = tiers.substring(6).trim();
        World world = World.of(SEED);
        Caves.setOff(off.equals("all") ? "" : off);
        Caves.setInputs(null);
        Caves.forget();
        try {
            List<String> got = new ArrayList<>();
            got.add(tiers);
            int wrong = 0, lines = 0;
            double fillMs = 0;
            int fillChunks = 0;
            List<int[]> cases = new ArrayList<>();
            for (String l : want) {
                if (!l.startsWith("case ")) continue;
                String[] p = l.split(" ");
                int cx = Integer.parseInt(p[2]), cz = Integer.parseInt(p[3]), n = Integer.parseInt(p[4]);
                cases.add(new int[] {cx, cz, n});
                got.add(l);
                long[] ns = new long[1];
                got.addAll(runCase(world, cx, cz, n, ns));
                fillMs += ns[0] / 1e6;
                fillChunks += n * n;
                out.add(String.format("%s: %s: fill %.2f ms a chunk cold", name, p[1], ns[0] / 1e6 / (n * n)));
            }
            for (int k = 0; k < Math.max(want.size(), got.size()); k++) {
                String w = k < want.size() ? want.get(k) : "(none)", g = k < got.size() ? got.get(k) : "(none)";
                lines++;
                if (!w.equals(g)) {
                    if (wrong++ < 12) out.add(name + ": DIFFERS\n    Rust: " + w + "\n    Java: " + g);
                }
            }
            out.add(String.format("%s (caves %s): %d of %d lines match Rust (%d chunks; fill %.2f ms a chunk cold)", name, off, lines - wrong,
                    lines, fillChunks, fillMs / Math.max(fillChunks, 1)));
            for (String l : want) {
                if (!l.startsWith("case ")) continue;
                String[] p = l.split(" ");
                out.add(String.format("%s: %s: fill %.2f ms a chunk warm", name, p[1],
                        warmFill(world, Integer.parseInt(p[2]), Integer.parseInt(p[3]), Integer.parseInt(p[4]), 3)));
            }
            return wrong == 0;
        } finally {
            Caves.setOff(null);
            Caves.forget();
        }
    }
}
