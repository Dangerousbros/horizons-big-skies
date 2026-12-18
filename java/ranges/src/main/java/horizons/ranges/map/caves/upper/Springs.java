package horizons.ranges.map.caves.upper;

import static horizons.ranges.map.caves.upper.Table.FALL_MOST;

import horizons.ranges.map.Column;
import horizons.ranges.map.Placed;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.Caves;
import horizons.ranges.map.caves.Caves.Cell;
import horizons.ranges.map.caves.Caves.Look;
import horizons.ranges.map.caves.Caves.Sense;
import java.util.List;

/**
 * Port of continents/caves/upper/springs.rs: springs and underground falls (docs/caves-upper.md 3.5), both built at
 * decoration, on the chunk's finished blocks.
 * <ul>
 *   <li>A <b>resurgence spring</b>: in a valley side over a stream, a short channel runs into the bank 2 blocks over the
 *       stream's water, full of still water, and pours out over a lip into the stream. Where it can be is the map's
 *       ({@link #site}), so Wilds hears it from the map ({@link #sense}); the blocks then decide whether it is built.
 *   <li>An <b>underground fall</b>: in a cave (vanilla's or the tier's), water spouts from a notch in the wall 2 to 4
 *       blocks over the floor and falls into a pit in the floor.
 * </ul>
 * Each step is FALL_MOST (4) blocks or less, written as it would settle, so nothing is scheduled.
 */
public final class Springs {
    private Springs() {}

    /** How far a spring's channel runs into the bank (blocks). */
    private static final int CHANNEL = 3;
    /** How much of the chunks with room hold a spring, and a fall. */
    private static final double SPRING_SHARE = 1.0;
    private static final double FALL_SHARE = 0.35;
    /** A fall's cover: the ground at least this far over its lip. */
    private static final int FALL_COVER = 10;

    private static final int[][] DIRS = {{1, 0}, {-1, 0}, {0, 1}, {0, -1}};

    /** A spring's place: the stream's column, the way into the bank, its water's top and the channel's level. */
    public record Spring(int streamX, int streamZ, int dirX, int dirZ, int water, int level) {
        /** The channel's m-th column (1..=CHANNEL): {x, z}. */
        int cx(int m) {
            return streamX + dirX * m;
        }

        int cz(int m) {
            return streamZ + dirZ * m;
        }
    }

    /**
     * The chunk at x0 z0's spring by the map alone, if it has room for one (at most one a chunk): a stream's column
     * whose bank rises at least 3 over the channel for its whole length, all in the chunk. Null for none.
     */
    public static Spring site(World world, int x0, int z0) {
        long seed = world.seed();
        if (Upper.unit(seed, x0 >> 4, z0 >> 4, 0x5B12L) >= SPRING_SHARE) return null;
        // (begun at a place of the chunk's own, so the springs don't all sit at a chunk's corner)
        int s0 = (int) (Upper.unit(seed, x0 >> 4, z0 >> 4, 0x5B13L) * 256.0);
        for (int k = 0; k < 256; k++) {
            int i = (s0 + k) % 256;
            int x = x0 + i % 16, z = z0 + i / 16;
            Column c = Caves.column(world, x, z);
            // a stream's water (not the sea's), well over the tier line
            if (!(c.water > Column.DRY && c.water > c.bottom && c.water >= c.ground + 0.5f)) continue;
            int water = Table.waterTop(c);
            if (water == Table.NONE) continue;
            int level = water + 2;
            if (level < 16) continue;
            for (int[] dir : DIRS) {
                Spring s = new Spring(x, z, dir[0], dir[1], water, level);
                boolean all = true;
                for (int m = 1; m <= CHANNEL && all; m++) {
                    int bx = s.cx(m), bz = s.cz(m);
                    all = bx >= x0 && bx < x0 + 16 && bz >= z0 && bz < z0 + 16;
                    if (all) {
                        Column b = Caves.column(world, bx, bz);
                        all = b.ground > b.water && (double) b.ground >= (double) level + 3.0;
                    }
                }
                if (all) return s;
            }
        }
        return null;
    }

    private static boolean rock(Cell c) {
        return c == Cell.SOLID || c == Cell.ORE;
    }

    /** Whether the blocks let the spring stand: the stream's water under an open column, rock about the channel. */
    private static boolean holds(Spring s, Look look) {
        int x = s.streamX(), z = s.streamZ();
        if (look.at(x, s.water(), z) != Cell.WATER) return false;
        for (int y = s.water() + 1; y <= s.level() + 1; y++) {
            if (look.at(x, y, z) != Cell.AIR) return false;
        }
        int px = s.dirZ(), pz = s.dirX();
        int backX = x + s.dirX() * (CHANNEL + 1), backZ = z + s.dirZ() * (CHANNEL + 1);
        if (!rock(look.at(backX, s.level(), backZ))) return false;
        for (int m = 1; m <= CHANNEL; m++) {
            int bx = s.cx(m), bz = s.cz(m);
            if (!(rock(look.at(bx, s.level() - 1, bz)) && rock(look.at(bx, s.level() + 2, bz))
                    && rock(look.at(bx + px, s.level(), bz + pz)) && rock(look.at(bx - px, s.level(), bz - pz)))) {
                return false;
            }
        }
        return true;
    }

    /** An underground fall: the cave's column, the way to the wall, the floor's height, the lip's height. */
    public record Fall(int x, int z, int dirX, int dirZ, int floor, int lip) {}

    /** An underground fall in the chunk at x0 z0, from its blocks; null for none. */
    public static Fall fall(World world, int x0, int z0, Look look) {
        long seed = world.seed();
        if (Upper.unit(seed, x0 >> 4, z0 >> 4, 0xFA11L) >= FALL_SHARE) return null;
        int s0 = (int) (Upper.unit(seed, x0 >> 4, z0 >> 4, 0xFA12L) * 196.0);
        for (int k = 0; k < 196; k++) {
            // (a column 1 or more in from the chunk's edge, so the pit's and notch's sides are in it)
            int i = (s0 + k) % 196;
            int x = x0 + 1 + i % 14, z = z0 + 1 + i / 14;
            int ground = (int) Math.floor(Caves.column(world, x, z).ground);
            int drop = 2 + (int) (Upper.hash(seed, x, 11, z) * (double) (FALL_MOST - 1));
            // a cave's floor, from the tier line up to under its cover
            int y = 9;
            while (y + drop + 1 + FALL_COVER <= ground) {
                int floor = y;
                int lip = floor + drop - 1;
                y++;
                if (!rock(look.at(x, floor - 1, z))) continue;
                boolean open = true;
                for (int h = floor; h <= lip + 1 && open; h++) open = look.at(x, h, z) == Cell.AIR;
                if (!open) continue;
                // the pit: rock round it and under it
                if (!rock(look.at(x, floor - 2, z))) continue;
                boolean pit = true;
                for (int[] o : DIRS) {
                    if (!rock(look.at(x + o[0], floor - 1, z + o[1]))) {
                        pit = false;
                        break;
                    }
                }
                if (!pit) continue;
                for (int[] dir : DIRS) {
                    int wx = x + dir[0], wz = z + dir[1];
                    // the notch: rock under, over and either side of it and behind it
                    int px = dir[1], pz = dir[0];
                    boolean notch = true;
                    for (int h = floor; h <= lip && notch; h++) notch = rock(look.at(wx, h, wz));
                    if (notch && rock(look.at(wx, lip + 1, wz)) && rock(look.at(wx + dir[0], lip, wz + dir[1]))
                            && rock(look.at(wx + px, lip, wz + pz)) && rock(look.at(wx - px, lip, wz - pz))) {
                        return new Fall(x, z, dir[0], dir[1], floor, lip);
                    }
                }
            }
        }
        return null;
    }

    /** The chunk's spring and fall, as blocks to set. */
    public static void decorate(World world, int x0, int z0, Look look, List<Placed> plan) {
        Spring s = site(world, x0, z0);
        if (s != null && holds(s, look)) {
            for (int m = 1; m <= CHANNEL; m++) {
                plan.add(new Placed(s.cx(m), s.level(), s.cz(m), "minecraft:water"));
                plan.add(new Placed(s.cx(m), s.level() + 1, s.cz(m), "minecraft:air"));
            }
            for (int y = s.water() + 1; y < s.level(); y++) plan.add(new Placed(s.streamX(), y, s.streamZ(), "minecraft:water[level=8]"));
            plan.add(new Placed(s.streamX(), s.level(), s.streamZ(), "minecraft:water[level=1]"));
        }
        Fall f = fall(world, x0, z0, look);
        if (f != null) {
            int x = f.x(), z = f.z();
            plan.add(new Placed(x, f.floor() - 1, z, "minecraft:water"));
            for (int y = f.floor(); y < f.lip(); y++) plan.add(new Placed(x, y, z, "minecraft:water[level=8]"));
            plan.add(new Placed(x, f.lip(), z, "minecraft:water[level=1]"));
            plan.add(new Placed(x + f.dirX(), f.lip(), z + f.dirZ(), "minecraft:water"));
        }
    }

    /** The springs within r of x z, for Wilds: each one's lip (x y z) and drop. */
    public static void sense(World world, int x, int z, int r, Sense sense) {
        for (int cz = (z - r) >> 4; cz <= (z + r) >> 4; cz++) {
            for (int cx = (x - r) >> 4; cx <= (x + r) >> 4; cx++) {
                Spring s = site(world, cx * 16, cz * 16);
                if (s != null) {
                    sense.falls.add(new Caves.Fall((float) s.streamX() + 0.5f, (float) s.level(), (float) s.streamZ() + 0.5f, (float) (s.level() - s.water())));
                }
            }
        }
    }
}
