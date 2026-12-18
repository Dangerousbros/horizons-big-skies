package horizons.ranges.map.caves.deep;

import static horizons.ranges.map.caves.deep.Deep.copper;
import static horizons.ranges.map.caves.deep.Deep.hash3;
import static horizons.ranges.map.caves.deep.Deep.noise3;

import horizons.ranges.map.Ops;
import horizons.ranges.map.caves.Caves.Cell;
import horizons.ranges.map.caves.deep.Region.Pen;
import java.util.ArrayList;
import java.util.List;

/**
 * Port of continents/caves/deep/machine.rs: the old machine in a copper region's caves (docs/caves.md 9): the caves
 * grew round it, and what shows of it is set in their rock. Denser near the trial chamber, sparse far out.
 *
 * <ul>
 *   <li><b>Gears.</b> Wheels standing on a floor half sunk in it, or laid flat on a wall or a vault: a rim of cut copper
 *       with teeth, spokes of copper, a lit copper bulb at the hub, grate panels near the chamber.
 *   <li><b>Conduits.</b> Lightning rods standing from floor to vault against a wall, a grate collar every fourth block.
 *   <li><b>Bulbs.</b> A few copper bulbs set in the walls, lit or dark.
 *   <li><b>Steam vents.</b> An aged waxed copper grate in the floor, a magma block under it and air over it.
 *   <li><b>Redstone.</b> Veins of redstone blocks in the rock, and broken mechanisms on the floor. Nothing powers
 *       anything: no dust, repeater or bulb lies within QUIET of a redstone block or torch.
 * </ul>
 *
 * <p>Everything copper is waxed. Every block is set through the restyling's pen, so it keeps STRUCTURE_MARGIN off every
 * structure piece, and its copper counts against the chunk's budget.
 */
public final class Machine {
    private Machine() {}

    /** No dust, repeater or bulb lies within this many blocks (on every axis) of a redstone block or a lit torch. */
    public static final int QUIET = 3;

    /** The copper the machine may add to a chunk, over COPPER_PER_CHUNK: this at a region's edge, MACHINE_NEAR more at
     * the chamber. */
    public static final int MACHINE_COPPER = 16;
    public static final int MACHINE_NEAR = 56;

    private static final int[] UP = {0, 1, 0};

    /** Whether a block gives redstone power. */
    static boolean source(String b) {
        return b.contains("redstone_block") || b.contains("redstone_torch") || b.contains("redstone_wall_torch");
    }

    /** Whether a block changes when powered. */
    static boolean sensitive(String b) {
        return b.contains("redstone_wire") || b.contains("repeater") || b.contains("comparator") || b.contains("copper_bulb");
    }

    /** The ways along a plane: two axes square to d. */
    private static int[][] plane(int[] d) {
        if (d[1] != 0) return new int[][] {{1, 0, 0}, {0, 0, 1}};
        if (d[0] != 0) return new int[][] {{0, 0, 1}, {0, 1, 0}};
        return new int[][] {{1, 0, 0}, {0, 1, 0}};
    }

    /** Which of the wheel's sectors between its spokes u v lies in (8 in a wheel of radius 4 or more, else 4). */
    private static int sector(int u, int v, int rad) {
        double n = rad >= 4 ? 8.0 : 4.0;
        double a = Math.atan2(v, u) + Math.PI;
        return (int) Math.floor(a / (2.0 * Math.PI) * n);
    }

    /** A full copper block, waxed. */
    private static String copperBlock(int stage) {
        return stage == 0 ? "minecraft:waxed_copper_block" : copper("copper", stage, true);
    }

    private static int[] add(int[] a, int[] b, int k) {
        return new int[] {a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k};
    }

    private static boolean same(int[] a, int[] b) {
        return a[0] == b[0] && a[1] == b[1] && a[2] == b[2];
    }

    /** (Rust's {@code impl Pen { fn quiet }}) Whether a block may go at local p: a source with nothing sensitive within
     * QUIET of it, or the other way round. */
    static boolean quiet(Pen pen, int[] p, String b) {
        boolean src = source(b), sen = sensitive(b);
        if (!src && !sen) return true;
        for (int dy = -QUIET; dy <= QUIET; dy++)
            for (int dz = -QUIET; dz <= QUIET; dz++)
                for (int dx = -QUIET; dx <= QUIET; dx++) {
                    String n = pen.name(p[0] + dx, p[1] + dy, p[2] + dz);
                    if (n != null && (src && sensitive(n) || sen && source(n))) return false;
                }
        return true;
    }

    /** One copper surface: local p, the way to its air d, and its region k. */
    private record Ours(int[] p, int[] d, int k) {}

    private static double roll(long seed, int x0, int z0, long salt) {
        return hash3(seed, x0, (int) salt, z0, 0xD000 + salt);
    }

    /** The machine in a chunk of a copper region: run before the surfaces are dressed, so the gears have the copper
     * first. {@code surfaces} are {local x y z, the way to the air}. */
    static void machinery(Pen pen, List<Region> regions, long seed, List<int[][]> surfaces, Region.Strength strength) {
        int x0 = pen.chunk.x0, z0 = pen.chunk.z0;
        // the copper surfaces, well inside their region
        List<Ours> ours = new ArrayList<>();
        for (int[][] s : surfaces) {
            int[] p = s[0];
            int k = strength.k(p[0], p[1], p[2]);
            if (k < 0) continue;
            double w = strength.w(p[0], p[1], p[2]);
            if (regions.get(k).style == Region.Style.COPPER && w > 0.45) ours.add(new Ours(p, s[1], k));
        }
        if (ours.isEmpty()) return;
        Region r = regions.get(ours.get(0).k);
        double cx = x0 + 8.0, cz = z0 + 8.0;
        double near = 1.0 - Math.min(Math.hypot(cx - r.c[0], cz - r.c[1]) / r.r, 1.0);
        int stage = near > 0.6 ? 1 : near > 0.3 ? 2 : 3;
        double dens = 0.2 + 0.8 * near;
        pen.cap = Region.COPPER_PER_CHUNK + MACHINE_COPPER + (int) ((double) MACHINE_NEAR * near);
        // the candidates in a fixed shuffled order
        int m = ours.size();
        double[] keys = new double[m];
        Integer[] boxed = new Integer[m];
        for (int i = 0; i < m; i++) {
            int[] p = ours.get(i).p;
            keys[i] = hash3(seed, x0 + p[0], p[1], z0 + p[2], 0xD1);
            boxed[i] = i;
        }
        java.util.Arrays.sort(boxed, (a, b) -> Double.compare(keys[a], keys[b]));
        int[] order = new int[m];
        for (int i = 0; i < m; i++) order[i] = boxed[i];
        List<Ours> walls = new ArrayList<>();
        for (int i : order) if (ours.get(i).d[1] == 0) walls.add(ours.get(i));

        // steam vents first, a grate each: in a floor, on a ledge or at a wall's foot; up to three near the chamber,
        // one or none far out; every surface of the chunk is tried until they are placed
        int vents = (roll(seed, x0, z0, 6) < 0.3 + 0.7 * dens ? 1 : 0) + (roll(seed, x0, z0, 7) < near ? 1 : 0)
                + (roll(seed, x0, z0, 10) < near - 0.4 ? 1 : 0);
        int placed = 0;
        for (int oi = m - 1; oi >= 0; oi--) {
            if (placed >= vents) break;
            Ours o = ours.get(order[oi]);
            int[] p = o.p, d = o.d;
            // the floor block the vent takes: the surface itself on a floor, the floor in front of a wall's foot
            int[] f;
            if (same(d, UP)) f = p;
            else if (d[1] == 0) f = new int[] {p[0] + d[0], p[1] - 1, p[2] + d[2]};
            else continue;
            // near the chamber a vent has a chimney of grates over it, and a bed of magma round it
            double hv = hash3(seed, x0 + f[0], f[1], z0 + f[2], 0xDD);
            int chimney = near > 0.5 ? 1 + (hv < 0.45 ? 1 : 0) : (hv < 0.3 ? 1 : 0);
            if (vent(pen, f, stage, chimney, near > 0.3 || hv > 0.6)) placed++;
        }

        // gears: one in most chunks near the chamber, two at its door; one in five far out
        int gears = (roll(seed, x0, z0, 1) < 0.15 + 0.8 * near ? 1 : 0) + (roll(seed, x0, z0, 2) < near - 0.45 ? 1 : 0);
        placed = 0;
        for (int n = 0; n < m; n++) {
            if (placed >= gears || n > 160) break;
            Ours o = ours.get(order[n]);
            int[] p = o.p, d = o.d;
            int wx = x0 + p[0], wz = z0 + p[2];
            int rad = 3 + (hash3(seed, wx, p[1], wz, 0xD2) < 0.5 ? 1 : 0)
                    + (near > 0.55 && hash3(seed, wx, p[1], wz, 0xD3) < 0.35 ? 1 : 0);
            // on a floor the wheel stands, half sunk, open between its spokes; on a wall or a vault it is laid on the rock
            boolean done = same(d, UP) ? standing(pen, seed, p, wx, wz, rad, stage, false) : wheel(pen, seed, p, wx, wz, d, rad, stage, near > 0.4);
            if (done) placed++;
        }

        // slag streams in the floors, after the gears (which stand in them)
        List<int[]> floors = new ArrayList<>();
        for (int i : order) if (same(ours.get(i).d, UP)) floors.add(ours.get(i).p);
        Slag.streams(pen, seed, floors, near);

        // conduits up the walls
        int conduits = (roll(seed, x0, z0, 3) < 0.25 + 0.6 * dens ? 1 : 0) + (roll(seed, x0, z0, 4) < near - 0.3 ? 1 : 0);
        placed = 0;
        for (Ours o : walls) {
            if (placed >= conduits) break;
            if (conduit(pen, o.p, o.d, stage)) placed++;
        }

        // bulbs in the walls
        int bulbs = (int) Ops.round(dens * 3.0 * roll(seed, x0, z0, 5));
        placed = 0;
        for (int wi = 7; wi < walls.size(); wi++) {
            if (placed >= bulbs) break;
            Ours o = walls.get(wi);
            int x = o.p[0], y = o.p[1], z = o.p[2];
            if (!pen.vol.free(x + o.d[0], y, z + o.d[2]) || !pen.vol.free(x + o.d[0], y - 1, z + o.d[2])) continue;
            boolean lit = hash3(seed, x0 + x, y, z0 + z, 0xD4) < 0.7;
            String b = copper("copper_bulb", Math.min(stage, 2), true) + "[lit=" + lit + ",powered=false]";
            if (pen.quiet(new int[] {x, y, z}, b) && pen.vol.at(x, y, z) == Cell.SOLID && pen.put(x, y, z, b, Cell.OTHER)) placed++;
        }

        // redstone veins in the rock
        int cap = (int) (1.0 + 4.0 * dens);
        placed = 0;
        for (Ours o : ours) {
            if (placed >= cap) break;
            int x = o.p[0], y = o.p[1], z = o.p[2];
            double fx = x0 + x, fy = y, fz = z0 + z;
            if (Math.abs(noise3(r.seed ^ 0xD5, fx, fy * 1.3, fz, 9.0)) > 0.03 + 0.02 * near) continue;
            String b = "minecraft:redstone_block";
            if (pen.vol.at(x, y, z) == Cell.SOLID && pen.quiet(new int[] {x, y, z}, b) && pen.put(x, y, z, b, Cell.OTHER)) placed++;
        }

        // broken mechanisms on the floor
        int wrecks = (roll(seed, x0, z0, 8) < 0.15 + 0.7 * dens ? 1 : 0) + (roll(seed, x0, z0, 9) < near - 0.4 ? 1 : 0);
        placed = 0;
        for (int oi = 3; oi < m; oi++) {
            if (placed >= wrecks) break;
            Ours o = ours.get(order[oi]);
            if (!same(o.d, UP)) continue;
            int x = o.p[0], y = o.p[1], z = o.p[2];
            if (mechanism(pen, seed, x, y, z, x0 + x, z0 + z)) placed++;
        }
    }

    /** The block of a gear wheel of radius rad at u v from its hub, if any (null). */
    private static String disc(int u, int v, int rad, int stage, boolean panels, double turn) {
        double teeth = Ops.round(2.0 * Math.PI * (double) rad / 2.2);
        double rho = Math.sqrt((double) (u * u + v * v));
        double ang = Math.atan2(v, u) + turn;
        boolean tooth = Ops.remEuclid(ang * teeth / (2.0 * Math.PI), 1.0) < 0.5;
        boolean spoke = u == 0 || v == 0 || rad >= 4 && Math.abs(u) == Math.abs(v);
        if (rho < 0.8) {
            // every hub a lit bulb: the wheel shows in the dark
            return copper("copper_bulb", 1, true) + "[lit=true,powered=false]";
        } else if (rad >= 4 && rho < 1.6) {
            return copper("chiseled_copper", stage, true);
        } else if (rho <= (double) rad + 0.4 && rho > (double) rad - 0.8) {
            return copper("cut_copper", stage, true);
        } else if (rho <= (double) rad + 1.4 && rho > (double) rad + 0.4 && tooth) {
            return copper("cut_copper", stage, true);
        } else if (rho <= (double) rad - 0.8 && spoke) {
            return copperBlock(stage);
        } else if (panels && rho <= (double) rad - 0.8 && sector(u, v, rad) % 2 == 0) {
            return copper("copper_grate", stage, true) + "[waterlogged=false]";
        }
        return null;
    }

    private record Step(int[] q, String b) {}

    /** A gear wheel of radius rad standing on the floor at local p, half sunk in it, as if the cave grew round it. */
    private static boolean standing(Pen pen, long seed, int[] p, int wx, int wz, int rad, int stage, boolean panels) {
        stage = Math.min(stage, 1);
        int[] across = hash3(seed, wx, p[1], wz, 0xDC) < 0.5 ? new int[] {1, 0, 0} : new int[] {0, 0, 1};
        int[] hub = {p[0], p[1] + 1, p[2]};
        double turn = hash3(seed, wx, p[1], wz, 0xD6);
        List<Step> plan = new ArrayList<>();
        int upper = 0, free = 0, held = 0;
        for (int v = -rad - 1; v <= rad + 1; v++)
            for (int u = -rad - 1; u <= rad + 1; u++) {
                String block = disc(u, v, rad, stage, panels, turn);
                if (block == null) continue;
                int[] q = add(add(hub, across, u), UP, v);
                Cell here = pen.vol.at(q[0], q[1], q[2]);
                if (v >= 0) upper++;
                if (pen.vol.free(q[0], q[1], q[2])) {
                    free += v >= 0 ? 1 : 0;
                    plan.add(new Step(q, block));
                } else if (here == Cell.SOLID && !pen.vol.guardAt(q)) {
                    held++;
                } else if (v >= 0) {
                    // the upper half meets something that is neither air nor rock (or kept clear): no wheel here
                    return false;
                }
            }
        // lit bulbs in the upper rim too (three on a big wheel, one at the top of a small one)
        String bulb = copper("copper_bulb", 1, true) + "[lit=true,powered=false]";
        double[] angles = rad >= 4 ? new double[] {35.0, 90.0, 145.0} : new double[] {90.0};
        for (double a : angles) {
            int u = (int) Ops.round((double) rad * Math.cos(Math.toRadians(a)));
            int v = (int) Ops.round((double) rad * Math.sin(Math.toRadians(a)));
            int[] q = add(add(hub, across, u), UP, v);
            for (int k = 0; k < plan.size(); k++) {
                Step e = plan.get(k);
                if (same(e.q, q) && e.b.contains("cut_copper")) {
                    plan.set(k, new Step(e.q, bulb));
                    break;
                }
            }
        }
        // nearly all the upper half in the air, the hub in it, and the rock holding the rest
        if (free * 10 < upper * 9 || held < 4) return false;
        boolean hubIn = false;
        for (Step e : plan) hubIn |= same(e.q, hub);
        if (!hubIn) return false;
        for (Step e : plan) if (!pen.quiet(e.q, e.b)) return false;
        // and a block of air on either face of it, so it stands clear of the walls
        int[] face = {across[2], 0, across[0]};
        for (Step e : plan) {
            int[] q = e.q;
            if (q[1] <= hub[1]) continue;
            if (!pen.vol.air(q[0] + face[0], q[1], q[2] + face[2]) || !pen.vol.air(q[0] - face[0], q[1], q[2] - face[2])) return false;
        }
        for (Step e : plan) pen.put(e.q[0], e.q[1], e.q[2], e.b, Cell.OTHER);
        return true;
    }

    /** A gear wheel of radius rad laid on the rock face at local p, whose air is the way d. */
    private static boolean wheel(Pen pen, long seed, int[] p, int wx, int wz, int[] d, int rad, int stage, boolean panels) {
        // a wheel keeps the bright copper wherever it is (weathered green is lost against the tuff)
        stage = Math.min(stage, 1);
        int[][] axes = plane(d);
        int[] uAx = axes[0], vAx = axes[1];
        List<Step> plan = new ArrayList<>();
        int cells = 0, fit = 0;
        double turn = hash3(seed, wx, p[1], wz, 0xD6);
        for (int v = -rad - 1; v <= rad + 1; v++)
            for (int u = -rad - 1; u <= rad + 1; u++) {
                String block = disc(u, v, rad, stage, panels, turn);
                if (block == null) continue;
                cells++;
                // laid on the rock's face: from two blocks out in the air back to the first solid block, three in at most
                int[] start = add(add(add(p, uAx, u), vAx, v), d, 2);
                for (int k = 0; k < 6; k++) {
                    int[] q = add(start, d, -k);
                    Cell c = pen.vol.at(q[0], q[1], q[2]);
                    if (c == Cell.AIR && k < 5) continue;
                    if (c == Cell.SOLID && k >= 1 && !pen.vol.guardAt(q)) {
                        plan.add(new Step(q, block));
                        fit++;
                    }
                    break;
                }
            }
        if (cells == 0 || fit * 10 < cells * 8) return false;
        for (Step e : plan) if (!pen.quiet(e.q, e.b)) return false;
        for (Step e : plan) pen.put(e.q[0], e.q[1], e.q[2], e.b, Cell.OTHER);
        return true;
    }

    /** A conduit up the wall at local p (the wall's air the way d): lightning rods from the floor to the vault in the
     * air against the wall, a grate collar every fourth block. Only where the air there runs 4 to 14 high. */
    private static boolean conduit(Pen pen, int[] p, int[] d, int stage) {
        int x = p[0] + d[0], z = p[2] + d[2];
        int lo = p[1];
        while (pen.vol.free(x, lo - 1, z)) lo--;
        int hi = p[1];
        while (pen.vol.free(x, hi + 1, z)) hi++;
        int h = hi - lo + 1;
        if (!pen.vol.free(x, p[1], z) || h < 4 || h > 14 || pen.vol.at(x, lo - 1, z) != Cell.SOLID || pen.vol.at(x, hi + 1, z) != Cell.SOLID)
            return false;
        // the wall behind it all the way up
        for (int y = lo; y <= hi; y++) if (pen.vol.at(p[0], y, p[2]) != Cell.SOLID) return false;
        String rod = "minecraft:waxed_" + Deep.STAGES[stage] + "lightning_rod[facing=up,powered=false,waterlogged=false]";
        String grate = copper("copper_grate", stage, true) + "[waterlogged=false]";
        for (int y = lo; y <= hi; y++) pen.put(x, y, z, (y - lo) % 4 == 2 ? grate : rod, Cell.OTHER);
        return true;
    }

    /** A steam vent at the floor block f (local): an aged grate there, a magma block under it, two blocks of air over
     * it; the floor round it levelled into a small pad. */
    private static boolean vent(Pen pen, int[] f, int stage, int chimney, boolean bed) {
        int x = f[0], y = f[1], z = f[2];
        if (pen.vol.at(x, y, z) != Cell.SOLID || pen.vol.guardAt(x, y, z) || pen.vol.at(x, y - 1, z) != Cell.SOLID || pen.vol.guardAt(x, y - 1, z))
            return false;
        if (pen.vol.headroom(x, y + 1, z) < 2) return false;
        int solid = 0;
        List<int[]> fill = new ArrayList<>();
        for (int[] s : Region.SIX) {
            if (s[1] != 0) continue;
            int sx = x + s[0], sz = z + s[2];
            Cell c = pen.vol.at(sx, y, sz);
            if (c == Cell.SOLID) solid++;
            else if (c == Cell.AIR) {
                if (pen.vol.at(sx, y - 1, sz) == Cell.SOLID && !pen.vol.guardAt(sx, y, sz)) {
                    fill.add(new int[] {sx, y, sz});
                    solid++;
                }
            } else return false;
        }
        if (solid < 2) return false;
        String grate = copper("copper_grate", Math.max(stage, 1), true) + "[waterlogged=false]";
        if (!pen.put(x, y - 1, z, "minecraft:magma_block", Cell.OTHER)) return false;
        if (!pen.put(x, y, z, grate, Cell.OTHER)) {
            pen.put(x, y - 1, z, "minecraft:tuff", Cell.SOLID);
            return false;
        }
        for (int[] q : fill) pen.put(q[0], q[1], q[2], "minecraft:polished_tuff", Cell.SOLID);
        // a chimney: more grates over it, where the air over it is tall enough to leave two blocks over the top
        int room = pen.vol.headroom(x, y + 1, z);
        for (int k = 1; k <= chimney; k++)
            if (room < k + 2 || !pen.vol.free(x, y + k, z) || !pen.put(x, y + k, z, grate, Cell.OTHER)) break;
        // a bed of magma: the floor beside it, glowing
        if (bed)
            for (int[] s : Region.SIX) {
                if (s[1] != 0) continue;
                int sx = x + s[0], sz = z + s[2];
                if (pen.vol.at(sx, y, sz) == Cell.SOLID && !pen.vol.guardAt(sx, y, sz) && pen.vol.air(sx, y + 1, sz))
                    pen.put(sx, y, sz, "minecraft:magma_block", Cell.OTHER);
            }
        return true;
    }

    /** A broken mechanism on the floor at local p: a run of dust along the floor ending in a repeater, or a lone lit
     * redstone torch. */
    private static boolean mechanism(Pen pen, long seed, int x, int y, int z, int wx, int wz) {
        if (hash3(seed, wx, y, wz, 0xD7) < 0.12) {
            String b = "minecraft:redstone_torch[lit=true]";
            return pen.vol.free(x, y + 1, z) && pen.quiet(new int[] {x, y + 1, z}, b) && pen.grow(x, y + 1, z, b);
        }
        boolean alongX = hash3(seed, wx, y, wz, 0xD8) < 0.5;
        int[] step = alongX ? new int[] {1, 0, 0} : new int[] {0, 0, 1};
        int len = 1 + (int) (hash3(seed, wx, y, wz, 0xD9) * 4.0);
        // each cell the air over the floor, a block up or down from the last at most
        List<int[]> cells = new ArrayList<>();
        cells.add(new int[] {x, y + 1, z});
        if (!onFloor(pen, cells.get(0))) return false;
        for (int s = 0; s < len; s++) {
            int[] last = cells.get(cells.size() - 1);
            int[] next = add(last, step, 1);
            int[] c = null;
            for (int dy : new int[] {0, 1, -1}) {
                int[] t = {next[0], next[1] + dy, next[2]};
                if (onFloor(pen, t)) {
                    c = t;
                    break;
                }
            }
            if (c == null) return false;
            // over a step the dust needs the air over the lower of the two
            if (c[1] > last[1] && !pen.vol.air(last[0], last[1] + 1, last[2]) || c[1] < last[1] && !pen.vol.air(c[0], c[1] + 1, c[2])) return false;
            cells.add(c);
        }
        int n = cells.size();
        if (cells.get(n - 1)[1] != cells.get(n - 2)[1]) return false;
        String e = alongX ? "side" : "none", ns = alongX ? "none" : "side";
        String dust = "minecraft:redstone_wire[east=" + e + ",north=" + ns + ",power=0,south=" + ns + ",west=" + e + "]";
        String rep = "minecraft:repeater[delay=" + (1 + (int) (hash3(seed, wx, y, wz, 0xDA) * 4.0)) + ",facing=" + (alongX ? "west" : "north")
                + ",locked=false,powered=false]";
        List<Step> plan = new ArrayList<>();
        for (int k = 0; k < n; k++) plan.add(new Step(cells.get(k), k == len ? rep : dust));
        for (Step s : plan) if (!pen.quiet(s.q, s.b)) return false;
        for (Step s : plan) {
            int[] c = s.q;
            // a gap or two where the dust has worn away
            if (s.b.equals(dust) && hash3(seed, wx + c[0] - x, c[1], wz + c[2] - z, 0xDB) < 0.15) continue;
            pen.grow(c[0], c[1], c[2], s.b);
        }
        return true;
    }

    private static boolean onFloor(Pen pen, int[] c) {
        return pen.vol.free(c[0], c[1], c[2]) && pen.vol.at(c[0], c[1] - 1, c[2]) == Cell.SOLID;
    }
}
