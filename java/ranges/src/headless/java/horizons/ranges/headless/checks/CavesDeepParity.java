package horizons.ranges.headless.checks;

import horizons.ranges.map.Ops;
import horizons.ranges.map.Placed;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.Caves;
import horizons.ranges.map.caves.deep.Cavern;
import horizons.ranges.map.caves.deep.Deep;
import horizons.ranges.map.caves.deep.Region;
import horizons.ranges.map.caves.deep.River;
import horizons.ranges.map.caves.deep.Settle;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * The caves-deep area's parity run, shared by the CavesDeep*Check classes: replays what the Rust probe
 * (java/ranges/rust-probe/caves-deep, built with {@code --features full}) did, in its order, and keeps every line it
 * would write to goldens/caves-deep-{regions,sites,chunks,points}.txt, with the timings of each phase. Run once (the
 * first check to ask runs it); each check compares its own file.
 */
final class CavesDeepParity {
    private CavesDeepParity() {}

    static final long SEED = 20261112L;
    /** The region and site cells probed (512-block cells), as the probe's I, J. */
    static final long I0 = 8, I1 = 15, J0 = -16, J1 = -9;
    /** The regions' patch (region cells start at 0) and the sites' patch (site cells start half a tile off). */
    static final int[] PATCH = {8 * 512, -16 * 512, 16 * 512 - 1, -8 * 512 - 1};
    static final int[] SPATCH = {8 * 512 - 8192, -16 * 512 - 8192, 16 * 512 - 8192 - 1, -8 * 512 - 8192 - 1};

    // ---- hashing (the probe's H: FNV-1a 64 over little-endian bytes) ---------------------------------------------------

    static final class H {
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

        void s(String v) {
            for (byte x : v.getBytes(StandardCharsets.UTF_8)) b(x);
            b(0xFF);
        }

        void q(double v) {
            i(q1024(v));
        }

        String hex() {
            return String.format("%016x", h);
        }
    }

    /** Rust's {@code (v * 1024.0).round() as i32}: half away from zero, saturating, NaN 0. */
    static int q1024(double v) {
        return (int) Ops.round(v * 1024.0);
    }

    static int code(Deep.Put.Op op) {
        return switch (op) {
            case SET -> 0;
            case SEAL -> 1;
            case DAMP -> 2;
            case COAT -> 3;
        };
    }

    static void hashPuts(H h, int x, int z, Deep.Puts out) {
        if (out.isEmpty()) return;
        h.i(x);
        h.i(z);
        h.i(out.n);
        for (int k = 0; k < out.n; k++) {
            h.i(out.y[k]);
            h.i(code(out.op[k]));
            h.s(out.block[k]);
        }
    }

    // ---- the made-up vanilla caves (the probe's base, copied exactly) ---------------------------------------------------

    static Caves.Cell base(int x, int y, int z) {
        if (y <= -63) return Caves.Cell.OTHER;
        int ty = Math.floorMod(y + 64, 14);
        boolean a = Math.floorMod(x, 24) < 5 && ty < 5;
        boolean b = Math.floorMod(z, 28) < 4 && ty >= 2 && ty < 7;
        int hx = Math.floorDiv(x, 48), hz = Math.floorDiv(z, 48);
        int mx = Math.floorMod(x, 48), mz = Math.floorMod(z, 48);
        boolean c = Math.floorMod(hx + hz, 3) == 0 && mx >= 8 && mx < 40 && mz >= 8 && mz < 40 && y >= -40 && y < -24;
        int h = x * 0x9E3779B1 ^ y * 0x85EBCA77 ^ z * 0xC2B2AE3D;
        h ^= h >>> 15;
        h *= 0x2C1B3C6D;
        h ^= h >>> 12;
        if (a || b || c) {
            if (y < -54) return Caves.Cell.LAVA;
            if (Math.floorMod(Math.floorDiv(x, 64) * 7 + Math.floorDiv(z, 64) * 3, 5) == 0 && y < -44) return Caves.Cell.WATER;
            return Caves.Cell.AIR;
        }
        return Integer.remainderUnsigned(h, 61) == 0 ? Caves.Cell.ORE : Caves.Cell.SOLID;
    }

    /** The made-up caves' block names (the probe's base_name). */
    static String baseName(int x, int y, int z) {
        return switch (base(x, y, z)) {
            case AIR -> "minecraft:cave_air";
            case WATER -> "minecraft:water";
            case LAVA -> "minecraft:lava";
            case ORE -> "minecraft:deepslate_iron_ore";
            case OTHER -> "minecraft:bedrock";
            default -> "minecraft:deepslate";
        };
    }

    static final Comparator<int[]> XYZ = (a, b) -> a[0] != b[0] ? Integer.compare(a[0], b[0])
            : a[1] != b[1] ? Integer.compare(a[1], b[1]) : Integer.compare(a[2], b[2]);

    /** A chunk filled over the made-up caves: the final blocks it set (last write wins) and the blocks it poured. */
    static final class Filled {
        final Map<Long, String> set = new HashMap<>();
        final List<int[]> pours = new ArrayList<>();
        double ms;

        String at(int x, int y, int z) {
            return set.get(Deep.key(x, y, z));
        }

        /** The blocks set, in Rust's BTreeMap order (x, y, z). */
        List<int[]> keys() {
            List<int[]> out = new ArrayList<>();
            for (long k : set.keySet()) out.add(new int[] {Deep.keyX(k), Deep.keyY(k), Deep.keyZ(k)});
            out.sort(XYZ);
            return out;
        }

        long hash() {
            H h = new H();
            for (int[] p : keys()) {
                h.i(p[0]);
                h.i(p[1]);
                h.i(p[2]);
                h.s(at(p[0], p[1], p[2]));
            }
            return h.h;
        }
    }

    static Filled fill(World world, int x0, int z0, int[] boxes) {
        Filled f = new Filled();
        Caves.Look look = (x, y, z) -> {
            String b = f.set.get(Deep.key(x, y, z));
            return b != null ? Caves.cell(b) : base(x, y, z);
        };
        Caves.Chunk chunk = new Caves.Chunk(x0, z0, -64, 319, look, (x, y, z, b) -> f.set.put(Deep.key(x, y, z), b),
                (x, y, z) -> f.pours.add(new int[] {x, y, z}), boxes);
        long t0 = System.nanoTime();
        Deep.fill(world, chunk);
        f.ms = (System.nanoTime() - t0) / 1e6;
        f.pours.sort(XYZ);
        return f;
    }

    /** settle.rs faults over a filled chunk's deep band: bodies, floating blocks, unsupported blocks, a hash. */
    static String faults(Filled f, int x0, int z0) {
        Settle.Faults r = Settle.faults(new int[] {x0, Deep.FLOOR - 6, z0}, new int[] {x0 + 15, Deep.TOP, z0 + 15}, p -> {
            String b = f.at(p[0], p[1], p[2]);
            return b != null ? b : baseName(p[0], p[1], p[2]);
        });
        H h = new H();
        for (var e : r.floating.entrySet()) {
            h.s(e.getKey());
            h.i(e.getValue());
        }
        for (var e : r.unsupported.entrySet()) {
            h.s(e.getKey());
            h.i(e.getValue());
        }
        return r.bodies + " " + r.floatingBlocks() + " " + r.unsupportedBlocks() + " " + h.hex();
    }

    // ---- the run -------------------------------------------------------------------------------------------------------

    final List<String> regions = new ArrayList<>(), sites = new ArrayList<>(), chunks = new ArrayList<>(),
            points = new ArrayList<>();
    double regionMs, heartsMs, siteMs, siteWarmMs, fillMs, decorateMs, fillWarmMs, decorateWarmMs, pointsMs;
    int nChunks;

    private static CavesDeepParity run;
    private static Throwable failed;

    /** The run (done once). */
    static synchronized CavesDeepParity get() throws Exception {
        if (failed != null) throw new IllegalStateException("the caves-deep run threw before", failed);
        if (run == null) {
            try {
                CavesDeepParity p = new CavesDeepParity();
                p.go();
                run = p;
            } catch (Throwable e) {
                failed = e;
                throw e;
            }
        }
        return run;
    }

    private static void addChunk(List<int[]> chunks, double x, double z, boolean boxed) {
        int x0 = Math.floorDiv((int) Math.floor(x), 16) * 16, z0 = Math.floorDiv((int) Math.floor(z), 16) * 16;
        for (int[] c : chunks) if (c[0] == x0 && c[1] == z0) return;
        chunks.add(new int[] {x0, z0, boxed ? 1 : 0});
    }

    private void go() {
        World world = World.of(SEED);
        world.home();

        // ---- regions
        long t0 = System.nanoTime();
        List<Object[]> regs = new ArrayList<>();
        for (long j = J0; j <= J1; j++)
            for (long i = I0; i <= I1; i++) regs.add(new Object[] {i, j, Region.region(world, i, j)});
        regionMs = (System.nanoTime() - t0) / 1e6 / regs.size();
        t0 = System.nanoTime();
        Deep.Puts puts = new Deep.Puts();
        for (Object[] o : regs) {
            Region r = (Region) o[2];
            if (r == null) {
                regions.add("region " + o[0] + " " + o[1] + " -");
                continue;
            }
            StringBuilder line = new StringBuilder(String.format("region %d %d %s %d %d %d", o[0], o[1], r.style.ty().label(),
                    q1024(r.c[0]), q1024(r.c[1]), q1024(r.r)));
            Cavern h = r.heart;
            if (h == null) line.append(" | -");
            else {
                int[][] b = h.bounds();
                H hash = new H();
                for (int z = b[0][2]; z <= b[1][2]; z += 3)
                    for (int x = b[0][0]; x <= b[1][0]; x += 3) {
                        puts.clear();
                        h.column(x, z, puts);
                        hashPuts(hash, x, z, puts);
                    }
                line.append(String.format(" | heart %d %d %d %d %d %s %d %d %d %d %d %d %s %d", q1024(h.c[0]), q1024(h.c[1]),
                        q1024(h.a[0]), q1024(h.a[1]), h.yf, h.lake == null ? "-" : h.lake.toString(), b[0][0], b[0][1], b[0][2],
                        b[1][0], b[1][1], b[1][2], hash.hex(), q1024(h.darkShare())));
            }
            regions.add(line.toString());
        }
        heartsMs = (System.nanoTime() - t0) / 1e6;

        // ---- sites
        t0 = System.nanoTime();
        List<Object[]> sts = new ArrayList<>();
        for (long j = J0; j <= J1; j++)
            for (long i = I0; i <= I1; i++) sts.add(new Object[] {i, j, Deep.why(world, i, j)});
        siteMs = (System.nanoTime() - t0) / 1e6 / sts.size();
        for (Object[] o : sts) {
            Deep.Why w = (Deep.Why) o[2];
            if (w.site() == null) {
                sites.add("site " + o[0] + " " + o[1] + " ! " + w.error());
                continue;
            }
            Deep s = w.site();
            H hash = new H();
            for (int z = s.min[2]; z <= s.max[2]; z += 2)
                for (int x = s.min[0]; x <= s.max[0]; x += 2) {
                    puts.clear();
                    s.column(x, z, puts);
                    hashPuts(hash, x, z, puts);
                }
            sites.add(String.format("site %d %d %s %d %d %d %d %d %d %s", o[0], o[1], s.ty.label(), s.min[0], s.min[1], s.min[2],
                    s.max[0], s.max[1], s.max[2], hash.hex()));
        }
        // (warm: the same choice again, the map's tiles built)
        t0 = System.nanoTime();
        for (long j = J0; j <= J1; j++)
            for (long i = I0; i <= I1; i++) Deep.why(world, i, j);
        siteWarmMs = (System.nanoTime() - t0) / 1e6 / sts.size();

        // ---- chunks
        List<int[]> list = new ArrayList<>();
        Map<String, Integer> perStyle = new HashMap<>();
        for (Object[] o : regs) {
            Region r = (Region) o[2];
            if (r == null) continue;
            int n = perStyle.getOrDefault(r.style.ty().label(), 0);
            if (n >= 2) continue;
            perStyle.put(r.style.ty().label(), n + 1);
            addChunk(list, r.c[0], r.c[1], false);
            addChunk(list, r.c[0] + 0.5 * r.r, r.c[1] + 8.0, false);
            addChunk(list, r.c[0] - 20.0, r.c[1] - 0.6 * r.r, false);
        }
        List<Region> coppers = new ArrayList<>();
        for (Region r : Region.regionsIn(world, PATCH[0], PATCH[1], PATCH[2], PATCH[3]))
            if (r.style == Region.Style.COPPER && coppers.size() < 3) coppers.add(r);
        for (int k = 0; k < coppers.size(); k++) {
            Region r = coppers.get(k);
            addChunk(list, r.c[0] + 24.0, r.c[1] + 24.0, k == 0);
            addChunk(list, r.c[0] - 40.0, r.c[1] + 10.0, false);
            addChunk(list, r.c[0] + 90.0, r.c[1] - 60.0, false);
        }
        Map<String, Integer> perType = new HashMap<>();
        for (Object[] o : sts) {
            Deep s = ((Deep.Why) o[2]).site();
            if (s == null) continue;
            int n = perType.getOrDefault(s.ty.label(), 0);
            if (n >= 2) continue;
            perType.put(s.ty.label(), n + 1);
            addChunk(list, (s.min[0] + s.max[0]) / 2.0, (s.min[2] + s.max[2]) / 2.0, false);
            if (s.plan instanceof River p) {
                double[][] pts = p.points();
                addChunk(list, pts[0][0], pts[0][1], false);
                for (int c = 1; c < Math.min(p.cascades.length, 3); c++) {
                    int k = p.cascades[c][0];
                    addChunk(list, pts[k][0], pts[k][1], false);
                }
            }
            if (s.ty == Deep.Type.RIVER) {
                int found = 0;
                scan:
                for (int z0 = s.min[2]; z0 <= s.max[2]; z0 += 16)
                    for (int x0 = s.min[0]; x0 <= s.max[0]; x0 += 16)
                        if (Deep.channel(world, x0 + 8, z0 + 8) != null) {
                            addChunk(list, x0 + 8, z0 + 8, false);
                            if (++found == 2) break scan;
                        }
            }
        }
        double total = 0.0, deco = 0.0;
        for (int[] c : list) {
            int x0 = c[0], z0 = c[1];
            boolean boxed = c[2] == 1;
            int[] boxes = boxed ? new int[] {x0 + 2, -40, z0 + 3, x0 + 9, -30, z0 + 12} : new int[0];
            Filled raw;
            System.setProperty("ranges.settle", "off");
            try {
                raw = fill(world, x0, z0, boxes);
            } finally {
                System.clearProperty("ranges.settle");
            }
            Filled f = fill(world, x0, z0, boxes);
            total += f.ms;
            H hp = new H();
            for (int[] p : f.pours) {
                hp.i(p[0]);
                hp.i(p[1]);
                hp.i(p[2]);
            }
            // the decoration, over the filled chunk
            Caves.Look look = (x, y, z) -> {
                String b = f.at(x, y, z);
                return b != null ? Caves.cell(b) : base(x, y, z);
            };
            List<Placed> plan = new ArrayList<>();
            long t1 = System.nanoTime();
            Deep.decorate(world, x0, z0, look, plan);
            deco += (System.nanoTime() - t1) / 1e6;
            plan.sort((a, b) -> {
                int k = XYZ.compare(new int[] {a.x(), a.y(), a.z()}, new int[] {b.x(), b.y(), b.z()});
                return k != 0 ? k : a.block().compareTo(b.block());
            });
            List<Placed> dedup = new ArrayList<>();
            for (Placed p : plan) if (dedup.isEmpty() || !dedup.get(dedup.size() - 1).equals(p)) dedup.add(p);
            H hd = new H();
            for (Placed p : dedup) {
                hd.i(p.x());
                hd.i(p.y());
                hd.i(p.z());
                hd.s(p.block());
            }
            chunks.add(String.format("chunk %d %d %d %d %016x %d %s %d %s | %d %016x %s | %s", x0, z0, c[2], f.set.size(), f.hash(),
                    f.pours.size(), hp.hex(), dedup.size(), hd.hex(), raw.set.size(), raw.hash(), faults(raw, x0, z0),
                    faults(f, x0, z0)));
        }
        nChunks = list.size();
        fillMs = total / list.size();
        decorateMs = deco / list.size();
        // (warm: every chunk filled and decorated again)
        total = 0.0;
        deco = 0.0;
        for (int[] c : list) {
            int x0 = c[0], z0 = c[1];
            int[] boxes = c[2] == 1 ? new int[] {x0 + 2, -40, z0 + 3, x0 + 9, -30, z0 + 12} : new int[0];
            Filled f = fill(world, x0, z0, boxes);
            total += f.ms;
            Caves.Look look = (x, y, z) -> {
                String b = f.at(x, y, z);
                return b != null ? Caves.cell(b) : base(x, y, z);
            };
            long t1 = System.nanoTime();
            Deep.decorate(world, x0, z0, look, new ArrayList<>());
            deco += (System.nanoTime() - t1) / 1e6;
        }
        fillWarmMs = total / list.size();
        decorateWarmMs = deco / list.size();

        // ---- points
        t0 = System.nanoTime();
        int[][] patches = {PATCH, SPATCH};
        for (int n = 0; n < 2; n++) {
            int px0 = patches[n][0], pz0 = patches[n][1], px1 = patches[n][2], pz1 = patches[n][3];
            for (int z = pz0; z <= pz1; z += 48) {
                H h = new H(), hs = new H();
                int[] found = new int[4];
                for (int x = px0; x <= px1; x += 48) {
                    point(world, x, z, h, found);
                    if (((x - px0) / 48) % 4 == 0 && ((z - pz0) / 48) % 4 == 0) senseHash(world, x, z, hs, found);
                }
                points.add(String.format("row %d %d %s %s %d %d %d %d", n, z, h.hex(), hs.hex(), found[0], found[1], found[2], found[3]));
            }
        }
        for (Object[] o : sts) {
            Deep s = ((Deep.Why) o[2]).site();
            if (s == null || !(s.plan instanceof River p)) continue;
            H h = new H(), hs = new H();
            int[] found = new int[4];
            double[][] pts = p.points();
            for (int k = 0; k < pts.length; k += 6) {
                int x = (int) Math.floor(pts[k][0]), z = (int) Math.floor(pts[k][1]);
                point(world, x, z, h, found);
                senseHash(world, x, z, hs, found);
            }
            points.add(String.format("course %d %d %s %s %d %d %d %d", o[0], o[1], h.hex(), hs.hex(), found[0], found[1], found[2],
                    found[3]));
        }
        pointsMs = (System.nanoTime() - t0) / 1e6;
    }

    private static final int[] YS = {-60, -53, -48, -40, -32, -24, -18, -12, -10};

    static void point(World world, int x, int z, H h, int[] found) {
        Region.At at = Region.at(world, x, z);
        if (at != null) {
            h.s(at.style().ty().label());
            h.q(at.w());
            found[0]++;
        } else h.i(-1);
        Region.Band band = Region.biomeBand(world, x, z);
        if (band != null) {
            h.s(band.style().ty().label());
            h.i(band.lo());
            h.i(band.hi());
        } else h.i(-1);
        for (int y : YS) {
            Deep.Block b = Deep.block(world, x, y, z);
            if (b != null) {
                h.s(b.block());
                found[1]++;
            } else h.i(-1);
        }
        Deep.Channel ch = Deep.channel(world, x, z);
        if (ch != null) {
            h.i(ch.level());
            h.q(ch.currentX());
            h.q(ch.currentZ());
            found[2]++;
        } else h.i(-1);
        for (int y : new int[] {-40, -30, -20}) {
            float[] c = Deep.current(world, x, y, z);
            if (c != null) {
                h.q(c[0]);
                h.q(c[1]);
            } else h.i(-1);
        }
        List<Caves.Site> near = Deep.sitesNear(world, x, z, 40);
        h.i(near.size());
        for (Caves.Site s : near)
            for (int v : new int[] {s.minX(), s.minY(), s.minZ(), s.maxX(), s.maxY(), s.maxZ()}) h.i(v);
    }

    static void senseHash(World world, int x, int z, H hs, int[] found) {
        Caves.Sense sense = new Caves.Sense();
        Deep.sense(world, x, z, sense);
        hs.i(sense.lakes.size());
        for (Caves.Lake l : sense.lakes) {
            hs.q(l.x());
            hs.q(l.y());
            hs.q(l.z());
            hs.q(l.reach());
        }
        hs.i(sense.falls.size());
        for (Caves.Fall f : sense.falls) {
            hs.q(f.x());
            hs.q(f.y());
            hs.q(f.z());
            hs.q(f.drop());
        }
        hs.i(sense.rivers.size());
        for (Caves.River r : sense.rivers) {
            hs.q(r.x());
            hs.q(r.y());
            hs.q(r.z());
            hs.q(r.width());
            hs.q(r.speed());
        }
        found[3] += sense.lakes.size() + sense.falls.size() + sense.rivers.size();
    }

    // ---- the goldens ---------------------------------------------------------------------------------------------------

    static List<String> golden(String name) throws IOException {
        InputStream in = CavesDeepParity.class.getResourceAsStream("/goldens/" + name);
        if (in == null) throw new IOException("no golden /goldens/" + name);
        List<String> out = new ArrayList<>();
        try (BufferedReader r = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8))) {
            for (String l; (l = r.readLine()) != null; )
                if (!l.isBlank() && !l.startsWith("#")) out.add(l.stripTrailing());
        }
        return out;
    }

    /** Compares a file's lines with the run's: the first few differences into the report. */
    static boolean same(String name, List<String> got, List<String> out) throws IOException {
        List<String> want = golden(name);
        int bad = 0;
        for (int i = 0; i < Math.max(want.size(), got.size()); i++) {
            String w = i < want.size() ? want.get(i) : "(none)", g = i < got.size() ? got.get(i) : "(none)";
            if (w.equals(g)) continue;
            if (bad++ < 8) out.add(String.format("  %s line %d:%n    Rust: %s%n    Java: %s", name, i + 1, w, g));
        }
        out.add(String.format("  %s: %d lines, %s", name, want.size(), bad == 0 ? "all exact" : bad + " differ"));
        // (-PgoldensOut=DIR on mapCheck: a differing golden written there from Java's output, its header kept, a line
        // saying why added: the regeneration, copied into resources/goldens by hand once the difference is understood)
        String dir = System.getProperty("ranges.goldens.out");
        String why = System.getProperty("ranges.goldens.why", "");
        if (bad > 0 && dir != null) {
            List<String> file = new ArrayList<>();
            try (InputStream in = CavesDeepParity.class.getResourceAsStream("/goldens/" + name);
                    BufferedReader r = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8))) {
                for (String l; (l = r.readLine()) != null; ) if (l.startsWith("#")) file.add(l);
            }
            if (!why.isBlank()) file.add("# " + why);
            file.addAll(got);
            java.nio.file.Files.createDirectories(java.nio.file.Path.of(dir));
            java.nio.file.Files.write(java.nio.file.Path.of(dir, name), file, StandardCharsets.UTF_8);
        }
        return bad == 0;
    }
}
