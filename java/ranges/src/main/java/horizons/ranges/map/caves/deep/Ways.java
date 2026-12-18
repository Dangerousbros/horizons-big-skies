package horizons.ranges.map.caves.deep;

import static horizons.ranges.map.caves.deep.Deep.noise3;

import horizons.ranges.map.Column;
import horizons.ranges.map.Glaciers;
import horizons.ranges.map.Ops;
import horizons.ranges.map.Sites;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.Caves;
import horizons.ranges.map.caves.Caves.Cell;
import horizons.ranges.map.caves.Caves.Chunk;
import horizons.ranges.map.caves.Caves.Sense;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * The ways to a deep river (Java only; not in Horizon's Rust): so a player exploring the caves meets it.
 *
 * <ul>
 *   <li><b>Passages</b>: every 60 to 110 blocks along the course a passage leaves the walkway through the tunnel's wall
 *       and climbs, winding, at a walkable grade (a block up for every one to five along, a jump at most) to between y
 *       8 and 40 (or 12 under the ground), where vanilla's caves and the upper tier are thick, and ends in a small
 *       chamber. Each is a string of flattened, wobbling blobs, so its floor steps up like a natural ramp.
 *   <li><b>A sinkhole</b>: where the course runs under level, dry ground 12 to 96 blocks from a surface river or lake
 *       (and on half the other rivers, on any level, dry ground), a funnel 11 to 17 blocks across opens in the ground
 *       and a rough shaft drops straight into the tunnel's roof over the channel. Beside a surface water a spring pours
 *       from the shaft's wall a little under the funnel, down into the river's channel: a way down (and, swimming, up)
 *       the shaft.
 * </ul>
 *
 * <p>Everything is cut only from rock and ore, never beside water or lava the chunk already holds (vanilla's aquifers,
 * a surface stream: so a surface river is never drained), never in a structure's box, never under a volcano or a
 * glacier, never near the river's tunnel below its water (where its water would leak), and only inside the river's
 * own cell. The ways are a function of the river's plan alone, so every chunk cuts the same shape.
 */
public final class Ways {
    /** How far apart the passages leave the course (points of River.STEP blocks), least and most. */
    static final int GAP0 = 15, GAP1 = 28;
    /** The heights the passages climb to (their floor), least and most. */
    static final double CLIMB0 = 8.0, CLIMB1 = 40.0;
    /** Rock kept over a passage's roof, under the map's ground. */
    static final double COVER = 12.0;
    /** The share of rivers with no surface water near their course that still get a (dry) sinkhole. */
    static final double DRY_SINKS = 0.5;
    /** How far a sinkhole's middle may lie from a surface water (map toWater, blocks) to count as near it. */
    static final double NEAR_WATER = 96.0;

    /**
     * Whether the ways are cut (the system property {@code ranges.ways=off} plans them but cuts nothing, and turns off
     * the second round of river sites, Deep.why: the world as before them, for the renders' comparison).
     */
    public static final boolean ON = !"off".equals(System.getProperty("ranges.ways", "").trim());

    /** Whether the shaft is cleared of vanilla's fluids and walled off from them ({@code ranges.ways=old}: as RC3 was, a plug left). */
    static final boolean SHAFT = !"old".equals(System.getProperty("ranges.ways", "").trim());

    /** A passage: its samples a block apart (floor x y z, half-width, half-height), and its box (with its reach). */
    static final class Passage {
        final double[] x, y, z, rw, rh;
        final int n;
        final int x0, z0, x1, z1, y0, y1;

        Passage(List<double[]> s) {
            n = s.size();
            x = new double[n];
            y = new double[n];
            z = new double[n];
            rw = new double[n];
            rh = new double[n];
            double ax = Double.MAX_VALUE, az = Double.MAX_VALUE, bx = -Double.MAX_VALUE, bz = -Double.MAX_VALUE;
            double ay = Double.MAX_VALUE, by = -Double.MAX_VALUE;
            for (int i = 0; i < n; i++) {
                double[] p = s.get(i);
                x[i] = p[0];
                y[i] = p[1];
                z[i] = p[2];
                rw[i] = p[3];
                rh[i] = p[4];
                ax = Math.min(ax, p[0] - p[3]);
                bx = Math.max(bx, p[0] + p[3]);
                az = Math.min(az, p[2] - p[3]);
                bz = Math.max(bz, p[2] + p[3]);
                ay = Math.min(ay, p[1]);
                by = Math.max(by, p[1] + 2.0 * p[4]);
            }
            x0 = (int) Math.floor(ax) - 1;
            z0 = (int) Math.floor(az) - 1;
            x1 = (int) Math.ceil(bx) + 1;
            z1 = (int) Math.ceil(bz) + 1;
            y0 = (int) Math.floor(ay) - 1;
            y1 = (int) Math.ceil(by) + 1;
        }

        /** Marks the heights the passage opens in column x z ({@code open[y - lo]}). */
        void column(int x, int z, boolean[] open, int lo) {
            if (x < x0 || x > x1 || z < z0 || z > z1) return;
            double fx = x + 0.5, fz = z + 0.5;
            for (int i = 0; i < n; i++) {
                double dx = fx - this.x[i], dz = fz - this.z[i], w = rw[i];
                if (Math.abs(dx) >= w || Math.abs(dz) >= w) continue;
                double q = (dx * dx + dz * dz) / (w * w);
                if (q >= 1.0) continue;
                double e = rh[i] * Math.sqrt(1.0 - q), cy = y[i] + rh[i];
                int a = (int) Math.round(cy - e), b = (int) Math.floor(cy + e);
                for (int yy = Math.max(a, lo); yy < Math.min(b, lo + open.length); yy++) open[yy - lo] = true;
            }
        }
    }

    /**
     * A sinkhole: its middle, the map's ground there, the funnel's radius and depth, the shaft's radius, the lowest
     * height it opens (the tunnel's walkway, plus one), and its spring (null for a dry one: {fall x, fall z, the
     * spring's facing dx dz, its height, the channel's level under the fall}).
     */
    static final class Sink {
        final long seed;
        final double cx, cz, ground, big, deep, shaft;
        final int bottom;
        final int[] spring;
        final int x0, z0, x1, z1;

        Sink(long seed, double cx, double cz, double ground, double big, double deep, double shaft, int bottom, int[] spring) {
            this.seed = seed;
            this.cx = cx;
            this.cz = cz;
            this.ground = ground;
            this.big = big;
            this.deep = deep;
            this.shaft = shaft;
            this.bottom = bottom;
            this.spring = spring;
            double r = reach();
            x0 = (int) Math.floor(cx - r);
            z0 = (int) Math.floor(cz - r);
            x1 = (int) Math.ceil(cx + r);
            z1 = (int) Math.ceil(cz + r);
        }

        double reach() {
            return big + 2.0;
        }

        /** The shaft's middle at height y (it wanders a block at most). */
        double[] middle(int y) {
            return new double[] {cx + noise3(seed ^ 0x51A, 0.0, y, 0.0, 22.0), cz + noise3(seed ^ 0x51B, 0.0, y, 0.0, 22.0)};
        }

        /** The heights over the ground the cut reaches (the engine's surface stands up to this over the map's). */
        static final int OVER = 12;

        void column(int x, int z, boolean[] open, int lo) {
            if (x < x0 || x > x1 || z < z0 || z > z1) return;
            double fx = x + 0.5, fz = z + 0.5;
            int top = (int) Math.floor(ground) + OVER;
            for (int y = Math.max(bottom, lo); y <= Math.min(top, lo + open.length - 1); y++) {
                double d = ground - y;
                double r;
                if (d <= 0.0) r = big;
                else if (d < deep) r = shaft + (big - shaft) * Math.pow(1.0 - d / deep, 1.6);
                else r = shaft;
                r += 0.6 * noise3(seed ^ 0x51C, fx, y * 1.5, fz, 5.0);
                double[] m = middle(y);
                if (Math.hypot(fx - m[0], fz - m[1]) < r) open[y - lo] = true;
            }
        }

        /** Whether column x z lies in the funnel's mouth (Detail leaves it open and bare). */
        boolean mouth(int x, int z) {
            return Math.hypot(x + 0.5 - cx, z + 0.5 - cz) <= big + 1.5;
        }
    }

    final Passage[] passages;
    final Sink sink;
    /** The river they lead to. */
    final River river;
    /** Everything's columns: x0 z0 x1 z1 (inclusive), and the heights, y0 y1. */
    final int[] box;

    private Ways(River river, Passage[] passages, Sink sink) {
        this.river = river;
        this.passages = passages;
        this.sink = sink;
        int ax = Integer.MAX_VALUE, az = Integer.MAX_VALUE, bx = Integer.MIN_VALUE, bz = Integer.MIN_VALUE;
        int ay = Integer.MAX_VALUE, by = Integer.MIN_VALUE;
        for (Passage p : passages) {
            ax = Math.min(ax, p.x0);
            az = Math.min(az, p.z0);
            bx = Math.max(bx, p.x1);
            bz = Math.max(bz, p.z1);
            ay = Math.min(ay, p.y0);
            by = Math.max(by, p.y1);
        }
        if (sink != null) {
            ax = Math.min(ax, sink.x0);
            az = Math.min(az, sink.z0);
            bx = Math.max(bx, sink.x1);
            bz = Math.max(bz, sink.z1);
            ay = Math.min(ay, sink.bottom);
            by = Math.max(by, (int) Math.floor(sink.ground) + Sink.OVER);
        }
        box = new int[] {ax, az, bx, bz, ay, by};
    }

    boolean isEmpty() {
        return passages.length == 0 && sink == null;
    }

    // ---- the plan -------------------------------------------------------------------------------------------------------

    /** A river's ways, chosen from its course and the map over it, inside its cell (x0 z0 x1 z1). */
    static Ways plan(World world, River r, double[] cell) {
        Ops.Rng rng = new Ops.Rng(Ops.mix(r.seed, 0x3A75L));
        int n = r.pts.length;
        double[] mid = {(cell[0] + cell[2]) / 2.0, (cell[1] + cell[3]) / 2.0};
        List<Passage> out = new ArrayList<>();
        for (int k = 6 + (int) Deep.rint(rng, 0, GAP0); k < n - 6; k += (int) Deep.rint(rng, GAP0, GAP1 + 1)) {
            // the side away from the cell's edge, mostly
            double[] p = r.pts[k], d = r.dir[k];
            double nx = -d[1], nz = d[0];
            double toMid = (mid[0] - p[0]) * nx + (mid[1] - p[1]) * nz;
            int side = (toMid >= 0.0) == (rng.f64() < 0.75) ? 1 : -1;
            double target = rng.uniform(CLIMB0, CLIMB1);
            // (a high river's passages climb 10 to 29 over its walkway, under the ground's cover as ever)
            if (r.top > Deep.TOP) target = r.around(k)[1] + 10.0 + (target - CLIMB0) * 0.6;
            Passage w = passage(world, r, Ops.mix(r.seed, k, 0x9A55L), k, side, cell, target);
            if (w != null) out.add(w);
        }
        Sink sink = sink(world, r, rng, cell);
        Ways ways = new Ways(r, out.toArray(new Passage[0]), sink);
        return ways;
    }

    private static double edge(double[] cell, double x, double z) {
        return Math.min(Math.min(x - cell[0], cell[2] - x), Math.min(z - cell[1], cell[3] - z));
    }

    /** A passage leaving the walkway at course point k on the side given, climbing to about {@code target}; null if the
     * ground doesn't let it. */
    private static Passage passage(World world, River r, long ps, int k, int side, double[] cell, double target) {
        Ops.Rng rng = new Ops.Rng(ps);
        double[] p = r.pts[k], d = r.dir[k];
        double nx = -d[1] * side, nz = d[0] * side;
        int lmax = r.around(k)[1];
        double off = r.half[k] + r.ledge[k] * 0.5;
        double x = p[0] + nx * off, z = p[1] + nz * off, f = lmax + 1;
        double a = Math.atan2(nz, nx);
        double g0 = rng.uniform(0.5, 0.8), bias = rng.normal() * 0.015;
        double rw0 = rng.uniform(1.7, 2.4), rh0 = rng.uniform(1.6, 2.1);
        double[] mid = {(cell[0] + cell[2]) / 2.0, (cell[1] + cell[3]) / 2.0};
        List<double[]> s = new ArrayList<>();
        for (int t = 0; t < 400; t++) {
            double rw = rw0 * (1.0 + 0.25 * noise3(ps, t, 0.0, 0.0, 9.0));
            double rh = rh0 * (1.0 + 0.2 * noise3(ps ^ 1, t, 0.0, 0.0, 11.0));
            s.add(new double[] {x, f, z, rw, rh});
            if (f >= target) break;
            Column c = world.cachedColumn((int) Math.floor(x), (int) Math.floor(z));
            if (c.toSea < Deep.SEA_CLEAR || c.peak == 2 || c.ground < 40.0f) return null;
            // (under the ground's cover: it ends here, a chamber)
            if (f + 2.0 * rh + COVER > c.ground) break;
            // the way on: a wander, turned home near the cell's edge
            a += 0.13 * noise3(ps ^ 2, t, 0.0, 0.0, 14.0) + bias;
            double e = edge(cell, x, z);
            if (e < 48.0) {
                double turn = Math.atan2(mid[1] - z, mid[0] - x) - a;
                while (turn > Math.PI) turn -= 2.0 * Math.PI;
                while (turn < -Math.PI) turn += 2.0 * Math.PI;
                a += turn * 0.12;
            }
            double grade = t < 5 ? 0.0 : Ops.clamp(g0 + 0.4 * noise3(ps ^ 3, t, 0.0, 0.0, 16.0), 0.2, 1.0);
            x += Math.cos(a);
            z += Math.sin(a);
            f += grade;
            if (edge(cell, x, z) < rw0 * 1.3 + 2.0 + 6.0) break;
            // never by the tunnel elsewhere at or under its walkway (its water would leak in); over it, it may open in
            River.On on = r.near(x, z);
            if (on != null && Math.abs(on.k() - k) > 5) {
                int j = on.k();
                double reach = r.half[j] + r.ledge[j] + River.SHELL + rw0 * 1.3 + 2.0;
                if (on.d() < reach && f <= r.around(j)[1] + 2) return null;
            }
        }
        if (s.size() < 12) return null;
        // the end: a chamber
        double[] last = s.get(s.size() - 1);
        s.add(new double[] {last[0], last[1], last[2], last[3] * 1.9, last[4] * 1.5});
        Passage w = new Passage(s);
        // clear of the trial chambers and ancient cities, of every region's heart, and inside the cell
        List<double[]> pts = new ArrayList<>();
        for (int i = 0; i < w.n; i += 4) pts.add(new double[] {w.x[i], w.z[i]});
        if (!Deep.clearOfStructures(world, new double[] {w.x0, w.z0, w.x1, w.z1}, pts, 6.0)) return null;
        if (w.x0 < cell[0] + 3 || w.x1 > cell[2] - 3 || w.z0 < cell[1] + 3 || w.z1 > cell[3] - 3) return null;
        for (Region g : Region.regionsIn(world, w.x0, w.z0, w.x1, w.z1)) {
            if (g.heart == null) continue;
            int[][] h = g.heart.bounds();
            if (h[0][0] <= w.x1 + 8 && h[1][0] >= w.x0 - 8 && h[0][2] <= w.z1 + 8 && h[1][2] >= w.z0 - 8) return null;
        }
        return w;
    }

    /** Villages (structure_sets.json: spacing, separation, salt) and how far a sinkhole keeps from a village's start. */
    static final int[] VILLAGES = {34, 8, 10_387_312};
    static final double VILLAGE_CLEAR = 128.0;

    /**
     * The middles of the villages that may start within VILLAGE_CLEAR of a cell: each village cell's start where the map's
     * siting puts it (Sites.choose, as StructureSites does in the game; RC3: a village's path laid over a sinkhole's
     * funnel at 821 218 closed it). A start whose biome then has no village is kept clear of all the same.
     */
    private static List<double[]> villagesNear(World world, double[] cell) {
        long seed = world.seed();
        int spacing = VILLAGES[0], limit = VILLAGES[0] - VILLAGES[1];
        double span = spacing * 16.0;
        List<double[]> out = new ArrayList<>();
        int rx0 = (int) Math.floor((cell[0] - VILLAGE_CLEAR) / span) - 1, rx1 = (int) Math.floor((cell[2] + VILLAGE_CLEAR) / span);
        int rz0 = (int) Math.floor((cell[1] - VILLAGE_CLEAR) / span) - 1, rz1 = (int) Math.floor((cell[3] + VILLAGE_CLEAR) / span);
        for (int rz = rz0; rz <= rz1; rz++)
            for (int rx = rx0; rx <= rx1; rx++) {
                int[] vanilla = Deep.spreadStart(seed, VILLAGES[0], VILLAGES[1], VILLAGES[2], rx, rz);
                int[] start = vanilla;
                Sites.Choice c = Sites.choose(world, Sites.Kind.VILLAGE, new int[] {rx * spacing, rz * spacing}, limit, vanilla);
                if (c instanceof Sites.Choice.Drop) continue;
                if (c instanceof Sites.Choice.Move m) start = new int[] {m.x(), m.z()};
                int[] mid = Sites.centre(start);
                if (mid[0] < cell[0] - VILLAGE_CLEAR || mid[0] > cell[2] + VILLAGE_CLEAR || mid[1] < cell[1] - VILLAGE_CLEAR
                        || mid[1] > cell[3] + VILLAGE_CLEAR) continue;
                out.add(new double[] {mid[0], mid[1]});
            }
        return out;
    }

    /** The river's sinkhole, if the ground over its course suits one: dry, level, clear of the sea, volcanoes, glaciers
     * and surface water, nearest a surface river or lake. */
    private static Sink sink(World world, River r, Ops.Rng rng, double[] cell) {
        int n = r.pts.length;
        long seed = Ops.mix(r.seed, 0x5124L);
        double big = rng.uniform(5.5, 8.5), deep = rng.uniform(9.0, 15.0), shaft = rng.uniform(3.0, 3.6);
        double dry = rng.f64();
        int best = -1;
        double score = Double.MAX_VALUE;
        List<double[]> villages = villagesNear(world, cell);
        for (int k = 6; k < n - 6; k += 3) {
            double[] p = r.pts[k];
            if (r.half[k] < 2.0 || r.height[k] < 5.0) continue;
            boolean byVillage = false;
            for (double[] v : villages) byVillage |= Math.hypot(v[0] - p[0], v[1] - p[1]) < VILLAGE_CLEAR;
            if (byVillage) continue;
            boolean nearFall = false;
            for (int[] c : r.cascades) nearFall |= Math.abs(c[0] - k) <= 3;
            if (nearFall) continue;
            Column c = world.cachedColumn((int) Math.floor(p[0]), (int) Math.floor(p[1]));
            if (c.water > Column.DRY || c.peak != 0 || c.toSea < 120.0f || c.ground < 63.0f || c.ground > 170.0f) continue;
            if (c.toWater < big + 6.0) continue;
            if (edge(cell, p[0], p[1]) < big + 8.0) continue;
            boolean ok = Glaciers.ice(world, (int) Math.floor(p[0]), (int) Math.floor(p[1])).t() <= 0.0;
            for (int q = 0; q < 8 && ok; q++) {
                double an = q * Math.PI / 4.0;
                int rx = (int) Math.floor(p[0] + (big + 3.0) * Math.cos(an)), rz = (int) Math.floor(p[1] + (big + 3.0) * Math.sin(an));
                Column e = world.cachedColumn(rx, rz);
                ok = e.water <= Column.DRY && e.peak == 0 && Math.abs(e.ground - c.ground) <= 7.0f && e.toWater >= 3.0f;
            }
            if (!ok) continue;
            double sc = c.toWater <= NEAR_WATER ? Math.abs(c.toWater - (big + 14.0)) : 1000.0 + c.toWater;
            if (sc < score) {
                score = sc;
                best = k;
            }
        }
        if (best < 0) return null;
        boolean wet = score < 1000.0;
        if (!wet && dry >= DRY_SINKS) return null;
        double[] p = r.pts[best];
        if (!Deep.clearOfStructures(world, new double[] {p[0] - big, p[1] - big, p[0] + big, p[1] + big},
                List.<double[]>of(p), big + 2.0)) return null;
        Column c = world.cachedColumn((int) Math.floor(p[0]), (int) Math.floor(p[1]));
        int bottom = r.around(best)[1] + 1;
        int[] spring = null;
        if (wet) {
            // the fall's column a block off the middle (inside the shaft however it wanders), the spring in the wall
            // beyond it, facing back; its height under the funnel
            int[][] dirs = {{1, 0}, {-1, 0}, {0, 1}, {0, -1}};
            int[] dd = dirs[(int) Deep.rint(rng, 0, 4)];
            int fx = (int) Math.floor(p[0]) + dd[0], fz = (int) Math.floor(p[1]) + dd[1];
            int ys = (int) Math.floor(c.ground - deep) - 3;
            int level = r.level[best];
            if (ys > bottom + 8) spring = new int[] {fx, fz, dd[0], dd[1], ys, level};
        }
        return new Sink(seed, p[0], p[1], c.ground, big, deep, shaft, bottom, spring);
    }

    // ---- the fill ---------------------------------------------------------------------------------------------------------

    private static boolean wetCell(Cell c) {
        return c == Cell.WATER || c == Cell.LAVA;
    }

    private static boolean inside(Chunk chunk, int x, int z) {
        return x >= chunk.x0 && x < chunk.x0 + 16 && z >= chunk.z0 && z < chunk.z0 + 16;
    }

    /**
     * Cuts the ways in the chunk: rock and ore to air, never beside a fluid the chunk holds, never in a structure's
     * piece (or within a block of one: {@code pieces}, each {min x y z, max x y z}; a mineshaft's whole box would
     * stop a passage dead).
     */
    void fill(Chunk chunk, int[][] pieces) {
        if (!ON) return;
        // (kept a block off every structure piece but a mineshaft's: a passage that met a mineshaft's corridor was
        // left walled off from it, RC3 at 725 30 884; the ways cut through those, as vanilla's caves do)
        List<int[]> keep = new ArrayList<>();
        for (int[] b : pieces)
            if (b.length < 7 || b[6] == 0) keep.add(new int[] {b[0] - 1, b[1] - 1, b[2] - 1, b[3] + 1, b[4] + 1, b[5] + 1});
        int[][] near = keep.toArray(new int[0][]);
        if (box[0] > chunk.x0 + 15 || box[2] < chunk.x0 || box[1] > chunk.z0 + 15 || box[3] < chunk.z0) return;
        int lo = Math.max(box[4], chunk.minY + 1), hi = Math.min(box[5], chunk.maxY);
        if (hi < lo) return;
        // the shaft first: a straight drop, so a pocket of vanilla's aquifer water it meets (RC3: a plug of rock and
        // water at y 32 to 37 over the river at 121 2856) is let out and walled off, not left as a plug
        if (sink != null && SHAFT) shaft(chunk, near, lo, hi);
        boolean[] open = new boolean[hi - lo + 1];
        for (int z = Math.max(chunk.z0, box[1]); z <= Math.min(chunk.z0 + 15, box[3]); z++)
            for (int x = Math.max(chunk.x0, box[0]); x <= Math.min(chunk.x0 + 15, box[2]); x++) {
                Arrays.fill(open, false);
                for (Passage p : passages) p.column(x, z, open, lo);
                if (sink != null && !SHAFT) sink.column(x, z, open, lo);
                for (int i = 0; i < open.length; i++) {
                    if (!open[i]) continue;
                    int y = lo + i;
                    Cell cell = chunk.look.at(x, y, z);
                    if (cell != Cell.SOLID && cell != Cell.ORE) continue;
                    if (Deep.inBoxes(near, x, y, z)) continue;
                    if ((inside(chunk, x + 1, z) && wetCell(chunk.look.at(x + 1, y, z)))
                            || (inside(chunk, x - 1, z) && wetCell(chunk.look.at(x - 1, y, z)))
                            || (inside(chunk, x, z + 1) && wetCell(chunk.look.at(x, y, z + 1)))
                            || (inside(chunk, x, z - 1) && wetCell(chunk.look.at(x, y, z - 1)))
                            || wetCell(chunk.look.at(x, y + 1, z))) continue;
                    chunk.set.set(x, y, z, "minecraft:cave_air");
                }
            }
        if (sink != null && sink.spring != null) spring(chunk, sink, near);
    }

    /**
     * The sinkhole's shaft in the chunk: every block of it that is rock, ore or a fluid of vanilla's (an aquifer's
     * pocket) opened, and every fluid block left beside it (six-way: its side, over it, under it) set to stone, so the
     * shaft is open all the way down and no fluid runs into it. The river's own channel under it is left as it is.
     */
    private void shaft(Chunk chunk, int[][] near, int lo, int hi) {
        Sink s = sink;
        int ax = Math.max(chunk.x0, s.x0 - 1), bx = Math.min(chunk.x0 + 15, s.x1 + 1);
        int az = Math.max(chunk.z0, s.z0 - 1), bz = Math.min(chunk.z0 + 15, s.z1 + 1);
        int ylo = Math.max(lo, s.bottom - 1), yhi = Math.min(hi, (int) Math.floor(s.ground) + Sink.OVER + 1);
        if (ax > bx || az > bz || ylo > yhi) return;
        // the shaft's blocks, the chunk's columns and one round them (a neighbour in the next chunk counts)
        int w = bx - ax + 3, d = bz - az + 3, h = yhi - ylo + 1;
        boolean[] open = new boolean[w * d * h], col = new boolean[h];
        for (int z = az - 1; z <= bz + 1; z++)
            for (int x = ax - 1; x <= bx + 1; x++) {
                Arrays.fill(col, false);
                s.column(x, z, col, ylo);
                int base = ((z - az + 1) * w + (x - ax + 1)) * h;
                System.arraycopy(col, 0, open, base, h);
            }
        for (int z = az; z <= bz; z++)
            for (int x = ax; x <= bx; x++) {
                int base = ((z - az + 1) * w + (x - ax + 1)) * h;
                for (int i = 0; i < h; i++) {
                    int y = ylo + i;
                    if (!open[base + i] || river.channelAt(x, y, z) || Deep.inBoxes(near, x, y, z)) continue;
                    Cell c = chunk.look.at(x, y, z);
                    if (c == Cell.SOLID || c == Cell.ORE || wetCell(c)) chunk.set.set(x, y, z, "minecraft:cave_air");
                }
            }
        int[][] six = {{1, 0, 0}, {-1, 0, 0}, {0, 0, 1}, {0, 0, -1}, {0, 1, 0}, {0, -1, 0}};
        for (int z = az; z <= bz; z++)
            for (int x = ax; x <= bx; x++)
                for (int y = ylo; y <= yhi; y++) {
                    int i = y - ylo, base = ((z - az + 1) * w + (x - ax + 1)) * h;
                    if (open[base + i] || river.channelAt(x, y, z) || Deep.inBoxes(near, x, y, z)) continue;
                    if (!wetCell(chunk.look.at(x, y, z))) continue;
                    boolean by = false;
                    for (int[] e : six) {
                        int nx = x + e[0], ny = y + e[1], nz = z + e[2];
                        if (ny < ylo || ny > yhi) continue;
                        by |= open[((nz - az + 1) * w + (nx - ax + 1)) * h + (ny - ylo)];
                    }
                    if (by) chunk.set.set(x, y, z, "minecraft:stone");
                }
    }

    /** The spring: a source in a niche of the shaft's wall, its lip, and its fall down the open shaft to the river. */
    private static void spring(Chunk chunk, Sink s, int[][] near) {
        int[] sp = s.spring;
        int fx = sp[0], fz = sp[1], dx = sp[2], dz = sp[3], ys = sp[4];
        int qx = fx + dx, qz = fz + dz;
        // the niche: rock round the source but on the shaft's side
        if (inside(chunk, qx, qz) && !Deep.inBoxes(near, qx, ys, qz)) {
            chunk.set.set(qx, ys - 1, qz, "minecraft:stone");
            chunk.set.set(qx, ys + 1, qz, "minecraft:stone");
            chunk.set.set(qx, ys, qz, "minecraft:water");
            chunk.pour.pour(qx, ys, qz);
        }
        int[][] around = {{qx + dx, qz + dz}, {qx + dz, qz + dx}, {qx - dz, qz - dx}};
        for (int[] a : around)
            if (inside(chunk, a[0], a[1]) && !Deep.inBoxes(near, a[0], ys, a[1])) {
                Cell c = chunk.look.at(a[0], ys, a[1]);
                if (c != Cell.SOLID && c != Cell.ORE) chunk.set.set(a[0], ys, a[1], "minecraft:stone");
            }
        if (!inside(chunk, fx, fz)) return;
        // the lip, then the fall down the open shaft, to the first thing it meets
        if (chunk.look.at(fx, ys, fz) != Cell.AIR || Deep.inBoxes(near, fx, ys, fz)) return;
        chunk.set.set(fx, ys, fz, "minecraft:water[level=1]");
        int y = ys - 1;
        while (y > chunk.minY + 1 && chunk.look.at(fx, y, fz) == Cell.AIR && !Deep.inBoxes(near, fx, y, fz)) {
            chunk.set.set(fx, y, fz, "minecraft:water[level=8]");
            y--;
        }
        chunk.pour.pour(fx, y + 1, fz);
    }

    // ---- what the ways tell others ----------------------------------------------------------------------------------------

    /** Whether column x z is a sinkhole's mouth. */
    boolean mouth(int x, int z) {
        return ON && sink != null && sink.mouth(x, z);
    }

    /** The sinkhole (an opening to the sky) and its spring's fall, within r of x z, for Wilds. */
    void sense(int x, int z, int r, Sense sense) {
        if (!ON || sink == null) return;
        if (Math.hypot(sink.cx - x, sink.cz - z) > r + sink.big) return;
        sense.openings.add(new Caves.Opening((float) sink.cx, (float) sink.ground, (float) sink.cz, (float) (2.0 * sink.big),
                0.0f, 1.0f, 0.0f));
        if (sink.spring != null) {
            int[] sp = sink.spring;
            sense.falls.add(new Caves.Fall(sp[0] + 0.5f, sp[4] + 1.0f, sp[1] + 0.5f, (float) (sp[4] - sp[5])));
        }
    }

    /** The blocks the ways open in column x z between y0 and y1 (the preview: solid ground assumed), as air. */
    boolean opens(int x, int y, int z) {
        if (!ON || y < box[4] || y > box[5]) return false;
        boolean[] open = new boolean[1];
        for (Passage p : passages) p.column(x, z, open, y);
        if (sink != null) sink.column(x, z, open, y);
        return open[0];
    }

    /**
     * Whether block x y z lies within r blocks of a passage's floor line or of the sinkhole's funnel and shaft: where a
     * vanilla feature placed after the cutting (an amethyst geode) would close the way (mc/Features keeps them off).
     */
    boolean near(int x, int y, int z, double r) {
        if (!ON) return false;
        double fx = x + 0.5, fy = y + 0.5, fz = z + 0.5, rr = r * r;
        for (Passage p : passages) {
            if (x < p.x0 - r || x > p.x1 + r || z < p.z0 - r || z > p.z1 + r || y < p.y0 - r || y > p.y1 + r) continue;
            for (int i = 0; i < p.n; i++) {
                double dx = fx - p.x[i], dy = fy - (p.y[i] + p.rh[i]), dz = fz - p.z[i], w = r + p.rw[i];
                if (dx * dx + dz * dz <= w * w && Math.abs(dy) <= r + p.rh[i]) return true;
            }
        }
        if (sink != null && y >= sink.bottom - r && y <= sink.ground + r) {
            double dx = fx - sink.cx, dz = fz - sink.cz, w = r + Math.max(sink.big, sink.shaft);
            if (dx * dx + dz * dz <= w * w) return true;
        }
        return false;
    }

    /** The sinkhole's middle {x, the map's ground, z, 1 if it has a spring}, or null. */
    public int[] sinkAt() {
        return sink == null ? null : new int[] {(int) Math.floor(sink.cx), (int) Math.floor(sink.ground), (int) Math.floor(sink.cz), sink.spring != null ? 1 : 0};
    }

    /** Each passage's samples {x[], floor y[], z[]} (the renders' unrolled sections). */
    public double[][][] paths() {
        double[][][] out = new double[passages.length][][];
        for (int i = 0; i < passages.length; i++) out[i] = new double[][] {passages[i].x, passages[i].y, passages[i].z};
        return out;
    }

    /** Each passage's start and end (floor) {x y z x y z}. */
    public int[][] passageEnds() {
        int[][] out = new int[passages.length][];
        for (int i = 0; i < passages.length; i++) {
            Passage p = passages[i];
            int e = p.n - 1;
            out[i] = new int[] {(int) p.x[0], (int) p.y[0], (int) p.z[0], (int) p.x[e], (int) p.y[e], (int) p.z[e]};
        }
        return out;
    }

    /** Counts: passages, their samples, whether a sinkhole and a spring. */
    public int[] counts() {
        int samples = 0;
        for (Passage p : passages) samples += p.n;
        return new int[] {passages.length, samples, sink == null ? 0 : 1, sink != null && sink.spring != null ? 1 : 0};
    }
}
