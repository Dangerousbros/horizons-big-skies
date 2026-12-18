package horizons.bigskies;

import horizons.bigskies.world.ColumnBlocks;
import horizons.bigskies.world.Heightmap;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.Iterator;
import java.util.List;
import java.util.Map;

/**
 * Waterfalls round the player, found in the world's own blocks (skies/mod/src/falls.rs): water coming down ten blocks
 * or more, straight through open air or stepping down a slope (a spring on a hillside cascading from ledge to ledge),
 * steeply enough not to be a stream. Vanilla's falls and a generator's alike. The shader draws mist and a spray
 * rainbow at the foot; the mod adds spray, mist and bubbles as particles. Both scale with the fall: a ten-block
 * trickle gets a wisp, a wide fall forty blocks high a cloud.
 *
 * <p>The world round the player is read in tiles of 32 x 32 columns, one a tick, nearest first, from the ocean floor
 * heightmap (which looks through water) up: a fall's column is water from the pool's bed up to its lip.
 */
public final class Falls {
    public static final int TAG = 0x5_FA11;
    static final int TILE = 32;
    /** Tiles each way from the player's: 9 x 9, about 144 blocks round. */
    static final int REACH = 4;
    /** Blocks read in each column: from 2 under its height (the pool's bed) to 62 over. */
    static final int BELOW = 2;
    static final int ABOVE = 62;
    /** The least drop that makes a waterfall, blocks. */
    public static final int MIN_DROP = 10;
    /** Falls handed to the shader, the nearest. */
    public static final int MAX = 8;
    /** Words a fall takes in the shader's data, after a count and three spare words. */
    public static final int FALL_WORDS = 8;
    public static final int WORDS = 4 + MAX * FALL_WORDS;

    /**
     * A fall: the plunge point (the middle of the falling water, on the pool's surface, the top of its blocks), the
     * blocks from the lip to the pool, and the falling columns. Mutable, as Rust's merges add to it.
     */
    public static final class Fall {
        public float x, z, pool, drop, width;

        public Fall(float x, float z, float pool, float drop, float width) {
            this.x = x;
            this.z = z;
            this.pool = pool;
            this.drop = drop;
            this.width = width;
        }

        Fall copy() {
            return new Fall(x, z, pool, drop, width);
        }
    }

    /** A column read the falls want (world::read_columns). */
    public record Ask(int tag, int[] columns, Heightmap heightmap, int below, int above) {}

    private enum B { WATER, AIR, SOLID }

    private final Map<Long, List<Fall>> tiles = new HashMap<>();
    /** The tile asked for, and the tick. */
    private long askedTile;
    private long askedAt = -1;
    private int next;
    private final List<int[]> order = new ArrayList<>();
    /** The nearest falls, as the shader has them. */
    public List<Fall> near = new ArrayList<>();

    private static long key(int i, int j) {
        return ((long) i << 32) | (j & 0xffffffffL);
    }

    /**
     * One step a tick: takes in an answer, asks for the next tile ({@code ask} gets the read, or none), and keeps the
     * nearest falls current. True when the nearest falls moved.
     */
    public boolean step(List<ColumnBlocks> answers, double px, double py, double pz, long tick, java.util.function.Consumer<Ask> ask) {
        if (order.isEmpty()) {
            for (int j = -REACH; j <= REACH; j++) {
                for (int i = -REACH; i <= REACH; i++) {
                    order.add(new int[]{i, j});
                }
            }
            // (a stable sort, as Rust's sort_by_key)
            order.sort(Comparator.comparingInt(o -> o[0] * o[0] + o[1] * o[1]));
        }
        int hi = Math.floorDiv((int) Math.floor(px), TILE), hj = Math.floorDiv((int) Math.floor(pz), TILE);
        boolean changed = false;
        for (ColumnBlocks ans : answers) {
            if (ans.tag() != TAG || askedAt < 0) {
                continue;
            }
            long tile = askedTile;
            askedAt = -1;
            List<Fall> found = readTile((int) (tile >> 32), (int) tile, ans);
            List<Fall> old = tiles.put(tile, found);
            if (old == null) {
                old = List.of();
            }
            boolean diff = old.size() != found.size();
            for (int k = 0; !diff && k < old.size(); k++) {
                Fall a = old.get(k), b = found.get(k);
                diff = Math.abs(a.x - b.x) + Math.abs(a.z - b.z) + Math.abs(a.pool - b.pool) > 0.1f;
            }
            changed |= diff;
        }
        if (askedAt >= 0 && tick - askedAt > 40) {
            // never answered
            askedAt = -1;
        }
        if (askedAt < 0) {
            int[] d = order.get(next % order.size());
            next = (next + 1) % order.size();
            int ti = hi + d[0], tj = hj + d[1];
            int w = TILE + 2;
            int[] cols = new int[w * w * 2];
            int c = 0;
            for (int j = 0; j < w; j++) {
                for (int i = 0; i < w; i++) {
                    cols[c++] = ti * TILE + i - 1;
                    cols[c++] = tj * TILE + j - 1;
                }
            }
            ask.accept(new Ask(TAG, cols, Heightmap.OCEAN_FLOOR, BELOW, ABOVE));
            askedTile = key(ti, tj);
            askedAt = tick;
        }
        int before = tiles.size();
        for (Iterator<Long> it = tiles.keySet().iterator(); it.hasNext(); ) {
            long t = it.next();
            int ti = (int) (t >> 32), tj = (int) t;
            if (!(Math.abs(ti - hi) <= REACH + 1 && Math.abs(tj - hj) <= REACH + 1)) {
                it.remove();
            }
        }
        changed |= before != tiles.size();
        if (changed || tick % 20 == 0) {
            List<Fall> all = new ArrayList<>();
            // (Rust's HashMap order is arbitrary too; the sort by distance below decides)
            for (List<Fall> v : tiles.values()) {
                for (Fall f : v) {
                    all.add(f.copy());
                }
            }
            all.sort(Comparator.comparingDouble(f -> {
                double dx = f.x - px, dy = f.pool - py, dz = f.z - pz;
                return dx * dx + dy * dy + dz * dz;
            }));
            // a fall across a tile's edge is found in both halves: one mist
            List<Fall> nearNow = new ArrayList<>();
            for (Fall f : all) {
                Fall g = null;
                for (Fall h : nearNow) {
                    if (Math.max(Math.abs(h.x - f.x), Math.abs(h.z - f.z)) < 3.5f && Math.abs(h.pool - f.pool) < 2.5f) {
                        g = h;
                        break;
                    }
                }
                if (g != null) {
                    float n = g.width + f.width;
                    g.x = (g.x * g.width + f.x * f.width) / n;
                    g.z = (g.z * g.width + f.z * f.width) / n;
                    g.drop = Math.max(g.drop, f.drop);
                    g.width = n;
                } else if (nearNow.size() < MAX) {
                    nearNow.add(f);
                }
            }
            boolean moved = nearNow.size() != near.size();
            for (int k = 0; !moved && k < near.size(); k++) {
                Fall a = nearNow.get(k), b = near.get(k);
                moved = Math.abs(a.x - b.x) + Math.abs(a.z - b.z) + Math.abs(a.width - b.width) > 0.05f;
            }
            near = nearNow;
            return moved;
        }
        return false;
    }

    /** The falls for the shader: a count, three spare words, then for each its plunge point x, pool y, z, the drop, the width, the mist's strength and a seed. */
    public void write(int[] out, int at) {
        writeWith(List.of(), null, out, at);
    }

    /**
     * As {@link #write}, with {@code more} falls from elsewhere (the map's, land.rs) beside the ones found in the blocks:
     * those not already found (no found fall within 16 blocks), and the nearest of all to {@code player} (x, z; or
     * null) go to the shader. Writes {@link #WORDS} words of {@code out} from {@code at}.
     */
    public void writeWith(List<Fall> more, double[] player, int[] out, int at) {
        java.util.Arrays.fill(out, at, at + WORDS, 0);
        List<Fall> all = new ArrayList<>(near);
        for (Fall m : more) {
            boolean found = false;
            for (Fall f : near) {
                if ((float) Math.hypot(f.x - m.x, f.z - m.z) < 16.0f) {
                    found = true;
                    break;
                }
            }
            if (!found) {
                all.add(m);
            }
        }
        if (player != null) {
            double ppx = player[0], ppz = player[1];
            // (powi(2) is a plain square)
            all.sort(Comparator.comparingDouble(f -> (f.x - ppx) * (f.x - ppx) + (f.z - ppz) * (f.z - ppz)));
        }
        int n = Math.min(all.size(), MAX);
        out[at] = n;
        for (int k = 0; k < n; k++) {
            Fall f = all.get(k);
            float power = power(f);
            int seed = Integer.remainderUnsigned(((int) Math.floor(f.x) * 73_856_093) ^ ((int) Math.floor(f.z) * 19_349_663), 1000);
            float[] v = {f.x, f.pool, f.z, f.drop, f.width, power, seed, 0.0f};
            for (int i = 0; i < v.length; i++) {
                out[at + 4 + k * FALL_WORDS + i] = Float.floatToRawIntBits(v[i]);
            }
        }
    }

    /** A particle near a pool (the commands Rust sends: {@code particle <name> x y z dx dy dz speed count}). */
    public record Particle(String name, double x, double y, double z, double dx, double dy, double dz, double speed, int count) {
        /** The command as Rust writes it: the place and spread to two places, the fixed dy and speed as written there. */
        public String command() {
            return "particle minecraft:" + name + " " + Skies.fixed(x, 2) + " " + Skies.fixed(y, 2) + " " + Skies.fixed(z, 2) + " "
                    + Skies.fixed(dx, 2) + " " + Skies.display(dy) + " " + Skies.fixed(dz, 2) + " " + Skies.display(speed) + " "
                    + Integer.toUnsignedString(count);
        }
    }

    /** Spray, mist and bubbles at the pools near enough to see them (particles are sent within 32 blocks). */
    public List<Particle> particles(double px, double py, double pz, long tick) {
        List<Particle> out = new ArrayList<>();
        for (int k = 0; k < near.size(); k++) {
            Fall f = near.get(k);
            double dx = f.x - px, dy = f.pool - py, dz = f.z - pz;
            if (dx * dx + dy * dy + dz * dz > 32.0 * 32.0 || (tick + k) % 4 != 0) {
                continue;
            }
            float x = f.x, y = f.pool, z = f.z;
            float r = 0.5f + 0.35f * Math.min(f.width, 8.0f);
            float big = power(f);
            if (big > 0.25f) {
                out.add(new Particle("cloud", x, y + 0.8f, z, r + 0.8f, 0.5, r + 0.8f, 0.02, count(f, 1.0f + 3.0f * big)));
            }
            out.add(new Particle("splash", x, y + 0.15f, z, r, 0.1, r, 0.2, count(f, 8.0f + 10.0f * big)));
            out.add(new Particle("bubble", x, y - 0.9f, z, r, 0.4, r, 0.05, count(f, 4.0f)));
            out.add(new Particle("bubble_pop", x, y + 0.05f, z, r + 0.6f, 0, r + 0.6f, 0, count(f, 3.0f)));
        }
        return out;
    }

    /** Rust's {@code (a * ..).round().max(1.0) as u32}: halves away from zero, then saturating to u32 (as an int's bits). */
    private static int count(Fall f, float a) {
        float v = roundF(a * (0.6f + 0.4f * Math.min(f.width, 6.0f) / 3.0f));
        v = Float.isNaN(v) ? 1.0f : Math.max(v, 1.0f);
        return v >= 4294967296.0f ? -1 : (int) (long) v;
    }

    /** Rust's {@code f32::round}: halves away from zero (the fraction taken off exactly; Math.round adds 0.5 in float). */
    static float roundF(float v) {
        float a = Math.abs(v);
        float t = (float) Math.floor(a);
        if (a - t >= 0.5f) {
            t += 1.0f;
        }
        return Math.copySign(t, v);
    }

    /** How much spray a fall throws up, 0..1: a trickle ten blocks high little, a wide fall forty or more high all of it. */
    static float power(Fall f) {
        float c = (f.drop - 6.0f) / 40.0f;
        c = c < 0.0f ? 0.0f : c > 1.0f ? 1.0f : c;
        float height = (float) Math.pow(c, 1.2f);
        float size = Math.min(f.width / 6.0f, 1.0f);
        return Math.max(height * (0.25f + 0.75f * size), 0.03f);
    }

    /** The falls in one tile's answer. Its columns are the tile's and a ring round it, 34 x 34, rows of x. */
    static List<Fall> readTile(int ti, int tj, ColumnBlocks ans) {
        int w = TILE + 2;
        int n = BELOW + ABOVE;
        if (ans.bases().length != w * w || ans.blocks().length != w * w * n) {
            return new ArrayList<>();
        }
        B[] kind = new B[ans.palette().size()];
        for (int i = 0; i < kind.length; i++) {
            String s = ans.palette().get(i);
            kind[i] = s.equals("minecraft:water") || s.equals("minecraft:bubble_column") ? B.WATER : s.endsWith("air") ? B.AIR : B.SOLID;
        }
        Tile t = new Tile(ans, kind, w, n);
        List<int[]> cols = t.cascades(ti, tj);
        // the falling columns side by side, one fall
        List<Fall> falls = new ArrayList<>();
        List<int[]> counts = new ArrayList<>();
        for (int[] c : cols) {
            int x = c[0], z = c[1], pool = c[2], top = c[3];
            float fx = x + 0.5f, fz = z + 0.5f;
            float surface = pool + 1.0f;
            int found = -1;
            for (int k = 0; k < falls.size(); k++) {
                Fall f = falls.get(k);
                float r = 1.5f + (float) Math.sqrt(counts.get(k)[0]);
                if (Math.max(Math.abs(f.x - fx), Math.abs(f.z - fz)) <= r && Math.abs(f.pool - surface) <= 2.0f) {
                    found = k;
                    break;
                }
            }
            if (found >= 0) {
                Fall f = falls.get(found);
                int nn = ++counts.get(found)[0];
                float k = nn;
                f.x += (fx - f.x) / k;
                f.z += (fz - f.z) / k;
                f.pool = Math.max(f.pool, surface);
                f.drop = Math.max(f.drop, top - pool);
                f.width = k;
            } else {
                falls.add(new Fall(fx, fz, surface, top - pool, 1.0f));
                counts.add(new int[]{1});
            }
        }
        return falls;
    }

    /** One tile's answer, read as water, air and solid. */
    private static final class Tile {
        final ColumnBlocks ans;
        final B[] kind;
        final int w, n;
        final Integer[] lo;

        Tile(ColumnBlocks ans, B[] kind, int w, int n) {
            this.ans = ans;
            this.kind = kind;
            this.w = w;
            this.n = n;
            lo = new Integer[ans.bases().length];
            for (int k = 0; k < lo.length; k++) {
                lo[k] = ans.bases()[k] == null ? null : ans.bases()[k] - BELOW;
            }
        }

        B at(int k, int y) {
            Integer base = ans.bases()[k];
            if (base == null) {
                return B.SOLID;
            }
            int l = base - BELOW;
            if (y < l || y >= l + n) {
                // (unread: a deep neighbour's water may go on up past what was read of it, so never open air)
                return B.SOLID;
            }
            int b = ans.blocks()[k * n + (y - l)];
            return b >= 0 && b < kind.length ? kind[b] : B.SOLID;
        }

        int cell(int k, int y) {
            Integer l = lo[k];
            if (l == null || y < l || y >= l + n) {
                return -1;
            }
            return k * n + (y - l);
        }

        boolean water(int k, int y) {
            return at(k, y) == B.WATER;
        }

        boolean open(int k, int y) {
            if (!water(k, y)) {
                return false;
            }
            int i = k % w, j = k / w;
            return at(k, y + 1) == B.AIR || (i > 0 && at(k - 1, y) == B.AIR) || (i + 1 < w && at(k + 1, y) == B.AIR)
                    || (j > 0 && at(k - w, y) == B.AIR) || (j + 1 < w && at(k + w, y) == B.AIR);
        }

        /** Water covered over on a step (walled in, more water falling onto it) still carries the flow on: it joins a body but is not counted in it. */
        boolean link(int k, int y) {
            return open(k, y) || (water(k, y) && !water(k, y - 1) && open(k, y + 1));
        }

        /**
         * The plunge columns of the water coming down in a tile: (x, z, the surface it lands on, the top it falls
         * from). Water open to the air is gathered into connected bodies; a body that comes down MIN_DROP or more,
         * steeply (no further across than half again its drop, leaving out the water lying over more water: pools
         * and rivers), is a fall; its foot is where water lands at its lowest level from straight above or from a
         * step beside.
         */
        List<int[]> cascades(int ti, int tj) {
            boolean[] seen = new boolean[w * w * n];
            List<int[]> out = new ArrayList<>();
            for (int k0 = 0; k0 < w * w; k0++) {
                Integer l0 = lo[k0];
                if (l0 == null) {
                    continue;
                }
                for (int y0 = l0; y0 < l0 + n; y0++) {
                    int c0 = cell(k0, y0);
                    if (c0 < 0 || seen[c0] || !open(k0, y0)) {
                        continue;
                    }
                    // one body, flooded through open water
                    seen[c0] = true;
                    List<int[]> body = new ArrayList<>();
                    body.add(new int[]{k0, y0});
                    for (int q = 0; q < body.size(); q++) {
                        int k = body.get(q)[0], y = body.get(q)[1];
                        int i = k % w, j = k / w;
                        List<int[]> nearBy = new ArrayList<>(6);
                        nearBy.add(new int[]{k, y + 1});
                        nearBy.add(new int[]{k, y - 1});
                        if (i > 0) nearBy.add(new int[]{k - 1, y});
                        if (i + 1 < w) nearBy.add(new int[]{k + 1, y});
                        if (j > 0) nearBy.add(new int[]{k - w, y});
                        if (j + 1 < w) nearBy.add(new int[]{k + w, y});
                        for (int[] nb : nearBy) {
                            int c = cell(nb[0], nb[1]);
                            if (c >= 0 && !seen[c] && link(nb[0], nb[1])) {
                                seen[c] = true;
                                body.add(nb);
                            }
                        }
                    }
                    body.removeIf(b -> !open(b[0], b[1]));
                    int top = 0, foot = 0;
                    if (!body.isEmpty()) {
                        top = Integer.MIN_VALUE;
                        foot = Integer.MAX_VALUE;
                        for (int[] b : body) {
                            top = Math.max(top, b[1]);
                            foot = Math.min(foot, b[1]);
                        }
                    }
                    if (top - foot < MIN_DROP) {
                        continue;
                    }
                    // steep: the moving water (not lying over more water) spans little ground for its drop
                    int i0 = w, i1 = 0, j0 = w, j1 = 0;
                    for (int[] b : body) {
                        if (water(b[0], b[1] - 1)) {
                            continue;
                        }
                        int i = b[0] % w, j = b[0] / w;
                        i0 = Math.min(i0, i);
                        i1 = Math.max(i1, i);
                        j0 = Math.min(j0, j);
                        j1 = Math.max(j1, j);
                    }
                    int across = Math.max(Math.max(i1 - i0, 0), Math.max(j1 - j0, 0));
                    if (across * 2 > (top - foot) * 3) {
                        continue;
                    }
                    // the foot: water at the lowest level (or one above it) fed from straight above or from a step beside
                    for (int[] b : body) {
                        int k = b[0], y = b[1];
                        if (y > foot + 1) {
                            continue;
                        }
                        int i = k % w, j = k / w;
                        if (i == 0 || j == 0 || i + 1 == w || j + 1 == w) {
                            continue;
                        }
                        boolean fed = water(k, y + 1);
                        for (int s : new int[]{k - 1, k + 1, k - w, k + w}) {
                            fed |= water(s, y + 1) && open(s, y + 1);
                        }
                        int x = ti * TILE + i - 1, z = tj * TILE + j - 1;
                        boolean dup = false;
                        for (int[] c : out) {
                            dup |= c[0] == x && c[1] == z;
                        }
                        if (fed && !dup) {
                            out.add(new int[]{x, z, foot, top});
                        }
                    }
                }
            }
            return out;
        }
    }
}
