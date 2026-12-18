package horizons.ranges.mc;

import horizons.ranges.map.World;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicLong;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents;
import net.minecraft.core.registries.Registries;
import net.minecraft.server.MinecraftServer;
import net.minecraft.world.level.dimension.LevelStem;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.phys.Vec3;

/**
 * Map tiles built ahead of need, on a pool of their own, so chunk generation seldom waits for one (a tile is some
 * 2 s of work; a chunk worker that needs one not built yet blocks until it is):
 * <ul>
 * <li>at server start, the tiles round the world's spawn, all at once (the cold start: spawn preparation would
 * otherwise build them one after another, as it meets them);</li>
 * <li>while playing, once a second, the tiles within {@link #MARGIN} map units of each player in a Ranges overworld and
 * of where they will be in {@link #LOOK_AHEAD} seconds at their speed now.</li>
 * </ul>
 * The pool's threads are daemons at low priority: the server thread never waits on them, and a build the game asks for
 * meanwhile simply joins it (World's tiles are built once, by whoever comes first).
 */
public final class TileAhead {
    private TileAhead() {}

    /** How near a tile's edge (map units) a place may be before the tile across it is built. */
    static final double MARGIN = 4096.0;
    /** How far ahead (seconds at the player's speed now) the tiles are built. */
    static final double LOOK_AHEAD = 60.0;

    /** Tiles asked for, built here, and the time spent on them (ns). */
    public static final AtomicInteger ASKED = new AtomicInteger(), BUILT = new AtomicInteger();
    public static final AtomicLong BUILD_NS = new AtomicLong();

    private static final AtomicInteger THREADS = new AtomicInteger();
    private static final ExecutorService POOL = Executors.newFixedThreadPool(
            Math.max(1, Math.min(2, Runtime.getRuntime().availableProcessors() / 4)), r -> {
                Thread t = new Thread(r, "ranges tiles ahead " + THREADS.incrementAndGet());
                t.setDaemon(true);
                t.setPriority(Thread.MIN_PRIORITY + 1);
                return t;
            });
    private static final Set<Long> ASKED_TILES = ConcurrentHashMap.newKeySet();
    private static volatile World asked;

    static void register() {
        ServerLifecycleEvents.SERVER_STARTING.register(TileAhead::spawn);
        ServerLifecycleEvents.SERVER_STARTED.register(server -> {
            World.serverRunning(true);
            World w = world(server);
            if (w != null) RangesMod.LOG.info("[mod ranges] map tiles built by the server's start: {}", w.tilesBuilt());
        });
        ServerLifecycleEvents.SERVER_STOPPING.register(server -> World.serverRunning(false));
        ServerTickEvents.END_SERVER_TICK.register(server -> {
            if (server.getTickCount() % 20 == 0) players(server);
        });
    }

    private static World world(MinecraftServer server) {
        ServerLevel overworld = server.overworld();
        if (overworld == null || !(overworld.getChunkSource().getGenerator() instanceof RangesChunkGenerator g)) return null;
        World w = g.world();
        return w != null ? w : World.of(overworld.getSeed());
    }

    /**
     * The tiles round spawn (world 0 0 is the map's home, and the spawn found later lies near it), as the server starts:
     * before its levels are made, so from the overworld's stem and the world's seed.
     */
    private static void spawn(MinecraftServer server) {
        LevelStem stem = server.registryAccess().lookupOrThrow(Registries.LEVEL_STEM).getValue(LevelStem.OVERWORLD);
        if (stem == null || !(stem.generator() instanceof RangesChunkGenerator)) return;
        World w = World.of(server.getWorldGenSettings().options().seed());
        POOL.execute(() -> round(w, 0, 0));
    }

    private static void players(MinecraftServer server) {
        World w = world(server);
        if (w == null) return;
        for (ServerPlayer p : server.overworld().players()) {
            Vec3 at = p.position(), v = p.getDeltaMovement();
            round(w, at.x, at.z);
            // (a tick's movement times 20 a second, times the look-ahead)
            round(w, at.x + v.x * 20.0 * LOOK_AHEAD, at.z + v.z * 20.0 * LOOK_AHEAD);
        }
    }

    /**
     * The tiles round a place that moves as a player would (at x z, moving vx vz blocks a tick), for a mover that is
     * not a player: the server-tick test's ticking area, or another mod's camera. Off the server thread's time: the
     * tiles are built on this pool.
     */
    public static void ahead(MinecraftServer server, double x, double z, double vx, double vz) {
        World w = world(server);
        if (w == null) return;
        round(w, x, z);
        round(w, x + vx * 20.0 * LOOK_AHEAD, z + vz * 20.0 * LOOK_AHEAD);
    }

    /** Asks for the tiles within MARGIN of world point x z (its own, and those across a near edge). */
    static void round(World w, double x, double z) {
        if (w != asked) {
            ASKED_TILES.clear();
            asked = w;
        }
        double[] m = w.mapPoint((int) Math.floor(x), (int) Math.floor(z));
        for (int dz = -1; dz <= 1; dz++)
            for (int dx = -1; dx <= 1; dx++) {
                int tx = World.tileIndex(m[0] + dx * MARGIN);
                int tz = World.tileIndex(m[1] + dz * MARGIN);
                ask(w, tx, tz);
            }
    }

    private static void ask(World w, int tx, int tz) {
        long key = ((long) tx << 32) | (tz & 0xffffffffL);
        if (!ASKED_TILES.add(key)) return;
        ASKED.incrementAndGet();
        POOL.execute(() -> {
            long t0 = System.nanoTime();
            w.tile(tx, tz);
            BUILD_NS.addAndGet(System.nanoTime() - t0);
            BUILT.incrementAndGet();
        });
    }

    /**
     * For the server-tick test (pack-tests TickCheck, by reflection): a world point {@code lead} blocks west of the
     * first map-tile edge met going east from x z, so a place moving east from it crosses into a tile not yet built.
     * Null if none lies within 64 km.
     */
    public static int[] edgeStart(long seed, int x, int z, int lead) {
        World w = World.of(seed);
        double[] p = w.mapPoint(x, z);
        int tile = World.tileIndex(p[0]), tz = World.tileIndex(p[1]);
        // the first edge east whose tile beyond is not built yet (the server's start builds the tiles its structures'
        // placement reads, far round spawn)
        for (int d = 256; d <= 1 << 20; d += 256) {
            int t = World.tileIndex(w.mapPoint(x + d, z)[0]);
            if (t == tile) continue;
            tile = t;
            if (!w.isBuilt(t, tz)) return new int[] {x + d - lead, z};
        }
        return null;
    }

    /** For the server-tick test: the tiles the map of this seed has built so far. */
    public static int tilesBuilt(long seed) {
        return World.of(seed).tilesBuilt();
    }
}
