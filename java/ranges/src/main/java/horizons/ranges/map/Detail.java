package horizons.ranges.map;

import horizons.ranges.map.Species.Cell;
import horizons.ranges.map.caves.Caves;
import horizons.ranges.map.caves.deep.Deep;
import horizons.ranges.map.caves.upper.Upper;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;

/**
 * Small-scale detail (port of continents/detail.rs; docs/small-scale.md), built once a chunk at decoration through one
 * placed feature (terrain.rs `detail_plan`), before the trees and plants: the map's terrain has a 4-block lattice, too
 * coarse for a boulder or a crevasse, so these are blocks set on the generated ground.
 *
 * <ul>
 *   <li>glaciers: valley and cirque glaciers, their crevasses, moraines and proglacial lakes ({@link Glaciers});
 *   <li>summits: blockfields, small tors and snow patches on the flattish high tops ({@link Summits});
 *   <li>scree: cones at the feet of the walls ({@link Scree});
 *   <li>forest: the forest floor's logs, stumps, root mounds, ground patches, mushrooms and glade flowers
 *       ({@link Forest});
 *   <li>rivers: gravel bars, riffles, driftwood and margin ice ({@link Rivers});
 *   <li>boulders: strews and erratics ({@link Boulders});
 *   <li>shores: palms on the warm seas' beaches, ice along the cold seas' shores ({@link Shores});
 *   <li>shafts: a vanilla cave entrance that opened as a narrow shaft far down from open ground (a block or three
 *       wide, SHAFT0 deep or more) is filled to the ground about it.
 * </ul>
 *
 * Nothing but the shafts' fill is built in a geothermal area or within GEO_CLEAR blocks of one.
 */
public final class Detail {
    private Detail() {}

    /** A column's ground's top block (Rust's {@code FnMut(i32, i32) -> Option<i32>}): {@link #NONE} for None. */
    @FunctionalInterface
    public interface Ground {
        int at(int x, int z);
    }

    /** What a block is, as a small number (Rust's {@code FnMut([i32; 3]) -> u8}): 0 open, 1 water, 2 solid (3 wood). */
    @FunctionalInterface
    public interface Block {
        int at(int x, int y, int z);
    }

    /** A test on a block (Rust's {@code FnMut([i32; 3]) -> bool}: open, soil). */
    @FunctionalInterface
    public interface Test {
        boolean at(int x, int y, int z);
    }

    /** Rust's None for a {@link Ground}'s answer (also its {@code unwrap_or(i32::MIN)}). */
    public static final int NONE = Integer.MIN_VALUE;

    private static final String OFF = System.getenv().getOrDefault("RANGES_DETAIL", "");

    /** `RANGES_DETAIL=off` (or a list of parts to leave out, e.g. `boulders`): for the measures. */
    public static boolean on(String part) {
        if (OFF.trim().equals("off")) return false;
        for (String p : OFF.split(",", -1)) if (p.trim().equals(part)) return false;
        return true;
    }

    private record GeoKey(long seed, int cx, int cz) {}

    private static final ThreadLocal<HashMap<GeoKey, Boolean>> NEAR = ThreadLocal.withInitial(HashMap::new);

    /**
     * Whether the chunk holding block x z may lie in a geothermal site's reach (Geothermal.sitesNear is empty all over
     * it otherwise): once a chunk, kept.
     */
    public static boolean geoNear(World world, int x, int z) {
        GeoKey key = new GeoKey(world.seed(), Math.floorDiv(x, 16), Math.floorDiv(z, 16));
        HashMap<GeoKey, Boolean> m = NEAR.get();
        Boolean b = m.get(key);
        if (b != null) return b;
        int x0 = key.cx * 16, z0 = key.cz * 16;
        double mx = x0 + 7.5, mz = z0 + 7.5;
        boolean near = false;
        outer:
        for (int pass = 0; pass < 2; pass++) {
            boolean lone = pass == 1;
            int cell = lone ? Geothermal.LONE_CELL : Geothermal.CELL;
            int cx = Math.floorDiv(x0, cell), cz = Math.floorDiv(z0, cell);
            for (int dz = -1; dz <= 1; dz++)
                for (int dx = -1; dx <= 1; dx++) {
                    Geothermal.Site s = lone ? Geothermal.lone(world, cx + dx, cz + dz) : Geothermal.site(world, cx + dx, cz + dz);
                    if (s != null && Ops.hypot(s.x - mx, s.z - mz) < s.r * 1.4 + 32.0 + 11.0) {
                        near = true;
                        break outer;
                    }
                }
        }
        if (m.size() > 50_000) m.clear();
        m.put(key, near);
        return near;
    }

    /** The blocks of the chunk whose corner is x0 z0 (in the order to set them), from `look` (what a block is). */
    public static List<Placed> plan(World world, int x0, int z0, Species.Look look) {
        List<Placed> out = new ArrayList<>();
        if (!on("all")) return out;
        // each column's ground: the top solid block, found down from a little over the map's ground (NONE: water on top)
        final int[] tops = new int[256];
        final boolean[] seen = new boolean[256];
        Ground ground = (x, z) -> {
            int lx = x - x0, lz = z - z0;
            if (lx < 0 || lx >= 16 || lz < 0 || lz >= 16) return NONE;
            int k = lz * 16 + lx;
            if (seen[k]) return tops[k];
            int start = (int) Math.floor(world.cachedColumn(x, z).ground) + 4;
            int found = NONE;
            for (int y = start; y >= start - 14; y--) {
                Cell c = look.at(x, y, z);
                if (c == Cell.AIR || c == Cell.PLANT || c == Cell.LEAVES || c == Cell.LOG) continue;
                if (c == Cell.WATER) break;
                found = y;
                break;
            }
            seen[k] = true;
            tops[k] = found;
            return found;
        };
        Block block = (x, y, z) -> {
            Cell c = look.at(x, y, z);
            return c == Cell.AIR || c == Cell.PLANT ? 0 : c == Cell.WATER ? 1 : 2;
        };
        if (on("shafts")) plugShafts(world, x0, z0, ground, look, out);
        int shafts = out.size();
        if (on("glaciers")) Glaciers.build(world, x0, z0, ground, block, out);
        if (on("rivers")) Rivers.build(world, x0, z0, ground, block, out);
        Test open = (x, y, z) -> {
            Cell c = look.at(x, y, z);
            return c == Cell.AIR || c == Cell.PLANT;
        };
        if (on("summits")) Summits.build(world, x0, z0, ground, open, out);
        if (on("scree")) Scree.build(world, x0, z0, ground, open, out);
        if (on("forest")) {
            Test soil = (x, y, z) -> look.at(x, y, z) == Cell.SOIL;
            Forest.build(world, x0, z0, ground, soil, open, out);
        }
        if (on("boulders")) Boulders.build(world, x0, z0, ground, open, out);
        if (on("shores")) {
            // (wood apart from rock: a pool mustn't take a trunk for the shelf, and the shelf's own wood is cleared)
            Block shoreBlock = (x, y, z) -> {
                Cell c = look.at(x, y, z);
                return c == Cell.AIR || c == Cell.PLANT ? 0 : c == Cell.WATER ? 1 : c == Cell.LEAVES || c == Cell.LOG ? 3 : 2;
            };
            Shores.build(world, x0, z0, ground, shoreBlock, out);
        }
        // none of it in a cave tier's way in from the sky (a skylight, a sinkhole's throat): a snow patch or a boulder
        // would cap it
        if (Caves.on("upper")) {
            ColumnMemo entrance = new ColumnMemo(x0, z0, (x, z) -> Upper.entrance(world, x, z));
            filterTail(out, shafts, entrance, false);
        }
        // (nor in a deep river's sinkhole's mouth: Ways)
        if (Caves.on("deep") && Deep.riversIn(world, x0, z0, x0 + 15, z0 + 15)) {
            ColumnMemo sink = new ColumnMemo(x0, z0, (x, z) -> Deep.entrance(world, x, z));
            filterTail(out, shafts, sink, false);
        }
        // none of it in a geothermal area or within GEO_CLEAR blocks of one (its kit is built there; geothermal.rs)
        if (geoNear(world, x0, z0) && !Geothermal.sitesNear(world, x0 + 8, z0 + 8).isEmpty()) {
            ColumnMemo near = new ColumnMemo(x0, z0, (x, z) -> Geothermal.at(world, x, z) != null
                    || Geothermal.at(world, x + GEO_CLEAR, z) != null || Geothermal.at(world, x - GEO_CLEAR, z) != null
                    || Geothermal.at(world, x, z + GEO_CLEAR) != null || Geothermal.at(world, x, z - GEO_CLEAR) != null);
            filterTail(out, shafts, near, false);
        }
        return out;
    }

    private interface ColumnTest {
        boolean at(int x, int z);
    }

    /** A column test, asked once a column (the chunk's in an array, any other in a map). */
    private static final class ColumnMemo {
        final int x0, z0;
        final ColumnTest test;
        final byte[] chunk = new byte[256];
        HashMap<Long, Boolean> rest;

        ColumnMemo(int x0, int z0, ColumnTest test) {
            this.x0 = x0;
            this.z0 = z0;
            this.test = test;
        }

        boolean at(int x, int z) {
            int lx = x - x0, lz = z - z0;
            if (lx >= 0 && lx < 16 && lz >= 0 && lz < 16) {
                int k = lz * 16 + lx;
                if (chunk[k] == 0) chunk[k] = (byte) (test.at(x, z) ? 2 : 1);
                return chunk[k] == 2;
            }
            if (rest == null) rest = new HashMap<>();
            return rest.computeIfAbsent(((long) x << 32) | (z & 0xffffffffL), k -> test.at(x, z));
        }
    }

    /** Drops the blocks from `from` on whose column the memo's test holds (keeping their order). */
    private static void filterTail(List<Placed> out, int from, ColumnMemo drop, boolean unused) {
        int w = from;
        for (int r = from; r < out.size(); r++) {
            Placed p = out.get(r);
            if (!drop.at(p.x(), p.z())) out.set(w++, p);
        }
        out.subList(w, out.size()).clear();
    }

    /** How far (blocks) the detail keeps from a geothermal area's edge. */
    static final int GEO_CLEAR = 3;

    /** A shaft: how deep (blocks under the ground about it) before it is filled, and how deep a fill goes at most. */
    static final int SHAFT0 = 12, SHAFT1 = 140;

    private static final int[][] RING2 = {{2, 0}, {-2, 0}, {0, 2}, {0, -2}, {2, 2}, {-2, 2}, {2, -2}, {-2, -2}};

    /**
     * Fills the chunk's narrow deep shafts: a column with no ground near the map's ground, open (no water) down SHAFT0
     * blocks, where at least 6 of the 8 columns two blocks round have their ground; filled from the rock under it to
     * the ground about it, its top the country's (sand, soil or rock, by the columns about it).
     */
    private static void plugShafts(World world, int x0, int z0, Ground ground, Species.Look look, List<Placed> out) {
        int[] tops = new int[8];
        Cell[] cells = new Cell[8];
        for (int lz = 0; lz < 16; lz++)
            for (int lx = 0; lx < 16; lx++) {
                int x = x0 + lx, z = z0 + lz;
                if (ground.at(x, z) != NONE) continue;
                Column c = world.cachedColumn(x, z);
                if (c.water > Column.DRY) continue;
                // (a cave tier's own way in, a skylight or a sinkhole's throat, stays open; a deep river's sinkhole too)
                if (Upper.entrance(world, x, z) || Deep.entrance(world, x, z)) continue;
                // the ground about it (in the chunk: a shaft on its edge is judged by the side it has)
                int n = 0, seen = 0, wet = 0;
                for (int[] d : RING2) {
                    int dx = d[0], dz = d[1];
                    if (lx + dx < 0 || lx + dx >= 16 || lz + dz < 0 || lz + dz >= 16) continue;
                    seen++;
                    int g = ground.at(x + dx, z + dz);
                    if (g != NONE) {
                        tops[n] = g;
                        cells[n] = look.at(x + dx, g, z + dz);
                        n++;
                    } else if (world.cachedColumn(x + dx, z + dz).water > Column.DRY) {
                        // (a stream or the sea beside it: its surface is there, at the water)
                        wet++;
                    }
                }
                if (seen < 4 || n == 0 || (n + wet) * 4 < seen * 3) continue;
                // (sorted by height, stably, as Rust's sort_by_key)
                for (int i = 1; i < n; i++) {
                    int t = tops[i];
                    Cell tc = cells[i];
                    int j = i - 1;
                    while (j >= 0 && tops[j] > t) {
                        tops[j + 1] = tops[j];
                        cells[j + 1] = cells[j];
                        j--;
                    }
                    tops[j + 1] = t;
                    cells[j + 1] = tc;
                }
                int level = tops[n / 2];
                // down the shaft to its floor (rock), open all the way
                int y = level;
                int floor;
                while (true) {
                    Cell k = look.at(x, y, z);
                    if (k == Cell.WATER) {
                        floor = NONE;
                        break;
                    }
                    if (k != Cell.AIR && k != Cell.PLANT && k != Cell.LEAVES && k != Cell.LOG) {
                        floor = y;
                        break;
                    }
                    y--;
                    if (y < level - SHAFT1 || y < -60) {
                        floor = NONE;
                        break;
                    }
                }
                if (floor == NONE) continue;
                if (level - floor < SHAFT0) continue;
                int sand = 0, soil = 0;
                for (int i = 0; i < n; i++) {
                    if (cells[i] == Cell.SAND) sand++;
                    if (cells[i] == Cell.SOIL) soil++;
                }
                boolean sandy = sand * 2 > n, soily = soil * 2 > n;
                for (int yy = floor + 1; yy <= level; yy++) {
                    String b;
                    if (yy == level) b = sandy ? "minecraft:sand" : soily ? "minecraft:grass_block" : "minecraft:stone";
                    else if (yy >= level - 3) b = sandy ? "minecraft:sandstone" : soily ? "minecraft:dirt" : "minecraft:stone";
                    else if (yy < 0) b = "minecraft:deepslate";
                    else b = "minecraft:stone";
                    out.add(new Placed(x, yy, z, b));
                }
            }
        Arrays.fill(cells, null);
    }
}
