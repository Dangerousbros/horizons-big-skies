package horizons.ranges.map.caves.deep;

import horizons.ranges.map.caves.Caves.Cell;
import horizons.ranges.map.caves.Caves.Chunk;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.function.Function;

/**
 * Port of continents/caves/deep/settle.rs: settling a chunk after the deep tier has written it, so nothing it wrote is
 * left hanging in the air.
 *
 * <ol>
 *   <li>A body of full blocks that touches no rock outside it (6-way, within the chunk) is cleared to cave air, if
 *       every block in it is plain ground or one the tier wrote. A body that reaches the chunk's sides, or holds an
 *       ore, a structure's block or any block the tier can't vouch for, stays.
 *   <li>Then each decoration block the tier wrote must have its support; one that hasn't is cleared (to water where it
 *       was waterlogged).
 * </ol>
 *
 * <p>{@code faults} counts the same two faults over any volume of block names, for the probe and the tests.
 */
public final class Settle {
    private Settle() {}

    /** How a block holds on, by its name ({@code name[props]}). */
    public enum Hold {
        /** A full block: it holds others, and is held by its body. */
        FULL,
        /** Stands on the block under it. */
        FLOOR,
        /** Floats on water (a lily pad). */
        ON_WATER,
        /** Hangs from the block over it (or from its own kind over it: vines, chains, roots). */
        HANG,
        /** Clings to the faces its properties name (lichen, veins). */
        FACES,
        /** Grows from the block behind its {@code facing} (buds, clusters, wall torches). */
        FACING,
        /** Needs nothing (air, fluids, lightning rods, which hold on by their ends). */
        FREE
    }

    static String bare(String name) {
        String n = name;
        while (n.startsWith("minecraft:")) n = n.substring(10);
        int b = n.indexOf('[');
        return b < 0 ? n : n.substring(0, b);
    }

    static String prop(String name, String key) {
        int b = name.indexOf('[');
        if (b < 0) return null;
        String props = name.substring(b + 1);
        while (props.endsWith("]")) props = props.substring(0, props.length() - 1);
        for (String kv : props.split(",", -1)) {
            int e = kv.indexOf('=');
            if (e >= 0 && kv.substring(0, e).equals(key)) return kv.substring(e + 1);
        }
        return null;
    }

    /** Each name's hold, worked out once (the names are a small set: the tier's own blocks). */
    private static final java.util.concurrent.ConcurrentHashMap<String, Hold> HOLDS = new java.util.concurrent.ConcurrentHashMap<>();

    /** How a block holds on. */
    public static Hold hold(String name) {
        Hold h = HOLDS.get(name);
        if (h == null) {
            h = holdOf(name);
            if (HOLDS.size() < 16_384) HOLDS.put(name, h);
        }
        return h;
    }

    private static Hold holdOf(String name) {
        String b = bare(name);
        switch (b) {
            case "air", "cave_air", "void_air", "water", "lava", "bubble_column", "lightning_rod" -> {
                return Hold.FREE;
            }
            case "lily_pad" -> {
                return Hold.ON_WATER;
            }
            case "spore_blossom", "cave_vines", "cave_vines_plant", "hanging_roots", "weeping_vines", "weeping_vines_plant",
                    "pale_hanging_moss", "pointed_dripstone" -> {
                return Hold.HANG;
            }
            case "glow_lichen", "sculk_vein", "vine", "resin_clump" -> {
                return Hold.FACES;
            }
            case "amethyst_cluster", "large_amethyst_bud", "medium_amethyst_bud", "small_amethyst_bud", "wall_torch",
                    "redstone_wall_torch" -> {
                return Hold.FACING;
            }
            default -> {}
        }
        if (b.endsWith("lightning_rod")) return Hold.FREE;
        if (b.endsWith("chain")) {
            String a = prop(name, "axis");
            return a == null || a.equals("y") ? Hold.HANG : Hold.FREE;
        }
        if (b.endsWith("lantern")) return "true".equals(prop(name, "hanging")) ? Hold.HANG : Hold.FLOOR;
        boolean floor = switch (b) {
            case "short_grass", "tall_grass", "fern", "large_fern", "azalea", "flowering_azalea", "moss_carpet", "pink_petals",
                    "sea_pickle", "small_dripleaf", "big_dripleaf", "big_dripleaf_stem", "sculk_sensor", "sculk_shrieker",
                    "dead_bush", "torch", "candle", "redstone_torch", "redstone_wire", "repeater", "comparator",
                    "torchflower", "pitcher_plant" -> true;
            default -> false;
        };
        if (b.endsWith("mushroom") && !b.endsWith("_block") || floor || b.endsWith("_carpet") || b.endsWith("_sapling")
                || b.endsWith("_rail") || b.equals("rail"))
            return Hold.FLOOR;
        return Hold.FULL;
    }

    /** Whether a block holds others up. */
    static boolean holds(String name) {
        return hold(name) == Hold.FULL;
    }

    static final int[][] SIDES = {{0, -1, 0}, {0, 1, 0}, {1, 0, 0}, {-1, 0, 0}, {0, 0, 1}, {0, 0, -1}};
    static final String[] SIDE_KEYS = {"down", "up", "east", "west", "south", "north"};

    /** What is at a block, or null outside what is known (taken as support). */
    interface At {
        String at(int x, int y, int z);
    }

    /** Whether a block, at p and with what {@code at} gives about it, has its support. */
    static boolean supported(String name, int px, int py, int pz, At at) {
        switch (hold(name)) {
            case FULL, FREE -> {
                return true;
            }
            case FLOOR -> {
                // a tall plant's upper half stands on its lower, a dripleaf on its stem
                String b = bare(name);
                String n = at.at(px, py - 1, pz);
                if (n == null) return true;
                String below = bare(n);
                return holds(n) || ("upper".equals(prop(name, "half")) && below.equals(b))
                        || (b.startsWith("big_dripleaf") && below.equals("big_dripleaf_stem"));
            }
            case ON_WATER -> {
                String n = at.at(px, py - 1, pz);
                return n == null || bare(n).equals("water");
            }
            case HANG -> {
                String b = bare(name);
                String n = at.at(px, py + 1, pz);
                if (n == null) return true;
                String above = bare(n);
                return holds(n) || above.equals(b) || (b.startsWith("cave_vines") && above.startsWith("cave_vines"))
                        || (b.startsWith("weeping_vines") && above.startsWith("weeping_vines"))
                        || (b.endsWith("chain") && above.endsWith("chain"))
                        || (b.endsWith("lantern") && above.endsWith("chain"));
            }
            case FACES -> {
                boolean any = false;
                boolean named = false;
                for (int k = 0; k < 6; k++) {
                    if (!"true".equals(prop(name, SIDE_KEYS[k]))) continue;
                    named = true;
                    int[] d = SIDES[k];
                    String n = at.at(px + d[0], py + d[1], pz + d[2]);
                    any |= n == null || holds(n);
                }
                if (named) return any;
                // (with no faces named, any full neighbour will do)
                for (int[] d : SIDES) {
                    String n = at.at(px + d[0], py + d[1], pz + d[2]);
                    if (n == null || holds(n)) return true;
                }
                return false;
            }
            case FACING -> {
                String f = prop(name, "facing");
                int[] back = switch (f == null ? "up" : f) {
                    case "up" -> new int[] {0, -1, 0};
                    case "down" -> new int[] {0, 1, 0};
                    case "east" -> new int[] {-1, 0, 0};
                    case "west" -> new int[] {1, 0, 0};
                    case "south" -> new int[] {0, 0, -1};
                    default -> new int[] {0, 0, 1};
                };
                String n = at.at(px + back[0], py + back[1], pz + back[2]);
                return n == null || holds(n);
            }
        }
        return true;
    }

    /**
     * What the tier wrote in a chunk, by block (the last write at a block kept): an array over the chunk's columns from
     * y DLO to DHI, where it all goes, and a map for anything outside it. In the order each block was first written.
     */
    static final class Written {
        static final int DLO = -64, DHI = Deep.TOP;
        final int x0, z0;
        final String[] dense = new String[256 * (DHI - DLO + 1)];
        /** The dense blocks written, by index, in the order first written. */
        int[] order = new int[512];
        int n;
        Map<Long, String> rest;

        Written(int x0, int z0) {
            this.x0 = x0;
            this.z0 = z0;
        }

        /** The dense index of a block, or -1 outside the array. */
        int index(int x, int y, int z) {
            int lx = x - x0, lz = z - z0;
            if (lx < 0 || lx > 15 || lz < 0 || lz > 15 || y < DLO || y > DHI) return -1;
            return ((y - DLO) * 16 + lz) * 16 + lx;
        }

        void put(int x, int y, int z, String b) {
            int i = index(x, y, z);
            if (i < 0) {
                if (rest == null) rest = new HashMap<>();
                rest.put(Deep.key(x, y, z), b);
                return;
            }
            if (dense[i] == null) {
                if (n == order.length) order = java.util.Arrays.copyOf(order, n * 2);
                order[n++] = i;
            }
            dense[i] = b;
        }

        String get(int x, int y, int z) {
            int i = index(x, y, z);
            if (i >= 0) return dense[i];
            return rest == null ? null : rest.get(Deep.key(x, y, z));
        }

        boolean isEmpty() {
            return n == 0 && (rest == null || rest.isEmpty());
        }

        interface Each {
            void at(int x, int y, int z, String b);
        }

        /** Every block written (the dense ones in the order first written, then the rest). */
        void each(Each f) {
            for (int k = 0; k < n; k++) {
                int i = order[k];
                f.at(x0 + (i & 15), (i >> 8) + DLO, z0 + ((i >> 4) & 15), dense[i]);
            }
            if (rest != null)
                for (var e : rest.entrySet()) {
                    long p = e.getKey();
                    f.at(Deep.keyX(p), Deep.keyY(p), Deep.keyZ(p), e.getValue());
                }
        }
    }

    /** Settles the chunk's y lo..=hi after the tier has written {@code written}: {cleared, dropped}. */
    static int[] settle(Chunk chunk, Written written, int lo, int hi) {
        if (written.isEmpty() || lo > hi) return new int[] {0, 0};
        int x0 = chunk.x0, z0 = chunk.z0;
        int h = hi - lo + 1;
        // per block: 0 air or fluid or decoration, 1 full and removable, 2 full and anchored, 3 cleared here
        byte[] grid = new byte[16 * 16 * h];
        for (int y = lo; y <= hi; y++)
            for (int z = 0; z < 16; z++)
                for (int x = 0; x < 16; x++) {
                    String n = written.get(x0 + x, y, z0 + z);
                    byte g;
                    if (n != null) g = (byte) (holds(n) ? 1 : 0);
                    else
                        g = switch (chunk.look.at(x0 + x, y, z0 + z)) {
                            case AIR, WATER, LAVA -> 0;
                            case SOLID -> 1;
                            // ore, ice, a structure's or any other block: never cleared, and it holds its body
                            case ORE, ICE, OTHER -> 2;
                        };
                    grid[((y - lo) * 16 + z) * 16 + x] = g;
                }
        // 1. bodies of full blocks, 6-way
        boolean[] seen = new boolean[grid.length];
        int cleared = 0;
        int[] stack = new int[256];
        int[] body = new int[256];
        for (int i = 0; i < grid.length; i++) {
            if (!(grid[i] == 1 || grid[i] == 2) || seen[i]) continue;
            seen[i] = true;
            int sn = 0, bn = 0;
            stack[sn++] = i;
            boolean held = false;
            while (sn > 0) {
                int j = stack[--sn];
                if (bn == body.length) body = java.util.Arrays.copyOf(body, bn * 2);
                body[bn++] = j;
                int bx = j & 15, bz = (j >> 4) & 15, by = (j >> 8) + lo;
                if (grid[j] == 2 || bx == 0 || bx == 15 || bz == 0 || bz == 15 || by == lo || by == hi) held = true;
                // the six neighbours, in SIDES' order: down, up, +x, -x, +z, -z
                if (sn + 6 > stack.length) stack = java.util.Arrays.copyOf(stack, stack.length * 2);
                int k;
                if (by > lo && (grid[k = j - 256] == 1 || grid[k] == 2) && !seen[k]) {
                    seen[k] = true;
                    stack[sn++] = k;
                }
                if (by < hi && (grid[k = j + 256] == 1 || grid[k] == 2) && !seen[k]) {
                    seen[k] = true;
                    stack[sn++] = k;
                }
                if (bx < 15 && (grid[k = j + 1] == 1 || grid[k] == 2) && !seen[k]) {
                    seen[k] = true;
                    stack[sn++] = k;
                }
                if (bx > 0 && (grid[k = j - 1] == 1 || grid[k] == 2) && !seen[k]) {
                    seen[k] = true;
                    stack[sn++] = k;
                }
                if (bz < 15 && (grid[k = j + 16] == 1 || grid[k] == 2) && !seen[k]) {
                    seen[k] = true;
                    stack[sn++] = k;
                }
                if (bz > 0 && (grid[k = j - 16] == 1 || grid[k] == 2) && !seen[k]) {
                    seen[k] = true;
                    stack[sn++] = k;
                }
            }
            if (!held) {
                for (int b = 0; b < bn; b++) {
                    int j = body[b];
                    chunk.set.set(x0 + (j & 15), (j >> 8) + lo, z0 + ((j >> 4) & 15), "minecraft:cave_air");
                    grid[j] = 3;
                }
                cleared += bn;
            }
        }
        // 2. the tier's decoration, hanging things top down and the rest bottom up, so a chain falls with its top
        // (sorted by that key, ties in the order written: each packed as the key over its number)
        List<int[]> spots = new ArrayList<>();
        List<String> names = new ArrayList<>();
        written.each((x, y, z, n) -> {
            Hold hn = hold(n);
            if (hn != Hold.FULL && hn != Hold.FREE) {
                spots.add(new int[] {x, y, z});
                names.add(n);
            }
        });
        long[] deco = new long[spots.size()];
        for (int k = 0; k < deco.length; k++) {
            int y = spots.get(k)[1];
            int key = hold(names.get(k)) == Hold.HANG ? -y : y;
            deco[k] = (long) key << 32 | k;
        }
        java.util.Arrays.sort(deco);
        Map<Long, String> gone = new HashMap<>();
        int dropped = 0;
        byte[] g = grid;
        At probe = (qx, qy, qz) -> {
            int lx = qx - x0, lz = qz - z0;
            if (lx < 0 || lx > 15 || lz < 0 || lz > 15 || qy < lo || qy > hi) return null;
            String n = gone.isEmpty() ? null : gone.get(Deep.key(qx, qy, qz));
            if (n != null) return n;
            n = written.get(qx, qy, qz);
            int gi = ((qy - lo) * 16 + lz) * 16 + lx;
            // a full block the first pass cleared reads as air
            if (n != null) return holds(n) && g[gi] == 3 ? "minecraft:cave_air" : n;
            return switch (g[gi]) {
                case 3 -> "minecraft:cave_air";
                case 0 -> switch (chunk.look.at(qx, qy, qz)) {
                    case WATER -> "minecraft:water";
                    case LAVA -> "minecraft:lava";
                    case AIR -> "minecraft:cave_air";
                    // (a block of vanilla's that isn't full: taken as support)
                    default -> null;
                };
                default -> "minecraft:stone";
            };
        };
        for (long d : deco) {
            int k = (int) d;
            int[] p = spots.get(k);
            String name = names.get(k);
            int px = p[0], py = p[1], pz = p[2];
            if (py < lo || py > hi) continue;
            if (!supported(name, px, py, pz, probe)) {
                String to = "true".equals(prop(name, "waterlogged")) ? "minecraft:water" : "minecraft:cave_air";
                chunk.set.set(px, py, pz, to);
                gone.put(Deep.key(px, py, pz), to);
                dropped++;
            }
        }
        return new int[] {cleared, dropped};
    }

    /** What {@code faults} found. */
    public static final class Faults {
        public int bodies;
        public final TreeMap<String, Integer> floating = new TreeMap<>();
        public final TreeMap<String, Integer> unsupported = new TreeMap<>();
        public final List<int[]> whereFloating = new ArrayList<>();
        public final List<int[]> whereUnsupported = new ArrayList<>();

        public int floatingBlocks() {
            return floating.values().stream().mapToInt(Integer::intValue).sum();
        }

        public int unsupportedBlocks() {
            return unsupported.values().stream().mapToInt(Integer::intValue).sum();
        }
    }

    /**
     * The faults in a volume of blocks ({@code name} gives each block's name, null outside the volume): bodies of full
     * blocks that touch nothing outside them and none of the volume's sides, and blocks without their support.
     */
    public static Faults faults(int[] min, int[] max, Function<int[], String> name) {
        int s0 = max[0] - min[0] + 1, s1 = max[1] - min[1] + 1, s2 = max[2] - min[2] + 1;
        boolean[] full = new boolean[s0 * s1 * s2];
        List<int[]> spots = new ArrayList<>();
        List<String> spotNames = new ArrayList<>();
        for (int y = min[1]; y <= max[1]; y++)
            for (int z = min[2]; z <= max[2]; z++)
                for (int x = min[0]; x <= max[0]; x++) {
                    String n = name.apply(new int[] {x, y, z});
                    if (n == null) n = "minecraft:stone";
                    int i = ((y - min[1]) * s2 + (z - min[2])) * s0 + (x - min[0]);
                    full[i] = holds(n);
                    if (!holds(n) && hold(n) != Hold.FREE) {
                        spots.add(new int[] {x, y, z});
                        spotNames.add(n);
                    }
                }
        Faults out = new Faults();
        boolean[] seen = new boolean[full.length];
        List<int[]> stack = new ArrayList<>();
        for (int y = min[1]; y <= max[1]; y++)
            for (int z = min[2]; z <= max[2]; z++)
                for (int x = min[0]; x <= max[0]; x++) {
                    int i = ((y - min[1]) * s2 + (z - min[2])) * s0 + (x - min[0]);
                    if (!full[i] || seen[i]) continue;
                    seen[i] = true;
                    stack.add(new int[] {x, y, z});
                    boolean held = false;
                    List<int[]> body = new ArrayList<>();
                    while (!stack.isEmpty()) {
                        int[] p = stack.remove(stack.size() - 1);
                        body.add(p);
                        for (int a = 0; a < 3; a++) if (p[a] == min[a] || p[a] == max[a]) held = true;
                        for (int[] d : SIDES) {
                            int[] q = {p[0] + d[0], p[1] + d[1], p[2] + d[2]};
                            boolean outside = false;
                            for (int a = 0; a < 3; a++) outside |= q[a] < min[a] || q[a] > max[a];
                            if (outside) continue;
                            int k = ((q[1] - min[1]) * s2 + (q[2] - min[2])) * s0 + (q[0] - min[0]);
                            if (full[k] && !seen[k]) {
                                seen[k] = true;
                                stack.add(q);
                            }
                        }
                    }
                    if (!held) {
                        out.bodies++;
                        for (int[] p : body) {
                            String n = name.apply(p);
                            out.floating.merge(bare(n == null ? "" : n), 1, Integer::sum);
                            if (out.whereFloating.size() < 8) out.whereFloating.add(p);
                        }
                    }
                }
        At probe = (qx, qy, qz) -> {
            if (qx < min[0] || qx > max[0] || qy < min[1] || qy > max[1] || qz < min[2] || qz > max[2]) return null;
            String n = name.apply(new int[] {qx, qy, qz});
            return n == null ? "minecraft:stone" : n;
        };
        for (int k = 0; k < spots.size(); k++) {
            int[] p = spots.get(k);
            String n = spotNames.get(k);
            if (!supported(n, p[0], p[1], p[2], probe)) {
                out.unsupported.merge(bare(n), 1, Integer::sum);
                if (out.whereUnsupported.size() < 8) out.whereUnsupported.add(p);
            }
        }
        return out;
    }
}
