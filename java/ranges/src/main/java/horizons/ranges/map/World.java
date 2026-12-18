package horizons.ranges.map;

import static horizons.ranges.map.Ops.fbm;
import static horizons.ranges.map.Ops.smooth;
import static horizons.ranges.map.Tile.CELL;
import static horizons.ranges.map.Tile.N;
import static horizons.ranges.map.Tile.SIZE;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicReferenceArray;

/**
 * The map of one world seed (port of mod.rs `World`): tiles built once on first use and shared by every thread, the
 * read-only tile list for the pack's reader, and the per-column read ({@link #column}, Rust's full {@code column()}
 * with the landforms; {@link #baseAtMap} without them).
 */
public final class World {
    // ---- mod.rs constants ------------------------------------------------------------------------------------------
    static final double EDGE = 300.0, BLEND = 500.0, EDGE_DEPTH = 26.0, WARP = 28.0, WARP_PERIOD = 600.0;
    static final double HUMMOCK_PERIOD = 14.0, HUMMOCK0 = 3.5, HUMMOCK1 = 5.5, KNOLL_PERIOD = 60.0, KNOLL0 = 4.0,
            KNOLL1 = 22.0, KNOLL_HOLLOW = 0.35;
    static final double SHORE_KIND0 = 380.0;
    static final double[] SHORE_KIND1 = {-0.3, -0.12, 0.25}, SHORE_KIND2 = {-0.6, 0.4, 0.55};
    static final double SHORE_WARM0 = -0.35, SHORE_WARM1 = 0.2;
    static final double BOULDERS0 = 2.5, BOULDERS1 = 5.0;
    static final double ROUGH0 = 0.3, ROUGH1 = 1.5, ROUGH2 = 1100.0;
    static final double DETAIL_DOWN = 0.4;
    static final double PLAINS0 = 1100.0, PLAINS1 = 1.0, PLAINS2 = 0.9, PLAINS3A = -0.4, PLAINS3B = -0.1,
            PLAINS4A = 40.0, PLAINS4B = 90.0, PLAINS5A = 50.0, PLAINS5B = 150.0, PLAINS6 = 0.2;
    static final double PLAINS_DROP = 20.0, PLAINS_FAN = 0.3;
    static final double PLAIN_FLOOR0 = 16.0, PLAIN_FLOOR1 = 0.03, PLAIN_FLOOR2 = 0.02;
    static final double COAST0 = 11.0, COAST1 = 110.0, COAST2 = 26.0;
    static final double CLIFF0 = 8.0, CLIFF1 = 26.0, CLIFF_EDGE = 0.3, CLIFF_FOOT = 3.5;
    static final double CLIFF_DEPTH0 = 14.0, CLIFF_DEPTH1 = 40.0, CLIFF_BACK0 = 48.0, CLIFF_BACK1 = 1.5;
    static final double CLIFFED0 = -0.3, CLIFFED1 = 0.0;
    static final double CLIFF_RELIEF0 = 10.0, CLIFF_RELIEF1 = 30.0, CLIFF_RELIEF2 = 48.0, CLIFF_RELIEF3 = 18.0;
    static final double BEACH0 = 6.0, BEACH1 = 0.3, BEACH2 = 2.5, BEACH3 = 3.0, BEACH_IN0 = 10.0, BEACH_IN1 = 26.0;
    static final double DEEP_SEA0 = -14.0, DEEP_SEA1 = 500.0, DEEP_SEA2 = -0.2, DEEP_SEA3 = 0.75;
    static final double DUNES0 = 5.5, DUNES1 = 12.0, D0 = 5.0, D1 = 12.0, D2 = 24.0, D3 = 38.0;
    static final double MOUTH_CLEAR0 = 4.0, MOUTH_CLEAR1 = 24.0;
    static final float BAR0 = 3.0f;
    static final double BAR1 = 2.5, BAR2 = 0.35;
    static final double STRATA_UP = 0.25, STRATA_DOWN = 0.95;
    static final double BANK_HOLD0 = 4.0, BANK_HOLD1 = 14.0, BANK_HOLD2 = 0.7;
    static final double CAP0 = 232.0, CAP1 = 314.0;
    static final double HOLD0 = 6.0, HOLD1 = 0.8, HOLD_FLAT = 2.5;
    static final double UPLIFT0 = 0.3, UPLIFT1 = 20.0;
    static final double SIDE0 = 1.6, SIDE1 = 4.0, SIDE2 = 36.0;
    /** Tidal inlets: how far past a mouth's last piece its channel is cut on, how far out past its half width, its floor. */
    static final double INLET0 = 48.0, INLET1 = 1.5, INLET2 = 61.0;
    static final double INLET_BANK = 1.0;
    static final double INLET_LOW0 = 64.5, INLET_LOW1 = 68.0;
    static final double COVE0 = -0.3, COVE1 = 0.05;
    /** Slot gorges: the least and most height of their sheer sides, the noise's period, the noise over which a slot. */
    static final double GORGE0 = 6.0, GORGE1 = 16.0, GORGE2 = 420.0, GORGE3 = 0.15;
    static final double SOFT = 6.0;
    static final float CURRENT_EDGE = 0.6f;
    /** No water, as a level. */
    public static final float DRY = Column.DRY;
    public static final int GRAVEL = 3, SAND = 4, CLAY = 5, MUD = 6, STONE = 7, DIRT = 8, COARSE_DIRT = 9;
    static final int SHORE_SAND = 0, SHORE_SHINGLE = 1, SHORE_BOULDERS = 2, SHORE_ROCKY = 3, SHORE_COVE = 4;

    /** The kinds of shore (mod.rs `Shore`); {@link #shoreKind} gives the ordinal's int as before. */
    public enum Shore { SAND, SHINGLE, BOULDERS, ROCKY, COVE }

    private final long seed;
    private final ConcurrentHashMap<Long, Holder> tiles = new ConcurrentHashMap<>();
    private volatile double[] home;
    /**
     * The tiles built, each put in the first free slot once built (never taken out), for the threads reading only to
     * find without a lock (mod.rs `built`).
     */
    private final AtomicReferenceArray<Built> built = new AtomicReferenceArray<>(BUILT_SLOTS);

    /** How many built tiles the reading threads can find. */
    static final int BUILT_SLOTS = 1024;

    private record Built(int tx, int tz, Tile tile) {}

    /** A tile cell: built once by the first thread to ask; the others wait for it (as Rust's OnceLock). */
    private static final class Holder {
        private volatile Tile tile;
    }

    private static final ConcurrentHashMap<Long, World> WORLDS = new ConcurrentHashMap<>();

    /** The continents of a world seed (one map a seed, kept while the program runs: mod.rs `world`). */
    public static World of(long seed) {
        return WORLDS.computeIfAbsent(seed, World::new);
    }

    /** The map of a seed let go (mod.rs `forget`): for tests that go through many seeds. */
    public static void forget(long seed) {
        WORLDS.remove(seed);
    }

    public World(long seed) {
        this.seed = seed;
    }

    public long seed() {
        return seed;
    }

    // ---- reading only what is built (mod.rs; the pack's reader, senses.rs) ------------------------------------------
    //
    // The other mods read the map on a thread of their own. That thread builds no tile and waits for none, and reads
    // only the tiles worldgen has built: on a thread marked readOnly, tile() hands back a tile only if it is built
    // (null otherwise, which every caller takes as "no map here") and counts each miss. Such a thread takes no lock of
    // the map's: it finds the built tiles in the `built` list, read without a lock.

    /** How far round a column every tile must be built before {@link #readIfBuilt} reads there (mod.rs). */
    public static final double READ_MARGIN = 1024.0;
    private static final ThreadLocal<boolean[]> READ_ONLY = ThreadLocal.withInitial(() -> new boolean[1]);
    private static final ThreadLocal<long[]> MISSES = ThreadLocal.withInitial(() -> new long[1]);

    private record SeenKey(long seed, int tx, int tz) {}

    /** The built tiles this reading thread has found (mod.rs SEEN): looked up in the list once each. */
    private static final ThreadLocal<HashMap<SeenKey, Tile>> SEEN = ThreadLocal.withInitial(HashMap::new);

    /** From now on this thread reads only tiles already built (mod.rs `read_only`). Worldgen's threads never call it. */
    public static void readOnly() {
        READ_ONLY.get()[0] = true;
    }

    /** {@code read} on this thread reading only, put back after; whether it met no unbuilt tile (mod.rs). */
    public static boolean readOnlyIn(Runnable read) {
        boolean[] flag = READ_ONLY.get();
        boolean back = flag[0];
        flag[0] = true;
        try {
            long missed = misses();
            read.run();
            return misses() == missed;
        } finally {
            flag[0] = back;
        }
    }

    public static boolean readingOnly() {
        return READ_ONLY.get()[0];
    }

    /** How many times this thread, reading only, met a tile not built (or one being built) (mod.rs `misses`). */
    public static long misses() {
        return MISSES.get()[0];
    }

    static void missed() {
        MISSES.get()[0]++;
    }

    private static final java.util.Set<String> WARNED = ConcurrentHashMap.newKeySet();

    /** Logs {@code what} to stderr the first time it is seen in this process (mod.rs `warn_once`). */
    public static void warnOnce(String what) {
        if (WARNED.add(what)) System.err.println("[ranges] " + what);
    }

    /**
     * The tile at (tx, tz), made the first time any thread asks (the others wait for it). On a thread reading only,
     * the tile if it is built, else null (and a miss counted): nothing built, nothing waited for.
     */
    public Tile tile(int tx, int tz) {
        if (readingOnly()) {
            Tile t = builtTile(tx, tz);
            if (t == null) missed();
            return t;
        }
        long key = ((long) tx << 32) | (tz & 0xffffffffL);
        Holder h = tiles.get(key);
        if (h == null) h = tiles.computeIfAbsent(key, k -> new Holder());
        Tile t = h.tile;
        if (t != null) return t;
        boolean made = false;
        // (the server thread must never build or wait for a tile once the server runs: said once, with where it came
        // from. Before then it is expected: vanilla's spawn finder samples the density round 0 0 while the level is made)
        if (serverRunning && "Server thread".equals(Thread.currentThread().getName())) {
            StringBuilder where = new StringBuilder("Ranges: the server thread asked for unbuilt map tile " + tx + " " + tz + ":");
            for (StackTraceElement e : new Throwable().getStackTrace()) where.append("\n    at ").append(e);
            warnOnce(where.toString());
        }
        synchronized (h) {
            t = h.tile;
            if (t == null) {
                t = TileGen.generate(seed, tx, tz);
                h.tile = t;
                made = true;
            }
        }
        if (made) publish(tx, tz, t);
        return t;
    }

    private static volatile boolean serverRunning;

    /** Whether a server has started (the server thread's tile warning applies from then on). */
    public static void serverRunning(boolean running) {
        serverRunning = running;
    }

    /** A tile just built, put in the list the reading threads look in (mod.rs `publish`). */
    private void publish(int tx, int tz, Tile t) {
        Built b = new Built(tx, tz, t);
        for (int i = 0; i < BUILT_SLOTS; i++)
            if (built.compareAndSet(i, null, b)) return;
        // (every slot taken: the reading threads won't find this one, and read nothing on it)
    }

    /** The tile at (tx, tz) if it is built; null if not. No lock taken, nothing waited for (mod.rs `built_tile`). */
    Tile builtTile(int tx, int tz) {
        SeenKey key = new SeenKey(seed, tx, tz);
        HashMap<SeenKey, Tile> seen = SEEN.get();
        Tile c = seen.get(key);
        if (c != null) return c;
        for (int i = 0; i < BUILT_SLOTS; i++) {
            // (slots fill in order: the first empty one ends the list)
            Built b = built.get(i);
            if (b == null) return null;
            if (b.tx == tx && b.tz == tz) {
                if (readingOnly()) seen.put(key, b.tile);
                return b.tile;
            }
        }
        return null;
    }

    /**
     * Whether every tile under the world square of {@code reach} blocks round column x z is built (a margin of 400 is
     * kept for the warp). False until the first tile, which places the world, is (mod.rs `built_round`).
     */
    public boolean builtRound(int x, int z, double reach) {
        double[] h = home;
        if (h == null) return false;
        double px = (double) x + h[0], pz = (double) z + h[1];
        double r = reach + 400.0;
        int t0x = tileIndex(px - r), t0z = tileIndex(pz - r), t1x = tileIndex(px + r), t1z = tileIndex(pz + r);
        for (int tz = t0z; tz <= t1z; tz++)
            for (int tx = t0x; tx <= t1x; tx++)
                if (builtTile(tx, tz) == null) return false;
        return true;
    }

    /** {@code read} at column x z only if the tiles round it are built, reading only (mod.rs `read_if_built`). */
    public boolean readIfBuilt(int x, int z, Runnable read) {
        return builtRound(x, z, READ_MARGIN) && readOnlyIn(read);
    }

    /** Whether the tile at (tx, tz) is built (for the tile-ahead pool and the server-tick test). */
    public boolean isBuilt(int tx, int tz) {
        Holder h = tiles.get(((long) tx << 32) | (tz & 0xffffffffL));
        return h != null && h.tile != null;
    }

    /** How many tiles are built. */
    public int tilesBuilt() {
        int n = 0;
        for (Holder h : tiles.values()) if (h.tile != null) n++;
        return n;
    }

    // ---- the per-thread column cache (mod.rs `cached_column`) ---------------------------------------------------
    private static final int CACHE_SLOTS = 65536;

    private static final class CacheSlots {
        final World[] worlds = new World[CACHE_SLOTS];
        final long[] keys = new long[CACHE_SLOTS];
        final Column[] columns = new Column[CACHE_SLOTS];
    }

    private static final ThreadLocal<CacheSlots> CACHE = ThreadLocal.withInitial(CacheSlots::new);

    /**
     * The column at (x, z), from a small per-thread cache (mod.rs `cached_column`), and behind it on worldgen's
     * threads the cache all of them share (below). The Column returned is shared: never change it (copy() it first).
     * A column read past an unbuilt tile is not kept.
     */
    public Column cachedColumn(int x, int z) {
        CacheSlots cache = CACHE.get();
        int slot = ((x * 0x9E3779B1) ^ (z * 0x85EBCA77)) >>> 16;
        long key = ((long) x << 32) | (z & 0xffffffffL);
        Column c = cache.columns[slot];
        if (c != null && cache.worlds[slot] == this && cache.keys[slot] == key) return c;
        if (readingOnly()) {
            // (a reading thread keeps exactly its old way: its own cache only, nothing read from or put in the
            // shared one, since a column it reads past an unbuilt tile is not the world's)
            long missed = misses();
            c = column(x, z);
            if (misses() == missed) {
                cache.columns[slot] = c;
                cache.worlds[slot] = this;
                cache.keys[slot] = key;
            }
            return c;
        }
        // (a search over the land far from the players, /ranges locate: its own cache only, so the columns worldgen
        // shares are not pushed out)
        c = APART.get()[0] ? column(x, z) : sharedColumn(x, z);
        cache.columns[slot] = c;
        cache.worlds[slot] = this;
        cache.keys[slot] = key;
        return c;
    }

    private static final ThreadLocal<boolean[]> APART = ThreadLocal.withInitial(() -> new boolean[1]);

    /**
     * {@code f} on this thread with its columns kept apart from the cache worldgen's threads share (it still builds the
     * tiles it needs): for a search over land no player is near ({@code /ranges locate}).
     */
    public static <T> T apart(java.util.function.Supplier<T> f) {
        boolean[] flag = APART.get();
        boolean back = flag[0];
        flag[0] = true;
        try {
            return f.get();
        } finally {
            flag[0] = back;
        }
    }

    // ---- the shared column cache ----------------------------------------------------------------------------------
    //
    // A chunk's stages (biomes, density, surface, features, caves) run on different worker threads at different times
    // and each read the same columns, so the per-thread cache above misses on most of them. Behind it every worldgen
    // thread shares one table of chunks: SHARED_SIDE x SHARED_SIDE slots, the chunk at cx cz in slot (cx mod side,
    // cz mod side), so any SHARED_SIDE-chunk square of the world is held whole and a chunk coming in only drops the
    // one a whole square away. A slot holds one chunk's 256 columns, each worked out the first time any thread asks
    // and published by a volatile store: a Column is complete before any other thread can see it, and is never
    // changed after. Two threads asking at once may both work a column out; both get the same values, one is kept.
    // Bound: SHARED_SIDE^2 = 4096 chunks a world, 256 columns each, about 120 bytes a column: about 130 MB a world
    // at most, filled only as chunks are asked for.

    static final int SHARED_SIDE = 64;
    private static final int SHARED_MASK = SHARED_SIDE - 1;

    private static final class SharedChunk {
        final int cx, cz;
        final AtomicReferenceArray<Column> columns = new AtomicReferenceArray<>(256);

        SharedChunk(int cx, int cz) {
            this.cx = cx;
            this.cz = cz;
        }
    }

    private final AtomicReferenceArray<SharedChunk> shared = new AtomicReferenceArray<>(SHARED_SIDE * SHARED_SIDE);

    /** The column at (x, z) from the shared table, worked out (and kept) if not there. Worldgen threads only. */
    private Column sharedColumn(int x, int z) {
        int cx = x >> 4, cz = z >> 4;
        int slot = (cx & SHARED_MASK) | (cz & SHARED_MASK) * SHARED_SIDE;
        int i = (x & 15) | (z & 15) << 4;
        SharedChunk ch = shared.get(slot);
        if (ch != null && ch.cx == cx && ch.cz == cz) {
            Column c = ch.columns.get(i);
            if (c != null) return c;
        }
        Column c = column(x, z);
        while (true) {
            ch = shared.get(slot);
            if (ch != null && ch.cx == cx && ch.cz == cz) {
                ch.columns.set(i, c);
                return c;
            }
            SharedChunk fresh = new SharedChunk(cx, cz);
            fresh.columns.set(i, c);
            if (shared.compareAndSet(slot, ch, fresh)) return c;
        }
    }

    // ---- home --------------------------------------------------------------------------------------------------

    /**
     * The point of the map at the world's origin (mod.rs `home`). Never throws. A thread reading only builds nothing,
     * so before worldgen has placed the world it gets 0 0, not kept, and a miss counted.
     */
    public double[] home() {
        double[] h = home;
        if (h != null) return h;
        if (readingOnly()) {
            missed();
            return new double[] {0.0, 0.0};
        }
        Tile t = tile(0, 0);
        synchronized (this) {
            if (home == null) home = findHome(t);
            return home;
        }
    }

    private double[] findHome(Tile t) {
        double[] best = new double[3], any = new double[3];
        homeCells(t, best, any);
        if (best[0] >= 0) return new double[] {best[1], best[2]};
        if (any[0] >= 0) return new double[] {any[1], any[2]};
        double[][] found = {null, null};
        for (int tz = -1; tz <= 1; tz++)
            for (int tx = -1; tx <= 1; tx++) {
                if (tx == 0 && tz == 0) continue;
                Tile near = tile(tx, tz);
                if (near == null) continue;
                double[] b = new double[3], a = new double[3];
                homeCells(near, b, a);
                double[][] hits = {b, a};
                for (int s = 0; s < 2; s++) {
                    if (hits[s][0] < 0) continue;
                    double x = hits[s][1] + tx * SIZE, z = hits[s][2] + tz * SIZE;
                    double d2 = (double) (long) (x * x + z * z);
                    if (found[s] == null || d2 < found[s][0]) found[s] = new double[] {d2, x, z};
                }
            }
        if (found[0] != null || found[1] != null) {
            warnOnce("home: no land in tile 0 0; the world starts on a neighbouring tile's land");
            double[] f = found[0] != null ? found[0] : found[1];
            return new double[] {f[1], f[2]};
        }
        warnOnce("home: no land in tile 0 0 or the tiles round it; the world starts on the open sea");
        return new double[] {0.0, 0.0};
    }

    /** out = {found ? d2 : -1, x, z} for the best and the nearest land cell. */
    private static void homeCells(Tile t, double[] bestOut, double[] anyOut) {
        long n = N;
        long bd = Long.MAX_VALUE, bi = n / 2, bj = n / 2, ad = Long.MAX_VALUE, ai = n / 2, aj = n / 2;
        for (long i = 0; i < n; i++)
            for (long j = 0; j < n; j++) {
                int c = (int) (i * n + j);
                long d2 = (i - n / 2) * (i - n / 2) + (j - n / 2) * (j - n / 2);
                if (t.height[c] <= 1.0f) continue;
                if (d2 < ad) {
                    ad = d2;
                    ai = i;
                    aj = j;
                }
                boolean ok = t.height[c] >= 4.0f && t.height[c] < 45.0f && t.toSea[c] >= 120.0f && t.linkOf[c] == -1
                        && t.temperature[c] >= -0.45f && t.temperature[c] < 0.5f;
                if (ok && d2 < bd) {
                    bd = d2;
                    bi = i;
                    bj = j;
                }
            }
        bestOut[0] = bd < Long.MAX_VALUE ? bd : -1;
        bestOut[1] = (double) (bj - n / 2) * CELL;
        bestOut[2] = (double) (bi - n / 2) * CELL;
        anyOut[0] = ad < Long.MAX_VALUE ? ad : -1;
        anyOut[1] = (double) (aj - n / 2) * CELL;
        anyOut[2] = (double) (ai - n / 2) * CELL;
    }

    // ---- warp ------------------------------------------------------------------------------------------------------

    public double warpX(double x, double z) {
        return x + WARP * fbm(seed ^ 0x57A1L, x, z, WARP_PERIOD, 2);
    }

    public double warpZ(double x, double z) {
        return z + WARP * fbm(seed ^ 0x57A2L, x, z, WARP_PERIOD, 2);
    }

    /** Where in the world a point of the map is: the block position the domain warp moves onto it (mod.rs `unwarp`). */
    public double[] unwarp(double mx, double mz) {
        double x = mx, z = mz;
        for (int i = 0; i < 8; i++) {
            double wx = warpX(x, z), wz = warpZ(x, z);
            x = mx - (wx - x);
            z = mz - (wz - z);
        }
        double[] h = home();
        return new double[] {x - h[0], z - h[1]};
    }

    /** The map point of world column x z. */
    public double[] mapPoint(int x, int z) {
        double[] h = home();
        double wx = x + h[0], wz = z + h[1];
        return new double[] {warpX(wx, wz), warpZ(wx, wz)};
    }

    private void unwarpDirection(double x, double z, float vx0, float vz0, Column c) {
        float speed = (float) Math.sqrt((double) vx0 * vx0 + (double) vz0 * vz0);
        if (speed == 0f) {
            c.currentX = vx0;
            c.currentZ = vz0;
            return;
        }
        final double H = 2.0;
        double exX = warpX(x + H, z), exZ = warpZ(x + H, z), wxX = warpX(x - H, z), wxZ = warpZ(x - H, z);
        double ezX = warpX(x, z + H), ezZ = warpZ(x, z + H), wzX = warpX(x, z - H), wzZ = warpZ(x, z - H);
        double a = (exX - wxX) / (2.0 * H), b = (ezX - wzX) / (2.0 * H);
        double cc = (exZ - wxZ) / (2.0 * H), d = (ezZ - wzZ) / (2.0 * H);
        double det = a * d - b * cc;
        if (Math.abs(det) < 1e-6) {
            c.currentX = vx0;
            c.currentZ = vz0;
            return;
        }
        double vx = vx0, vz = vz0;
        double ux = (d * vx - b * vz) / det, uz = (a * vz - cc * vx) / det;
        double len = Math.max(Ops.hypot(ux, uz), 1e-9);
        c.currentX = (float) (ux / len) * speed;
        c.currentZ = (float) (uz / len) * speed;
    }

    // ---- locating a map point ------------------------------------------------------------------------------------

    /** The tile index (Rust's `locate`, `tx as i32`) of a map coordinate. */
    public static int tileIndex(double p) {
        return (int) Math.floor((p + SIZE / 2.0) / SIZE);
    }

    /** The tile holding map point px pz (null if a reading thread finds it unbuilt); loc = the point in it. */
    Tile located(double px, double pz, double[] loc) {
        double tx = Math.floor((px + SIZE / 2.0) / SIZE), tz = Math.floor((pz + SIZE / 2.0) / SIZE);
        loc[0] = px - tx * SIZE;
        loc[1] = pz - tz * SIZE;
        return tile((int) tx, (int) tz);
    }

    // ---- the column --------------------------------------------------------------------------------------------

    /** The column at world column x z: mod.rs `column()`, with the landforms. */
    public Column column(int x, int z) {
        Column c = new Column();
        column(x, z, c);
        return c;
    }

    /** {@link #column(int, int)} into {@code out}. */
    public void column(int x, int z, Column out) {
        double[] h = home();
        double wx = x + h[0], wz = z + h[1];
        columnMap(wx, wz, warpX(wx, wz), warpZ(wx, wz), true, out);
    }

    /** The column at a map point, without the landforms (mod.rs `base_at_map`): what they are sited and shaped from. */
    public Column baseAtMap(double px, double pz) {
        Column c = new Column();
        columnMap(px, pz, px, pz, false, c);
        return c;
    }

    /** How much of a plain a map point is (PLAINS; tile.rs `calm`): 0 to 1 (mod.rs `plain_at`). */
    public double plainAt(double px, double pz) {
        double[] loc = new double[2];
        Tile tile = located(px, pz, loc);
        if (tile == null) return 0.0;
        double half = N / 2;
        return Ops.clamp(Ops.bilinear(tile.calm, N, loc[1] / CELL + half, loc[0] / CELL + half), 0.0, 1.0);
    }

    public static double plains(long seed, double px, double pz, double broad, double toSea) {
        double field = smooth(PLAINS3A, PLAINS3B, fbm(seed ^ 0x9A1A5L, px, pz, PLAINS0, 2));
        if (field <= 0.0) return 0.0;
        return field * (1.0 - smooth(PLAINS4A, PLAINS4B, broad)) * smooth(PLAINS5A, PLAINS5B, toSea);
    }

    /** The kind of shore at a map point (mod.rs `shore_kind`), as SHORE_* (the {@link Shore} ordinal). */
    public static int shoreKind(long seed, double px, double pz, float temperature) {
        if (fbm(seed ^ 0xC058L, px, pz, 2000.0, 2) > CLIFFED1 + 0.25) return SHORE_COVE;
        double k = fbm(seed ^ 0x5402L, px, pz, SHORE_KIND0, 2);
        double w = smooth(SHORE_WARM0, SHORE_WARM1, temperature);
        double a = SHORE_KIND1[0] + (SHORE_KIND2[0] - SHORE_KIND1[0]) * w;
        double b = SHORE_KIND1[1] + (SHORE_KIND2[1] - SHORE_KIND1[1]) * w;
        double cc = SHORE_KIND1[2] + (SHORE_KIND2[2] - SHORE_KIND1[2]) * w;
        if (k < a) return SHORE_ROCKY;
        if (k < b) return SHORE_SAND;
        if (k < cc) return SHORE_SHINGLE;
        return SHORE_BOULDERS;
    }

    /** The kind of shore as the enum. */
    public static Shore shore(long seed, double px, double pz, float temperature) {
        return Shore.values()[shoreKind(seed, px, pz, temperature)];
    }

    static double softMin(double a, double b, double k) {
        if (k <= 0.0) return Math.min(a, b);
        double h = Math.max(k - Math.abs(a - b), 0.0) / k;
        return Math.min(a, b) - h * h * k / 4.0;
    }

    static double arid(double temperature, double humidity) {
        return smooth(-0.15, -0.55, humidity) * (0.35 + 0.65 * smooth(0.0, 0.45, temperature));
    }

    static int streamBed(double noise, boolean steep, boolean low, double temperature, double humidity) {
        double u = Ops.clamp(0.5 + 0.5 * noise * 1.6, 0.0, 1.0);
        if (steep) return u < 0.45 ? STONE : u < 0.7 ? GRAVEL : COARSE_DIRT;
        if (arid(temperature, humidity) > 0.5) return u < 0.7 ? SAND : GRAVEL;
        if (u < 0.42) return DIRT;
        if (u < 0.55) return SAND;
        if (u < 0.64) return COARSE_DIRT;
        if (u < 0.71) return low ? MUD : DIRT;
        if (u < 0.77) return CLAY;
        if (u < 0.83) return GRAVEL;
        return STONE;
    }

    private void edgeColumn(double z, Column c) {
        c.reset();
        c.ground = (float) (63.0 - EDGE_DEPTH);
        c.temperature = (float) Ops.clamp(Tile.latitude(z) * (1.0 - 0.35), -1.0, 1.0);
        c.humidity = 0f;
        c.continentalness = -0.8f;
        c.erosion = 0f;
        c.weirdness = 0.3f;
        c.toWater = 0f;
    }

    /**
     * The map's sea-level temperature and height at map point px pz (mod.rs `sea_climate`): out = {t, hs}; false at
     * the map's edge (or on a tile a reading thread finds unbuilt).
     */
    boolean seaClimate(double px, double pz, double[] out) {
        double tx = Math.floor((px + SIZE / 2.0) / SIZE), tz = Math.floor((pz + SIZE / 2.0) / SIZE);
        double lx = px - tx * SIZE, lz = pz - tz * SIZE;
        if (SIZE / 2.0 - Math.max(Math.abs(lx), Math.abs(lz)) < EDGE) return false;
        Tile tile = tile((int) tx, (int) tz);
        if (tile == null) return false;
        double half = N / 2;
        double mi = lz / CELL + half, mj = lx / CELL + half;
        double[] m = new double[6];
        Climate.mosaic(seed, tile, px, pz, mi, mj, m);
        out[0] = m[0];
        out[1] = Ops.bicubic(tile.height, N, mi, mj);
        return true;
    }

    /** How far map point px pz lies in the warm open sea that holds islands (0 to 1: isles.rs WARM and OPEN). */
    double warmSeaAt(double px, double pz) {
        double[] tc = new double[2];
        if (!seaClimate(px, pz, tc)) return 0.0;
        return smooth(Isles.WARM0, Isles.WARM1, tc[0]) * smooth(Isles.OPEN0, Isles.OPEN1, tc[1]);
    }

    private boolean deep(double x, double z, double[] tc) {
        return seaClimate(x, z, tc) && tc[1] < DEEP_SEA0 && tc[0] >= DEEP_SEA2 && tc[0] < DEEP_SEA3;
    }

    /** Whether map point px pz lies far out on the deep open sea where a mushroom island may stand (mod.rs). */
    public boolean deepSeaAt(double px, double pz) {
        double[] tc = new double[2];
        if (!deep(px, pz, tc)) return false;
        for (int k = 0; k < 8; k++) {
            double a = 2.0 * Math.PI * k / 8.0;
            if (!deep(px + DEEP_SEA1 * Math.cos(a), pz + DEEP_SEA1 * Math.sin(a), tc)) return false;
        }
        return true;
    }

    /** The mushroom islands within r blocks (map) of px pz: their centres {x, z} (mod.rs `mushroom_isles`). */
    public List<double[]> mushroomIsles(double px, double pz, double r) {
        // (isles.rs `mushrooms_near`)
        double m = Isles.MUSH0;
        List<double[]> out = new ArrayList<>();
        for (long j = (long) Math.floor((pz - r) / m); j <= (long) Math.floor((pz + r) / m); j++)
            for (long i = (long) Math.floor((px - r) / m); i <= (long) Math.floor((px + r) / m); i++) {
                Isles.Isle isle = Isles.mushroomCell(seed, i, j);
                if (isle != null && deepSeaAt(isle.cx, isle.cz)) out.add(new double[] {isle.cx, isle.cz});
            }
        return out;
    }

    /**
     * mod.rs `column_map`: the column at map point px pz (world point x z, home added, for the current's direction),
     * with the landforms ({@code forms}) or without.
     */
    void columnMap(double x, double z, double px, double pz, boolean forms, Column c) {
        final long s = seed;
        double tfx = Math.floor((px + SIZE / 2.0) / SIZE), tfz = Math.floor((pz + SIZE / 2.0) / SIZE);
        double lx = px - tfx * SIZE, lz = pz - tfz * SIZE;
        double inFromEdge = SIZE / 2.0 - Math.max(Math.abs(lx), Math.abs(lz));
        if (inFromEdge < EDGE) {
            edgeColumn(pz, c);
            return;
        }
        double blend = smooth(EDGE, EDGE + BLEND, inFromEdge);
        Tile tile = tile((int) tfx, (int) tfz);
        if (tile == null) {
            edgeColumn(pz, c);
            return;
        }
        c.reset();
        double half = N / 2;
        double mi = lz / CELL + half, mj = lx / CELL + half;
        double[] m = new double[6];
        Climate.mosaic(s, tile, px, pz, mi, mj, m);
        double temperature = m[0], humidity = m[1];
        c.temperature = (float) temperature;
        c.humidity = (float) humidity;
        c.continentalness = (float) Ops.bilinear(tile.continentalness, N, mi, mj);
        c.erosion = (float) m[3];
        c.weirdness = (float) m[2];
        c.dryT = (float) m[4];
        c.dryH = (float) m[5];
        float[] hg = tile.height;
        double hs = Ops.bicubic(hg, N, mi, mj);
        double eased = Math.min(Ops.bicubic(tile.eased, N, mi, mj), hs);
        double land = 63.0 + eased + UPLIFT0 * Math.max(eased - UPLIFT1, 0.0);
        double plain = Ops.clamp(Ops.bilinear(tile.calm, N, mi, mj), 0.0, 1.0);
        double troughFloor = Ops.clamp(Ops.bilinear(tile.trough, N, mi, mj), 0.0, 1.0);
        c.trough = (float) troughFloor;
        double sea = hs < 0.0 ? 0.0 : Ops.bilinear(tile.toSea, N, mi, mj);
        double env = Double.POSITIVE_INFINITY, rawEnv = Double.POSITIVE_INFINITY, nearest = Double.POSITIVE_INFINITY;
        double envLevel = 63.0, envD = Double.POSITIVE_INFINITY, envHalf = 0.0;
        double toStream = Double.POSITIVE_INFINITY, toMouth = Double.POSITIVE_INFINITY;
        double lip = Double.NEGATIVE_INFINITY, lipInland = Double.NEGATIVE_INFINITY, bank = Double.NEGATIVE_INFINITY;
        double against = Double.NEGATIVE_INFINITY, hold = Double.NEGATIVE_INFINITY, floor = Double.NEGATIVE_INFINITY;
        double inlet = Double.POSITIVE_INFINITY;
        boolean wet = false, wetInside = false;
        double wetD = 0.0;
        int wetK = -1, wetP = -1;
        float wetLevel = 0f;
        // slot gorges (stage 6): in layered country, stretches of the small streams cut in sheer-sided slots
        double gorge = 0.0;
        if (forms && Landform.on("water")) {
            double layered = smooth(-0.5, -0.1, fbm(s ^ 0x57A7L, px, pz, 2600.0, 2));
            double n = fbm(s ^ 0x6026L, px, pz, GORGE2, 2);
            gorge = layered * smooth(GORGE3, GORGE3 + 0.25, n) * (GORGE0 + (GORGE1 - GORGE0) * smooth(0.0, 0.6, n));
        }
        final float[] pc = tile.pieces;
        final double[] co = new double[2];
        int cell = Tile.cellAt(lx, lz);
        int[] index = tile.index;
        for (int e = tile.start[cell], eEnd = tile.start[cell + 1]; e < eEnd; e++) {
            int k = index[e];
            if (!tile.linkHolds(k, lx, lz)) continue;
            int pStart = tile.linkFirst(k), pEnd = tile.linkLast(k);
            if (forms && tile.linkDown(k) == -1 && pEnd > pStart) {
                // a tidal inlet: a mouth's channel cut on out to the open sea
                int o = (pEnd - 1) * Tile.PS;
                if (pc[o + Tile.LEVEL] <= 63.5f) {
                    double ax = pc[o + Tile.AX], az = pc[o + Tile.AZ];
                    double dx = (double) pc[o + Tile.BX] - ax, dz = (double) pc[o + Tile.BZ] - az;
                    double len = Math.max(Ops.hypot(dx, dz), 1e-6);
                    double ahead = ((lx - ax) * dx + (lz - az) * dz) / len - len;
                    double off = Math.abs((lx - ax) * dz - (lz - az) * dx) / len;
                    if (ahead >= 0.0 && ahead < INLET0) {
                        double side = Math.max(off - (double) pc[o + Tile.HALF] - INLET1, 0.0);
                        inlet = Math.min(inlet, INLET2 + INLET_BANK * side);
                    }
                }
            }
            for (int p = pStart; p < pEnd; p++) {
                int o = p * Tile.PS;
                double v = Tile.cone(pc, o, lx, lz, co);
                double d = co[0], along = co[1];
                float pLevel = pc[o + Tile.LEVEL];
                double ph = pc[o + Tile.HALF];
                if (gorge > 0.0 && pc[o + Tile.HALF] <= 3.0f && pLevel > 75.0f && pc[o + Tile.NOTCH] == 0.0f
                        && pc[o + Tile.STEP] == 0.0f)
                    v += gorge * smooth(ph + 0.5, ph + 2.5, d) * (1.0 - smooth(ph + 12.0, ph + 30.0, d));
                rawEnv = Math.min(rawEnv, v - Tile.reachFade(d));
                nearest = Math.min(nearest, d);
                double level = pLevel;
                toStream = Math.min(toStream, d - ph);
                if (eased < hs && d < Tile.REACH) {
                    double fade = Ops.clamp((d - (Tile.REACH - 10.0)) / 10.0, 0.0, 1.0);
                    double out = Math.max(d - ph, 0.0);
                    double ex = Math.max(out - PLAIN_FLOOR0, 0.0);
                    double fall = PLAIN_FLOOR1 * out + PLAIN_FLOOR2 * (ex * ex);
                    floor = Math.max(floor, level - 0.5 - fall - 400.0 * fade * fade);
                }
                if (pLevel <= 64.5f) toMouth = Math.min(toMouth, d - ph);
                if (d <= ph + 1.5) against = Math.max(against, level - 0.5);
                if (d <= ph + 1.5 + HOLD_FLAT + HOLD0 && pLevel > 64.5f)
                    hold = Math.max(hold, level - 0.5 - HOLD1 * Math.max(d - ph - 1.5 - HOLD_FLAT, 0.0));
                boolean alongIn = along >= -0.05 && along <= 1.05;
                if (d <= ph + 1.5 && alongIn) {
                    lip = Math.max(lip, level);
                    if (pLevel > 64.5f) lipInland = Math.max(lipInland, level);
                }
                if (d <= ph + BANK_HOLD1 && alongIn) bank = Math.max(bank, level - BANK_HOLD2 * Math.max(d - ph - BANK_HOLD0, 0.0));
                if (v < env) {
                    env = v;
                    envLevel = level;
                    envD = d;
                    envHalf = ph;
                }
                if (d <= ph) {
                    boolean inside = along >= 0.0 && along <= 1.0;
                    boolean better = !wet || (inside && !wetInside)
                            || (inside && wetInside && (d < wetD - 1e-6 || (d < wetD + 1e-6 && pLevel < wetLevel)))
                            || (!inside && !wetInside && (pLevel < wetLevel || (pLevel == wetLevel && d < wetD)));
                    if (better) {
                        wet = true;
                        wetInside = inside;
                        wetD = d;
                        wetK = k;
                        wetP = p;
                        wetLevel = pLevel;
                    }
                }
            }
        }
        // the valleys' outer side, rising to the land no steeper than SIDE allows
        double gap = land - rawEnv;
        if (gap > 0.0 && Landform.on("sides")) {
            double edge = Tile.REACH - Tile.FADE;
            double span = Ops.clamp(gap / SIDE0, SIDE1, SIDE2);
            env = Math.max(env, rawEnv + gap * smooth(edge - span, edge, nearest));
        }
        double shore = (1.0 - smooth(0.0, COAST2, Math.abs(hs))) * smooth(envHalf + 3.0, envHalf + 12.0, envD)
                * smooth(MOUTH_CLEAR0, MOUTH_CLEAR1, toMouth);
        double gx = (Ops.bicubic(hg, N, mi, mj + 2.0 / CELL) - Ops.bicubic(hg, N, mi, mj + -2.0 / CELL)) / 4.0;
        double gz = (Ops.bicubic(hg, N, mi + 2.0 / CELL, mj) - Ops.bicubic(hg, N, mi + -2.0 / CELL, mj)) / 4.0;
        double mapSlope = Ops.hypot(gx, gz);
        double jag = fbm(s ^ 0xC0A5L, px, pz, COAST1, 3);
        double ragged = shore * (COAST0 * jag + 0.4 * COAST0 * fbm(s ^ 0xC0A6L, px, pz, COAST1 / 3.0, 2));
        double natural = Math.max(lift(eased) + ragged * (1.0 - PLAINS2 * plain), Math.min(floor, lift(hs) + ragged));
        double cliffy = smooth(CLIFFED0, CLIFFED1, fbm(s ^ 0xC058L, px, pz, 2000.0, 2)) * shore;
        cliffy = cliffy * smooth(COVE0, COVE1, jag);
        double g = Math.max(mapSlope, 1e-6);
        if (cliffy > 0.0) {
            double relief = Math.max(inland(hg, mi, mj, gx, gz, g, CLIFF_RELIEF2), inland(hg, mi, mj, gx, gz, g, 2.0 * CLIFF_RELIEF2))
                    + CLIFF_RELIEF3 * jag;
            cliffy = cliffy * smooth(CLIFF_RELIEF0, CLIFF_RELIEF1, relief);
        } else {
            cliffy = 0.0;
        }
        double beach = shore * (1.0 - smooth(0.0, 0.5, cliffy)) * (1.0 - smooth(BEACH_IN0, BEACH_IN1, sea));
        if (beach > 0.0) {
            natural -= beach * Math.max(ragged, 0.0) * smooth(0.0, BEACH3, -hs);
            double u = natural - 63.0;
            double reach = u < -1.0 ? BEACH2 : BEACH0;
            double flat = u * (BEACH1 + (1.0 - BEACH1) * u * u / (u * u + reach * reach));
            double eb = u + (flat - u) * beach;
            natural = 63.0 + (u >= -1.0 ? Math.max(eb, -0.95) : Math.min(eb, -1.05));
            double band = smooth(D0, D1, sea) * (1.0 - smooth(D2, D3, sea));
            if (band > 0.0 && natural > 63.0 && temperature > -0.15 && shoreKind(s, px, pz, (float) temperature) == SHORE_SAND) {
                double nn = fbm(s ^ 0xD0E5L, px, pz, DUNES1, 2);
                natural += beach * band * DUNES0 * Ops.clamp(2.0 * nn, 0.0, 1.0);
            }
        }
        // tropical islands (isles.rs) and volcanic ones (peaks.rs)
        boolean isle = false, mushroom = false;
        boolean hasIsleIn = false;
        double isleIn = 0.0;
        Peaks.At volcano = null;
        double volcanoY = 0.0;
        if (forms && hs < Peaks.ISLAND[1] * 0.5) {
            double[] vi = new double[2];
            Peaks.At at = Peaks.island(this, px, pz, vi);
            if (at != null && vi[0] > natural) {
                natural = vi[0];
                volcanoY = vi[0];
                isle = true;
                volcano = at;
                hasIsleIn = true;
                isleIn = natural >= 62.0 ? vi[1] : 0.0;
            }
        }
        if (volcano == null && hs < -0.5 && temperature > DEEP_SEA2 - 0.1) {
            double cap = 61.9 + 40.0 * smooth(Isles.OPEN0, Isles.OPEN0 - 2.0, hs);
            double[] ig = new double[3];
            if (Isles.ground(s, px, pz, (cx, cz) -> warmSeaAt(cx, cz) >= 0.35, this::deepSeaAt, ig)) {
                double y = Math.min(ig[0], cap);
                if ((y > natural || (y >= 59.0 && y < 62.0)) && natural < 62.0) {
                    natural = y;
                    isle = true;
                    mushroom = ig[2] != 0.0;
                    hasIsleIn = true;
                    if (natural >= 62.0) {
                        isleIn = ig[1];
                    } else {
                        natural = Math.min(natural, 61.9);
                        isleIn = 0.0;
                    }
                }
            }
        }
        if (isle) cliffy = 0.0;
        double bare = natural;
        if (!isle && shore > 0.0 && natural > 58.0 && natural < 68.0 && cliffy < 0.5
                && shoreKind(s, px, pz, (float) temperature) == SHORE_BOULDERS) {
            double rock = shore * (1.0 - 2.0 * cliffy) * BOULDERS0 * Math.max(2.0 * fbm(s ^ 0x5403L, px, pz, BOULDERS1, 1), 0.0);
            natural = natural < 62.5 ? Math.max(Math.min(natural + rock, 62.0), natural) : natural + rock;
        }
        double shoreHeight = natural - 63.0;
        double cliffTop = Double.NEGATIVE_INFINITY;
        if (cliffy > 0.0) {
            if (bare > 63.0) {
                double cliff = cliffy * (CLIFF0 + (CLIFF1 - CLIFF0) * (0.5 + 0.5 * fbm(s ^ 0xC059L, px, pz, 300.0, 2)));
                double back = Math.max(inland(hg, mi, mj, gx, gz, g, 0.5 * CLIFF_BACK0), inland(hg, mi, mj, gx, gz, g, CLIFF_BACK0));
                cliff = Math.min(cliff, Math.max(back, 0.0) + CLIFF_BACK1);
                cliffTop = 63.0 + cliff * smooth(0.0, CLIFF_EDGE, bare - 63.0);
                double dIn = (bare - 63.0) / Math.max(mapSlope, 0.02);
                cliffTop -= Math.max(cliffTop - natural, 0.0) * smooth(CLIFF_DEPTH0, CLIFF_DEPTH1, dIn);
            } else {
                natural -= CLIFF_FOOT * Math.min(cliffy, 0.5) * 2.0 * smooth(-8.0, -0.5, natural - 63.0);
            }
        }
        double k = SOFT * smooth(envHalf + 2.0, envHalf + 12.0, envD);
        double ground = softMin(natural, env, k);
        double below = Math.max(Math.max(Double.isFinite(env) ? envLevel : 63.0, bank), against);
        double room = Math.max(ground - below, 0.0);
        double high = smooth(10.0, 160.0, hs);
        double byWater = 0.4 + 0.6 * smooth(envHalf + 2.0, envHalf + 10.0, envD);
        double hummock = byWater * (HUMMOCK0 + (HUMMOCK1 - HUMMOCK0) * high) * fbm(s ^ 0xF1E1L, px, pz, HUMMOCK_PERIOD, 2);
        double knoll = (KNOLL0 + (KNOLL1 - KNOLL0) * high) * fbm(s ^ 0xF1E2L, px, pz, KNOLL_PERIOD, 2);
        if (knoll < 0.0) knoll = KNOLL_HOLLOW * knoll;
        double rough = ROUGH0 + (ROUGH1 - ROUGH0) * smooth(-0.35, 0.35, fbm(s ^ 0xC4A7L, px, pz, ROUGH2, 2));
        double calm = 1.0 - PLAINS2 * plain;
        hummock = hummock * rough * calm;
        knoll = knoll * rough * calm;
        double detail = Math.max(hummock * Math.min(0.75 * DETAIL_DOWN * room / HUMMOCK1, 1.0)
                + knoll * Math.min(0.5 * DETAIL_DOWN * room / KNOLL1, 1.0), -DETAIL_DOWN * room);
        // layered rock: benches and walls (tile::strata); `wall` the strata's wall the column lies on, for the alcoves
        Beds beds = isle ? null : Beds.at(s, px, pz);
        boolean lifted = false;
        double stepped, tier;
        Beds.Stepped wall = null;
        if (beds != null) {
            double lift = beds.lift(s, px, pz, ground - 63.0, gx, gz);
            lifted = !Double.isNaN(lift);
            double hh = lifted ? lift : ground - 63.0;
            Beds.Stepped st = new Beds.Stepped();
            beds.wall(hh + detail, st);
            Beds.Stepped at0 = new Beds.Stepped();
            beds.wall(hh, at0);
            double fl = at0.stepped + Math.min(detail, 0.0);
            tier = st.tier;
            if (st.stepped < fl || lifted) {
                stepped = Math.max(st.stepped, fl);
            } else {
                stepped = st.stepped;
                if (st.hasWall) wall = st;
            }
        } else {
            stepped = ground + detail - 63.0;
            tier = stepped;
        }
        stepped = stepped + troughFloor * (ground + detail - 63.0 - stepped);
        if (troughFloor > 0.5) wall = null;
        ground += detail;
        stepped = 63.0 + stepped;
        if (stepped < ground) {
            ground -= Math.min(ground - stepped, STRATA_DOWN * room);
        } else if (!wet) {
            double most = lifted && bank == Double.NEGATIVE_INFINITY ? Double.POSITIVE_INFINITY : STRATA_UP * room;
            ground += Math.min(stepped - ground, most);
        }
        if (cliffTop > ground) ground = Math.max(ground, softMin(cliffTop + 0.5 * Math.max(detail, 0.0), env, k));
        // the landforms (landform.rs): crags and a fine roughness; then the sites, never at the streams
        boolean pond = false;
        double pondLevel = 0.0;
        int pondBed = 0;
        double rim = Double.NEGATIVE_INFINITY;
        if (forms && !wet && !isle) {
            ground = Math.max(ground + Landform.crag(s, px, pz, mapSlope * (1.0 - PLAINS1 * plain), room, calm),
                    Math.min(below, ground));
            Landform.Shaped shaped = Landform.shape(this,
                    new Landform.Here(px, pz, hs, ground, Math.max(toStream, 0.0), toMouth, room, temperature, humidity));
            ground = shaped.ground;
            if (shaped.hasWater()) {
                pond = true;
                pondLevel = shaped.waterLevel;
                pondBed = shaped.waterBed;
            }
            rim = shaped.rim;
        }
        // undercuts (carve.rs): alcoves at the foot of the strata's walls, sea caves under cliffs
        if (forms && !wet && !pond && !isle) {
            Carve.Hollow hollow = Carve.hollow(s,
                    new Carve.At(px, pz, ground, Math.max(toStream, 0.0), toMouth, mapSlope, cliffy, shoreHeight), wall);
            if (hollow != null) {
                if (hollow.roofed()) {
                    c.hollowLo = (float) hollow.lo();
                    c.hollowHi = (float) hollow.hi();
                } else {
                    ground = Math.max(Math.min(ground, hollow.lo()), Math.min(rim, ground));
                }
            }
        }
        if (inlet < ground && !wet) ground -= (ground - inlet) * (1.0 - smooth(INLET_LOW0, INLET_LOW1, ground));
        if (!wet) {
            double lp = ground < 63.0 || natural < 63.0 ? lipInland : lip;
            c.raised = (float) Math.max(lp - 0.5 - ground, 0.0);
            ground = Math.max(ground, Math.max(lp - 0.5, hold));
        }
        if (ground > CAP0) ground = CAP0 + (CAP1 - CAP0) * Math.tanh((ground - CAP0) / (CAP1 - CAP0));
        c.ground = (float) ground;
        // the peaks (peaks.rs): a horn's or a pyramid's rise, an inland volcano's cone and crater
        if (forms && !wet && !pond && !isle) {
            Peaks.Shape sh = Peaks.shape(this, px, pz);
            if (sh != null) {
                double pg = ground;
                if (sh.add != 0.0) {
                    double add = sh.add * smooth(4.0, 30.0, toStream);
                    pg += add;
                    if (add > 15.0) c.peak = 1;
                }
                if (!Double.isNaN(sh.setY) && sh.volcano != null) {
                    double blended = pg + (sh.setY - pg) * sh.setW;
                    pg = sh.volcano.crater() ? blended : Math.max(pg, blended);
                    c.peak = 2;
                    c.volcano = sh.volcano;
                }
                double soft = Peaks.TOP - 8.0;
                if (pg > soft) pg = soft + 8.0 * Math.tanh((pg - soft) / 8.0);
                c.ground = (float) pg;
            }
        }
        boolean groundOrNaturalLow = ground < 63.0 || natural < 63.0;
        if (wet) {
            // a bar: a river's gravel or sand standing at its water's surface along its edges
            int o = wetP * Tile.PS;
            float pLevel = pc[o + Tile.LEVEL], pHalf = pc[o + Tile.HALF];
            boolean atSea = pLevel <= 64.5f && groundOrNaturalLow;
            if (!atSea && pHalf >= BAR0 && pc[o + Tile.NOTCH] == 0f && against <= (double) pLevel - 0.5
                    && wetD > (double) pHalf - BAR1 && fbm(s ^ 0xBA25L, px, pz, 22.0, 2) > BAR2) {
                wet = false;
                c.ground = pLevel;
                c.bed = fbm(s ^ 0xBA26L, px, pz, 40.0, 1) > 0.0 ? GRAVEL : SAND;
                c.toWater = 0f;
            }
        }
        if (forms && wet) {
            // an island in a small river: a lens of gravel, sand or turf mid-stream (landform.rs)
            int o = wetP * Tile.PS;
            float pLevel = pc[o + Tile.LEVEL];
            boolean atSea = pLevel <= 64.5f && groundOrNaturalLow;
            if (!atSea && against <= (double) pLevel - 0.5) {
                double top = Landform.island(s, px, pz, wetD, pc, o);
                if (!Double.isNaN(top)) {
                    wet = false;
                    c.ground = pLevel + (float) top;
                    c.bed = top < 0.5 ? GRAVEL : 0;
                    c.toWater = 0f;
                }
            }
        }
        if (wet) {
            int o = wetP * Tile.PS;
            float pLevel = pc[o + Tile.LEVEL], pHalf = pc[o + Tile.HALF];
            c.water = pLevel;
            c.bottom = pLevel - pc[o + Tile.DEPTH];
            c.cut = true;
            c.channel = wetK;
            float dx = pc[o + Tile.BX] - pc[o + Tile.AX], dz = pc[o + Tile.BZ] - pc[o + Tile.AZ];
            float len = Math.max((float) Math.sqrt((double) dx * dx + (double) dz * dz), 1e-3f);
            double q = Math.min(wetD / pHalf, 1.0);
            float speed = tile.linkSpeed(wetK) * (1.0f - CURRENT_EDGE * (float) (q * q));
            unwarpDirection(x, z, dx / len * speed, dz / len * speed, c);
            double noise = fbm(s ^ 0xBED5L, px, pz, 14.0, 2);
            boolean steep = pc[o + Tile.STEP] >= 2.0f || pc[o + Tile.WALL] >= 6.0f;
            c.bed = streamBed(noise, steep, pLevel < 63.0f + 12.0f, temperature, humidity);
            if (pLevel <= 64.5f) c.bed = noise > 0.25 ? GRAVEL : SAND;
            if (pLevel <= 64.5f && groundOrNaturalLow) {
                c.cut = false;
                c.water = Column.DRY;
                c.bottom = Column.DRY;
                c.bed = 0;
                c.currentX = c.currentZ = 0f;
                c.ground = Math.min(c.ground, (float) INLET2);
            }
        }
        // a pond's, a tarn's or a spring's still water
        if (pond && c.water == Column.DRY && (double) c.ground < pondLevel && (hs > 0.0 || (double) c.ground >= 63.5)) {
            c.water = (float) pondLevel;
            c.bottom = c.ground;
            c.cut = true;
            c.channel = -1;
            c.bed = pondBed;
        }
        c.toWater = c.water != Column.DRY ? 0f : (float) Math.min(Math.max(toStream, 0.0), sea);
        c.toSea = (float) sea;
        if (volcano != null) {
            c.peak = 2;
            c.volcano = volcano;
            // (its crater block-exact, as the cone made it)
            if (volcano.crater()) c.ground = (float) volcanoY;
        }
        if (hasIsleIn) {
            c.isle = true;
            c.mushroom = mushroom;
            c.toSea = (float) isleIn;
            if (c.water == Column.DRY && isleIn > 0.0) c.toWater = (float) isleIn;
        }
        c.tier = (float) tier;
        c.slope = (float) (mapSlope * (1.0 - PLAINS1 * plain));
        c.aspect = (float) Math.atan2(-gz, -gx);
        if (blend < 1.0) {
            float g0 = (float) (63.0 - EDGE_DEPTH);
            float t0 = (float) Ops.clamp(Tile.latitude(pz) * (1.0 - 0.35), -1.0, 1.0);
            c.ground = mix(g0, c.ground, blend);
            c.temperature = mix(t0, c.temperature, blend);
            c.humidity = mix(0f, c.humidity, blend);
            c.continentalness = mix(-0.8f, c.continentalness, blend);
            c.erosion = mix(0f, c.erosion, blend);
            c.weirdness = mix(0.3f, c.weirdness, blend);
        }
        // a hollow keeps a roof of 3 blocks or more, or isn't cut
        if (c.hollowLo < c.hollowHi && c.ground < c.hollowHi + 3.0f) {
            c.hollowLo = 0f;
            c.hollowHi = 0f;
        }
    }

    private static float mix(float a, float b, double blend) {
        return (float) ((double) a + ((double) b - (double) a) * blend);
    }

    private static double lift(double h) {
        return 63.0 + h + UPLIFT0 * Math.max(h - UPLIFT1, 0.0);
    }

    private static double inland(float[] hg, double mi, double mj, double gx, double gz, double g, double d) {
        double h = Ops.bicubic(hg, N, mi + d * gz / g / CELL, mj + d * gx / g / CELL);
        return h + UPLIFT0 * Math.max(h - UPLIFT1, 0.0);
    }

    // ---- /ranges river -------------------------------------------------------------------------------------------

    /**
     * The watershed at world column x z, for {@code /ranges river}: the basin the column drains to and the nearest
     * channel (mod.rs `watershed`).
     */
    public String watershed(int x, int z) {
        double[] mp = mapPoint(x, z);
        double px = mp[0], pz = mp[1];
        int tx = tileIndex(px), tz = tileIndex(pz);
        double[] loc = new double[2];
        Tile tile = located(px, pz, loc);
        if (tile == null) return "no map here";
        double lx = loc[0], lz = loc[1];
        int c = Tile.cellAt(lx, lz);
        if (tile.height[c] <= 0.0f) return "the sea";
        int b = tile.basin[c];
        double km = CELL / 1000.0;
        double area = (double) tile.area[b] * (km * km);
        double bx = ((double) (b % N) - (double) (N / 2)) * CELL + (double) tx * SIZE;
        double bz = ((double) (b / N) - (double) (N / 2)) * CELL + (double) tz * SIZE;
        double[] mm = unwarp(bx, bz);
        StringBuilder line = new StringBuilder(String.format(Locale.ROOT, "basin %.2f km2, reaching the sea near %.0f %.0f", area, mm[0], mm[1]));
        boolean found = false;
        double bd = 0;
        int bk = -1;
        double[] co = new double[2];
        for (int e = tile.start[c], end = tile.start[c + 1]; e < end; e++) {
            int k = tile.index[e];
            if (!tile.linkHolds(k, lx, lz)) continue;
            for (int p = tile.linkFirst(k), pe = tile.linkLast(k); p < pe; p++) {
                int o = p * Tile.PS;
                Tile.cone(tile.pieces, o, lx, lz, co);
                double d = co[0] - (double) tile.pieces[o + Tile.HALF];
                if (!found || d < bd) {
                    found = true;
                    bd = d;
                    bk = k;
                }
            }
        }
        if (found) {
            line.append(String.format(Locale.ROOT, "; a stream of order %d draining %.2f km2, %.1f blocks a second, %.0f blocks away",
                    tile.linkInts[bk * Tile.LI + 4], (double) tile.linkFloats[bk * Tile.LF + 4], (double) tile.linkSpeed(bk),
                    Math.max(bd, 0.0)));
        }
        return line.toString();
    }
}
