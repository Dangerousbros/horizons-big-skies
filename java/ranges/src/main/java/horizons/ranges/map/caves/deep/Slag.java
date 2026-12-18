package horizons.ranges.map.caves.deep;

import static horizons.ranges.map.caves.deep.Deep.hash3;

import horizons.ranges.map.caves.Caves.Cell;
import horizons.ranges.map.caves.deep.Region.Pen;
import java.util.ArrayList;
import java.util.List;

/**
 * Port of continents/caves/deep/slag.rs: the copper regions' slag streams (docs/caves.md 11): lava channels let into the
 * caves' floors, as if the old machine still ran its slag out. A stream wells up at a fissure (a magma block in the
 * floor), runs along the floor in a channel of basalt, and ends in a small pool; now and then a block of raw copper or
 * raw iron lies at its end.
 *
 * <p>Safe to walk beside, and kept where it is: the lava is the floor's own level; every block round each lava block,
 * beside it and under it, is rock or the channel's rim; over it is air or rock; no water is beside, over or under it;
 * it is wholly inside its chunk (two blocks from the sides at the least), and no structure is within lava's fire reach
 * (three aside, four up); it is set as worldgen sets it.
 */
public final class Slag {
    private Slag() {}

    static final String LAVA = "minecraft:lava";
    static final String[] RIMS = {"minecraft:smooth_basalt", "minecraft:blackstone", "minecraft:smooth_basalt"};
    static final int[][] DIRS = {{1, 0, 0}, {0, 0, 1}, {-1, 0, 0}, {0, 0, -1}};

    private static boolean rock(Pen pen, int[] q) {
        Cell c = pen.vol.at(q[0], q[1], q[2]);
        return (c == Cell.SOLID || c == Cell.ORE) && !pen.vol.guardAt(q);
    }

    private static int[] add(int[] a, int[] b) {
        return new int[] {a[0] + b[0], a[1] + b[1], a[2] + b[2]};
    }

    private static boolean same(int[] a, int[] b) {
        return a[0] == b[0] && a[1] == b[1] && a[2] == b[2];
    }

    private static boolean contains(List<int[]> list, int[] q) {
        for (int[] p : list) if (same(p, q)) return true;
        return false;
    }

    private static boolean inner(int[] q) {
        return q[0] >= 2 && q[0] <= 13 && q[2] >= 2 && q[2] <= 13;
    }

    /** Whether local q may hold lava: rock now, rock under it, air or rock over it, and no water beside, over or under
     * it; and no structure within lava's fire reach. */
    private static boolean mayHold(Pen pen, int[] q) {
        if (!inner(q) || !rock(pen, q) || !rock(pen, add(q, new int[] {0, -1, 0}))) return false;
        Cell over = pen.vol.at(q[0], q[1] + 1, q[2]);
        if (!(over == Cell.AIR || over == Cell.SOLID || over == Cell.ORE) || pen.vol.guardAt(q[0], q[1] + 1, q[2])) return false;
        for (int[] d : Region.SIX) if (pen.vol.at(q[0] + d[0], q[1] + d[1], q[2] + d[2]) == Cell.WATER) return false;
        // lava sets fire up to three blocks aside and four up: no structure within that reach
        for (int dy = 0; dy <= 4; dy++)
            for (int dz = -3; dz <= 3; dz++)
                for (int dx = -3; dx <= 3; dx++) {
                    int rx = q[0] + dx, ry = q[1] + dy, rz = q[2] + dz;
                    if (rx >= 0 && rx < 16 && rz >= 0 && rz < 16 && pen.vol.guardAt(rx, ry, rz)) return false;
                }
        return true;
    }

    /** The slag streams of a chunk of a copper region: {@code floors} its floor blocks (local), {@code near} how near
     * the chamber. Returns {the streams made, the raw blocks at their ends}. */
    static int[] streams(Pen pen, long seed, List<int[]> floors, double near) {
        int x0 = pen.chunk.x0, z0 = pen.chunk.z0;
        // one stream in most chunks near the chamber, one in five far out
        int want = (hash3(seed, x0, 1, z0, 0xE100) < 0.2 + 0.5 * near ? 1 : 0) + (hash3(seed, x0, 2, z0, 0xE100) < near - 0.6 ? 1 : 0);
        int made = 0, raw = 0;
        for (int[] p : floors) {
            if (made >= want) break;
            int r = stream(pen, seed, p, x0 + p[0], z0 + p[2]);
            if (r >= 0) {
                made++;
                raw += r;
            }
        }
        return new int[] {made, raw};
    }

    /** A stream from the floor block at local p, if one fits: 1 if a raw block lies at its end, 0 if not, -1 none. */
    private static int stream(Pen pen, long seed, int[] p, int wx, int wz) {
        // the air over the head, to see it by
        if (!mayHold(pen, p) || pen.vol.headroom(p[0], p[1] + 1, p[2]) < 3) return -1;
        int dir = (int) (hash3(seed, wx, p[1], wz, 0xE101) * 4.0) % 4;
        int len = 5 + (int) (hash3(seed, wx, p[1], wz, 0xE102) * 9.0);
        List<int[]> lava = new ArrayList<>();
        lava.add(p);
        int[] cur = p;
        for (int k = 1; k < len; k++) {
            // a bend now and then, never back on itself
            if (k > 2 && hash3(seed, wx, k, wz, 0xE103) < 0.25) dir = hash3(seed, wx, k, wz, 0xE104) < 0.5 ? (dir + 1) % 4 : (dir + 3) % 4;
            int[] next = add(cur, DIRS[dir]);
            // the channel keeps its level, and never meets itself
            boolean meets = false;
            for (int[] q : lava) meets |= Math.abs(q[0] - next[0]) + Math.abs(q[2] - next[2]) <= 1 && !same(q, cur);
            if (!mayHold(pen, next) || meets) break;
            lava.add(next);
            cur = next;
        }
        if (lava.size() < 5) return -1;
        // the end pool: the last block widened to either side
        int[] end = cur;
        int[] side = DIRS[(dir + 1) % 4];
        for (int[] q : new int[][] {add(end, side), add(end, new int[] {-side[0], 0, -side[2]})})
            if (mayHold(pen, q) && !contains(lava, q)) lava.add(q);
        // the fissure at the head: a magma block in the floor behind it
        int[] back = DIRS[dirAtHead(lava) % 4];
        int[] fissure = {p[0] - back[0], p[1], p[2] - back[2]};
        if (!inner(fissure) || !rock(pen, fissure) || contains(lava, fissure)) return -1;
        // the rim: every block beside the lava at its level that isn't lava, rock now or built up on rock
        List<int[]> rim = new ArrayList<>();
        for (int[] q : lava)
            for (int[] d : DIRS) {
                int[] r = add(q, d);
                if (contains(lava, r) || same(r, fissure) || contains(rim, r)) continue;
                boolean ok = rock(pen, r) || pen.vol.free(r[0], r[1], r[2]) && rock(pen, add(r, new int[] {0, -1, 0}));
                if (!ok || r[0] < 1 || r[0] > 14 || r[2] < 1 || r[2] > 14) return -1;
                rim.add(r);
            }
        // the raw block at the end, sitting on the rim ahead of the pool (now and then)
        int[] ahead = add(end, DIRS[dir]);
        int[] over = add(ahead, new int[] {0, 1, 0});
        boolean reward = hash3(seed, wx, p[1], wz, 0xE105) < 0.4 && contains(rim, ahead) && pen.vol.free(over[0], over[1], over[2]) && rock(pen, ahead);
        // set it all
        pen.put(fissure[0], fissure[1], fissure[2], "minecraft:magma_block", Cell.OTHER);
        for (int k = 0; k < rim.size(); k++) {
            int[] r = rim.get(k);
            String b = RIMS[(int) (hash3(seed, wx + k, r[1], wz, 0xE106) * 3.0) % 3];
            if (pen.vol.at(r[0], r[1], r[2]) != Cell.ORE) pen.put(r[0], r[1], r[2], b, Cell.SOLID);
        }
        for (int[] q : lava) pen.put(q[0], q[1], q[2], LAVA, Cell.LAVA);
        if (reward) {
            String b = hash3(seed, wx, p[1], wz, 0xE107) < 0.6 ? "minecraft:raw_copper_block" : "minecraft:raw_iron_block";
            reward = pen.put(over[0], over[1], over[2], b, Cell.ORE);
        }
        return reward ? 1 : 0;
    }

    /** The way the stream leaves its head (from its first block to its second). */
    private static int dirAtHead(List<int[]> lava) {
        int[] d = {lava.get(1)[0] - lava.get(0)[0], 0, lava.get(1)[2] - lava.get(0)[2]};
        for (int k = 0; k < 4; k++) if (same(DIRS[k], d)) return k;
        return 0;
    }
}
