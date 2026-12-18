package horizons.ranges.map.caves.deep;

import static horizons.ranges.map.caves.deep.Deep.FLOOR;
import static horizons.ranges.map.caves.deep.Deep.TOP;
import static horizons.ranges.map.caves.deep.Deep.copper;
import static horizons.ranges.map.caves.deep.Deep.fbm3;
import static horizons.ranges.map.caves.deep.Deep.hash3;
import static horizons.ranges.map.caves.deep.Deep.noise3;
import static horizons.ranges.map.caves.deep.Deep.unit;

import horizons.ranges.map.Column;
import horizons.ranges.map.Geothermal;
import horizons.ranges.map.Ops;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.Caves.Cell;
import horizons.ranges.map.caves.Caves.Chunk;
import java.util.ArrayList;
import java.util.List;

/**
 * Port of continents/caves/deep/region.rs: the deep regions (docs/caves.md 9), cave biomes hundreds of blocks across
 * under the hand-over band. Inside one, vanilla's own caves take its character: their walls widened, their floors,
 * walls and vaults restyled, growths and lights set in them; its edge blends out over BLEND blocks; and a colossal
 * cavern ({@link Cavern}) at its heart.
 *
 * <ul>
 *   <li><b>Lush, crystal and mushroom regions</b> lie on a jittered grid of REGION-block cells, one in most cells, each
 *       choosing its kind by the ground over it.
 *   <li><b>Copper regions</b> lie round every trial chamber: the caves within COPPER_REACH of one turned to old works.
 *       The chamber's own blocks (and STRUCTURE_MARGIN round every structure piece) are never touched.
 * </ul>
 *
 * <p>Nothing is restyled where vanilla's deep dark lies. Only solid ground is restyled (never ore, never a structure's
 * block), and walls are widened only where no fluid lies within two blocks. An instance is Rust's {@code struct
 * Region}.
 */
public final class Region {
    /** A deep region's kind. */
    public enum Style {
        LUSH,
        CRYSTAL,
        MUSHROOM,
        COPPER;

        public Deep.Type ty() {
            return switch (this) {
                case LUSH -> Deep.Type.LUSH;
                case CRYSTAL -> Deep.Type.CRYSTAL;
                case MUSHROOM -> Deep.Type.MUSHROOM;
                case COPPER -> Deep.Type.COPPER;
            };
        }
    }

    /** The cells the lush, crystal and mushroom regions are chosen on (blocks). */
    public static final double REGION = 512.0;
    /** The share of cells holding a region (before the sea and the deep dark turn some down). */
    public static final double REGION_SHARE = 0.85;
    /** A region's radius (blocks): the least and the most. */
    public static final double RADIUS0 = 170.0, RADIUS1 = 230.0;
    /** How far a region's edge blends out (blocks). */
    public static final double BLEND = 48.0;
    /** How far round a trial chamber's start its copper region reaches (blocks). */
    public static final double COPPER_REACH = 150.0;
    /** How far every structure piece's box is kept clear of the restyling (blocks). */
    public static final int STRUCTURE_MARGIN = 3;
    /** The most copper blocks the restyling sets in a chunk: about a third of vanilla's copper ore in a chunk. */
    public static final int COPPER_PER_CHUNK = 48;
    /** How far the edge's warp may push a region out (a share of its radius). */
    static final double WARP = 0.18;

    public final Style style;
    public final double[] c;
    public final double r;
    final long seed;
    public final Cavern heart;

    Region(Style style, double[] c, double r, long seed, Cavern heart) {
        this.style = style;
        this.c = c;
        this.r = r;
        this.seed = seed;
        this.heart = heart;
    }

    private static double smooth(double t) {
        t = Ops.clamp(t, 0.0, 1.0);
        return t * t * (3.0 - 2.0 * t);
    }

    /** The farthest the region reaches from its middle. */
    public double reach() {
        return r * (1.0 + WARP) + 1.0;
    }

    /** How strongly column x z takes the region's character: 1 inside, 0 outside, blending over BLEND at its warped
     * edge. */
    public double weight(double x, double z) {
        double d = Math.hypot(x - c[0], z - c[1]);
        if (d >= reach()) return 0.0;
        double warp = WARP * r * fbm3(seed ^ 0xB0D, x, 0.0, z, 110.0);
        return smooth((r + warp - d) / BLEND);
    }

    // ---- where the regions lie ----------------------------------------------------------------------------------------

    private static final Deep.Kept<Region> REGIONS = new Deep.Kept<>();

    /** The region of cell (i, j), chosen once (and shared), or null. */
    public static Region region(World world, long i, long j) {
        return REGIONS.get(world, i, j, (a, b) -> choose(world, a, b));
    }

    /** The region's biome band reaches up to here (the deep tier's line) and down to the bottom of the world, but for
     * where the deep dark may lie. */
    public static final int BAND_HI = TOP + 2;
    public static final int BAND_LO = -64;
    /** Blocks kept between the deep dark and a region's cells, above it and beside it. */
    public static final int DARK_MARGIN = 6;
    /** A column is a region's only where it may own at least this tall a band. */
    static final int MIN_BAND = 14;

    /** The highest y at which the engine may find the deep dark under a column (erring wide of it). */
    public static int darkTop(Column c) {
        double e = Math.max((double) c.erosion + 0.375 - 0.03, 0.0);
        double depth = 1.05 - 0.04 + 5.0 * e * e;
        return (int) Math.floor((double) c.ground - 128.0 * depth);
    }

    /** The lowest y a region may own under column x z: clear of the deep dark under it and under the columns round it. */
    public static int ownedFloor(World world, int x, int z) {
        if (World.readingOnly()) return ownedFloorRead(world, x, z);
        DarkTops d = darkTops(world);
        int m = 2 * DARK_MARGIN;
        int t = d.at(x, z);
        t = Math.max(t, d.at(x + m, z));
        t = Math.max(t, d.at(x - m, z));
        t = Math.max(t, d.at(x, z + m));
        t = Math.max(t, d.at(x, z - m));
        return Math.max(t + DARK_MARGIN + 1, BAND_LO);
    }

    /** ownedFloor read from the columns themselves (a thread reading only: what it reads past an unbuilt tile isn't
     * the map's, so nothing is kept). */
    private static int ownedFloorRead(World world, int x, int z) {
        int m = 2 * DARK_MARGIN;
        int t = darkTop(world.cachedColumn(x, z));
        t = Math.max(t, darkTop(world.cachedColumn(x + m, z)));
        t = Math.max(t, darkTop(world.cachedColumn(x - m, z)));
        t = Math.max(t, darkTop(world.cachedColumn(x, z + m)));
        t = Math.max(t, darkTop(world.cachedColumn(x, z - m)));
        return Math.max(t + DARK_MARGIN + 1, BAND_LO);
    }

    /**
     * Each column's darkTop, worked out once and kept by 16x16 blocks (Java's: a column costs more to make than Rust's,
     * and the columns cache drops them; ownedFloor asks five columns for every one, so a chunk's restyling asks its
     * neighbours' columns too). Only worldgen's threads use it: theirs never read past an unbuilt tile, so a darkTop is
     * the same whenever it is worked out. A block's ints are written by any thread, always with the same values.
     */
    static final class DarkTops {
        private static final int UNKNOWN = Integer.MIN_VALUE;
        private static final int MAX_BLOCKS = 8192;
        final World world;
        private final java.util.concurrent.ConcurrentHashMap<Long, int[]> blocks = new java.util.concurrent.ConcurrentHashMap<>();
        DarkTops(World world) {
            this.world = world;
        }

        private int[] block(int bx, int bz) {
            long k = (long) bx << 32 | (bz & 0xFFFF_FFFFL);
            int[] b = blocks.get(k);
            if (b == null) {
                if (blocks.size() >= MAX_BLOCKS) blocks.clear();
                b = blocks.computeIfAbsent(k, q -> {
                    int[] a = new int[256];
                    java.util.Arrays.fill(a, UNKNOWN);
                    return a;
                });
            }
            return b;
        }

        /** darkTop(world.cachedColumn(x, z)). */
        int at(int x, int z) {
            int[] b = block(x >> 4, z >> 4);
            int i = (z & 15) << 4 | (x & 15);
            int t = b[i];
            if (t == UNKNOWN) {
                t = darkTop(world.cachedColumn(x, z));
                b[i] = t;
            }
            return t;
        }
    }

    private static volatile DarkTops DARK_TOPS;

    static DarkTops darkTops(World world) {
        DarkTops d = DARK_TOPS;
        if (d == null || d.world != world) DARK_TOPS = d = new DarkTops(world);
        return d;
    }

    private static Region choose(World world, long i, long j) {
        long seed = world.seed();
        if (unit(seed, i, j, 0x5E61) > REGION_SHARE) return null;
        // up to four places in the cell, the first over dry ground clear of the deep dark
        double ox = (double) i * REGION, oz = (double) j * REGION;
        double[] at = null;
        Column c = null;
        for (long t = 0; t < 4; t++) {
            double[] p = {ox + REGION * (0.15 + 0.7 * unit(seed, i, j, 0x5E62 + 2 * t)), oz + REGION * (0.15 + 0.7 * unit(seed, i, j, 0x5E63 + 2 * t))};
            Column pc = world.cachedColumn((int) p[0], (int) p[1]);
            if (pc.toSea >= 120.0f && pc.ground >= 40.0f && ownedFloor(world, (int) p[0], (int) p[1]) <= FLOOR) {
                at = p;
                c = pc;
                break;
            }
        }
        if (at == null) return null;
        Ops.Rng rng = new Ops.Rng(Ops.mix4(seed, i, j, 0x5E64));
        double g = c.ground;
        double wet = c.humidity;
        boolean lush = false;
        for (int y = -40; y <= -12; y += 7) lush |= Deep.vanillaUnder(c, y) == Deep.Under.LUSH;
        boolean volcanic = false;
        for (Geothermal.Site s : Geothermal.sitesNear(world, (int) at[0], (int) at[1]))
            volcanic |= Math.hypot(s.x - at[0], s.z - at[1]) < 500.0;
        volcanic |= c.peak == 2;
        Style[] styles = {Style.LUSH, Style.CRYSTAL, Style.MUSHROOM};
        double[] weights = {
            0.33 * (lush ? 4.0 : wet > 0.3 ? 1.8 : wet > -0.1 ? 1.0 : 0.35),
            0.33 * (volcanic ? 3.0 : g > 110.0 ? 1.5 : 0.8),
            0.33 * (wet > 0.1 ? 1.5 : wet > -0.3 ? 1.0 : 0.4)
        };
        double total = weights[0] + weights[1] + weights[2];
        double pick = rng.f64() * total;
        Style style = null;
        for (int k = 0; k < 3; k++) {
            pick -= weights[k];
            if (pick <= 0.0) {
                style = styles[k];
                break;
            }
        }
        if (style == null) return null;
        double r = rng.uniform(RADIUS0, RADIUS1);
        long rseed = Ops.mix4(seed, i, j, 0x5E65);
        // the heart: at the middle, or near it
        Cavern heart = null;
        for (int k = 0; k < 7; k++) {
            double[] p;
            if (k == 0) p = at;
            else {
                double t = rng.uniform(0.0, 2.0 * Math.PI), d = rng.uniform(30.0, 100.0);
                p = new double[] {at[0] + d * Math.cos(t), at[1] + d * Math.sin(t)};
            }
            Cavern cav = Cavern.plan(world, style, rng, p);
            if (cav != null && heartClear(world, cav)) {
                heart = cav;
                break;
            }
        }
        return new Region(style, at, r, rseed, heart);
    }

    /** Whether the engine may find the deep dark where a trial chamber's start piece sits (y -40 to -20), erring wide. */
    private static boolean chamberRefused(Column c) {
        if (!((double) c.erosion <= -0.375 + 0.03)) return false;
        for (int y = -44; y <= -16; y += 4) if (((double) c.ground - (double) y) / 128.0 >= 1.0) return true;
        return false;
    }

    /** The copper region round the trial chamber starting at block x z (null under the sea, or where the deep dark keeps
     * trial chambers out). */
    private static Region copperRegion(World world, double[] s) {
        Column c = world.cachedColumn((int) s[0], (int) s[1]);
        if (c.toSea < Deep.SEA_CLEAR) return null;
        // the start piece sits at the chunk's corner, the centre column eight blocks in
        for (int[] d : new int[][] {{-8, -8}, {0, 0}, {8, 8}})
            if (chamberRefused(world.cachedColumn((int) s[0] + d[0], (int) s[1] + d[1]))) return null;
        return new Region(Style.COPPER, s, COPPER_REACH, Ops.mix4(world.seed(), Deep.u64(s[0]), Deep.u64(s[1]), 0xC0), null);
    }

    private static boolean meets(Region r, double fx0, double fz0, double fx1, double fz1) {
        double dx = Math.abs(r.c[0] - Math.max(fx0, Math.min(r.c[0], fx1)));
        double dz = Math.abs(r.c[1] - Math.max(fz0, Math.min(r.c[1], fz1)));
        return Math.hypot(dx, dz) < r.reach();
    }

    /** The regions (of every kind) whose reach meets the box x0 z0 .. x1 z1. */
    public static List<Region> regionsIn(World world, int x0, int z0, int x1, int z1) {
        double far = RADIUS1 * (1.0 + WARP) + 2.0;
        double fx0 = x0, fz0 = z0, fx1 = x1, fz1 = z1;
        List<Region> out = new ArrayList<>();
        long j0 = (long) Math.floor((fz0 - far) / REGION), j1 = (long) Math.floor((fz1 + far) / REGION);
        long i0 = (long) Math.floor((fx0 - far) / REGION), i1 = (long) Math.floor((fx1 + far) / REGION);
        for (long j = j0; j <= j1; j++)
            for (long i = i0; i <= i1; i++) {
                Region r = region(world, i, j);
                if (r != null && meets(r, fx0, fz0, fx1, fz1)) out.add(r);
            }
        double reach = COPPER_REACH * (1.0 + WARP) + 2.0;
        for (double[] s : Deep.spreadStarts(world.seed(), Deep.TRIAL_CHAMBERS, new double[] {fx0, fz0, fx1, fz1}, reach)) {
            Region r = copperRegion(world, s);
            if (r != null && meets(r, fx0, fz0, fx1, fz1)) out.add(r);
        }
        return out;
    }

    /** The region a column lies most in, and how strongly (Rust's {@code Option<(usize, f64)>}). */
    public record Strong(int k, double w) {}

    /** The region column x z lies most in, and how strongly (copper winning a tie), or null. */
    public static Strong strongest(List<Region> regions, double x, double z) {
        int bk = -1;
        double bw = 0.0;
        for (int k = 0; k < regions.size(); k++) {
            Region r = regions.get(k);
            double w = r.weight(x, z);
            if (w <= 0.0) continue;
            boolean better = bk < 0 || w > bw || (w == bw && r.style == Style.COPPER && regions.get(bk).style != Style.COPPER);
            if (better) {
                bk = k;
                bw = w;
            }
        }
        return bk < 0 ? null : new Strong(bk, bw);
    }

    /** The lowest y a region owns under column x z, if it may own the column at all (else null). */
    public static Integer suits(World world, int x, int z) {
        int lo = ownedFloor(world, x, z);
        return lo <= BAND_HI - MIN_BAND ? lo : null;
    }

    /** Whether a heart lies wholly in cells a region may own: its floor clear of the deep dark everywhere under it. */
    private static boolean heartClear(World world, Cavern cav) {
        int[][] b = cav.bounds();
        int[] lo = b[0], hi = b[1];
        for (int z = lo[2]; ; z += 12) {
            int zz = z <= hi[2] ? z : hi[2];
            for (int x = lo[0]; ; x += 12) {
                int xx = x <= hi[0] ? x : hi[0];
                if (ownedFloor(world, xx, zz) > lo[1]) return false;
                if (x > hi[0]) break;
            }
            if (z > hi[2]) break;
        }
        return true;
    }

    /** A region's biome band under a column: its kind and the y it owns from and to. */
    public record Band(Style style, int lo, int hi) {}

    private static final class Near {
        long seed = Long.MIN_VALUE;
        int cx, cz;
        boolean set;
        List<Region> regions = List.of();
    }

    private static final ThreadLocal<Near> NEAR = ThreadLocal.withInitial(Near::new);

    /** The region's biome band under column x z (or null). (The regions about a chunk are kept between calls.) */
    public static Band biomeBand(World world, int x, int z) {
        Near near = NEAR.get();
        long seed = world.seed();
        int cx = x >> 4, cz = z >> 4;
        if (!near.set || near.seed != seed || near.cx != cx || near.cz != cz) {
            near.regions = regionsIn(world, cx * 16, cz * 16, cx * 16 + 15, cz * 16 + 15);
            near.seed = seed;
            near.cx = cx;
            near.cz = cz;
            near.set = true;
        }
        Strong s = strongest(near.regions, x + 0.5, z + 0.5);
        if (s == null) return null;
        Style style = near.regions.get(s.k).style;
        Integer lo = suits(world, x, z);
        return lo == null ? null : new Band(style, lo, BAND_HI);
    }

    /** The region kind and its strength under column x z, where it restyles the caves (the frames, Wilds). */
    public record At(Style style, double w) {}

    public static At at(World world, int x, int z) {
        List<Region> rs = regionsIn(world, x, z, x, z);
        Strong s = strongest(rs, x + 0.5, z + 0.5);
        if (s == null) return null;
        return suits(world, x, z) != null ? new At(rs.get(s.k).style, s.w) : null;
    }

    // ---- the decoration's second pass (caves/Restyle) ----------------------------------------------------------------

    /** The region a column lies most in, its strength there and the lowest y it owns (Restyle's pass). */
    public record Owner(Region region, double w, int lo) {
        /** The strength at height y: the column's, tapering out under the band's top and over its floor. */
        public double at(int y) {
            return w * smooth((double) (TOP - y) / 8.0) * smooth((double) (y - Math.max(LO, lo)) / 3.0);
        }
    }

    /** The region column x z lies most in of {@code rs} (regionsIn about it), where it may own it (else null). */
    public static Owner owner(World world, List<Region> rs, int x, int z) {
        Strong s = strongest(rs, x + 0.5, z + 0.5);
        if (s == null) return null;
        Integer lo = suits(world, x, z);
        return lo == null ? null : new Owner(rs.get(s.k), s.w, lo);
    }

    /**
     * The region's rock for a bare face of a cave at x y z the restyling left plain (a wall by a chunk's side, the
     * blocks its dressing skips, vanilla's ore blobs set after it): way 0 a floor, 1 a vault, 2 a wall. Only the
     * region's own ground blocks, never a growth, a light or copper.
     */
    public String face(int x, int y, int z, int way) {
        double n = noise3(seed ^ 0x51, x, y, z, 9.0);
        return switch (style) {
            case LUSH -> way == 0 ? (n < -0.55 ? "minecraft:clay" : "minecraft:moss_block")
                    : n > (way == 1 ? 0.3 : 0.45) ? "minecraft:rooted_dirt" : "minecraft:moss_block";
            case CRYSTAL -> n > 0.42 ? "minecraft:amethyst_block" : n < -0.3 ? "minecraft:smooth_basalt" : "minecraft:calcite";
            case MUSHROOM -> way == 0 ? (n > 0.1 ? "minecraft:mycelium[snowy=false]" : n > -0.5 ? "minecraft:podzol[snowy=false]" : "minecraft:mud")
                    : way == 1 ? (n > 0.0 ? "minecraft:brown_mushroom_block" : n < -0.5 ? "minecraft:mushroom_stem" : "minecraft:mycelium[snowy=false]")
                    : n > 0.25 ? "minecraft:brown_mushroom_block" : n > -0.15 ? "minecraft:mushroom_stem" : n > -0.5 ? "minecraft:mycelium[snowy=false]" : "minecraft:mud";
            case COPPER -> {
                // the old works' rock: tuff, dressed where the works were cut (bricks in the walls, polished floors)
                double m = noise3(seed ^ 0xC4, x, y, z, 7.0);
                if (way == 0) yield n > -0.5 ? "minecraft:polished_tuff" : "minecraft:tuff";
                yield m > 0.1 ? "minecraft:tuff_bricks" : m < -0.2 ? "minecraft:polished_tuff" : "minecraft:tuff";
            }
        };
    }

    // ---- the restyling -------------------------------------------------------------------------------------------------

    /** The volume of the chunk the restyling reads and writes: x z 0..16, y LO..=HI. */
    static final int LO = FLOOR - 2;
    static final int HI = TOP;
    static final int NY = HI - LO + 1;

    static int idx(int x, int y, int z) {
        return ((y - LO) * 16 + z) * 16 + x;
    }

    /** The ways out of a block: (dx, dy, dz). */
    static final int[][] SIX = {{1, 0, 0}, {-1, 0, 0}, {0, 1, 0}, {0, -1, 0}, {0, 0, 1}, {0, 0, -1}};

    static final class Vol {
        final Cell[] cell;
        /** Kept clear: within STRUCTURE_MARGIN of a structure piece. */
        final boolean[] guard;

        Vol(Cell[] cell, boolean[] guard) {
            this.cell = cell;
            this.guard = guard;
        }

        /** The cell at local x z and height y; outside the volume it is Other (unknown). */
        Cell at(int x, int y, int z) {
            if (x < 0 || x > 15 || z < 0 || z > 15 || y < LO || y > HI) return Cell.OTHER;
            return cell[idx(x, y, z)];
        }

        boolean air(int x, int y, int z) {
            return at(x, y, z) == Cell.AIR;
        }

        boolean free(int x, int y, int z) {
            return air(x, y, z) && !guard[idx(x, y, z)];
        }

        /** Whether local p is kept clear (outside the volume: yes). */
        boolean guardAt(int x, int y, int z) {
            return x < 0 || x > 15 || z < 0 || z > 15 || y < LO || y > HI || guard[idx(x, y, z)];
        }

        boolean guardAt(int[] p) {
            return guardAt(p[0], p[1], p[2]);
        }

        /** The air over a block, counting up from it (0 if it is not air). */
        int headroom(int x, int y, int z) {
            int h = 0;
            while (air(x, y + h, z)) h++;
            return h;
        }
    }

    /** What the restyling writes, kept so the volume knows it and the copper is counted. */
    static final class Pen {
        final Chunk chunk;
        final Vol vol;
        int copper;
        /** The most copper blocks it sets (COPPER_PER_CHUNK, more where the old machine lies: Machine). */
        int cap;
        /** What it has set, by the volume's index of local x y z. */
        final String[] names = new String[256 * NY];

        Pen(Chunk chunk, Vol vol) {
            this.chunk = chunk;
            this.vol = vol;
            this.cap = COPPER_PER_CHUNK;
        }

        /** Sets a block into local x y z (air or solid as {@code cell} says it becomes). */
        boolean put(int x, int y, int z, String block, Cell cell) {
            if (x < 0 || x > 15 || z < 0 || z > 15 || y < LO + 1 || y > HI || vol.guard[idx(x, y, z)]) return false;
            if (block.contains("copper") || block.contains("lightning_rod")) {
                if (copper >= cap) return false;
                copper++;
            }
            chunk.set.set(chunk.x0 + x, y, chunk.z0 + z, block);
            vol.cell[idx(x, y, z)] = cell;
            names[idx(x, y, z)] = block;
            return true;
        }

        /** What it has set at local x y z (null where nothing, or outside the volume). */
        String name(int x, int y, int z) {
            if (x < 0 || x > 15 || z < 0 || z > 15 || y < LO || y > HI) return null;
            return names[idx(x, y, z)];
        }

        /** Sets a thing into air only. */
        boolean grow(int x, int y, int z, String block) {
            return vol.free(x, y, z) && put(x, y, z, block, Cell.OTHER);
        }

        /** Sets a block over solid ground only. */
        boolean paint(int x, int y, int z, String block) {
            return vol.at(x, y, z) == Cell.SOLID && put(x, y, z, block, Cell.OTHER);
        }

        /** (machine.rs) Whether a block may go at local p: a source with nothing sensitive within QUIET of it, or the
         * other way round. */
        boolean quiet(int[] p, String b) {
            return Machine.quiet(this, p, b);
        }
    }

    /** A block's region and strength in the chunk being restyled (Rust's {@code strength} closure). */
    static final class Strength {
        private final int[] colK = new int[256];
        private final double[] colW = new double[256];
        private final int[] colLo = new int[256];

        /** The region index at local x y z, or -1. */
        int k(int x, int y, int z) {
            int c = z * 16 + x;
            if (colK[c] < 0 || y < colLo[c]) return -1;
            return colK[c];
        }

        /** The strength at local x y z (where {@code k} is not -1): its column's, tapering out under the band. */
        double w(int x, int y, int z) {
            int c = z * 16 + x;
            int lo = colLo[c];
            double taper = smooth((double) (TOP - y) / 8.0) * smooth((double) (y - Math.max(LO, lo)) / 3.0);
            return colW[c] * taper;
        }
    }

    /** The deep regions' restyling of vanilla's caves in a chunk (before the hearts and the sites are filled). */
    public static void restyle(World world, Chunk chunk) {
        int x0 = chunk.x0, z0 = chunk.z0;
        List<Region> regions = regionsIn(world, x0, z0, x0 + 15, z0 + 15);
        if (regions.isEmpty()) return;
        // each column's region and strength
        Strength strength = new Strength();
        boolean any = false;
        for (int z = 0; z < 16; z++)
            for (int x = 0; x < 16; x++) {
                int c = z * 16 + x;
                strength.colK[c] = -1;
                int wx = x0 + x, wz = z0 + z;
                Strong s = strongest(regions, wx + 0.5, wz + 0.5);
                if (s == null) continue;
                Integer lo = suits(world, wx, wz);
                if (lo == null) continue;
                strength.colK[c] = s.k;
                strength.colW[c] = s.w;
                strength.colLo[c] = lo;
                any = true;
            }
        if (!any) return;
        // the chunk's volume, and what is kept clear of it
        Cell[] cell = new Cell[256 * NY];
        java.util.Arrays.fill(cell, Cell.OTHER);
        for (int y = Math.max(LO, chunk.minY + 1); y <= Math.min(HI, chunk.maxY); y++)
            for (int z = 0; z < 16; z++)
                for (int x = 0; x < 16; x++) cell[idx(x, y, z)] = chunk.look.at(x0 + x, y, z0 + z);
        boolean[] guard = new boolean[256 * NY];
        int m = STRUCTURE_MARGIN;
        for (int[] b : Deep.boxes(chunk)) {
            int xa = Math.max(b[0] - m - x0, 0), xb = Math.min(b[3] + m - x0, 15);
            int za = Math.max(b[2] - m - z0, 0), zb = Math.min(b[5] + m - z0, 15);
            int ya = Math.max(b[1] - m, LO), yb = Math.min(b[4] + m, HI);
            for (int y = ya; y <= yb; y++)
                for (int z = za; z <= zb; z++)
                    for (int x = xa; x <= xb; x++) guard[idx(x, y, z)] = true;
        }
        long seed = world.seed();
        Pen pen = new Pen(chunk, new Vol(cell, guard));
        widen(pen, seed, x0, z0, strength);
        // the surfaces: (local x y z, the way to the air)
        List<int[][]> surfaces = new ArrayList<>();
        int[][] ways = {{0, 1, 0}, {0, -1, 0}, {1, 0, 0}, {-1, 0, 0}, {0, 0, 1}, {0, 0, -1}};
        for (int y = LO + 1; y <= HI - 1; y++)
            for (int z = 0; z < 16; z++)
                for (int x = 0; x < 16; x++) {
                    if (pen.vol.at(x, y, z) != Cell.SOLID || pen.vol.guard[idx(x, y, z)]) continue;
                    // up first (a floor), then down (a vault), then the sides (a wall)
                    for (int[] d : ways)
                        if (pen.vol.air(x + d[0], y + d[1], z + d[2])) {
                            surfaces.add(new int[][] {{x, y, z}, d});
                            break;
                        }
                }
        // the old machine in the copper caves first, so its gears have the copper
        Machine.machinery(pen, regions, seed, surfaces, strength);
        // the deep lush regions' pools, before the floors round them are dressed
        Pools.pools(pen, regions, seed, surfaces, strength);
        for (int[][] s : surfaces) {
            int x = s[0][0], y = s[0][1], z = s[0][2];
            int[] d = s[1];
            // a floor a pool took is water now
            if (pen.vol.at(x, y, z) == Cell.WATER) continue;
            int k = strength.k(x, y, z);
            if (k < 0) continue;
            double w = strength.w(x, y, z);
            int wx = x0 + x, wz = z0 + z;
            if (hash3(seed, wx, y, wz, 0x9A) >= w * 1.2) continue;
            dress(pen, regions.get(k), seed, x, y, z, wx, wz, d, w);
        }
    }

    /** By a chunk's sides the widening keeps this far from a fluid in the chunk, and keeps out at and under SIDE_LAVA. */
    static final int SIDE_DRY = 6;
    static final int SIDE_LAVA = -50;

    /** Widens the caves: solid ground within a block to three (more at the middle) of the caves' air becomes air, where
     * no fluid lies within two blocks and nothing is kept clear. */
    private static void widen(Pen pen, long seed, int x0, int z0, Strength strength) {
        int n = 256 * NY;
        // steps from the air (up to 3), and from a fluid (up to SIDE_DRY), within the chunk
        int[] toAir = new int[n];
        int[] toWet = new int[n];
        java.util.Arrays.fill(toAir, 255);
        java.util.Arrays.fill(toWet, 255);
        int[] qa = new int[n], qw = new int[n];
        int na = 0, nw = 0;
        for (int y = LO; y <= HI; y++)
            for (int z = 0; z < 16; z++)
                for (int x = 0; x < 16; x++) {
                    int i = idx(x, y, z);
                    switch (pen.vol.cell[i]) {
                        case AIR -> {
                            toAir[i] = 0;
                            qa[na++] = i;
                        }
                        case WATER, LAVA -> {
                            toWet[i] = 0;
                            qw[nw++] = i;
                        }
                        default -> {}
                    }
                }
        spread(qa, na, toAir, 3);
        spread(qw, nw, toWet, SIDE_DRY);
        Deep.Lattice lumps = null;
        for (int y = FLOOR + 1; y <= TOP - 2; y++)
            for (int z = 0; z < 16; z++)
                for (int x = 0; x < 16; x++) {
                    int i = idx(x, y, z);
                    int d = toAir[i];
                    if (pen.vol.cell[i] != Cell.SOLID || d == 0 || d > 3 || toWet[i] <= 2 || pen.vol.guard[i]) continue;
                    // by the chunk's sides the next chunk's fluids are out of sight: further from this chunk's, and never
                    // in the lava's depths
                    boolean side = x < 2 || x > 13 || z < 2 || z > 13;
                    if (side && (toWet[i] <= SIDE_DRY || y <= SIDE_LAVA)) continue;
                    if (strength.k(x, y, z) < 0) continue;
                    double w = strength.w(x, y, z);
                    double fx = x0 + x, fy = y, fz = z0 + z;
                    // lumpy: a 3-D noise sets how far each wall goes back
                    if (lumps == null)
                        lumps = new Deep.Lattice(seed ^ 0xCA4E, 13.0, x0, x0 + 15, (double) (FLOOR + 1) * 1.4, (double) (TOP - 2) * 1.4, z0, z0 + 15);
                    double k = w * (0.6 + 2.6 * (0.5 + 0.5 * lumps.noise(fx, fy * 1.4, fz)));
                    if ((double) d <= k) pen.put(x, y, z, "minecraft:cave_air", Cell.AIR);
                }
    }

    /** A breadth-first spread of steps (up to {@code cap}) through the volume from the queued blocks. */
    private static void spread(int[] q, int n, int[] dist, int cap) {
        int head = 0;
        // (each block enters the queue at most once more after its first: an int array the volume's size holds it)
        int[] queue = q;
        int tail = n;
        while (head < tail) {
            int i = queue[head++];
            int d = dist[i];
            if (d >= cap) continue;
            int x = i & 15, z = (i >> 4) & 15, y = (i >> 8) + LO;
            for (int[] s : SIX) {
                int a = x + s[0], b = y + s[1], c = z + s[2];
                if (a < 0 || a > 15 || c < 0 || c > 15 || b < LO || b > HI) continue;
                int j = idx(a, b, c);
                if (dist[j] > d + 1) {
                    dist[j] = d + 1;
                    if (tail == queue.length) queue = java.util.Arrays.copyOf(queue, queue.length * 2);
                    queue[tail++] = j;
                }
            }
        }
    }

    /** One surface block of a region's caves restyled, and what grows on it: d the way to its air. */
    private static void dress(Pen pen, Region r, long seed, int x, int y, int z, int wx, int wz, int[] d, double w) {
        double fx = wx, fy = y, fz = wz;
        double h = hash3(seed, wx, y, wz, 0x9B);
        double n = noise3(r.seed ^ 0x51, fx, fy, fz, 9.0);
        boolean floor = d[0] == 0 && d[1] == 1 && d[2] == 0;
        boolean vault = d[0] == 0 && d[1] == -1 && d[2] == 0;
        switch (r.style) {
            case LUSH -> {
                if (floor) {
                    boolean wet = pen.vol.at(x + 1, y + 1, z) == Cell.WATER || pen.vol.at(x - 1, y + 1, z) == Cell.WATER;
                    boolean moss = !(wet || n < -0.55);
                    pen.paint(x, y, z, moss ? "minecraft:moss_block" : "minecraft:clay");
                    pen.paint(x, y - 1, z, "minecraft:rooted_dirt");
                    // the ancient plants, now and then on the moss (a pitcher plant where it has two blocks of air)
                    String ancient = Pools.ancient(h);
                    if (ancient != null && !(moss && pen.vol.free(x, y + 1, z))) ancient = null;
                    if (ancient != null) {
                        if (ancient.equals("minecraft:torchflower")) pen.grow(x, y + 1, z, ancient);
                        else if (pen.vol.free(x, y + 2, z)) {
                            pen.grow(x, y + 1, z, ancient);
                            pen.grow(x, y + 2, z, "minecraft:pitcher_plant[half=upper]");
                        }
                    } else if (pen.vol.free(x, y + 1, z) && !wet) {
                        String p = h < 0.32 ? "minecraft:moss_carpet"
                                : h < 0.35 ? "minecraft:azalea"
                                : h < 0.37 ? "minecraft:flowering_azalea"
                                : h < 0.43 ? "minecraft:short_grass"
                                : h < 0.47 ? "minecraft:fern"
                                : null;
                        if (p != null) pen.grow(x, y + 1, z, p);
                        // a giant tree in the tunnel, now and then
                        if (h > 1.0 - 0.006 * w) tunnelTree(pen, seed, x, y, z, wx, wz);
                    }
                } else if (vault) {
                    double sky = noise3(r.seed ^ 0x5C, fx, 0.0, fz, 11.0);
                    // a high vault (more than 7 blocks of air under it) takes the sky's lights
                    int below = 0;
                    while (pen.vol.air(x, y - 1 - below, z)) below++;
                    boolean open = below > 7;
                    String b = open && sky > 0.55 ? "minecraft:glowstone"
                            : open && sky > 0.47 ? "minecraft:shroomlight"
                            : n > 0.3 ? "minecraft:rooted_dirt"
                            : "minecraft:moss_block";
                    pen.paint(x, y, z, b);
                    if (b.equals("minecraft:rooted_dirt") && h < 0.5) {
                        pen.grow(x, y - 1, z, "minecraft:hanging_roots[waterlogged=false]");
                    } else if (b.equals("minecraft:moss_block") && h < 0.09) {
                        int len = 1 + (int) (hash3(seed, wx, y, wz, 0x9C) * 7.0);
                        for (int k = 1; k <= len; k++) {
                            if (!pen.vol.free(x, y - k, z)) break;
                            boolean berries = hash3(seed, wx, y - k, wz, 0x9D) < 0.45;
                            boolean tip = k == len || !pen.vol.free(x, y - k - 1, z);
                            String v = tip ? "minecraft:cave_vines[age=25,berries=" + berries + "]" : "minecraft:cave_vines_plant[berries=" + berries + "]";
                            pen.grow(x, y - k, z, v);
                            if (tip) break;
                        }
                    } else if (h > 0.995) {
                        pen.grow(x, y - 1, z, "minecraft:spore_blossom");
                    }
                } else {
                    pen.paint(x, y, z, n > 0.45 ? "minecraft:rooted_dirt" : "minecraft:moss_block");
                    if (h < 0.05) {
                        String face = facingFrom(d);
                        pen.grow(x + d[0], y, z + d[2], "minecraft:glow_lichen[" + face + "=true,waterlogged=false]");
                    }
                }
            }
            case CRYSTAL -> {
                String b = n > 0.42 ? "minecraft:amethyst_block" : n < -0.3 ? "minecraft:smooth_basalt" : "minecraft:calcite";
                pen.paint(x, y, z, b);
                double rate = floor ? 0.010 : vault ? 0.014 : 0.007;
                if (h < rate * w) {
                    shard(pen, seed, x, y, z, wx, wz, d);
                } else if (b.equals("minecraft:amethyst_block") && h > 0.88) {
                    String way = dirName(d);
                    String bud = h > 0.95 ? "amethyst_cluster" : "large_amethyst_bud";
                    pen.grow(x + d[0], y + d[1], z + d[2], "minecraft:" + bud + "[facing=" + way + ",waterlogged=false]");
                }
            }
            case MUSHROOM -> {
                if (floor) {
                    String b = n > 0.1 ? "minecraft:mycelium[snowy=false]" : n > -0.5 ? "minecraft:podzol[snowy=false]" : "minecraft:mud";
                    pen.paint(x, y, z, b);
                    pen.paint(x, y - 1, z, "minecraft:dirt");
                    if (!b.equals("minecraft:mud") && pen.vol.free(x, y + 1, z)) {
                        if (h < 0.09) pen.grow(x, y + 1, z, "minecraft:brown_mushroom");
                        else if (h < 0.13) pen.grow(x, y + 1, z, "minecraft:red_mushroom");
                        else if (h > 1.0 - 0.012 * w) tunnelMushroom(pen, seed, x, y, z, wx, wz);
                    }
                } else if (vault) {
                    String b = h < 0.012 ? "minecraft:shroomlight"
                            : n > 0.0 ? "minecraft:brown_mushroom_block"
                            : n < -0.5 ? "minecraft:mushroom_stem"
                            : "minecraft:mycelium[snowy=false]";
                    pen.paint(x, y, z, b);
                    if (h > 0.975) pen.grow(x, y - 1, z, "minecraft:spore_blossom");
                } else {
                    String b;
                    if (n > 0.25) b = "minecraft:brown_mushroom_block";
                    else if (n > -0.15) b = "minecraft:mushroom_stem";
                    else if (n > -0.5) b = "minecraft:mycelium[snowy=false]";
                    else return;
                    pen.paint(x, y, z, b);
                }
            }
            case COPPER -> {
                // nearer the chamber, the brighter the copper
                double near = 1.0 - Math.min(Math.hypot(fx - r.c[0], fz - r.c[1]) / r.r, 1.0);
                int stage = near > 0.6 ? 1 : near > 0.3 ? 2 : 3;
                boolean vein = Math.abs(noise3(r.seed ^ 0xC1, fx, fy, fz, 10.0)) < 0.05;
                boolean tuff = noise3(r.seed ^ 0xC2, fx, fy, fz, 14.0) > -0.25;
                // the plating takes at most half the chunk's copper, so the pipes and their bulbs keep the rest
                if (vein && !floor && pen.copper < COPPER_PER_CHUNK / 2) pen.paint(x, y, z, copper("cut_copper", stage, true));
                else if (tuff) pen.paint(x, y, z, floor && n > 0.35 ? "minecraft:polished_tuff" : "minecraft:tuff");
                if (vault) {
                    pipes(pen, r, x, y, z, wx, wz, stage);
                    if (h < 0.012 * w) lantern(pen, x, y, z, stage, (int) (hash3(seed, wx, y, wz, 0xC3) * 3.0));
                }
            }
        }
    }

    static String dirName(int[] d) {
        if (d[0] == 0 && d[1] == 1 && d[2] == 0) return "up";
        if (d[0] == 0 && d[1] == -1 && d[2] == 0) return "down";
        if (d[0] == 1 && d[1] == 0 && d[2] == 0) return "east";
        if (d[0] == -1 && d[1] == 0 && d[2] == 0) return "west";
        if (d[0] == 0 && d[1] == 0 && d[2] == 1) return "south";
        return "north";
    }

    /** The face of a thing set beside a wall that faces it (glow lichen's side: the way back to the wall). */
    static String facingFrom(int[] d) {
        return dirName(new int[] {-d[0], -d[1], -d[2]});
    }

    /** A giant tree in a lush tunnel: a trunk of jungle logs from the floor to the vault, a crown of leaves under the
     * vault, mangrove roots at its foot. */
    private static void tunnelTree(Pen pen, long seed, int x, int y, int z, int wx, int wz) {
        if (x < 3 || x >= 13 || z < 3 || z >= 13) return;
        int room = pen.vol.headroom(x, y + 1, z);
        if (room < 7) return;
        boolean thick = room >= 11;
        if (thick)
            for (int a = 0; a < 2 && thick; a++)
                for (int b = 0; b < 2; b++)
                    if (!pen.vol.free(x + a, y + 1, z + b)) {
                        thick = false;
                        break;
                    }
        int top = y + room;
        int[][] trunk = thick ? new int[][] {{0, 0}, {1, 0}, {0, 1}, {1, 1}} : new int[][] {{0, 0}};
        for (int k = 1; k < room; k++)
            for (int[] ab : trunk) pen.grow(x + ab[0], y + k, z + ab[1], "minecraft:jungle_log[axis=y]");
        for (int[] ab : new int[][] {{-1, 0}, {1, 0}, {0, -1}, {0, 1}, {2, 0}, {2, 1}, {0, 2}, {1, 2}, {-1, 1}, {1, -1}}) {
            int a = ab[0], b = ab[1];
            if (!thick && (a == 2 || b == 2 || a + b == 0 && a != 0)) continue;
            if (hash3(seed, wx + a, y, wz + b, 0x7E) < 0.7) pen.grow(x + a, y + 1, z + b, "minecraft:mangrove_roots[waterlogged=false]");
        }
        // the crown: under the vault, spreading
        int r = thick ? 4 : 3;
        for (int dy = 1; dy <= 3; dy++)
            for (int dz = -r; dz <= r; dz++)
                for (int dx = -r; dx <= r; dx++) {
                    double rr = Math.sqrt((double) (dx * dx + dz * dz));
                    if (rr > (double) r - (double) (dy - 1) * 0.8 || hash3(seed, wx + dx, top - dy, wz + dz, 0x7F) < 0.15) continue;
                    pen.grow(x + dx, top - dy, z + dz, "minecraft:jungle_leaves[distance=7,persistent=true,waterlogged=false]");
                }
    }

    /** A giant mushroom in a mushroom tunnel. */
    private static void tunnelMushroom(Pen pen, long seed, int x, int y, int z, int wx, int wz) {
        if (x < 4 || x >= 12 || z < 4 || z >= 12) return;
        int room = pen.vol.headroom(x, y + 1, z);
        if (room < 7) return;
        int tall = Math.min(room - 2, 5 + (int) (hash3(seed, wx, y, wz, 0x61) * 8.0));
        boolean red = hash3(seed, wx, y, wz, 0x62) < 0.45;
        int r = red ? 2 : 3 + (tall > 8 ? 1 : 0);
        for (int k = 1; k <= tall; k++) pen.grow(x, y + k, z, "minecraft:mushroom_stem");
        int cap = y + tall + 1;
        if (red) {
            for (int dy = -2; dy <= 0; dy++)
                for (int dz = -r; dz <= r; dz++)
                    for (int dx = -r; dx <= r; dx++) {
                        boolean edge = Math.abs(dx) == r || Math.abs(dz) == r;
                        if ((dy == 0 && (Math.abs(dx) == r && Math.abs(dz) == r)) || (dy < 0 && !edge) || (Math.abs(dx) == r && Math.abs(dz) == r)) continue;
                        pen.grow(x + dx, cap + dy, z + dz, "minecraft:red_mushroom_block");
                    }
        } else {
            for (int dz = -r; dz <= r; dz++)
                for (int dx = -r; dx <= r; dx++) {
                    if (Math.abs(dx) == r && Math.abs(dz) == r) continue;
                    pen.grow(x + dx, cap, z + dz, "minecraft:brown_mushroom_block");
                    double under = hash3(seed, wx + dx, cap, wz + dz, 0x63);
                    boolean mid = dx == 0 && dz == 0;
                    if (!mid && under < 0.18) pen.grow(x + dx, cap - 1, z + dz, "minecraft:shroomlight");
                    else if (!mid && under > 0.94) pen.grow(x + dx, cap - 1, z + dz, "minecraft:spore_blossom");
                }
        }
    }

    /** A glass shard growing out of a crystal cave's surface, lit from a froglight or sea lantern sunk in the rock
     * behind its foot. */
    private static void shard(Pen pen, long seed, int x, int y, int z, int wx, int wz, int[] d) {
        int bx = x - d[0], by = y - d[1], bz = z - d[2];
        if (pen.vol.at(bx, by, bz) != Cell.SOLID) return;
        double pick = hash3(seed, wx, y, wz, 0xA1);
        String glass, light;
        if (pick < 0.32) {
            glass = "minecraft:purple_stained_glass";
            light = "minecraft:pearlescent_froglight[axis=y]";
        } else if (pick < 0.6) {
            glass = "minecraft:light_blue_stained_glass";
            light = "minecraft:sea_lantern";
        } else if (pick < 0.82) {
            glass = "minecraft:magenta_stained_glass";
            light = "minecraft:pearlescent_froglight[axis=y]";
        } else if (pick < 0.92) {
            glass = "minecraft:glass";
            light = "minecraft:sea_lantern";
        } else {
            glass = "minecraft:tinted_glass";
            light = "minecraft:calcite";
        }
        double len = 4.0 + 10.0 * Math.pow(hash3(seed, wx, y, wz, 0xA2), 1.5);
        // the lean: the surface's way, tipped up to 0.6 sideways
        double s0 = (hash3(seed, wx, y, wz, 0xA3) - 0.5) * 1.2, s1 = (hash3(seed, wx, y, wz, 0xA4) - 0.5) * 1.2,
                s2 = (hash3(seed, wx, y, wz, 0xA5) - 0.5) * 1.2;
        double d0 = d[0] + s0, d1 = d[1] + s1, d2 = d[2] + s2;
        double l = Math.sqrt(d0 * d0 + d1 * d1 + d2 * d2);
        d0 = d0 / l;
        d1 = d1 / l;
        d2 = d2 / l;
        pen.put(bx, by, bz, light, Cell.OTHER);
        pen.put(x, y, z, glass, Cell.OTHER);
        double t = 0.5;
        while (t <= len) {
            int px = (int) Math.floor((double) x + 0.5 + d0 * t), py = (int) Math.floor((double) y + 0.5 + d1 * t),
                    pz = (int) Math.floor((double) z + 0.5 + d2 * t);
            if (px != x || py != y || pz != z) {
                Cell c = pen.vol.at(px, py, pz);
                if (c != Cell.AIR && c != Cell.OTHER) break;
                pen.grow(px, py, pz, glass);
            }
            // thick at the foot
            if (t < len * 0.4)
                for (int[] s : SIX) {
                    if (s[0] * d[0] + s[1] * d[1] + s[2] * d[2] != 0) continue;
                    pen.grow(px + s[0], py + s[1], pz + s[2], glass);
                }
            t += 0.5;
        }
    }

    /** Copper pipes along a copper cave's vault, running toward the trial chamber: lightning rods laid end to end, a
     * grate at every sixth block and a lit bulb at every ninth. */
    private static void pipes(Pen pen, Region r, int x, int y, int z, int wx, int wz, int stage) {
        if (!pen.vol.free(x, y - 1, z)) return;
        if (noise3(r.seed ^ 0xC4, wx, 0.0, wz, 26.0) < -0.25) return;
        boolean alongX = Math.abs(r.c[0] - wx) > Math.abs(r.c[1] - wz);
        int across = alongX ? wz : wx, along = alongX ? wx : wz;
        int off = (int) Long.remainderUnsigned(r.seed, 7);
        if (Math.floorMod(across + off, 7) != 0) return;
        String block;
        if (Math.floorMod(along, 9) == 4) block = copper("copper_bulb", Math.min(stage, 2), true) + "[lit=true,powered=false]";
        else if (Math.floorMod(along, 6) == 0) block = copper("copper_grate", stage, true) + "[waterlogged=false]";
        else block = "minecraft:waxed_" + Deep.STAGES[stage] + "lightning_rod[facing=" + (alongX ? "east" : "south") + ",powered=false,waterlogged=false]";
        // (a bulb keeps clear of the machine's redstone: Machine.QUIET)
        if (block.contains("bulb") && !pen.quiet(new int[] {x, y - 1, z}, block)) block = copper("copper_grate", stage, true) + "[waterlogged=false]";
        pen.grow(x, y - 1, z, block);
    }

    /** A copper lantern hung on a chain from a copper cave's vault. */
    private static void lantern(Pen pen, int x, int y, int z, int stage, int chain) {
        int k = 1;
        while (k <= chain) {
            if (!pen.vol.free(x, y - k, z) || !pen.vol.free(x, y - k - 1, z)) return;
            pen.grow(x, y - k, z, copper("copper_chain", stage, true) + "[axis=y,waterlogged=false]");
            k++;
        }
        if (pen.vol.free(x, y - k, z) && pen.vol.free(x, y - k - 1, z))
            pen.grow(x, y - k, z, copper("copper_lantern", stage, true) + "[hanging=true,waterlogged=false]");
    }
}
