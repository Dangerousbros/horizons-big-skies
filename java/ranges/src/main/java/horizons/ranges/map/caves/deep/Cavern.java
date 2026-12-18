package horizons.ranges.map.caves.deep;

import static horizons.ranges.map.caves.deep.Deep.FLOOR;
import static horizons.ranges.map.caves.deep.Deep.TOP;
import static horizons.ranges.map.caves.deep.Deep.fbm3;
import static horizons.ranges.map.caves.deep.Deep.hash3;
import static horizons.ranges.map.caves.deep.Deep.noise3;

import horizons.ranges.map.Column;
import horizons.ranges.map.Ops;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.deep.Region.Style;
import java.util.ArrayList;
import java.util.List;

/**
 * Port of continents/caves/deep/cavern.rs: the heart of a deep region (docs/caves.md 9), one colossal cavern at the
 * region's middle, its floor near the deep tier's foot and its vault near its top, open to every vanilla cave that runs
 * into it (its shell keeps fluids out, never air).
 *
 * <ul>
 *   <li><b>Lush</b>: a forest under a far vault, round an underground lake: giant trees, giant mushrooms among them,
 *       moss and azalea underfoot, and a sky of glowstone and shroomlight overhead, with hanging suns.
 *   <li><b>Crystal</b>: huge leaning shards of stained and clear glass, each lit from inside by a core of froglight or
 *       sea lantern; calcite and smooth basalt round them, amethyst only at their feet.
 *   <li><b>Mushroom</b>: a forest of giant mushrooms in layered canopies on mycelium and podzol, its glow turned down
 *       till a share of the floor stays dark for vanilla's monsters.
 * </ul>
 *
 * An instance is Rust's {@code struct Cavern}.
 */
public final class Cavern {
    private static final double TAU = 2.0 * Math.PI;

    /** A thing standing in the cavern, drawn block by block. */
    sealed interface Thing permits Tree, Mush, Shard, Sun {
        /** Its box: {x0, x1, z0, z1, y0, y1}. */
        int[] bbox();

        String at(long seed, int x, int y, int z);

        /** What it puts in column x z from y0 up to y1 (each {@code at} that isn't null, bottom up). */
        default void column(long seed, int x, int z, int y0, int y1, Deep.Puts out) {
            for (int y = y0; y <= y1; y++) {
                String s = at(seed, x, y, z);
                if (s != null) out.set(y, s);
            }
        }
    }

    // ---- giant trees ---------------------------------------------------------------------------------------------------

    /** A giant tree: its trunk's middle, foot, height and radius, its wood, and its branches (at, way, rise, length)
     * with a crown of leaves ({c, rx, ry}) at each end and one at the top. */
    static final class Tree implements Thing {
        final double x, z;
        final int base, h;
        final double r;
        final boolean mangrove;
        final List<double[]> branches;
        final List<double[]> crowns;

        Tree(double x, double z, int base, int h, double r, boolean mangrove, List<double[]> branches, List<double[]> crowns) {
            this.x = x;
            this.z = z;
            this.base = base;
            this.h = h;
            this.r = r;
            this.mangrove = mangrove;
            this.branches = branches;
            this.crowns = crowns;
            wxs = new double[branches.size()];
            wzs = new double[branches.size()];
            for (int k = 0; k < wxs.length; k++) {
                wxs[k] = Math.cos(branches.get(k)[1]);
                wzs[k] = Math.sin(branches.get(k)[1]);
            }
        }

        /** Each branch's way's cos and sin. */
        private final double[] wxs, wzs;

        double reach() {
            double m = r + 4.0;
            for (double[] c : crowns) m = Math.max(m, Math.hypot(c[0] - x, c[2] - z) + c[3]);
            return m + 1.0;
        }

        String log(String axis) {
            return "minecraft:" + (mangrove ? "mangrove" : "jungle") + "_log[axis=" + axis + "]";
        }

        @Override
        public int[] bbox() {
            double r = reach();
            return new int[] {(int) Math.floor(x - r), (int) Math.ceil(x + r), (int) Math.floor(z - r), (int) Math.ceil(z + r), base - 2, base + h + 9};
        }

        @Override
        public String at(long seed, int x, int y, int z) {
            double dx = x + 0.5 - this.x, dz = z + 0.5 - this.z;
            return at(seed, x, y, z, Math.hypot(dx, dz), Double.NaN);
        }

        @Override
        public void column(long seed, int x, int z, int y0, int y1, Deep.Puts out) {
            // (the distance from the trunk and the roots' lobes: the same all up the column)
            double dx = x + 0.5 - this.x, dz = z + 0.5 - this.z;
            double rho = Math.hypot(dx, dz);
            double lobes = Math.cos(5.0 * Math.atan2(dz, dx) + this.x);
            for (int y = y0; y <= y1; y++) {
                String s = at(seed, x, y, z, rho, lobes);
                if (s != null) out.set(y, s);
            }
        }

        /** at, with the column's rho and lobes given (lobes NaN: worked out here). */
        private String at(long seed, int x, int y, int z, double rho, double lobesGiven) {
            double fx = x + 0.5, fy = y + 0.5, fz = z + 0.5;
            double dx = fx - this.x, dz = fz - this.z;
            int up = y - base;
            // the trunk, thinning a little upward
            if (up >= -2 && up < h && rho <= r * (1.0 - 0.25 * (double) Math.max(up, 0) / (double) h)) return log("y");
            // buttress roots: lobes flaring out over the foot
            if (up >= -1 && up < 4) {
                double lobes = Double.isNaN(lobesGiven) ? Math.cos(5.0 * Math.atan2(dz, dx) + this.x) : lobesGiven;
                double reach = r + 3.5 * (1.0 - (double) (up + 1) / 5.0) * (0.5 + 0.5 * lobes);
                if (rho <= reach && lobes > -0.2) return "minecraft:mangrove_roots[waterlogged=false]";
            }
            // the branches: a log line from the trunk out and up
            for (int k = 0; k < wxs.length; k++) {
                double[] b = branches.get(k);
                double at = b[0], rise = b[2], len = b[3];
                double wx = wxs[k], wz = wzs[k];
                double along = dx * wx + dz * wz;
                if (along < r * 0.5 || along > len) continue;
                double side = Math.abs(-dx * wz + dz * wx);
                double by = (double) base + at + along * rise;
                if (side <= 0.9 && Math.abs(fy - by) <= 0.9) return log(Math.abs(wx) > Math.abs(wz) ? "x" : "z");
            }
            // the crowns, and what hangs under them
            for (double[] cr : crowns) {
                double c0 = cr[0], c1 = cr[1], c2 = cr[2], rx = cr[3], ry = cr[4];
                double qa = (fx - c0) / rx, qb = (fz - c2) / rx, qc = (fy - c1) / ry;
                double q = qa * qa + qb * qb + qc * qc;
                if (q <= 1.0) {
                    boolean holes = noise3(seed ^ 0x1EAF, fx, fy, fz, 4.0) < -0.35 && q > 0.55;
                    if (holes) return null;
                    String leaf = mangrove ? "mangrove_leaves" : hash3(seed, x, y, z, 0xA2) < 0.3 ? "azalea_leaves" : "jungle_leaves";
                    return "minecraft:" + leaf + "[distance=7,persistent=true,waterlogged=false]";
                }
                double d2 = qa * qa + qb * qb;
                if (d2 < 0.85) {
                    double bottom = c1 - ry * Math.sqrt(1.0 - d2);
                    double below = bottom - fy;
                    if (below > 0.0) {
                        double hh = hash3(seed, x, 0, z, 0x7A1);
                        // long curtains of glow berries, to light the forest floor (kept 3 over the tree's foot)
                        double len = Math.min(6.0 + 16.0 * hash3(seed, x, 1, z, 0x7A2), bottom - (double) base - 3.0);
                        if (hh < 0.07 && below <= len) {
                            boolean tip = below + 1.0 > len;
                            boolean berries = hash3(seed, x, y, z, 0x7A3) < 0.45;
                            return tip ? "minecraft:cave_vines[age=25,berries=" + berries + "]" : "minecraft:cave_vines_plant[berries=" + berries + "]";
                        }
                        if (hh > 0.93 && below <= 1.0) return "minecraft:hanging_roots[waterlogged=false]";
                    }
                }
            }
            return null;
        }
    }

    // ---- giant mushrooms -------------------------------------------------------------------------------------------------

    /** A cap of a giant mushroom: its height, radius, and red (a dome) or brown (a flat plate). */
    record Cap(int y, double r, boolean red) {}

    /** A giant mushroom: its stem (middle, foot, thickness) and its caps, from the top down, and how much of it glows. */
    static final class Mush implements Thing {
        final double x, z;
        final int base;
        final double stem;
        final List<Cap> caps;
        double glow;

        Mush(double x, double z, int base, double stem, List<Cap> caps, double glow) {
            this.x = x;
            this.z = z;
            this.base = base;
            this.stem = stem;
            this.caps = caps;
            this.glow = glow;
        }

        /** The highest block of the mushroom: a red dome rises about 0.6 of its radius over its cap's y. */
        int crown() {
            int m = Integer.MIN_VALUE;
            for (Cap c : caps) m = Math.max(m, c.red ? c.y + (int) Math.ceil(0.6 * c.r) : c.y);
            return caps.isEmpty() ? base : m;
        }

        /** The stem's top (exclusive): into the shell of the highest red dome, else the top plate. */
        int stemTop() {
            int m = Integer.MIN_VALUE;
            for (Cap c : caps) m = Math.max(m, c.red ? (int) Math.floor((double) c.y + 0.6 * c.r - 0.7) + 1 : c.y);
            return caps.isEmpty() ? base : m;
        }

        @Override
        public int[] bbox() {
            double r = stem;
            for (Cap c : caps) r = Math.max(r, c.r);
            r += 1.0;
            return new int[] {(int) Math.floor(x - r), (int) Math.ceil(x + r), (int) Math.floor(z - r), (int) Math.ceil(z + r), base - 1, crown() + 2};
        }

        @Override
        public String at(long seed, int x, int y, int z) {
            double dx = x + 0.5 - this.x, dz = z + 0.5 - this.z;
            return at(seed, x, y, z, Math.hypot(dx, dz), stemTop());
        }

        @Override
        public void column(long seed, int x, int z, int y0, int y1, Deep.Puts out) {
            // (the distance from the stem and the stem's top: the same all up the column)
            double dx = x + 0.5 - this.x, dz = z + 0.5 - this.z;
            double rho = Math.hypot(dx, dz);
            int top = stemTop();
            for (int y = y0; y <= y1; y++) {
                String s = at(seed, x, y, z, rho, top);
                if (s != null) out.set(y, s);
            }
        }

        private String at(long seed, int x, int y, int z, double rho, int stemTop) {
            for (Cap cap : caps) {
                if (cap.red) {
                    double cy = (double) cap.y - 0.4 * cap.r;
                    double dy = (double) y + 0.5 - cy;
                    // (hypot is at least the larger of its two: past the dome's radius by a margin it is out, unasked)
                    double past = cap.r + 1e-9 * (1.0 + cap.r);
                    double d = Math.abs(rho) > past || Math.abs(dy) > past ? Double.POSITIVE_INFINITY : Math.hypot(rho, dy);
                    if (d <= cap.r && d > cap.r - 1.4 && (double) y + 0.5 >= cy - 0.1 * cap.r) {
                        boolean low = (double) y + 0.5 < cy + 0.25 * cap.r;
                        return low && hash3(seed, x, y, z, 0x611) < 0.18 * glow ? "minecraft:shroomlight" : "minecraft:red_mushroom_block";
                    }
                    // under a red cap, about its rim: spore blossoms hung from it
                    if (y == (int) Math.floor(cy - 0.1 * cap.r) - 1 && rho > cap.r - 2.0 && rho <= cap.r - 1.0 && hash3(seed, x, y, z, 0x614) < 0.06)
                        return "minecraft:spore_blossom";
                } else {
                    if (y == cap.y && rho <= cap.r) return "minecraft:brown_mushroom_block";
                    if (y == cap.y - 1 && rho <= cap.r && rho > cap.r - 1.3) return "minecraft:brown_mushroom_block";
                    if (y == cap.y - 1 && rho > stem + 0.4 && rho <= cap.r - 1.3) {
                        double h = hash3(seed, x, y, z, 0x613);
                        if (h < 0.3 * glow) return "minecraft:shroomlight";
                        if (h > 0.97) return "minecraft:spore_blossom";
                    }
                }
            }
            return y >= base && y < stemTop && rho <= stem ? "minecraft:mushroom_stem" : null;
        }
    }

    // ---- crystal shards ------------------------------------------------------------------------------------------------

    static double[] cross(double[] a, double[] b) {
        return new double[] {a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]};
    }

    static double[] unit(double[] v) {
        double l = Math.max(Math.sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]), 1e-9);
        return new double[] {v[0] / l, v[1] / l, v[2] / l};
    }

    /** A shard: its foot, its way (unit), length, half-width at the foot, its glass, and the light in its core (null for
     * a dark tinted one), and its faces' normals. */
    static final class Shard implements Thing {
        final double[] a, d;
        final double len, w;
        final String glass, core;
        final double[][] e;

        Shard(double[] a, double[] d, double len, double w, String glass, String core, double turn) {
            d = unit(d);
            double[] side = unit(cross(d, Math.abs(d[1]) > 0.9 ? new double[] {1.0, 0.0, 0.0} : new double[] {0.0, 1.0, 0.0}));
            double[] other = cross(d, side);
            // three face normals 120 degrees apart about the axis (a six-sided prism)
            double[][] e = new double[3][];
            for (int k = 0; k < 3; k++) {
                double t = turn + (double) k * TAU / 6.0;
                e[k] = new double[] {side[0] * Math.cos(t) + other[0] * Math.sin(t), side[1] * Math.cos(t) + other[1] * Math.sin(t),
                    side[2] * Math.cos(t) + other[2] * Math.sin(t)};
            }
            this.a = a;
            this.d = d;
            this.len = len;
            this.w = w;
            this.glass = glass;
            this.core = core;
            this.e = e;
        }

        double[] tip() {
            return new double[] {a[0] + d[0] * len, a[1] + d[1] * len, a[2] + d[2] * len};
        }

        @Override
        public int[] bbox() {
            double[] b = tip();
            double ww = w + 1.0;
            double lo0 = Math.min(a[0], b[0]) - ww, lo1 = Math.min(a[1], b[1]) - ww, lo2 = Math.min(a[2], b[2]) - ww;
            double hi0 = Math.max(a[0], b[0]) + ww, hi1 = Math.max(a[1], b[1]) + ww, hi2 = Math.max(a[2], b[2]) + ww;
            return new int[] {(int) Math.floor(lo0), (int) Math.ceil(hi0), (int) Math.floor(lo2), (int) Math.ceil(hi2), (int) Math.floor(lo1), (int) Math.ceil(hi1)};
        }

        @Override
        public String at(long seed, int x, int y, int z) {
            double p0 = x + 0.5 - a[0], p1 = y + 0.5 - a[1], p2 = z + 0.5 - a[2];
            double along = p0 * d[0] + p1 * d[1] + p2 * d[2];
            double t = along / len;
            if (!(t >= -0.12 && t <= 1.0)) return null;
            double q0 = p0 - d[0] * along, q1 = p1 - d[1] * along, q2 = p2 - d[2] * along;
            double hex = 0.0;
            for (double[] f : e) hex = Math.max(hex, Math.abs(q0 * f[0] + q1 * f[1] + q2 * f[2]));
            // full width to a third of the way, then to a point
            double ww = w * (t < 0.35 ? 1.0 : 1.0 - Math.pow((t - 0.35) / 0.65, 1.3) * 0.95);
            if (hex > ww) return null;
            double r = Math.sqrt(q0 * q0 + q1 * q1 + q2 * q2);
            if (core != null && r < 0.75 && t < 0.8) return core;
            return glass;
        }
    }

    // ---- suns ----------------------------------------------------------------------------------------------------------

    /** A hanging sun: a lumpy ball of glowstone with a shroomlight skin in places, hung from the vault. */
    record Sun(double[] c, double r) implements Thing {
        @Override
        public int[] bbox() {
            double rr = r + 1.0;
            return new int[] {(int) Math.floor(c[0] - rr), (int) Math.ceil(c[0] + rr), (int) Math.floor(c[2] - rr), (int) Math.ceil(c[2] + rr),
                (int) Math.floor(c[1] - rr), (int) Math.ceil(c[1] + rr)};
        }

        @Override
        public String at(long seed, int x, int y, int z) {
            double p0 = x + 0.5, p1 = y + 0.5, p2 = z + 0.5;
            double d = Math.hypot(Math.hypot(p0 - c[0], p1 - c[1]), p2 - c[2]) + 0.8 * noise3(seed ^ 0x5A, p0, p1, p2, 3.0);
            if (d > r) return null;
            return d > r - 1.0 && hash3(seed, x, y, z, 0x5B) < 0.35 ? "minecraft:shroomlight" : "minecraft:glowstone";
        }
    }

    // ---- the cavern ----------------------------------------------------------------------------------------------------

    public final Style style;
    final long seed;
    public final double[] c;
    /** Its radii (x, z). */
    public final double[] a;
    /** Its floor's base height, and the vault's height over it at the middle. */
    public final int yf;
    final double h;
    /** The lake's level (its water's top), or null. */
    public final Integer lake;
    final List<Thing> things = new ArrayList<>();
    /** The things' boxes (kept: a column asks each thing's box). */
    private volatile int[][] boxes;

    Cavern(Style style, long seed, double[] c, double[] a, int yf, double h, Integer lake) {
        this.style = style;
        this.seed = seed;
        this.c = c;
        this.a = a;
        this.yf = yf;
        this.h = h;
        this.lake = lake;
    }

    /** The share of a mushroom cavern's floor kept dark (block light 0) for vanilla's monsters, at least. */
    public static final double MUSHROOM_DARK_FLOOR = 0.3;

    /** How far out in its footprint a column is (under 1 inside), with a lumpy edge. */
    double reach(double fx, double fz) {
        double qx = (fx - c[0]) / a[0], qz = (fz - c[1]) / a[1];
        double v = Math.sqrt(qx * qx + qz * qz);
        return v + 0.12 * fbm3(seed ^ 0xED6E, fx, 0.0, fz, 40.0);
    }

    double lakeField(double fx, double fz, double v) {
        return fbm3(seed ^ 0x1A4E, fx, 0.0, fz, 55.0) + 0.9 * v - 0.35;
    }

    /** The floor's top block over a column inside (v under 1): terraced, rising toward the walls; under the lake its
     * bed. */
    int floor(double fx, double fz, double v) {
        double v2 = v * v;
        int f = yf + (int) Ops.round(2.5 * fbm3(seed ^ 0xF100, fx, 0.0, fz, 30.0)) + (int) Ops.round(7.0 * (v2 * v2));
        if (lake != null) {
            int l = lake;
            double lf;
            if (v < 0.72 && (lf = lakeField(fx, fz, v)) < 0.0) {
                int deep = (int) Ops.round(1.0 + 5.0 * Math.min(-lf, 0.6) / 0.6);
                return Math.max(l - deep, FLOOR - 1);
            }
            return Math.max(f, l);
        }
        return f;
    }

    /** The vault's highest air over a column inside. */
    int roof(double fx, double fz, double v, int floor) {
        double r = (double) yf + h * Math.pow(Math.max(1.0 - v * v, 0.0), 0.3) + 2.5 * fbm3(seed ^ 0x500F, fx, 0.0, fz, 18.0);
        return Math.max(Math.min((int) Math.floor(r), TOP - 2), floor + 3);
    }

    /** floorBlock's noise over a column. */
    double floorNoise(double fx, double fz) {
        return noise3(seed ^ 0xF10, fx, 0.0, fz, 9.0);
    }

    String floorBlock(int x, int y, int z, double fx, double fz, boolean underWater) {
        return floorBlock(x, y, z, floorNoise(fx, fz), underWater);
    }

    /** floorBlock with its column's noise {@code n} given. */
    String floorBlock(int x, int y, int z, double n, boolean underWater) {
        double hh = hash3(seed, x, y, z, 0xF11);
        return switch (style) {
            case LUSH -> {
                if (underWater) {
                    // mostly clay, the axolotls' bed
                    yield n > -0.25 ? "minecraft:clay" : n > -0.5 ? "minecraft:sand" : "minecraft:gravel";
                }
                yield n > 0.55 ? "minecraft:rooted_dirt" : n < -0.6 ? "minecraft:clay" : "minecraft:moss_block";
            }
            case CRYSTAL -> n > 0.62 && hh < 0.7 ? "minecraft:amethyst_block"
                    : n < -0.35 ? "minecraft:smooth_basalt"
                    : hh < 0.12 ? "minecraft:tuff"
                    : "minecraft:calcite";
            case MUSHROOM -> n > 0.15 ? "minecraft:mycelium[snowy=false]" : n > -0.55 ? "minecraft:podzol[snowy=false]" : "minecraft:mud";
            case COPPER -> "minecraft:tuff";
        };
    }

    /** The vault's own block over a column (its lights among it). */
    String vaultBlock(int x, int y, int z, double fx, double fz, double v) {
        double n = noise3(seed ^ 0x7A17, fx, 0.0, fz, 7.0);
        double hh = hash3(seed, x, y, z, 0x7A18);
        return switch (style) {
            case LUSH -> {
                // a sky of glowstone and shroomlight clusters, thickest over the middle
                double sky = n + 0.35 * (1.0 - v);
                yield sky > 0.62 ? "minecraft:glowstone" : sky > 0.52 ? "minecraft:shroomlight" : hh < 0.35 ? "minecraft:rooted_dirt" : "minecraft:moss_block";
            }
            case CRYSTAL -> n > 0.66 ? "minecraft:amethyst_block" : n < -0.2 ? "minecraft:smooth_basalt" : "minecraft:calcite";
            case MUSHROOM -> hh < 0.03 * glowShare() ? "minecraft:shroomlight"
                    : n > 0.25 ? "minecraft:brown_mushroom_block"
                    : n < -0.45 ? "minecraft:mushroom_stem"
                    : "minecraft:deepslate";
            case COPPER -> "minecraft:tuff_bricks";
        };
    }

    double glowShare() {
        for (Thing t : things) if (t instanceof Mush m) return m.glow;
        return 1.0;
    }

    /** A small thing on the floor (none on most columns). */
    String floorPlant(int x, int y, int z, String floorBlock) {
        double hh = hash3(seed, x, y, z, 0xF1A);
        switch (style) {
            case LUSH -> {
                if (!floorBlock.equals("minecraft:moss_block")) return null;
                if (hh < 0.30) return "minecraft:moss_carpet";
                if (hh < 0.33) return "minecraft:azalea";
                if (hh < 0.35) return "minecraft:flowering_azalea";
                if (hh < 0.40) return "minecraft:fern";
                if (hh < 0.45) return "minecraft:short_grass";
                if (hh < 0.48) return "minecraft:glow_lichen[down=true,east=false,north=false,south=false,up=false,waterlogged=false,west=false]";
                // the ancient plants: torchflowers, and pitcher plants (their upper half set by `column`)
                if (hh < 0.492) return "minecraft:torchflower";
                if (hh < 0.498) return "minecraft:pitcher_plant[half=lower]";
                return null;
            }
            case CRYSTAL -> {
                if (!floorBlock.equals("minecraft:amethyst_block")) return null;
                if (hh < 0.12) return "minecraft:amethyst_cluster[facing=up,waterlogged=false]";
                if (hh < 0.2) return "minecraft:large_amethyst_bud[facing=up,waterlogged=false]";
                return null;
            }
            case MUSHROOM -> {
                if (floorBlock.equals("minecraft:mud")) return null;
                if (hh < 0.07) return "minecraft:brown_mushroom";
                if (hh < 0.11) return "minecraft:red_mushroom";
                return null;
            }
            default -> {
                return null;
            }
        }
    }

    /** What hangs from the vault over a column, from its top down (none on most). */
    void hanging(int x, int roof, int z, String vault, Deep.Puts out) {
        double hh = hash3(seed, x, roof, z, 0x4A9);
        switch (style) {
            case LUSH -> {
                if (vault.equals("minecraft:rooted_dirt") && hh < 0.5) {
                    out.set(roof, "minecraft:hanging_roots[waterlogged=false]");
                } else if (vault.equals("minecraft:moss_block") && hh < 0.05) {
                    int len = 3 + (int) (hash3(seed, x, roof, z, 0x4AA) * 9.0);
                    for (int k = 0; k < len; k++) {
                        boolean berries = hash3(seed, x, roof - k, z, 0x4AB) < 0.4;
                        out.set(roof - k, k + 1 == len ? "minecraft:cave_vines[age=25,berries=" + berries + "]" : "minecraft:cave_vines_plant[berries=" + berries + "]");
                    }
                } else if (hh > 0.992) {
                    out.set(roof, "minecraft:spore_blossom");
                }
            }
            case MUSHROOM -> {
                if (hh < 0.025 && !vault.equals("minecraft:shroomlight")) out.set(roof, "minecraft:spore_blossom");
            }
            case CRYSTAL -> {
                if (vault.equals("minecraft:amethyst_block") && hh < 0.15) out.set(roof, "minecraft:amethyst_cluster[facing=down,waterlogged=false]");
            }
            case COPPER -> {}
        }
    }

    private int[][] thingBoxes() {
        int[][] b = boxes;
        if (b == null || b.length != things.size()) {
            b = new int[things.size()][];
            for (int k = 0; k < b.length; k++) b[k] = things.get(k).bbox();
            boxes = b;
        }
        return b;
    }

    public void column(int x, int z, Deep.Puts out) {
        double fx = x + 0.5, fz = z + 0.5;
        double v = reach(fx, fz);
        double shell = 4.0 / Math.min(a[0], a[1]);
        String rock = style == Style.CRYSTAL ? "minecraft:smooth_basalt" : "minecraft:deepslate";
        if (v < 1.0) {
            int f = floor(fx, fz, v);
            int roof = roof(fx, fz, v, f);
            // sealed under its floor, so no cave under it drains the lake or opens a pit
            for (int y = Math.max(f - 6, FLOOR - 6); y < f - 2; y++) out.seal(y, rock);
            boolean wet = lake != null && f < lake;
            double fn = floorNoise(fx, fz);
            for (int y = f - 2; y <= f; y++) out.set(y, floorBlock(x, y, z, fn, wet));
            int top = f;
            if (wet) {
                int l = lake;
                for (int y = f + 1; y <= l; y++) out.set(y, "minecraft:water");
                top = l;
            }
            for (int y = top + 1; y <= roof; y++) out.set(y, "minecraft:air");
            if (wet) {
                double hh = hash3(seed, x, top, z, 0x111);
                if (hh < 0.05) out.set(top + 1, "minecraft:lily_pad");
                // sea pickles glowing on the lake's bed
                if (hh > 0.95) {
                    int n = 1 + (int) ((hh - 0.95) / 0.0125);
                    out.set(f + 1, "minecraft:sea_pickle[pickles=" + Math.min(n, 4) + ",waterlogged=true]");
                }
            } else {
                String p = floorPlant(x, f + 1, z, floorBlock(x, f, z, fn, false));
                if (p != null) {
                    if (p.equals("minecraft:pitcher_plant[half=lower]")) {
                        // two blocks tall: only where the cavern has the room
                        if (roof > f + 3) {
                            out.set(f + 1, p);
                            out.set(f + 2, "minecraft:pitcher_plant[half=upper]");
                        }
                    } else {
                        out.set(f + 1, p);
                    }
                }
            }
            String vault = vaultBlock(x, roof + 1, z, fx, fz, v);
            out.set(roof + 1, vault);
            for (int y = roof + 2; y <= Math.min(roof + 3, TOP); y++) out.damp(y, rock);
            hanging(x, roof, z, vault, out);
        } else if (v < 1.0 + shell) {
            // the shell: fluids kept out, air left (vanilla's caves open into the cavern)
            for (int y = Math.max(yf - 6, FLOOR - 6); y <= TOP; y++) out.damp(y, rock);
        }
        // the things, last
        int[][] boxes = thingBoxes();
        for (int k = 0; k < boxes.length; k++) {
            int[] b = boxes[k];
            if (x < b[0] || x > b[1] || z < b[2] || z > b[3]) continue;
            things.get(k).column(seed, x, z, Math.max(b[4], FLOOR - 6), Math.min(b[5], TOP - 1), out);
        }
    }

    /** The box the cavern writes in (inclusive): {min, max}. */
    public int[][] bounds() {
        double ax = a[0] * 1.25 + 6.0, az = a[1] * 1.25 + 6.0;
        int[] lo = {(int) Math.floor(c[0] - ax), Math.max(yf - 6, FLOOR - 6), (int) Math.floor(c[1] - az)};
        int[] hi = {(int) Math.ceil(c[0] + ax), TOP, (int) Math.ceil(c[1] + az)};
        for (int[] b : thingBoxes()) {
            lo[0] = Math.min(lo[0], b[0]);
            hi[0] = Math.max(hi[0], b[1]);
            lo[2] = Math.min(lo[2], b[2]);
            hi[2] = Math.max(hi[2], b[3]);
        }
        return new int[][] {lo, hi};
    }

    /** The share of the floor at block light 0 over its box (the tests, and the mushroom's glow). */
    public double darkShare() {
        return Rooms.darkFloor(bounds(), this::column, name -> {
            switch (name) {
                case "minecraft:air", "minecraft:water" -> {
                    return 0;
                }
                case "minecraft:shroomlight", "minecraft:glowstone", "minecraft:sea_lantern" -> {
                    return 15;
                }
                default -> {}
            }
            if (name.contains("froglight")) return 15;
            if (name.startsWith("minecraft:cave_vines") && name.contains("berries=true")) return 14;
            if (name.startsWith("minecraft:amethyst_cluster")) return 5;
            if (name.contains("glass") || name.contains("leaves") || name.contains("cave_vines") || name.contains("roots") || name.contains("spore")) return 0;
            return -1;
        });
    }

    /** One place found for a thing: where, and the floor there. */
    private record Spot(double[] p, int f) {}

    private Spot spot(Ops.Rng rng, double[] at, double gap, double out, List<double[]> placed) {
        for (int k = 0; k < 40; k++) {
            double t = rng.uniform(0.0, TAU), r = out * Math.sqrt(rng.f64());
            double[] p = {at[0] + a[0] * r * Math.cos(t), at[1] + a[1] * r * Math.sin(t)};
            double v = reach(p[0], p[1]);
            if (v > out) continue;
            int f = floor(p[0], p[1], v);
            if (lake != null && f < lake || lake != null && lakeField(p[0], p[1], v) < 0.25 && v < 0.8) continue;
            boolean close = false;
            for (double[] q : placed) close |= Math.hypot(q[0] - p[0], q[1] - p[1]) < q[2] + gap;
            if (close) continue;
            placed.add(new double[] {p[0], p[1], gap});
            return new Spot(p, f);
        }
        return null;
    }

    /** The cavern at a region's middle, if the ground and the structures there allow one (else null). */
    public static Cavern plan(World world, Style style, Ops.Rng rng, double[] at) {
        long seed = Ops.mix(world.seed(), rng.nextU64());
        double a0;
        int yf;
        switch (style) {
            case LUSH -> {
                a0 = rng.uniform(62.0, 82.0);
                yf = (int) Deep.rint(rng, FLOOR + 5, FLOOR + 8);
            }
            case CRYSTAL -> {
                a0 = rng.uniform(46.0, 60.0);
                yf = (int) Deep.rint(rng, FLOOR + 3, FLOOR + 7);
            }
            case MUSHROOM -> {
                a0 = rng.uniform(52.0, 66.0);
                yf = (int) Deep.rint(rng, FLOOR + 2, FLOOR + 6);
            }
            default -> {
                return Deep.no("copper has no cavern");
            }
        }
        double[] a = {a0, a0 * rng.uniform(0.7, 0.95)};
        if (!(rng.f64() < 0.5)) a = new double[] {a[1], a[0]};
        double h = (double) (TOP - 2 - yf) - 1.0;
        // land over it all round, clear of the sea
        for (int k = 0; k < 13; k++) {
            double px, pz;
            if (k == 0) {
                px = at[0];
                pz = at[1];
            } else {
                double t = (double) k * TAU / 12.0;
                px = at[0] + (a[0] + 16.0) * Math.cos(t);
                pz = at[1] + (a[1] + 16.0) * Math.sin(t);
            }
            Column c = world.cachedColumn((int) px, (int) pz);
            if (c.toSea < Deep.SEA_CLEAR || c.ground < 30.0f) return Deep.no("sea");
        }
        double reach = Math.max(a[0], a[1]) * 1.25 + 8.0;
        double[] bbox = {at[0] - reach, at[1] - reach, at[0] + reach, at[1] + reach};
        if (!Deep.clearOfStructures(world, bbox, List.<double[]>of(at), reach)) return Deep.no("structures");
        Integer lake = style == Style.LUSH ? yf + 1 : null;
        Cavern cav = new Cavern(style, seed, at, a, yf, h, lake);
        // the things, kept apart, on dry floor
        List<double[]> placed = new ArrayList<>();
        switch (style) {
            case LUSH -> {
                long trees = Deep.rint(rng, 8, 13);
                for (long q = 0; q < trees; q++) {
                    Spot s = cav.spot(rng, at, 11.0, 0.85, placed);
                    if (s == null) continue;
                    double[] p = s.p;
                    int f = s.f;
                    double v = cav.reach(p[0], p[1]);
                    double room = (double) (cav.roof(p[0], p[1], v, f) - f);
                    double tall = Math.min(room * rng.uniform(0.6, 0.82), 34.0);
                    if (tall < 14.0) continue;
                    double r = rng.uniform(1.4, 2.6);
                    List<double[]> branches = new ArrayList<>();
                    List<double[]> crowns = new ArrayList<>();
                    long nb = Deep.rint(rng, 3, 6);
                    for (long b = 0; b < nb; b++) {
                        double bat = tall * rng.uniform(0.5, 0.85);
                        double way = rng.uniform(0.0, TAU);
                        double rise = rng.uniform(0.15, 0.5);
                        double len = rng.uniform(5.0, 10.0);
                        branches.add(new double[] {bat, way, rise, len});
                        double c0 = p[0] + len * Math.cos(way), c1 = (double) (f + 1) + bat + len * rise + 1.0, c2 = p[1] + len * Math.sin(way);
                        double rx = rng.uniform(3.5, 6.0);
                        double ry = rng.uniform(2.2, 3.2);
                        crowns.add(new double[] {c0, c1, c2, rx, ry});
                    }
                    double rx = rng.uniform(5.5, 8.0);
                    double ry = rng.uniform(2.8, 3.8);
                    crowns.add(new double[] {p[0], (double) (f + 1) + tall + 1.0, p[1], rx, ry});
                    boolean mangrove = rng.f64() < 0.35;
                    cav.things.add(new Tree(Math.floor(p[0]) + 0.5, Math.floor(p[1]) + 0.5, f + 1, (int) tall, r, mangrove, branches, crowns));
                }
                long mushes = Deep.rint(rng, 6, 10);
                for (long q = 0; q < mushes; q++) {
                    Spot s = cav.spot(rng, at, 8.0, 0.9, placed);
                    if (s == null) continue;
                    double[] p = s.p;
                    int f = s.f;
                    double v = cav.reach(p[0], p[1]);
                    int room = cav.roof(p[0], p[1], v, f) - f;
                    int tall = (int) ((double) room * rng.uniform(0.35, 0.6));
                    if (tall < 8) continue;
                    boolean red = rng.f64() < 0.55;
                    double r = rng.uniform(4.0, 7.5);
                    double stem = rng.uniform(0.8, 1.5);
                    cav.things.add(new Mush(Math.floor(p[0]) + 0.5, Math.floor(p[1]) + 0.5, f + 1, stem, List.of(new Cap(f + 1 + tall, r, red)), 1.0));
                }
                // the suns, hung from the high middle of the vault
                long suns = Deep.rint(rng, 4, 8);
                for (long q = 0; q < suns; q++) {
                    double t = rng.uniform(0.0, TAU), r = 0.55 * Math.sqrt(rng.f64());
                    double[] p = {at[0] + a[0] * r * Math.cos(t), at[1] + a[1] * r * Math.sin(t)};
                    double v = cav.reach(p[0], p[1]);
                    int f = cav.floor(p[0], p[1], v);
                    double roof = cav.roof(p[0], p[1], v, f);
                    double sr = rng.uniform(2.5, 4.2);
                    cav.things.add(new Sun(new double[] {p[0], roof - 0.3 * sr, p[1]}, sr));
                }
            }
            case CRYSTAL -> {
                // the great shards: from the floor leaning up, from the vault down, out of the walls in
                long great = Deep.rint(rng, 14, 22);
                for (long k = 0; k < great; k++) {
                    double t = rng.uniform(0.0, TAU), r = Math.sqrt(rng.f64());
                    int from = k % 4 == 3 ? 2 : k % 4 == 2 ? 1 : 0;
                    r = from == 2 ? 0.96 : 0.9 * r;
                    double[] p = {at[0] + a[0] * r * Math.cos(t), at[1] + a[1] * r * Math.sin(t)};
                    double v = cav.reach(p[0], p[1]);
                    int f = cav.floor(p[0], p[1], v);
                    int roof = cav.roof(p[0], p[1], v, f);
                    double in0 = at[0] - p[0], in1 = at[1] - p[1];
                    double il = Math.max(Math.hypot(in0, in1), 1e-6);
                    double ix = in0 / il, iz = in1 / il;
                    double lean = rng.uniform(0.15, 0.7);
                    double turn = rng.uniform(0.0, TAU);
                    double[] foot, d;
                    switch (from) {
                        case 0 -> {
                            foot = new double[] {p[0], (double) f - 2.0, p[1]};
                            double d0 = ix * lean + rng.normal() * 0.2;
                            double d2 = iz * lean + rng.normal() * 0.2;
                            d = new double[] {d0, 1.0, d2};
                        }
                        case 1 -> {
                            foot = new double[] {p[0], (double) roof + 3.0, p[1]};
                            double d0 = ix * lean * 0.6 + rng.normal() * 0.15;
                            double d2 = iz * lean * 0.6 + rng.normal() * 0.15;
                            d = new double[] {d0, -1.0, d2};
                        }
                        default -> {
                            foot = new double[] {p[0], (double) f + rng.uniform(4.0, Math.max((double) (roof - f), 6.0) * 0.7), p[1]};
                            d = new double[] {ix, rng.uniform(0.1, 0.7), iz};
                        }
                    }
                    double len = switch (from) {
                        case 0 -> rng.uniform(18.0, 44.0);
                        case 1 -> rng.uniform(10.0, 22.0);
                        default -> rng.uniform(16.0, 34.0);
                    };
                    double w = Ops.clamp(len / 9.0, 1.8, 4.6) * rng.uniform(0.85, 1.15);
                    double pick = rng.f64();
                    String glass, core;
                    if (pick < 0.34) {
                        glass = "minecraft:purple_stained_glass";
                        core = "minecraft:pearlescent_froglight[axis=y]";
                    } else if (pick < 0.6) {
                        glass = "minecraft:light_blue_stained_glass";
                        core = "minecraft:sea_lantern";
                    } else if (pick < 0.8) {
                        glass = "minecraft:magenta_stained_glass";
                        core = "minecraft:pearlescent_froglight[axis=y]";
                    } else if (pick < 0.9) {
                        glass = "minecraft:glass";
                        core = "minecraft:sea_lantern";
                    } else {
                        glass = "minecraft:tinted_glass";
                        core = null;
                    }
                    cav.things.add(new Shard(foot, d, len, w, glass, core, turn));
                    // amethyst at a floor shard's foot
                    if (from == 0)
                        cav.things.add(new Shard(new double[] {p[0], (double) f - 1.0, p[1]}, new double[] {0.0, 1.0, 0.0}, 1.6, w + 1.2, "minecraft:amethyst_block", null, turn));
                }
                // and a scatter of small ones
                long small = Deep.rint(rng, 20, 34);
                for (long k = 0; k < small; k++) {
                    double t = rng.uniform(0.0, TAU), r = 0.92 * Math.sqrt(rng.f64());
                    double[] p = {at[0] + a[0] * r * Math.cos(t), at[1] + a[1] * r * Math.sin(t)};
                    double v = cav.reach(p[0], p[1]);
                    int f = cav.floor(p[0], p[1], v);
                    double d0 = rng.normal() * 0.5;
                    double d2 = rng.normal() * 0.5;
                    double[] d = {d0, 1.0, d2};
                    String glass = rng.f64() < 0.5 ? "minecraft:purple_stained_glass" : "minecraft:light_blue_stained_glass";
                    double len = rng.uniform(4.0, 9.0);
                    double w = rng.uniform(0.9, 1.5);
                    double turn = rng.uniform(0.0, TAU);
                    cav.things.add(new Shard(new double[] {p[0], (double) f, p[1]}, d, len, w, glass, "minecraft:pearlescent_froglight[axis=y]", turn));
                }
            }
            case MUSHROOM -> {
                long count = Deep.rint(rng, 16, 24);
                for (long q = 0; q < count; q++) {
                    Spot s = cav.spot(rng, at, 9.0, 0.88, placed);
                    if (s == null) continue;
                    double[] p = s.p;
                    int f = s.f;
                    double v = cav.reach(p[0], p[1]);
                    int room = cav.roof(p[0], p[1], v, f) - f;
                    int tall = (int) ((double) room * rng.uniform(0.45, 0.88));
                    if (tall < 10) continue;
                    boolean red = rng.f64() < 0.45;
                    double r = Ops.clamp((double) tall * rng.uniform(0.3, 0.45), 5.0, 14.0);
                    List<Cap> caps = new ArrayList<>();
                    caps.add(new Cap(f + 1 + tall, r, red));
                    // lower canopies on the tall ones
                    if (tall >= 18) {
                        int y = f + 1 + (int) ((double) tall * rng.uniform(0.5, 0.62));
                        caps.add(new Cap(y, r * rng.uniform(0.55, 0.75), false));
                    }
                    if (tall >= 26 && rng.f64() < 0.6) {
                        int y = f + 1 + (int) ((double) tall * rng.uniform(0.28, 0.38));
                        caps.add(new Cap(y, r * rng.uniform(0.4, 0.55), false));
                    }
                    cav.things.add(new Mush(Math.floor(p[0]) + 0.5, Math.floor(p[1]) + 0.5, f + 1, Ops.clamp(r / 5.0, 1.2, 2.8), caps, 1.0));
                }
                // dark enough: the glow turned down till MUSHROOM_DARK_FLOOR of the floor is dark
                for (int k = 0; k < 6; k++) {
                    if (cav.darkShare() >= MUSHROOM_DARK_FLOOR) break;
                    for (Thing t : cav.things) if (t instanceof Mush m) m.glow *= 0.65;
                }
            }
            default -> {}
        }
        return cav;
    }
}
