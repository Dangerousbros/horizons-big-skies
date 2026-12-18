package horizons.ranges.map;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;

/**
 * Tree species (port of continents/species.rs, docs/trees.md "Species"): real trees' shapes that vanilla's tree placers
 * can't make (a baobab's bottle trunk, a kapok's plank buttresses, a mangrove's arched prop roots, a cypress's knees, a
 * willow's curtain), built here in vanilla blocks. Each is a landmark, a few to a square kilometre of its biomes
 * (Ecology.landmarkAllows); the glue asks for a species' plan where its placed feature (ranges:tree/WOOD/NAME, a no_op)
 * is kept, and writes it with the world's own setBlock.
 *
 * <p>A plan reads only the blocks about it (through {@link Look}) and a random stream seeded by the world's seed, its
 * block and its name, so a tree is the same whichever chunk is decorated first. It stays within 12 blocks of its
 * origin. Nothing is placed unless the ground under it holds and its trunk is clear.
 */
public final class Species {
    private Species() {}

    /** What a block is, to a tree being built over it. */
    public enum Cell {
        AIR,
        /** Plants, snow layers, vines: a tree grows through them. */
        PLANT,
        WATER,
        LEAVES,
        LOG,
        /** Dirt, grass, podzol, mud, moss: roots and flares may go into it. */
        SOIL,
        SAND,
        /** Stone, gravel, terracotta, snow blocks: only the hardy species root on it. */
        STONE,
        OTHER
    }

    /** What the block at x y z is (Rust's {@code look: &mut dyn FnMut([i32; 3]) -> Cell}). */
    @FunctionalInterface
    public interface Look {
        Cell at(int x, int y, int z);
    }

    /** What a block's name is to a tree. */
    public static Cell cell(String name) {
        String n = name.startsWith("minecraft:") ? name.substring("minecraft:".length()) : name;
        // (Rust's trim_start_matches strips the prefix as often as it repeats)
        while (n.startsWith("minecraft:")) n = n.substring("minecraft:".length());
        switch (n) {
            case "air", "cave_air", "void_air", "":
                return Cell.AIR;
            case "water", "bubble_column":
                return Cell.WATER;
            case "grass_block", "dirt", "coarse_dirt", "podzol", "rooted_dirt", "mud", "moss_block", "mycelium",
                    "farmland", "muddy_mangrove_roots", "pale_moss_block", "dirt_path", "clay":
                return Cell.SOIL;
            case "sand", "red_sand", "suspicious_sand":
                return Cell.SAND;
            case "snow", "vine", "short_grass", "tall_grass", "fern", "large_fern", "dead_bush", "bush", "short_dry_grass",
                    "tall_dry_grass", "leaf_litter", "moss_carpet", "pale_moss_carpet", "pink_petals", "wildflowers",
                    "sweet_berry_bush", "firefly_bush", "seagrass", "tall_seagrass", "lily_pad", "glow_lichen":
                return Cell.PLANT;
            default:
                break;
        }
        if (n.endsWith("_leaves")) return Cell.LEAVES;
        if (n.endsWith("_log") || n.endsWith("_wood") || n.endsWith("_stem") || n.endsWith("mangrove_roots"))
            return Cell.LOG;
        if (n.contains("flower") || n.contains("tulip") || n.endsWith("_sapling") || n.contains("mushroom")
                || n.contains("orchid") || n.contains("allium") || n.contains("bluet") || n.contains("daisy")
                || n.equals("poppy") || n.equals("dandelion") || n.equals("cornflower") || n.contains("lily")
                || n.contains("rose") || n.equals("peony") || n.equals("lilac") || n.equals("sunflower")
                || n.contains("eyeblossom") || n.contains("cactus_flower"))
            return Cell.PLANT;
        if (n.contains("stone") || n.equals("gravel") || n.contains("terracotta") || n.equals("snow_block")
                || n.equals("andesite") || n.equals("diorite") || n.equals("granite") || n.equals("tuff")
                || n.equals("calcite") || n.contains("sandstone") || n.equals("deepslate") || n.equals("packed_ice")
                || n.equals("ice"))
            return Cell.STONE;
        return Cell.OTHER;
    }

    /** The species, by their placed features' names (the wood is the folder; the far shape is Trees.FAR's). */
    public static final String[] NAMES = {
        "ranges:tree/acacia/baobab",
        "ranges:tree/acacia/umbrella_thorn",
        "ranges:tree/jungle/kapok",
        "ranges:tree/jungle/banyan",
        "ranges:tree/spruce/bald_cypress",
        "ranges:tree/oak/weeping_willow",
        "ranges:tree/mangrove/red_mangrove",
        "ranges:tree/oak/english_oak",
        "ranges:tree/oak/lombardy_poplar",
        "ranges:tree/pale_oak/beech",
        "ranges:tree/birch/paper_birch",
        "ranges:tree/dark_oak/yew",
        "ranges:tree/spruce/sequoia",
        "ranges:tree/spruce/scots_pine",
        "ranges:tree/spruce/monterey_cypress",
        "ranges:tree/spruce/bristlecone",
        "ranges:tree/jungle/joshua",
        "ranges:tree/cherry/weeping_cherry",
    };

    /** Whether a placed feature is a species (built here). */
    public static boolean isSpecies(String name) {
        return index(name) >= 0;
    }

    private static int index(String name) {
        for (int i = 0; i < NAMES.length; i++) if (NAMES[i].equals(name)) return i;
        return -1;
    }

    // ---- the canvas: blocks planned, logs over leaves ----------------------------------------------------------

    /** A block's place packed in a long (x and z 26 bits, y 12 bits, all signed). */
    static long key(int x, int y, int z) {
        return ((long) x << 38) | (((long) z & 0x3FFFFFFL) << 12) | ((long) y & 0xFFFL);
    }

    static int kx(long k) {
        return (int) (k >> 38);
    }

    static int kz(long k) {
        return (int) ((k << 26) >> 38);
    }

    static int ky(long k) {
        return (int) ((k << 52) >> 52);
    }

    private record Planned(String block, boolean wood) {}

    private static final int NONE = Integer.MIN_VALUE;

    private static final class Canvas {
        final Look look;
        final HashMap<Long, Cell> seen = new HashMap<>();
        /** planned blocks: (block, is wood) */
        final HashMap<Long, Planned> plan = new HashMap<>();
        long rng;
        /** The kind of the ground last found by {@link #ground} (its y is the return value). */
        Cell found;

        Canvas(Look look, long rng) {
            this.look = look;
            this.rng = rng;
        }

        Cell at(int x, int y, int z) {
            long k = key(x, y, z);
            Cell c = seen.get(k);
            if (c != null) return c;
            c = look.at(x, y, z);
            seen.put(k, c);
            return c;
        }

        boolean planned(int x, int y, int z) {
            return plan.containsKey(key(x, y, z));
        }

        long next() {
            // splitmix64
            rng += 0x9E3779B97F4A7C15L;
            long z = rng;
            z = (z ^ (z >>> 30)) * 0xBF58476D1CE4E5B9L;
            z = (z ^ (z >>> 27)) * 0x94D049BB133111EBL;
            return z ^ (z >>> 31);
        }

        /** 0..1 */
        double f() {
            return (double) (next() >>> 11) / (double) (1L << 53);
        }

        double range(double a, double b) {
            return a + (b - a) * f();
        }

        int integer(int a, int b) {
            return a + (int) Long.remainderUnsigned(next(), (long) (b - a + 1));
        }

        boolean chance(double p) {
            return f() < p;
        }

        /** Wood: over air, plants, leaves and water, and into the ground when {@code ground}. */
        void wood(int x, int y, int z, String block, boolean ground) {
            long k = key(x, y, z);
            Planned p = plan.get(k);
            if (p != null && p.wood) return;
            Cell c = at(x, y, z);
            boolean ok = switch (c) {
                case AIR, PLANT, LEAVES, WATER -> true;
                case SOIL, SAND -> ground;
                default -> false;
            };
            if (ok) plan.put(k, new Planned(block, true));
        }

        /** Leaves (or a hanging block): only over air and plants, never over planned wood. */
        void leaf(int x, int y, int z, String block) {
            long k = key(x, y, z);
            if (plan.containsKey(k)) return;
            Cell c = at(x, y, z);
            if (c == Cell.AIR || c == Cell.PLANT) plan.put(k, new Planned(block, false));
        }

        /** A log line from a to b (centres), its axis by its main direction. */
        void line(double[] a, double[] b, String wood) {
            double d0 = b[0] - a[0], d1 = b[1] - a[1], d2 = b[2] - a[2];
            int n = (int) Math.max(Math.ceil(Math.max(Math.max(Math.abs(d0), Math.abs(d1)), Math.abs(d2))), 1.0);
            String axis = Math.abs(d1) >= Math.max(Math.abs(d0), Math.abs(d2)) ? "y"
                    : Math.abs(d0) >= Math.abs(d2) ? "x" : "z";
            String block = log(wood, axis);
            for (int k = 0; k <= n; k++) {
                double t = (double) k / (double) n;
                wood((int) Math.floor(a[0] + d0 * t), (int) Math.floor(a[1] + d1 * t), (int) Math.floor(a[2] + d2 * t),
                        block, false);
            }
        }

        /** An ellipsoid of leaves about c, its edge ragged. */
        void blob(double[] c, double rx, double ry, double rz, String block, double ragged) {
            int x0 = (int) Math.floor(c[0] - rx), x1 = (int) Math.ceil(c[0] + rx);
            int y0 = (int) Math.floor(c[1] - ry), y1 = (int) Math.ceil(c[1] + ry);
            int z0 = (int) Math.floor(c[2] - rz), z1 = (int) Math.ceil(c[2] + rz);
            for (int y = y0; y <= y1; y++)
                for (int z = z0; z <= z1; z++)
                    for (int x = x0; x <= x1; x++) {
                        double dx = ((double) x + 0.5 - c[0]) / rx, dy = ((double) y + 0.5 - c[1]) / ry,
                                dz = ((double) z + 0.5 - c[2]) / rz;
                        double r = dx * dx + dy * dy + dz * dz;
                        if (r <= 1.0 && !(r > 0.6 && chance(ragged))) leaf(x, y, z, block);
                    }
        }

        /** A flat tier of leaves about (cx, cz) at y, radius r, its rim ragged, with a cap one higher over its middle. */
        void tier(double cx, int y, double cz, double r, String block, double ragged) {
            int n = (int) Math.ceil(r) + 1;
            for (int dz = -n; dz <= n; dz++)
                for (int dx = -n; dx <= n; dx++) {
                    int x = (int) Math.floor(cx) + dx, z = (int) Math.floor(cz) + dz;
                    double ex = (double) x + 0.5 - cx, ez = (double) z + 0.5 - cz;
                    double d = Math.sqrt(ex * ex + ez * ez) / r;
                    if (d > 1.0 || (d > 0.75 && chance(ragged))) continue;
                    leaf(x, y, z, block);
                    if (d < 0.55) leaf(x, y + 1, z, block);
                }
        }

        /** A disc of wood (a trunk's slice) of radius r about (cx, cz) at y. */
        void disc(double cx, int y, double cz, double r, String block, boolean ground) {
            int n = (int) Math.ceil(r) + 1;
            for (int dz = -n; dz <= n; dz++)
                for (int dx = -n; dx <= n; dx++) {
                    int x = (int) Math.floor(cx) + dx, z = (int) Math.floor(cz) + dz;
                    double ex = (double) x + 0.5 - cx, ez = (double) z + 0.5 - cz;
                    if (ex * ex + ez * ez <= r * r + 0.25) wood(x, y, z, block, ground);
                }
        }

        /** The ground's top under column x z, looking from y down (at most depth): its y (NONE for none); its kind in
         * {@link #found}. */
        int ground(int x, int y, int z, int depth) {
            for (int k = 0; k < depth; k++) {
                Cell c = at(x, y - k, z);
                if (c == Cell.SOIL || c == Cell.SAND || c == Cell.STONE || c == Cell.OTHER || c == Cell.LOG) {
                    found = c;
                    return y - k;
                }
            }
            found = null;
            return NONE;
        }

        /** The water's top over (x, floor, z) if water stands there (NONE if not). */
        int waterTop(int x, int floor, int z) {
            int top = NONE;
            for (int y = floor + 1; y < floor + 6; y++) {
                if (at(x, y, z) == Cell.WATER) top = y;
                else break;
            }
            return top;
        }

        /** A hanging strand from p down, len blocks at most, stopping over anything but air. */
        void strand(int px, int py, int pz, int len, String block) {
            for (int k = 0; k < len; k++) {
                int qy = py - k;
                if (!airy(at(px, qy, pz)) || planned(px, qy, pz)) break;
                // (a block of air left under the strand's end)
                if (!airy(at(px, qy - 1, pz))) break;
                leaf(px, qy, pz, block);
            }
        }
    }

    private static boolean airy(Cell c) {
        return c == Cell.AIR || c == Cell.PLANT;
    }

    private static boolean open(Cell c) {
        return c == Cell.AIR || c == Cell.PLANT || c == Cell.LEAVES;
    }

    private static boolean soily(Cell c) {
        return c == Cell.SOIL || c == Cell.SAND;
    }

    private static final String[] AXIS_WOODS = {
        "minecraft:oak_log", "minecraft:birch_log", "minecraft:spruce_log", "minecraft:dark_oak_log",
        "minecraft:jungle_log", "minecraft:acacia_log", "minecraft:cherry_log", "minecraft:mangrove_log",
        "minecraft:pale_oak_log", "minecraft:stripped_spruce_log", "minecraft:stripped_oak_log",
        "minecraft:stripped_acacia_log", "minecraft:stripped_birch_log",
    };
    private static final HashMap<String, String> AXIS_X = new HashMap<>(), AXIS_Z = new HashMap<>();

    static {
        for (String w : AXIS_WOODS) {
            AXIS_X.put(w, w + "[axis=x]");
            AXIS_Z.put(w, w + "[axis=z]");
        }
    }

    private static String log(String wood, String axis) {
        String s = switch (axis) {
            case "x" -> AXIS_X.get(wood);
            case "z" -> AXIS_Z.get(wood);
            default -> null;
        };
        return s == null ? wood : s;
    }

    static final String L_ACACIA = "minecraft:acacia_leaves[persistent=true]";
    static final String L_JUNGLE = "minecraft:jungle_leaves[persistent=true]";
    static final String L_OAK = "minecraft:oak_leaves[persistent=true]";
    static final String L_BIRCH = "minecraft:birch_leaves[persistent=true]";
    static final String L_SPRUCE = "minecraft:spruce_leaves[persistent=true]";
    static final String L_MANGROVE = "minecraft:mangrove_leaves[persistent=true]";
    static final String L_CHERRY = "minecraft:cherry_leaves[persistent=true]";

    /**
     * A species' plan at origin (the air block over the ground, or the floor under shallow water): the blocks to set,
     * as {@code name[prop=value,...]}, logs first, then leaves, then what hangs, each by y, x, z; or null where it
     * can't stand.
     */
    public static List<Placed> plan(String name, long seed, int ox, int oy, int oz, Look look) {
        int salt = index(name);
        if (salt < 0) return null;
        Canvas c = new Canvas(look, Ops.mix(seed ^ 0x5BEC1E5L, ox, oz, salt));
        // the real ground: the placement's heightmap stops on another tree's crown, so look down to it
        int y = oy;
        for (int k = 0; k < 48; k++) {
            if (open(c.at(ox, y - 1, oz))) y--;
            else break;
        }
        int[] o = {ox, y, oz};
        boolean ok = switch (salt) {
            case 0 -> baobab(c, o);
            case 1 -> umbrellaThorn(c, o);
            case 2 -> kapok(c, o);
            case 3 -> banyan(c, o);
            case 4 -> baldCypress(c, o);
            case 5 -> weepingWillow(c, o);
            case 6 -> redMangrove(c, o);
            case 7 -> englishOak(c, o);
            case 8 -> lombardyPoplars(c, o);
            case 9 -> beech(c, o);
            case 10 -> paperBirch(c, o);
            case 11 -> yew(c, o);
            case 12 -> sequoia(c, o);
            case 13 -> scotsPine(c, o);
            case 14 -> montereyCypress(c, o);
            case 15 -> bristlecone(c, o);
            case 16 -> joshua(c, o);
            case 17 -> weepingCherry(c, o);
            default -> false;
        };
        if (!ok || c.plan.isEmpty()) return null;
        List<Placed> out = new ArrayList<>(c.plan.size());
        c.plan.forEach((k, p) -> out.add(new Placed(kx(k), ky(k), kz(k), p.block)));
        out.sort(Species::order);
        return out;
    }

    /** Logs before leaves before what hangs; then by place, so the order is the same every time. */
    public static int order(Placed a, Placed b) {
        int c = Boolean.compare(!a.block().contains("_log") && !a.block().contains("_wood"),
                !b.block().contains("_log") && !b.block().contains("_wood"));
        if (c != 0) return c;
        c = Boolean.compare(a.block().contains("hanging"), b.block().contains("hanging"));
        if (c != 0) return c;
        c = Integer.compare(a.y(), b.y());
        if (c != 0) return c;
        c = Integer.compare(a.x(), b.x());
        return c != 0 ? c : Integer.compare(a.z(), b.z());
    }

    // ---- footing -------------------------------------------------------------------------------------------------

    /** The ground under a trunk of radius r at origin is {@code kinds}, within {@code slack} blocks of the origin's
     * ground, and the trunk's first {@code clear} blocks are open. */
    private static boolean footing(Canvas c, int[] o, double r, Cell[] kinds, int slack, int clear) {
        int g = c.ground(o[0], o[1] - 1, o[2], 3);
        if (g == NONE) return false;
        if (!has(kinds, c.found) || g != o[1] - 1) return false;
        int n = (int) Math.ceil(r);
        for (int dz = -n; dz <= n; dz++)
            for (int dx = -n; dx <= n; dx++) {
                if ((double) (dx * dx + dz * dz) > r * r + 0.25) continue;
                int gy = c.ground(o[0] + dx, o[1] + slack, o[2] + dz, 2 * slack + 2);
                if (gy != NONE && has(kinds, c.found) && Math.abs(gy - g) <= slack) continue;
                // (another tree's trunk in the footprint: the trunks grow together)
                if (gy != NONE && c.found == Cell.LOG) continue;
                return false;
            }
        for (int k = 0; k < clear; k++) if (!open(c.at(o[0], o[1] + k, o[2]))) return false;
        return true;
    }

    private static boolean has(Cell[] kinds, Cell k) {
        for (Cell c : kinds) if (c == k) return true;
        return false;
    }

    /** Fill a trunk's footprint (radius r) down from y to the ground, so it stands on uneven ground. */
    private static void foot(Canvas c, int[] o, double r, String block) {
        int n = (int) Math.ceil(r) + 1;
        for (int dz = -n; dz <= n; dz++)
            for (int dx = -n; dx <= n; dx++) {
                double ex = dx, ez = dz;
                if (ex * ex + ez * ez > r * r + 0.25) continue;
                for (int k = 1; k <= 4; k++) {
                    int x = o[0] + dx, y = o[1] - k, z = o[2] + dz;
                    Cell at = c.at(x, y, z);
                    if (at == Cell.AIR || at == Cell.PLANT || at == Cell.WATER) c.wood(x, y, z, block, false);
                    else break;
                }
            }
    }

    private static final Cell[] SOIL = {Cell.SOIL};
    private static final Cell[] SOIL_SAND = {Cell.SOIL, Cell.SAND};
    private static final Cell[] HARDY = {Cell.SOIL, Cell.SAND, Cell.STONE};
    private static final double PI = Math.PI;

    private static double[] v(double x, double y, double z) {
        return new double[] {x, y, z};
    }

    private static double cosr(double a, double r) {
        return Math.cos(a) * r;
    }

    private static double sinr(double a, double r) {
        return Math.sin(a) * r;
    }

    private static int fl(double v) {
        return (int) Math.floor(v);
    }

    private static int rnd(double v) {
        return (int) Ops.round(v);
    }

    // ---- savanna ---------------------------------------------------------------------------------------------------

    /** Baobab: a fat bottle trunk, swollen above its foot and tapering, short stubby branches with small flat tufts. */
    private static boolean baobab(Canvas c, int[] o) {
        int h = c.integer(10, 14);
        double base = c.range(2.0, 2.6);
        if (!footing(c, o, base, SOIL_SAND, 1, 6)) return false;
        double cx = o[0] + 0.5, cz = o[2] + 0.5;
        String wood = "minecraft:acacia_wood";
        foot(c, o, base, wood);
        for (int k = 0; k < h; k++) {
            double t = (double) k / (double) h;
            double r = t < 0.35 ? base * (1.0 + 0.45 * t)
                    : base * 1.16 * (1.0 - 0.62 * Math.pow((t - 0.35) / 0.65, 1.3));
            c.disc(cx, o[1] + k, cz, Math.max(r, 1.0), wood, k == 0);
        }
        double top = o[1] + h;
        int n = c.integer(6, 8);
        double a0 = c.range(0.0, 6.283);
        for (int i = 0; i < n; i++) {
            double a = a0 + (double) i * 6.283 / (double) n + c.range(-0.3, 0.3);
            double len = c.range(2.5, 4.5);
            double rise = c.range(1.0, 2.5);
            double sx = cosr(a, 0.8), sz = sinr(a, 0.8);
            double ex = cosr(a, len + 1.0), ez = sinr(a, len + 1.0);
            double[] start = v(cx + sx, top - 1.0, cz + sz);
            double[] end = v(cx + ex, top - 1.0 + rise, cz + ez);
            c.line(start, end, "minecraft:acacia_log");
            // a twig up and the tuft
            c.wood(fl(end[0]), (int) end[1] + 1, fl(end[2]), "minecraft:acacia_log", false);
            c.blob(v(end[0], end[1] + 2.0, end[2]), 2.2, 0.9, 2.2, L_ACACIA, 0.35);
        }
        c.blob(v(cx, top + 1.0, cz), 1.8, 0.8, 1.8, L_ACACIA, 0.4);
        return true;
    }

    /** Umbrella thorn acacia: one or two leaning stems forking low, a very wide flat crown in two layers. */
    private static boolean umbrellaThorn(Canvas c, int[] o) {
        if (!footing(c, o, 0.0, SOIL_SAND, 1, 3)) return false;
        double cx = o[0] + 0.5, cz = o[2] + 0.5;
        int h = c.integer(7, 9);
        int fork = c.integer(2, 3);
        String stem = "minecraft:acacia_log";
        c.line(v(cx, o[1], cz), v(cx, o[1] + fork, cz), stem);
        double top = o[1] + h;
        int n = c.integer(3, 4);
        double a0 = c.range(0.0, 6.283);
        for (int i = 0; i < n; i++) {
            double a = a0 + (double) i * 6.283 / (double) n + c.range(-0.4, 0.4);
            double rr = c.range(3.5, 5.0);
            double ex = cosr(a, rr), ez = sinr(a, rr);
            double[] end = v(cx + ex, top - c.range(0.0, 1.5), cz + ez);
            c.line(v(cx, o[1] + fork, cz), end, stem);
            // the lower layer under the limb's end
            c.blob(v(end[0], end[1], end[2]), 3.8, 0.7, 3.8, L_ACACIA, 0.3);
        }
        // the upper, widest layer: a flat disc
        double r = c.range(7.0, 8.5);
        double rz = r * c.range(0.8, 1.0);
        c.blob(v(cx, top + 1.0, cz), r, 0.75, rz, L_ACACIA, 0.25);
        return true;
    }

    // ---- jungle ---------------------------------------------------------------------------------------------------

    /** Kapok: an emergent, its bare trunk rising through the canopy from plank buttresses, a wide umbrella crown. */
    private static boolean kapok(Canvas c, int[] o) {
        if (!footing(c, o, 1.5, SOIL, 2, 10)) return false;
        double cx = o[0] + 0.5, cz = o[2] + 0.5;
        int h = c.integer(34, 42);
        String bark = "minecraft:jungle_wood";
        foot(c, o, 1.5, bark);
        for (int k = 0; k < h; k++) {
            double r = k < h - 6 ? 1.5 : 1.0;
            c.disc(cx, o[1] + k, cz, r, k < 3 ? bark : "minecraft:jungle_log", k == 0);
        }
        // the buttresses: thin walls out from the trunk, high at it and falling to the ground
        int n = c.integer(4, 6);
        double a0 = c.range(0.0, 6.283);
        for (int i = 0; i < n; i++) {
            double a = a0 + (double) i * 6.283 / (double) n + c.range(-0.25, 0.25);
            double len = c.range(4.0, 6.5);
            double high = c.range(6.0, 9.0);
            int steps = (int) (len * 2.0);
            for (int s = 0; s <= steps; s++) {
                double d = 1.5 + (double) s / 2.0;
                if (d > len + 1.5) break;
                int x = fl(cx + cosr(a, d)), z = fl(cz + sinr(a, d));
                int top = rnd(high * Math.pow(1.0 - (d - 1.5) / len, 1.4));
                int g = c.ground(x, o[1] + 2, z, 6);
                if (g == NONE) continue;
                for (int y = g; y <= o[1] + Math.max(top, 0); y++) c.wood(x, y, z, bark, y <= g);
            }
        }
        // the crown: great limbs up and out, each ending in a flat spread of leaves, and one over the top
        double top = o[1] + h;
        int limbs = c.integer(4, 6);
        a0 = c.range(0.0, 6.283);
        for (int i = 0; i < limbs; i++) {
            double a = a0 + (double) i * 6.283 / (double) limbs + c.range(-0.3, 0.3);
            double rr = c.range(5.0, 7.5);
            double ex = cosr(a, rr), ez = sinr(a, rr);
            double[] start = v(cx, top - c.range(4.0, 7.0), cz);
            double[] end = v(cx + ex, top + c.range(0.0, 2.0), cz + ez);
            c.line(start, end, "minecraft:jungle_log");
            c.blob(v(end[0], end[1] + 1.0, end[2]), 3.6, 1.6, 3.6, L_JUNGLE, 0.3);
        }
        c.blob(v(cx, top + 1.5, cz), 4.5, 1.8, 4.5, L_JUNGLE, 0.3);
        // vines down the trunk's upper part
        int vines = c.integer(3, 6);
        for (int q = 0; q < vines; q++) {
            double a = c.range(0.0, 6.283);
            double dx = cosr(a, 2.6), dz = sinr(a, 2.6);
            int x = fl(cx + dx), z = fl(cz + dz);
            int y0 = o[1] + h - c.integer(6, 14);
            String vine = Math.abs(dx) > Math.abs(dz) ? (dx > 0.0 ? "minecraft:vine[west=true]" : "minecraft:vine[east=true]")
                    : dz > 0.0 ? "minecraft:vine[north=true]" : "minecraft:vine[south=true]";
            int len = c.integer(3, 7);
            for (int k = 0; k < len; k++) c.leaf(x, y0 - k, z, vine);
        }
        return true;
    }

    /** Banyan: a short thick trunk, a very wide low crown, and curtains of aerial roots let down from it. */
    private static boolean banyan(Canvas c, int[] o) {
        if (!footing(c, o, 1.0, SOIL, 2, 6)) return false;
        double cx = o[0] + 0.5, cz = o[2] + 0.5;
        int h = c.integer(10, 13);
        String bark = "minecraft:jungle_wood";
        foot(c, o, 1.0, bark);
        for (int k = 0; k < h; k++) c.disc(cx, o[1] + k, cz, 1.0, bark, k == 0);
        double top = o[1] + h;
        // limbs out level under the crown
        for (int i = 0; i < 5; i++) {
            double a = (double) i * 1.2566 + c.range(-0.3, 0.3);
            double rr = c.range(4.0, 6.0);
            c.line(v(cx, top - 2.0, cz), v(cx + cosr(a, rr), top - 1.0, cz + sinr(a, rr)), "minecraft:jungle_log");
        }
        double r = c.range(6.5, 8.0);
        double rz = r * c.range(0.8, 1.0);
        c.blob(v(cx, top + 0.5, cz), r, 2.6, rz, L_JUNGLE, 0.25);
        // the aerial roots: props of wood, curtains of mangrove roots ending in hanging roots short of the ground
        int n = c.integer(12, 18);
        for (int q = 0; q < n; q++) {
            double a = c.range(0.0, 6.283);
            double rr = c.range(2.0, r - 1.0);
            int x = fl(cx + cosr(a, rr)), z = fl(cz + sinr(a, rr));
            int from = (int) top - 1;
            int g = c.ground(x, from, z, 20);
            if (g == NONE) continue;
            if (!soily(c.found)) continue;
            boolean prop = c.chance(0.35);
            int stop = prop ? g + 1 : g + c.integer(1, 4);
            for (int y = from; y >= stop; y--)
                c.wood(x, y, z, prop ? "minecraft:jungle_log" : "minecraft:mangrove_roots", false);
            if (!prop) c.leaf(x, stop - 1, z, "minecraft:hanging_roots");
        }
        return true;
    }

    // ---- swamps ---------------------------------------------------------------------------------------------------

    /** Bald cypress: a broad flared foot in still water or mud, a straight trunk, knees about it, flat tiers of crown
     * hung with moss. */
    private static boolean baldCypress(Canvas c, int[] o) {
        // origin: the floor under water at most 3 deep, or wet ground
        int g = c.ground(o[0], o[1] - 1, o[2], 3);
        if (g == NONE) return false;
        if (!soily(c.found) || g != o[1] - 1) return false;
        int water = c.waterTop(o[0], g, o[2]);
        if (water != NONE && water - g > 3) return false;
        // (the trunk's column clear over the water)
        int surface = water == NONE ? o[1] : water + 1;
        for (int k = 0; k < 6; k++) if (!open(c.at(o[0], surface + k, o[2]))) return false;
        double cx = o[0] + 0.5, cz = o[2] + 0.5;
        int h = c.integer(18, 24);
        String bark = "minecraft:spruce_wood";
        // the flare: from the floor to a block or two over the water, then narrowing to the trunk
        int flareTop = surface + c.integer(1, 2);
        double baseR = c.range(2.2, 2.8);
        foot(c, o, baseR, bark);
        int narrow = 5;
        for (int y = o[1]; y < o[1] + h; y++) {
            double r;
            if (y <= flareTop) {
                r = baseR;
            } else {
                double t = (double) (y - flareTop) / (double) narrow;
                r = t >= 1.0 ? 0.0 : 0.5 + (baseR - 0.5) * Math.pow(1.0 - t, 1.6);
            }
            if (r < 0.6) c.wood(o[0], y, o[2], "minecraft:spruce_log", false);
            else c.disc(cx, y, cz, r, bark, y == o[1]);
        }
        // buttress ribs: four to six fins out from the flare, falling to the floor
        int ribs = c.integer(4, 6);
        double a0 = c.range(0.0, 6.283);
        for (int i = 0; i < ribs; i++) {
            double a = a0 + (double) i * 6.283 / (double) ribs + c.range(-0.25, 0.25);
            double len = c.range(1.5, 2.5);
            int steps = (int) (len * 2.0);
            for (int s = 0; s <= steps; s++) {
                double d = baseR + (double) s * 0.5;
                int x = fl(cx + cosr(a, d)), z = fl(cz + sinr(a, d));
                int top = flareTop - (int) ((double) s * 0.9);
                int fg = c.ground(x, surface + 1, z, 8);
                if (fg == NONE) continue;
                for (int y = fg + 1; y <= Math.max(top, fg + 1); y++) c.wood(x, y, z, bark, false);
            }
        }
        // knees: stumps of the trunk's wood, 1-3 over the water (or the mud)
        int knees = c.integer(7, 12);
        for (int q = 0; q < knees; q++) {
            double a = c.range(0.0, 6.283);
            double rr = c.range(baseR + 1.5, 6.5);
            int x = fl(cx + cosr(a, rr)), z = fl(cz + sinr(a, rr));
            int kg = c.ground(x, surface + 1, z, 8);
            if (kg == NONE) continue;
            if (!soily(c.found) || surface - kg > 4) continue;
            int up = Math.max(surface, kg + 1) + c.integer(0, 2);
            for (int y = kg + 1; y <= up; y++) c.wood(x, y, z, bark, false);
        }
        // the crown: three or four flat tiers in the top third, narrowing upwards, each on short level branches
        int top = o[1] + h;
        int tiers = c.integer(3, 4);
        int first = o[1] + (int) ((double) h * 0.6);
        int step = Math.max((top - first) / tiers, 2);
        for (int t = 0; t < tiers; t++) {
            int y = first + t * step;
            double r = 4.2 - 0.7 * (double) t + c.range(-0.3, 0.3);
            for (int b = 0; b < 3; b++) {
                double a = c.range(0.0, 6.283) + (double) b * 2.1;
                c.line(v(cx, y, cz), v(cx + cosr(a, r - 0.5), y, cz + sinr(a, r - 0.5)), "minecraft:spruce_log");
            }
            c.tier(cx, y + 1, cz, r, L_JUNGLE, 0.3);
            // moss: short strands under the tier's rim
            int strands = c.integer(7, 11);
            for (int q = 0; q < strands; q++) {
                double a = c.range(0.0, 6.283);
                double rr = c.range(r * 0.65, r - 0.2);
                int x = fl(cx + cosr(a, rr)), z = fl(cz + sinr(a, rr));
                int len = c.integer(2, 4);
                moss(c, x, y, z, len);
            }
        }
        c.blob(v(cx, (double) top + 0.5, cz), 1.4, 1.5, 1.4, L_JUNGLE, 0.2);
        return true;
    }

    private static boolean held(Canvas c, int x, int y, int z) {
        if (c.planned(x, y, z)) return true;
        Cell k = c.at(x, y, z);
        return k == Cell.LEAVES || k == Cell.LOG;
    }

    /** Pale hanging moss let down from under the crown at p's column (its last block the tip). */
    private static void moss(Canvas c, int px, int py, int pz, int len) {
        // the first open block under the leaves or wood about p: from 2 over it down, past the crown's own blocks
        int y = py + 2;
        boolean under = false;
        for (int k = 0; k < 6; k++) {
            if (held(c, px, y, pz)) under = true;
            else if (under) break;
            y--;
        }
        if (!under || held(c, px, y, pz)) return;
        int n = 0;
        while (n < len && c.at(px, y - n, pz) == Cell.AIR && !c.planned(px, y - n, pz)) n++;
        for (int k = 0; k < n; k++) {
            String b = k == n - 1 ? "minecraft:pale_hanging_moss[tip=true]" : "minecraft:pale_hanging_moss[tip=false]";
            c.leaf(px, y - k, pz, b);
        }
    }

    /** The way to the nearest open water within r blocks of o, about its ground's level (an angle), or NaN. */
    private static double towardsWater(Canvas c, int[] o, int r) {
        for (int d = 2; d <= r; d++)
            for (int k = 0; k < 16; k++) {
                double a = (double) k * (2.0 * Math.PI) / 16.0;
                int x = o[0] + rnd(cosr(a, d)), z = o[2] + rnd(sinr(a, d));
                for (int dy = -2; dy <= 1; dy++) if (c.at(x, o[1] + dy, z) == Cell.WATER) return a;
            }
        return Double.NaN;
    }

    /** Weeping willow: a short stout trunk leaning toward the water, a broad low dome, long curtains of leaves. */
    private static boolean weepingWillow(Canvas c, int[] o) {
        if (!footing(c, o, 0.5, SOIL_SAND, 1, 4)) return false;
        double cx = o[0] + 0.5, cz = o[2] + 0.5;
        int h = c.integer(6, 8);
        double lean = towardsWater(c, o, 10);
        if (Double.isNaN(lean)) lean = c.range(0.0, 6.283);
        double lr = c.range(1.0, 2.0);
        double lx = cosr(lean, lr), lz = sinr(lean, lr);
        double[] top = v(cx + lx, o[1] + h, cz + lz);
        double[] knee = v(cx + lx * 0.4, o[1] + 2, cz + lz * 0.4);
        c.line(v(cx, o[1], cz), knee, "minecraft:oak_wood");
        c.line(knee, top, "minecraft:oak_log");
        double r = c.range(5.4, 6.6);
        // limbs arching up and out towards the dome's rim
        int n = c.integer(5, 7);
        double a0 = c.range(0.0, 6.283);
        for (int i = 0; i < n; i++) {
            double a = a0 + (double) i * 6.283 / (double) n + c.range(-0.3, 0.3);
            double mx = cosr(a, r * 0.45), mz = sinr(a, r * 0.45);
            double ex = cosr(a, r * 0.8), ez = sinr(a, r * 0.8);
            double[] mid = v(top[0] + mx, top[1] + 1.5, top[2] + mz);
            c.line(v(top[0], top[1] - 1.0, top[2]), mid, "minecraft:oak_log");
            c.line(mid, v(top[0] + ex, top[1] + 0.5, top[2] + ez), "minecraft:oak_log");
        }
        // the dome: low and broad
        c.blob(v(top[0], top[1] + 1.5, top[2]), r, 2.8, r, L_OAK, 0.12);
        // the curtains: from the dome's underside about its rim, down to a block or two over the ground
        int m = (int) Math.ceil(r) + 1;
        int tx = fl(top[0]), tz = fl(top[2]);
        for (int dz = -m; dz <= m; dz++)
            for (int dx = -m; dx <= m; dx++) {
                double d = Math.sqrt((double) (dx * dx + dz * dz));
                if (d < r - 2.6 || d > r + 0.4 || !c.chance(0.9)) continue;
                int x = tx + dx, z = tz + dz;
                // the dome's lowest leaf in this column
                int y = (int) top[1] + 4;
                while (y > o[1] - 2 && !c.planned(x, y, z)) y--;
                if (y <= o[1] - 2) continue;
                int gy = c.ground(x, y - 1, z, 16);
                if (gy == NONE) continue;
                int room = y - 1 - gy - 1;
                if (room < 2) continue;
                int a = c.integer(4, 7);
                int len = Math.max(Math.min(a, room - c.integer(0, 1)), 1);
                c.strand(x, y - 1, z, len, L_OAK);
            }
        return true;
    }

    /** Red mangrove: a trunk raised over the water on a skirt of arching prop roots, their feet in the mud. */
    private static boolean redMangrove(Canvas c, int[] o) {
        int g = c.ground(o[0], o[1] - 1, o[2], 3);
        if (g == NONE) return false;
        if (!soily(c.found) || g != o[1] - 1) return false;
        int water = c.waterTop(o[0], g, o[2]);
        if (water != NONE && water - g > 4) return false;
        int surface = water == NONE ? g : water;
        int base = surface + c.integer(3, 5);
        for (int y = base; y < base + 4; y++) if (!open(c.at(o[0], y, o[2]))) return false;
        double cx = o[0] + 0.5, cz = o[2] + 0.5;
        int h = c.integer(5, 7);
        for (int y = base; y <= base + h; y++) c.wood(o[0], y, o[2], "minecraft:mangrove_log", false);
        // the props: arcs out from the trunk, rising a little and then falling ever more steeply into the mud
        int n = c.integer(10, 14);
        double a0 = c.range(0.0, 6.283);
        for (int i = 0; i < n; i++) {
            double a = a0 + (double) i * 6.283 / (double) n + c.range(-0.2, 0.2);
            double reach = c.range(4.5, 6.5);
            double start = base + c.integer(0, 2);
            int steps = (int) (reach * 3.0);
            boolean have = false;
            int lx = 0, ly = 0, lz = 0;
            for (int s = 0; s <= steps; s++) {
                double t = (double) s / (double) steps;
                double rr = 0.6 + reach * t;
                double y = start + 1.2 * Math.sin(PI * t) - (start - (double) g) * Math.pow(t, 2.2);
                int px = fl(cx + cosr(a, rr)), py = fl(y), pz = fl(cz + sinr(a, rr));
                if (have && lx == px && ly == py && lz == pz) continue;
                // (no gaps where the arc drops more than a block between steps)
                if (have) for (int yy = py + 1; yy < ly; yy++) root(c, px, yy, pz);
                have = true;
                lx = px;
                ly = py;
                lz = pz;
                root(c, px, py, pz);
            }
            // its foot: down into the mud
            if (have) {
                int fg = c.ground(lx, ly - 1, lz, 6);
                if (fg != NONE) for (int y = fg + 1; y < ly; y++) root(c, lx, y, lz);
            }
        }
        double topY = base + h;
        for (int q = 0; q < 3; q++) {
            double a = c.range(0.0, 6.283);
            c.line(v(cx, topY - 2.0, cz), v(cx + cosr(a, 2.5), topY - 0.5, cz + sinr(a, 2.5)), "minecraft:mangrove_log");
        }
        c.blob(v(cx, topY + 0.8, cz), 3.3, 2.1, 3.3, L_MANGROVE, 0.2);
        return true;
    }

    private static void root(Canvas c, int x, int y, int z) {
        String b = c.at(x, y, z) == Cell.WATER ? "minecraft:mangrove_roots[waterlogged=true]" : "minecraft:mangrove_roots";
        c.wood(x, y, z, b, false);
    }

    // ---- open temperate country -------------------------------------------------------------------------------------

    /** English oak, the field's lone giant: a short massive bole, heavy limbs out nearly level, a broad dome. */
    private static boolean englishOak(Canvas c, int[] o) {
        if (!footing(c, o, 1.0, SOIL, 1, 5)) return false;
        double cx = o[0] + 0.5, cz = o[2] + 0.5;
        int h = c.integer(5, 7);
        foot(c, o, 1.0, "minecraft:oak_wood");
        for (int k = 0; k < h; k++)
            c.disc(cx, o[1] + k, cz, 1.0, k < 2 ? "minecraft:oak_wood" : "minecraft:oak_log", k == 0);
        int n = c.integer(5, 7);
        double a0 = c.range(0.0, 6.283);
        for (int i = 0; i < n; i++) {
            double a = a0 + (double) i * 6.283 / (double) n + c.range(-0.3, 0.3);
            double len = c.range(5.0, 7.5);
            double ex = cosr(a, len), ez = sinr(a, len);
            double y0 = (double) (o[1] + h) - c.range(0.0, 2.0);
            double[] end = v(cx + ex, y0 + len * c.range(0.25, 0.55), cz + ez);
            c.line(v(cx, y0, cz), end, "minecraft:oak_log");
            c.blob(v(end[0], end[1] + 1.0, end[2]), 3.4, 2.2, 3.4, L_OAK, 0.3);
        }
        c.blob(v(cx, (double) (o[1] + h) + 3.0, cz), 5.0, 3.0, 5.0, L_OAK, 0.25);
        return true;
    }

    private static final int[][] DIRS = {{1, 0}, {0, 1}, {1, 1}, {1, -1}};

    /** Lombardy poplars: a row of narrow columns along a field's edge or a stream, with air between their leaves. */
    private static boolean lombardyPoplars(Canvas c, int[] o) {
        int n = c.integer(4, 6);
        int[] dir = DIRS[c.integer(0, 3)];
        int gap = 4;
        int grown = 0;
        for (int i = 0; i < n; i++) {
            int off = (i - n / 2) * gap;
            int x = o[0] + dir[0] * off, z = o[2] + dir[1] * off;
            int g = c.ground(x, o[1] + 2, z, 6);
            if (g == NONE) continue;
            if (!soily(c.found)) continue;
            if (!airy(c.at(x, g + 1, z)) || !airy(c.at(x, g + 3, z))) continue;
            int h = c.integer(12, 16);
            for (int k = 0; k < h; k++) c.wood(x, g + 1 + k, z, "minecraft:oak_log", false);
            double fx = x + 0.5, fz = z + 0.5;
            for (int k = 3; k <= h + 1; k++) {
                double t = (double) k / (double) h;
                double r = t >= 0.25 && t < 0.8 ? 1.45 : 1.0;
                c.blob(v(fx, (double) (g + 1 + k) + 0.5, fz), r, 0.6, r, L_BIRCH, 0.15);
            }
            c.leaf(x, g + h + 3, z, L_BIRCH);
            grown++;
        }
        return grown >= 2;
    }

    /** European beech: a smooth grey bole (pale oak's bark), forking into upswept limbs under a great dome. */
    private static boolean beech(Canvas c, int[] o) {
        if (!footing(c, o, 1.0, SOIL, 2, 6)) return false;
        double cx = o[0] + 0.5, cz = o[2] + 0.5;
        int h = c.integer(7, 9);
        foot(c, o, 1.0, "minecraft:pale_oak_wood");
        for (int k = 0; k < h; k++)
            c.disc(cx, o[1] + k, cz, k < 2 ? 1.0 : 0.7, k < 1 ? "minecraft:pale_oak_wood" : "minecraft:pale_oak_log", k == 0);
        double top = o[1] + h;
        int limbs = c.integer(4, 5);
        for (int i = 0; i < limbs; i++) {
            double a = (double) i * 1.4 + c.range(0.0, 0.8);
            double rr = c.range(3.0, 4.5);
            double[] end = v(cx + cosr(a, rr), top + c.range(3.0, 5.0), cz + sinr(a, rr));
            c.line(v(cx, top - 1.0, cz), end, "minecraft:pale_oak_log");
            c.blob(end, 3.0, 2.2, 3.0, L_OAK, 0.25);
        }
        double r = c.range(6.0, 7.0);
        c.blob(v(cx, top + 4.0, cz), r, 4.0, r, L_OAK, 0.2);
        return true;
    }

    /** Paper birch clump: three to five white stems from one foot, leaning apart, each with a narrow crown. */
    private static boolean paperBirch(Canvas c, int[] o) {
        if (!footing(c, o, 0.5, SOIL, 1, 4)) return false;
        double cx = o[0] + 0.5, cz = o[2] + 0.5;
        int n = c.integer(3, 5);
        double a0 = c.range(0.0, 6.283);
        for (int i = 0; i < n; i++) {
            double a = a0 + (double) i * 6.283 / (double) n + c.range(-0.3, 0.3);
            double bx = cosr(a, 0.8), bz = sinr(a, 0.8);
            double tr = c.range(1.8, 3.0);
            double tx = cosr(a, tr), tz = sinr(a, tr);
            double h = c.range(12.0, 16.0);
            double[] footP = v(cx + bx, o[1], cz + bz);
            int g = c.ground(fl(footP[0]), o[1] + 1, fl(footP[2]), 4);
            if (g == NONE) continue;
            double[] top = v(cx + tx, (double) o[1] + h, cz + tz);
            c.line(v(footP[0], g + 1, footP[2]), top, "minecraft:birch_log");
            c.blob(v(top[0], top[1] - 1.0, top[2]), 2.3, 4.0, 2.3, L_BIRCH, 0.25);
        }
        return true;
    }

    // ---- dark woods, old growth ---------------------------------------------------------------------------------------

    /** Ancient yew: a hollow, split bole (dark oak's bark), gnarled limbs twisting out low, a dense dark dome. */
    private static boolean yew(Canvas c, int[] o) {
        if (!footing(c, o, 2.0, SOIL, 2, 3)) return false;
        double cx = o[0] + 0.5, cz = o[2] + 0.5;
        int h = c.integer(5, 7);
        String bark = "minecraft:dark_oak_wood";
        foot(c, o, 2.0, bark);
        double gap = c.range(0.0, 6.283);
        for (int k = 0; k < h; k++) {
            double r = 2.2 - 0.15 * (double) k;
            int n = (int) Math.ceil(r) + 1;
            for (int dz = -n; dz <= n; dz++)
                for (int dx = -n; dx <= n; dx++) {
                    double ex = dx, ez = dz;
                    double d = Math.sqrt(ex * ex + ez * ez);
                    // the shell, hollow inside, split open on one side at the foot
                    boolean split = k < 3 && Ops.remEuclid(Math.atan2(ez, ex) - gap, 6.283) < 0.7;
                    if (d <= r + 0.5 && (d >= r - 0.9 || k >= h - 1) && !split)
                        c.wood(o[0] + dx, o[1] + k, o[2] + dz, bark, k == 0);
                }
        }
        double top = o[1] + h;
        int limbs = c.integer(5, 6);
        for (int i = 0; i < limbs; i++) {
            double a = (double) i * 1.15 + c.range(0.0, 0.6);
            // a gnarled limb: out, kinking up and down
            double[] p = v(cx, top - c.range(0.0, 2.0), cz);
            for (int q = 0; q < 3; q++) {
                double aa = a + c.range(-0.5, 0.5);
                double rr = c.range(1.6, 2.6);
                double[] nq = v(p[0] + cosr(aa, rr), p[1] + c.range(-0.5, 1.5), p[2] + sinr(aa, rr));
                c.line(p, nq, "minecraft:dark_oak_log");
                p = nq;
            }
            c.blob(v(p[0], p[1] + 1.0, p[2]), 3.0, 2.0, 3.0, L_SPRUCE, 0.2);
        }
        c.blob(v(cx, top + 2.0, cz), 5.0, 3.0, 5.0, L_SPRUCE, 0.15);
        return true;
    }

    /** Giant sequoia: a vast red bole flared at its foot, bare for half its height, then a narrow crown. */
    private static boolean sequoia(Canvas c, int[] o) {
        if (!footing(c, o, 3.0, HARDY, 3, 6)) return false;
        double cx = o[0] + 0.5, cz = o[2] + 0.5;
        int h = c.integer(42, 54);
        String bark = "minecraft:mangrove_wood";
        foot(c, o, 3.4, bark);
        for (int k = 0; k < h; k++) {
            double t = (double) k / (double) h;
            double r = k < 2 ? 3.4 - 0.3 * (double) k : 3.0 - 2.0 * t;
            c.disc(cx, o[1] + k, cz, Math.max(r, 0.6), bark, k == 0);
        }
        int bare = o[1] + (int) ((double) h * 0.5);
        int top = o[1] + h;
        int y = bare;
        while (y < top) {
            double t = (double) (y - bare) / (double) (top - bare);
            double reach = (1.0 - t) * 3.5 + 2.0;
            double rTrunk = 3.0 - 2.0 * (double) (y - o[1]) / (double) h;
            int k = c.integer(2, 3);
            for (int q = 0; q < k; q++) {
                double a = c.range(0.0, 6.283);
                double sx = cosr(a, rTrunk), sz = sinr(a, rTrunk);
                double ex = cosr(a, rTrunk + reach), ez = sinr(a, rTrunk + reach);
                double[] end = v(cx + ex, (double) y + c.range(-1.0, 1.0), cz + ez);
                c.line(v(cx + sx, y, cz + sz), end, "minecraft:spruce_log");
                c.blob(v(end[0], end[1] + 0.5, end[2]), 2.2, 1.4, 2.2, L_SPRUCE, 0.25);
            }
            y += c.integer(2, 3);
        }
        c.blob(v(cx, (double) top + 1.0, cz), 2.0, 3.0, 2.0, L_SPRUCE, 0.2);
        return true;
    }

    /** Scots pine: a long bare trunk, its upper part stripped spruce's orange, a flat-topped broken crown. */
    private static boolean scotsPine(Canvas c, int[] o) {
        if (!footing(c, o, 0.0, SOIL, 1, 8)) return false;
        double cx = o[0] + 0.5, cz = o[2] + 0.5;
        int h = c.integer(14, 18);
        double lean = c.range(0.0, 6.283);
        double lr = c.range(0.5, 2.0);
        double lx = cosr(lean, lr), lz = sinr(lean, lr);
        double[] mid = v(cx + lx * 0.3, (double) o[1] + (double) h * 0.55, cz + lz * 0.3);
        double[] top = v(cx + lx, o[1] + h, cz + lz);
        c.line(v(cx, o[1], cz), mid, "minecraft:spruce_log");
        c.line(mid, top, "minecraft:stripped_spruce_log");
        int limbs = c.integer(2, 4);
        for (int i = 0; i < limbs; i++) {
            double a = (double) i * 2.1 + c.range(0.0, 1.0);
            double rr = c.range(1.5, 3.0);
            double[] end = v(top[0] + cosr(a, rr), top[1] - c.range(0.0, 3.0), top[2] + sinr(a, rr));
            c.line(v(top[0], end[1] - 1.0, top[2]), end, "minecraft:stripped_spruce_log");
            double rx = c.range(2.5, 3.5), rz = c.range(2.5, 3.5);
            c.blob(v(end[0], end[1] + 0.5, end[2]), rx, 1.1, rz, L_SPRUCE, 0.3);
        }
        c.blob(v(top[0], top[1] + 0.8, top[2]), 3.0, 1.2, 3.0, L_SPRUCE, 0.3);
        return true;
    }

    // ---- exposed country -----------------------------------------------------------------------------------------------

    /** The way the wind blows at o: away from the nearest open water within 16 blocks, else the tree's own. */
    private static double downwind(Canvas c, int[] o) {
        double a = towardsWater(c, o, 16);
        return Double.isNaN(a) ? c.range(0.0, 6.283) : a + Math.PI;
    }

    /** Monterey cypress: a gnarled trunk leaning off the sea wind, limbs thrown downwind, a flat sheared table crown. */
    private static boolean montereyCypress(Canvas c, int[] o) {
        if (!footing(c, o, 0.5, HARDY, 1, 3)) return false;
        double cx = o[0] + 0.5, cz = o[2] + 0.5;
        double wind = downwind(c, o);
        double wx = cosr(wind, 1.0), wz = sinr(wind, 1.0);
        String bark = "minecraft:spruce_wood";
        // the foot: two across, two high
        for (int k = 0; k < 2; k++) {
            c.wood(o[0], o[1] + k, o[2], bark, false);
            c.wood(o[0] + rnd(wx), o[1] + k, o[2] + rnd(wz), bark, false);
        }
        // the trunk: a kinked lean downwind
        double h = c.integer(6, 8);
        double[] knee = v(cx + wx - wz * 0.8, (double) o[1] + h * 0.5, cz + wz + wx * 0.8);
        double[] fork = v(cx + wx * 2.2, (double) o[1] + h, cz + wz * 2.2);
        c.line(v(cx, (double) o[1] + 1.0, cz), knee, bark);
        c.line(knee, fork, bark);
        // the limbs: out downwind and to the sides, nearly level, their ends just under the table
        int n = c.integer(4, 5);
        double base = Math.floor(fork[1]) + 2.0;
        for (int i = 0; i < n; i++) {
            double side = ((double) i / (double) (n - 1) - 0.5) * 2.4;
            double a = wind + side + c.range(-0.2, 0.2);
            double rr = c.range(3.5, 5.5);
            c.line(fork, v(fork[0] + cosr(a, rr), base - 0.5, fork[2] + sinr(a, rr)), "minecraft:spruce_log");
        }
        // the table: 2 or 3 thin flat layers stacked, each an ellipse thrown downwind and cut short on its windward side
        int layers = c.integer(2, 3);
        for (int l = 0; l < layers; l++) {
            int y = (int) base + l;
            double len = c.range(7.5, 8.5) - (double) l * 1.8;
            double wide = c.range(5.0, 5.8) - (double) l * 1.3;
            double off = 2.5 + (double) l * 1.5;
            double mx = fork[0] + wx * off, mz = fork[2] + wz * off;
            int m = (int) Math.ceil(len) + 1;
            for (int dz = -m; dz <= m; dz++)
                for (int dx = -m; dx <= m; dx++) {
                    int x = fl(mx) + dx, z = fl(mz) + dz;
                    double ex = (double) x + 0.5 - mx, ez = (double) z + 0.5 - mz;
                    double along = ex * wx + ez * wz;
                    double across = -ex * wz + ez * wx;
                    double la = along < 0.0 ? len * 0.4 : len;
                    double ta = along / la, tc = across / wide;
                    double r = ta * ta + tc * tc;
                    // (only the rim ragged)
                    if (r > 1.0 || (r > 0.75 && c.chance(0.35))) continue;
                    c.leaf(x, y, z, L_SPRUCE);
                }
        }
        return true;
    }

    private static final int[][] SQUARE = {{0, 0}, {1, 0}, {0, 1}, {1, 1}};

    /** Bristlecone pine: squat and gnarled; a twisted 2x2 trunk half bleached, living tufts, a dead limb and spike. */
    private static boolean bristlecone(Canvas c, int[] o) {
        // (fairly flat ground: no footing hung down a ledge)
        if (!footing(c, o, 1.0, HARDY, 1, 3)) return false;
        double live = c.range(0.0, 6.283);
        double lx = cosr(live, 1.0), lz = sinr(live, 1.0);
        String bark = "minecraft:spruce_wood";
        String bone = "minecraft:stripped_birch_wood";
        // the trunk: 2x2, stepping one block aside once (the twist); the two columns away from the living side bleached
        int h = c.integer(5, 6);
        int step = c.integer(2, h - 2);
        int sx = lx > 0.0 ? -1 : 1, sz = lz > 0.0 ? 1 : -1;
        int b0 = o[0], b1 = o[2];
        for (int k = 0; k < h; k++) {
            if (k == step) {
                b0 += sx;
                b1 += sz;
            }
            for (int[] d : SQUARE) {
                int x = b0 + d[0], z = b1 + d[1];
                double side = ((double) x + 0.5 - ((double) b0 + 1.0)) * lx + ((double) z + 0.5 - ((double) b1 + 1.0)) * lz;
                String b = side < 0.0 && k >= 1 ? bone : bark;
                c.wood(x, o[1] + k, z, b, k == 0);
                // (its foot on uneven ground: down at most 2)
                if (k == 0) {
                    for (int dd = 1; dd <= 2; dd++) {
                        Cell at = c.at(x, o[1] - dd, z);
                        if (at == Cell.AIR || at == Cell.PLANT || at == Cell.WATER) c.wood(x, o[1] - dd, z, bark, false);
                        else break;
                    }
                }
            }
        }
        double[] top = v((double) b0 + 1.0, (double) (o[1] + h) - 0.5, (double) b1 + 1.0);
        // the living leader, up and a little to the living side, under its tuft
        double[] leader = v(top[0] + lx * 1.5, top[1] + (double) c.integer(2, 3), top[2] + lz * 1.5);
        c.line(v(top[0] + lx * 0.5, top[1] - 1.0, top[2] + lz * 0.5), leader, "minecraft:spruce_log");
        c.blob(v(leader[0], leader[1] + 0.8, leader[2]), 2.6, 1.2, 2.6, L_SPRUCE, 0.1);
        // a living limb out low on the living side, under a smaller tuft
        double a = live + c.range(-0.7, 0.7);
        double rr = c.range(3.5, 4.5);
        double ex = cosr(a, rr), ez = sinr(a, rr);
        double[] limb = v(top[0] + ex, top[1] - 1.0 + c.range(0.5, 1.5), top[2] + ez);
        c.line(v(top[0], top[1] - 2.0, top[2]), limb, "minecraft:spruce_log");
        c.blob(v(limb[0], limb[1] + 0.8, limb[2]), 2.2, 1.1, 2.2, L_SPRUCE, 0.1);
        // the dead limb: bleached, out the other way and up, ending in a spike
        a = live + Math.PI + c.range(-0.6, 0.6);
        rr = c.range(3.0, 4.0);
        ex = cosr(a, rr);
        ez = sinr(a, rr);
        double[] end = v(top[0] + ex, top[1] + c.range(1.0, 2.0), top[2] + ez);
        c.line(v(top[0], top[1] - 1.5, top[2]), end, bone);
        // (thick: a second course under it)
        c.line(v(top[0], top[1] - 2.5, top[2]), v(end[0], end[1] - 1.0, end[2]), bone);
        double up = c.range(1.5, 2.5);
        c.line(end, v(end[0] + ex * 0.1, end[1] + up, end[2] + ez * 0.1), "minecraft:stripped_birch_log");
        // a dead spike from the crown, on the dead side
        double dx = cosr(live + Math.PI, 0.8), dz = sinr(live + Math.PI, 0.8);
        up = c.range(2.0, 3.0);
        c.line(v(top[0] + dx, top[1], top[2] + dz), v(top[0] + dx * 1.5, top[1] + up, top[2] + dz * 1.5),
                "minecraft:stripped_birch_log");
        return true;
    }

    private static final int[][] PLUS = {{0, 0}, {1, 0}, {-1, 0}, {0, 1}, {0, -1}};
    private static final int[][] DIAGONALS = {{1, 1}, {-1, -1}, {1, -1}, {-1, 1}};

    /** A Joshua tree's tuft on an arm's tip: a plus of leaves just over the tip, now and then a leaf on a diagonal. */
    private static void spiky(Canvas c, int[] t) {
        int x = t[0], y = t[1] + 1, z = t[2];
        for (int[] d : PLUS) c.leaf(x + d[0], y, z + d[1], L_JUNGLE);
        for (int[] d : DIAGONALS) if (c.chance(0.15)) c.leaf(x + d[0], y, z + d[1], L_JUNGLE);
    }

    /** A bare log arm's blocks from a to b: a staircase out and up until it is over b, then straight up to it. */
    private static void arm(int[] a, int[] b, List<int[]> out) {
        int[] p = a.clone();
        while (p[0] != b[0] || p[2] != b[2]) {
            if (p[0] != b[0] && (p[2] == b[2] || Math.abs(b[0] - p[0]) >= Math.abs(b[2] - p[2])))
                p[0] += Integer.signum(b[0] - p[0]);
            else p[2] += Integer.signum(b[2] - p[2]);
            out.add(p.clone());
            if (p[1] < b[1]) {
                p[1]++;
                out.add(p.clone());
            }
        }
        while (p[1] < b[1]) {
            p[1]++;
            out.add(p.clone());
        }
    }

    /** Joshua tree: a candelabra on the sand, 9 high every time; its whole frame must be clear. */
    private static boolean joshua(Canvas c, int[] o) {
        if (!footing(c, o, 0.0, HARDY, 1, 5)) return false;
        int t = 4;
        int[] top = {o[0], o[1] + t - 1, o[2]};
        int midY = top[1] + 1;
        int tipY = midY + 3;
        int n = c.chance(0.2) ? 3 : 2;
        double a0 = c.range(0.0, 6.283);
        List<int[]> frame = new ArrayList<>();
        List<int[]> tips = new ArrayList<>();
        for (int i = 0; i < n; i++) {
            double a = a0 + (double) i * 6.283 / (double) n + c.range(-0.25, 0.25);
            // the first arm: out 2 and up 1
            int[] q = {top[0] + rnd(cosr(a, 2.0)), midY, top[2] + rnd(sinr(a, 2.0))};
            arm(top, q, frame);
            int left = n - i - 1;
            boolean fork = c.chance(n == 3 ? 0.35 : 0.9) || tips.size() + 1 + 2 * left <= 3;
            if (fork) {
                for (double s : new double[] {-1.0, 1.0}) {
                    int[] r = {q[0] + rnd(cosr(a + s, 2.0)), tipY, q[2] + rnd(sinr(a + s, 2.0))};
                    arm(q, r, frame);
                    tips.add(r);
                }
            } else {
                int[] r = {q[0], tipY - 1, q[2]};
                arm(q, r, frame);
                tips.add(r);
            }
        }
        for (int[] p : frame) if (!open(c.at(p[0], p[1], p[2]))) return false;
        for (int k = 0; k < t; k++) c.wood(o[0], o[1] + k, o[2], "minecraft:spruce_wood", false);
        for (int[] p : frame) c.wood(p[0], p[1], p[2], "minecraft:spruce_log", false);
        for (int[] p : tips) spiky(c, p);
        return true;
    }

    // ---- cherry ---------------------------------------------------------------------------------------------------

    /** Weeping cherry: a short trunk, arching branches, a pink dome trailing curtains of blossom to the ground. */
    private static boolean weepingCherry(Canvas c, int[] o) {
        if (!footing(c, o, 0.5, SOIL, 1, 4)) return false;
        double cx = o[0] + 0.5, cz = o[2] + 0.5;
        int h = c.integer(4, 5);
        double[] top = v(cx, o[1] + h, cz);
        c.line(v(cx, o[1], cz), top, "minecraft:cherry_log");
        int n = c.integer(4, 6);
        double a0 = c.range(0.0, 6.283);
        List<double[]> ends = new ArrayList<>();
        for (int i = 0; i < n; i++) {
            double a = a0 + (double) i * 6.283 / (double) n;
            double mr = c.range(2.0, 2.8);
            double er = c.range(3.5, 4.5);
            double[] mid = v(cx + cosr(a, mr), top[1] + 1.5, cz + sinr(a, mr));
            double[] end = v(cx + cosr(a, er), top[1] + 0.5, cz + sinr(a, er));
            c.line(v(cx, top[1] - 1.0, cz), mid, "minecraft:cherry_log");
            c.line(mid, end, "minecraft:cherry_log");
            ends.add(end);
        }
        c.blob(v(cx, top[1] + 1.5, cz), 4.5, 2.0, 4.5, L_CHERRY, 0.2);
        for (double[] end : ends) c.blob(v(end[0], end[1] + 0.5, end[2]), 2.0, 1.2, 2.0, L_CHERRY, 0.25);
        // the curtains of blossom
        int m = 6;
        for (int dz = -m; dz <= m; dz++)
            for (int dx = -m; dx <= m; dx++) {
                double d = Math.sqrt((double) (dx * dx + dz * dz));
                if (!(d >= 3.2 && d <= 5.6) || !c.chance(0.65)) continue;
                int x = o[0] + dx, z = o[2] + dz;
                int y = (int) top[1] + 3;
                while (y > o[1] && !c.planned(x, y, z)) y--;
                if (y <= o[1]) continue;
                int len = c.integer(2, Math.max(y - o[1], 2));
                c.strand(x, y - 1, z, len, L_CHERRY);
            }
        return true;
    }
}
