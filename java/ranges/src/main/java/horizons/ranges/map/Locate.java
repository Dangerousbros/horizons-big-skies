package horizons.ranges.map;

import horizons.ranges.api.Fall;
import horizons.ranges.map.caves.Caves;
import horizons.ranges.map.caves.deep.Deep;
import horizons.ranges.map.caves.deep.Reach;
import horizons.ranges.map.caves.deep.Region;
import horizons.ranges.map.caves.deep.River;
import horizons.ranges.map.caves.deep.Variants;
import horizons.ranges.map.caves.upper.Halls;
import horizons.ranges.map.caves.upper.Karst;
import horizons.ranges.map.caves.upper.Sea;
import horizons.ranges.map.caves.upper.Tubes;
import java.util.ArrayList;
import java.util.Collections;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Set;

/**
 * {@code /ranges locate}: the nearest of Ranges' places that {@code /locate biome} and {@code /locate structure} can't
 * find, read from the map's own lists (the deep tier's site cells, the regions, the volcanoes, the geothermal sites,
 * the map tiles' falls, the upper tier's cells, the arches), never from blocks. The cave biomes (the deep regions, the
 * ice, desert, oasis and sulfur caves) are biomes, found by {@code /locate biome} (RangesBiomeSource).
 *
 * <p>Each answer is a place a player can stand at or by: a funnel's or crater's rim beside the opening, a cave's floor,
 * a pool's edge, the ice's top; and with it the place it vouches for ({@link Found#mark}: an opening to the sky, a
 * pool's water, a crater) and what is there, for the checks. Searches run on any thread but a reading one: they build
 * the map tiles they need and keep their columns apart from worldgen's shared cache ({@link World#apart}). Run them off
 * the server thread.
 */
public final class Locate {
    private Locate() {}

    /** How far a search looks (blocks): vanilla's {@code /locate}'s 6,400. */
    public static final int RADIUS = 6400;

    /** What can be looked for: its command word and what it is called. */
    public enum Kind {
        RIVER("river", "underground river"),
        SINKHOLE("sinkhole", "sinkhole down to an underground river"),
        RIFT("rift", "deep dark rift"),
        HEART("heart", "cave region's heart"),
        LAVA_TUBE("lava_tube", "lava tube"),
        KARST("karst", "karst sinkhole"),
        SEA_CAVE("sea_cave", "sea cave"),
        HALL("hall", "cave hall"),
        VOLCANO("volcano", "volcano"),
        VOLCANIC_ISLAND("volcanic_island", "volcanic island"),
        GEOTHERMAL("geothermal", "geothermal field"),
        GEYSER("geyser", "geyser"),
        HOT_SPRING("hot_spring", "hot spring"),
        SALT_LAKE("salt_lake", "salt lake"),
        WATERFALL("waterfall", "waterfall"),
        GLACIER("glacier", "glacier"),
        SUMMIT("summit", "shattered summit"),
        ARCH("arch", "natural arch");

        public final String word;
        public final String label;

        Kind(String word, String label) {
            this.word = word;
            this.label = label;
        }
    }

    /** What the mark is: the checks read the real blocks there. */
    public enum Expect {
        /** Water (or another fluid) at the mark or a block round it. */
        WATER,
        /** Open (air) at the mark and over it. */
        AIR,
        /** Air or water at the mark, under a roof. */
        CAVE,
        /** Open to the sky from the mark up: nothing solid over it. */
        SKY,
        /** The highest solid or fluid block of the mark's column lies under the mark (a crater). */
        BELOW,
        /** Ice (or snow) at the top of the mark's column or a few blocks under it. */
        ICE,
        /** Nothing to check but the standing place. */
        NONE
    }

    /**
     * A place found: where to stand {@code x y z}, what it is ({@code what}: which part of it, said after the answer), the place it
     * vouches for ({@code mark}) and what is there ({@code expect}), and how far it lies across from where the search
     * began.
     */
    public record Found(int x, int y, int z, String what, int[] mark, Expect expect, double distance) {}

    /** The nearest {@code kind} within {@code radius} of column x z, or null. */
    public static Found find(World world, Kind kind, int x, int z, int radius) {
        return World.apart(() -> switch (kind) {
            case RIVER -> deep(world, x, z, radius, false);
            case SINKHOLE -> deep(world, x, z, radius, true);
            case RIFT -> rift(world, x, z, radius);
            case HEART -> heart(world, x, z, radius);
            case LAVA_TUBE -> tube(world, x, z, radius);
            case KARST -> karst(world, x, z, radius);
            case SEA_CAVE -> seaCave(world, x, z, radius);
            case HALL -> hall(world, x, z, radius);
            case VOLCANO -> volcano(world, x, z, radius, false);
            case VOLCANIC_ISLAND -> volcano(world, x, z, radius, true);
            case GEOTHERMAL, GEYSER, HOT_SPRING, SALT_LAKE -> geothermal(world, kind, x, z, radius);
            case WATERFALL -> waterfall(world, x, z, radius);
            case GLACIER -> glacier(world, x, z, radius);
            case SUMMIT -> summit(world, x, z, radius);
            case ARCH -> arch(world, x, z, radius);
        });
    }

    // ---- the search over cells ------------------------------------------------------------------------------------------

    private interface InCell {
        void in(long i, long j, List<Found> out);
    }

    private static Found at(int ox, int oz, int x, int y, int z, String what, int[] mark, Expect expect) {
        return new Found(x, y, z, what, mark, expect, Math.hypot(x - ox, z - oz));
    }

    /**
     * The nearest place found in the cells of a grid ({@code cell} blocks, cell i from {@code origin + i * cell}),
     * the cells read nearest first, until the next is further than the best found ({@code spill}: how far past its
     * cell a place may lie).
     */
    private static Found nearestInCells(int ox, int oz, int radius, double cell, double origin, double spill, InCell f) {
        long i0 = (long) Math.floor((ox - radius - spill - origin) / cell), i1 = (long) Math.floor((ox + radius + spill - origin) / cell);
        long j0 = (long) Math.floor((oz - radius - spill - origin) / cell), j1 = (long) Math.floor((oz + radius + spill - origin) / cell);
        List<double[]> cells = new ArrayList<>();
        for (long j = j0; j <= j1; j++)
            for (long i = i0; i <= i1; i++) {
                double x0 = origin + i * cell, z0 = origin + j * cell;
                double dx = Math.max(Math.max(x0 - ox, ox - (x0 + cell)), 0.0), dz = Math.max(Math.max(z0 - oz, oz - (z0 + cell)), 0.0);
                double d = Math.hypot(dx, dz);
                if (d <= radius + spill) cells.add(new double[] {d, i, j});
            }
        cells.sort((a, b) -> Double.compare(a[0], b[0]));
        Found best = null;
        List<Found> out = new ArrayList<>();
        for (double[] c : cells) {
            if (best != null && c[0] - spill > best.distance()) break;
            out.clear();
            f.in((long) c[1], (long) c[2], out);
            for (Found g : out)
                if (g.distance() <= radius && (best == null || g.distance() < best.distance())) best = g;
        }
        return best;
    }

    /** A standing place on the ground at distance r from x z, toward ox oz: {x, y, z}. */
    private static int[] rim(World world, double cx, double cz, double r, int ox, int oz) {
        double dx = ox - cx, dz = oz - cz, l = Math.hypot(dx, dz);
        if (l < 1e-6) {
            dx = 1.0;
            dz = 0.0;
            l = 1.0;
        }
        int x = (int) Math.floor(cx + dx / l * r), z = (int) Math.floor(cz + dz / l * r);
        return new int[] {x, ground(world, x, z) + 1, z};
    }

    /** The map's ground (the top solid block) at column x z. */
    private static int ground(World world, int x, int z) {
        return (int) Math.floor(world.cachedColumn(x, z).ground);
    }

    private static Found at(int ox, int oz, int[] p, String what, int[] mark, Expect expect) {
        return at(ox, oz, p[0], p[1], p[2], what, mark, expect);
    }

    // ---- the deep tier ----------------------------------------------------------------------------------------------------

    /** The deep tier's cells: Deep.cellIndex's grid. */
    private static final double DEEP_ORIGIN = -Tile.SIZE / 2.0;

    /**
     * An underground river, aimed at a way a player can take to it: its sinkhole's rim (the sky open down the shaft to
     * the river), else the chamber at the top of its nearest passage up, else its water. With {@code sinks}, sinkholes
     * only.
     */
    private static Found deep(World world, int ox, int oz, int radius, boolean sinks) {
        if (!Caves.on("deep")) return null;
        return nearestInCells(ox, oz, radius, Deep.CELL, DEEP_ORIGIN, 0.0, (i, j, out) -> {
            Deep s = Deep.site(world, i, j);
            if (s == null || !(s.plan instanceof River r)) return;
            double[] sink = Reach.sink(r);
            if (sink != null) {
                int[] p = rim(world, sink[0], sink[1], sink[3] + 3.0, ox, oz);
                int[] mark = {(int) Math.floor(sink[0]), (int) Math.floor(sink[2]) - 8, (int) Math.floor(sink[1])};
                out.add(at(ox, oz, p, sinks ? "" : "the rim of its sinkhole, whose shaft drops to the water", mark, Expect.SKY));
                return;
            }
            if (sinks) return;
            Found best = null;
            for (int[] t : Reach.passageTops(r)) {
                Found g = at(ox, oz, t, "the chamber at the top of a passage up from it", t, Expect.AIR);
                if (best == null || g.distance() < best.distance()) best = g;
            }
            if (best == null) {
                int[] w = Reach.water(r, ox, oz);
                best = at(ox, oz, w, "its water", w, Expect.WATER);
            }
            out.add(best);
        });
    }

    /** A deep dark rift: the floor of the ruin hall at its foot. */
    private static Found rift(World world, int ox, int oz, int radius) {
        if (!Caves.on("deep")) return null;
        return nearestInCells(ox, oz, radius, Deep.CELL, DEEP_ORIGIN, 0.0, (i, j, out) -> {
            Deep s = Deep.site(world, i, j);
            if (s == null || !(s.plan instanceof Variants.Rift rift)) return;
            int[] p = Reach.standNear(rift, Reach.hall(rift));
            if (p != null) out.add(at(ox, oz, p, "the ruin hall at its foot", p, Expect.AIR));
        });
    }

    /** A deep region's heart, its colossal cavern: a place on its floor near its middle. */
    private static Found heart(World world, int ox, int oz, int radius) {
        if (!Caves.on("deep")) return null;
        double spill = Region.RADIUS1 * 1.2 + 8.0;
        return nearestInCells(ox, oz, radius, Region.REGION, 0.0, spill, (i, j, out) -> {
            Region g = Region.region(world, i, j);
            if (g == null || g.heart == null) return;
            int[] p = Reach.standNear(g.heart, g.heart.c);
            if (p != null)
                out.add(at(ox, oz, p, "the floor of a " + g.style.name().toLowerCase(Locale.ROOT) + " region's great cavern", p, Expect.AIR));
        });
    }

    // ---- the upper tier ---------------------------------------------------------------------------------------------------

    /** The farthest a lava tube reaches from its volcano's middle (at most 1.6 times its cone's reach, about 360: kept wide). */
    private static final double TUBE_REACH = 700.0;

    /** A lava tube: the rim of a skylight, where its roof fell in. */
    private static Found tube(World world, int ox, int oz, int radius) {
        if (!Caves.on("upper")) return null;
        Set<Tubes.Tube> seen = Collections.newSetFromMap(new IdentityHashMap<>());
        // (each volcano's tubes, the volcanoes' cells nearest first: a cell further than a tube reaches past the best
        // found holds none nearer)
        return volcanoCells(world, ox, oz, radius, TUBE_REACH, true, true, (p, w, out) -> {
            for (Tubes.Tube t : Tubes.tubesNear(world, (int) Math.floor(w[0]), (int) Math.floor(w[1]))) {
                if (!seen.add(t)) continue;
                for (int m = 0; m < t.skyAt.length; m++) {
                    double[] q = t.pts[t.skyAt[m]];
                    int[] s = rim(world, q[0], q[1], t.skyR[m] + 2.0, ox, oz);
                    int[] mark = {(int) Math.floor(q[0]), ground(world, (int) q[0], (int) q[1]) - 4, (int) Math.floor(q[1])};
                    out.add(at(ox, oz, s, "the rim of a skylight into it", mark, Expect.SKY));
                }
            }
        });
    }
    /** A karst sinkhole: the rim of its funnel, whose throat drops into a chamber. */
    private static Found karst(World world, int ox, int oz, int radius) {
        if (!Caves.on("upper")) return null;
        return nearestInCells(ox, oz, radius, Karst.SINK_CELL, 0.0, 0.0, (i, j, out) -> {
            Karst.Sink s = Karst.sinkIn(world, (int) i, (int) j);
            if (s == null) return;
            int[] p = rim(world, s.x(), s.z(), s.r() + 2.0, ox, oz);
            int[] mark = {(int) Math.floor(s.x()), (int) Math.floor(s.ground() - s.depth()) - 2, (int) Math.floor(s.z())};
            out.add(at(ox, oz, p, "the rim of its funnel", mark, Expect.SKY));
        });
    }

    /** A sea cave: the floor at its back, past the sea's reach. */
    private static Found seaCave(World world, int ox, int oz, int radius) {
        if (!Caves.on("upper")) return null;
        return nearestInCells(ox, oz, radius, Sea.CELL, 0.0, 56.0, (i, j, out) -> {
            // (a sea cave lies under a cliffed coast only: the map's slow noise for where its coasts are cliffed (World's
            // column, period 2,000 blocks), read once at the cell's middle, with a margin, before the cell's columns)
            double[] m = world.mapPoint((int) (i * Sea.CELL) + Sea.CELL / 2, (int) (j * Sea.CELL) + Sea.CELL / 2);
            if (Ops.smooth(World.CLIFFED0, World.CLIFFED1, Ops.fbm(world.seed() ^ 0xC058L, m[0], m[1], 2000.0, 2)) < 0.3) return;
            // (and only where a first look finds an undercut at sea level: undercut, kept for the next search)
            if (!UNDERCUT.computeIfAbsent(new SeaCell(world.seed(), i, j), k -> undercut(world, i, j))) return;
            for (double[][] pts : Sea.passagesNear(world, (int) (i * Sea.CELL), (int) (j * Sea.CELL), 0)) {
                double[] b = pts[pts.length - 1];
                int[] p = {(int) Math.floor(b[0]), (int) Math.round(b[2]), (int) Math.floor(b[1])};
                out.add(at(ox, oz, p, "the back of the cave", p, Expect.CAVE));
            }
        });
    }

    private record SeaCell(long seed, long i, long j) {}

    private static final java.util.concurrent.ConcurrentHashMap<SeaCell, Boolean> UNDERCUT = new java.util.concurrent.ConcurrentHashMap<>();

    /**
     * Whether sea cell i j may hold a sea cave: the coast near its middle (Sea's own first test), cliffed ground (66 or
     * higher within 48 of the sea) on a 12-block lattice, then a column undercut at sea level on every other point of
     * the lattice Sea reads for a cave's back. A first look, a quarter of Sea's columns or fewer: a cave whose
     * undercut misses all of them is passed over.
     */
    private static boolean undercut(World world, long i, long j) {
        if (UNDERCUT.size() > 200_000) UNDERCUT.clear();
        int x0 = (int) (i * Sea.CELL), z0 = (int) (j * Sea.CELL);
        if (Caves.column(world, x0 + Sea.CELL / 2, z0 + Sea.CELL / 2).toSea > 60.0f) return false;
        boolean cliff = false;
        for (int dz = 2; dz < Sea.CELL && !cliff; dz += 12)
            for (int dx = 2; dx < Sea.CELL && !cliff; dx += 12) {
                Column c = Caves.column(world, x0 + dx, z0 + dz);
                cliff = c.toSea < 48.0f && c.ground >= 66.0f;
            }
        if (!cliff) return false;
        for (int dz = 0; dz < Sea.CELL; dz += 6)
            for (int dx = 0; dx < Sea.CELL; dx += 6) {
                Column c = Caves.column(world, x0 + dx, z0 + dz);
                if (c.hollowLo < c.hollowHi && c.hollowLo < 63.0f) return true;
            }
        return false;
    }

    /** A hall under high ground: its floor at the middle. */
    private static Found hall(World world, int ox, int oz, int radius) {
        if (!Caves.on("upper")) return null;
        return nearestInCells(ox, oz, radius, Halls.CELL, 0.0, 0.0, (i, j, out) -> {
            Halls.Hall h = Halls.hallIn(world, (int) i, (int) j);
            if (h == null) return;
            int[] p = {(int) Math.floor(h.x()), (int) h.floor(), (int) Math.floor(h.z())};
            out.add(at(ox, oz, p, "its floor", new int[] {p[0], p[1] + 2, p[2]}, Expect.CAVE));
        });
    }

    // ---- the surface ------------------------------------------------------------------------------------------------------

    /** A volcano (on land, or an island in the sea): a place on its crater's rim. */
    private static Found volcano(World world, int ox, int oz, int radius, boolean island) {
        return volcanoCells(world, ox, oz, radius, 0.0, !island, island, (p, w, out) -> {
            double crater = p.crater();
            int[] s = rim(world, w[0], w[1], crater + 1.0, ox, oz);
            int[] mark = {(int) Math.floor(w[0]), (int) Math.floor(Peaks.rimOf(p)) - 2, (int) Math.floor(w[1])};
            String what = "its crater's rim" + (p.hasLava() ? ", lava in the crater" : ", dormant");
            out.add(at(ox, oz, s, what, mark, Expect.BELOW));
        });
    }

    private interface AtPeak {
        void at(Peaks.Peak p, double[] world, List<Found> out);
    }

    /** How far the map's warp moves a point (blocks, at most). */
    private static final double WARP = 250.0;

    /**
     * The volcanoes' cells (Peaks' grids 2, on land, and 3, islands: map cells), nearest first, each volcano at its
     * world middle; {@code reach}: how far past its middle a place found at it may lie.
     */
    private static Found volcanoCells(World world, int ox, int oz, int radius, double reach, boolean land, boolean islands, AtPeak f) {
        double[] m = world.mapPoint(ox, oz);
        Found best = null;
        for (int grid = 2; grid <= 3; grid++) {
            if (grid == 2 ? !land : !islands) continue;
            int g = grid;
            double cell = g == 2 ? Peaks.VOLCANO[0] : Peaks.ISLAND[0];
            Found one = nearestInCells((int) Math.floor(m[0]), (int) Math.floor(m[1]), radius, cell, -Peaks.HALF, WARP + reach, (i, j, out) -> {
                Peaks.Peak p = Peaks.site(world, g, i, j);
                if (p == null || (p.kind() != Peaks.Kind.VOLCANO && p.kind() != Peaks.Kind.ISLAND)) return;
                f.at(p, world.unwarp(p.x(), p.z()), out);
            });
            if (one != null && (best == null || one.distance() < best.distance())) best = one;
        }
        return best;
    }
    /** A geothermal place: a field's middle, or the edge of a geyser's basin, a hot spring or a salt lake. */
    private static Found geothermal(World world, Kind kind, int ox, int oz, int radius) {
        Found best = nearestInCells(ox, oz, radius, Geothermal.CELL, 0.0, 0.0,
                (i, j, out) -> pools(world, Geothermal.site(world, (int) i, (int) j), kind, ox, oz, out));
        if (kind == Kind.HOT_SPRING) {
            double far = best == null ? radius : best.distance();
            Found lone = nearestInCells(ox, oz, (int) Math.ceil(far), Geothermal.LONE_CELL, 0.0, 0.0,
                    (i, j, out) -> pools(world, Geothermal.lone(world, (int) i, (int) j), kind, ox, oz, out));
            if (lone != null && (best == null || lone.distance() < best.distance())) best = lone;
        }
        return best;
    }

    private static void pools(World world, Geothermal.Site s, Kind kind, int ox, int oz, List<Found> out) {
        if (s == null) return;
        String site = s.lone ? "a lone spring" : "a site of the " + s.kind.name() + " kind";
        if (kind == Kind.GEOTHERMAL) {
            if (s.lone) return;
            Geothermal.Pool first = s.pools.isEmpty() ? null : s.pools.get(0);
            if (first != null) {
                int[] p = rim(world, first.x(), first.z(), Geothermal.reachToward(first, ox - first.x(), oz - first.z()) + 2.0, ox, oz);
                int[] mark = {(int) Math.floor(first.x()), first.level(), (int) Math.floor(first.z())};
                out.add(at(ox, oz, p, "a site of the " + s.kind.name() + " kind", mark, Expect.WATER));
            } else {
                int x = (int) Math.floor(s.x), z = (int) Math.floor(s.z);
                out.add(at(ox, oz, x, ground(world, x, z) + 1, z, "a site of the " + s.kind.name() + " kind", new int[] {x, 0, z}, Expect.NONE));
            }
            return;
        }
        for (Geothermal.Pool q : s.pools) {
            Geothermal.Form f = q.form();
            boolean wanted = switch (kind) {
                case GEYSER -> f == Geothermal.Form.GEYSER;
                case HOT_SPRING -> f == Geothermal.Form.PRISMATIC || f == Geothermal.Form.TERRACE || f == Geothermal.Form.MAGMA
                        || (f == Geothermal.Form.PLAIN && q.hot());
                case SALT_LAKE -> f == Geothermal.Form.LAKE;
                default -> false;
            };
            if (!wanted) continue;
            int[] p = rim(world, q.x(), q.z(), Geothermal.reachToward(q, ox - q.x(), oz - q.z()) + 2.0, ox, oz);
            int[] mark = {(int) Math.floor(q.x()), q.level(), (int) Math.floor(q.z())};
            out.add(at(ox, oz, p, kind == Kind.SALT_LAKE ? "its shore" : "the edge of its pool, " + site, mark,
                    Expect.WATER));
        }
    }

    /** A waterfall: the pool at its foot (the map's falls, a drop of 10 blocks or more; none under a glacier's ice). */
    private static Found waterfall(World world, int ox, int oz, int radius) {
        for (Fall f : Senses.fallsNear(world, ox, oz, radius)) {
            if (iced(world, (int) Math.floor(f.x()), (int) Math.floor(f.z()))) continue;
                int x = (int) Math.floor(f.x()), z = (int) Math.floor(f.z()), y = (int) Math.floor(f.y());
            String what = String.format(Locale.ROOT, "the pool at its foot, a drop of %d blocks", Math.round(f.drop()));
            return at(ox, oz, x, y + 1, z, what, new int[] {x, y, z}, Expect.WATER);
        }
        return null;
    }

    /** Whether a glacier's ice lies on or about column x z (8 blocks round). */
    private static boolean iced(World world, int x, int z) {
        for (int dz = -8; dz <= 8; dz += 4)
            for (int dx = -8; dx <= 8; dx += 4)
                if (Glaciers.ice(world, x + dx, z + dz).t() > 0.0) return true;
        return false;
    }

    /** Samples a lattice of {@code step} blocks out from x z, ring by ring, for the nearest column {@code test} holds. */
    private interface Test {
        Found at(int x, int z);
    }

    private static Found nearestOnLattice(int ox, int oz, int radius, int step, Test test) {
        Found best = null;
        int rings = radius / step;
        for (int r = 0; r <= rings; r++) {
            if (best != null && (r - 1.5) * step > best.distance()) break;
            for (int dz = -r; dz <= r; dz++)
                for (int dx = -r; dx <= r; dx++) {
                    if (Math.max(Math.abs(dx), Math.abs(dz)) != r || Math.hypot(dx, dz) * step > radius) continue;
                    Found g = test.at(ox + dx * step, oz + dz * step);
                    if (g != null && (best == null || g.distance() < best.distance())) best = g;
                }
        }
        return best;
    }

    /** A glacier: the top of its ice. */
    private static Found glacier(World world, int ox, int oz, int radius) {
        return nearestOnLattice(ox, oz, radius, 32, (x, z) -> {
            Column c = world.cachedColumn(x, z);
            if (c.ground < 100.0f || c.toSea < 64.0f) return null;
            Glaciers.Ice ice = Glaciers.ice(world, x, z);
            // (ice a few blocks thick: thin ice at a tongue's edge may lie under the blocks' own roughness)
            if (ice.t() < 3.0) return null;
            // (then the thickest ice within 16 blocks: the glacier's middle, clear of the rock at its edges)
            int bx = x, bz = z;
            double bt = ice.t();
            for (int dz = -16; dz <= 16; dz += 4)
                for (int dx = -16; dx <= 16; dx += 4) {
                    double t = Glaciers.ice(world, x + dx, z + dz).t();
                    if (t > bt) {
                        bt = t;
                        bx = x + dx;
                        bz = z + dz;
                    }
                }
            int top = (int) Math.floor(world.cachedColumn(bx, bz).ground + bt);
            x = bx;
            z = bz;
            return at(ox, oz, x, top + 1, z, ice.valley() ? "a valley glacier's ice" : "a cirque glacier's ice",
                    new int[] {x, top, z}, Expect.ICE);
        });
    }

    /** A shattered summit: a high, flattish top in the blockfield's rubble. */
    private static Found summit(World world, int ox, int oz, int radius) {
        return nearestOnLattice(ox, oz, radius, 24, (x, z) -> {
            Column c = world.cachedColumn(x, z);
            if (c.ground < Ecology.SEA + 60.0f) return null;
            if (Summits.top(world, x, z, c) < 0.7 || Summits.field(world, x, z) < 0.7) return null;
            int y = ground(world, x, z) + 1;
            return at(ox, oz, x, y, z, "", new int[] {x, y, z}, Expect.NONE);
        });
    }

    /** A natural arch: on its crown over the opening (a sea arch, a bridge), or by a desert fin's window. */
    private static Found arch(World world, int ox, int oz, int radius) {
        return nearestInCells(ox, oz, radius, Arch.SITE, 0.0, 128.0, (i, j, out) -> {
            Arch a = Arch.site(world, (int) i, (int) j);
            if (a == null) return;
            int x = (int) Math.floor(a.centreX), z = (int) Math.floor(a.centreZ);
            if (a.kind == Arch.Kind.DESERT) {
                out.add(at(ox, oz, x, ground(world, x, z) + 1, z, "by a desert fin's window", new int[] {x, 0, z}, Expect.NONE));
                return;
            }
            int crown = (int) Math.floor(a.base + a.rise * (a.radius + a.thick / 2.0));
            int[] mark = {x, (int) Math.floor(a.base) + 1, z};
            out.add(at(ox, oz, x, crown + 1, z, a.kind == Arch.Kind.SEA ? "on a sea arch's crown" : "on a bridge's crown", mark,
                    Expect.CAVE));
        });
    }
}
