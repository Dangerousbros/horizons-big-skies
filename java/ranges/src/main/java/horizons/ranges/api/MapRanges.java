package horizons.ranges.api;

import horizons.ranges.map.World;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.OptionalLong;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.LinkedBlockingQueue;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * The real {@link RangesApi}: the port of ranges/native/api/src/lib.rs (its reader; not watch.rs). What the Ranges map
 * says round a place, for Big Skies' weather and Horizon Wilds' ambience.
 *
 * <p><b>Entry points.</b> {@link #start(long)} when the client learns it plays the Ranges world of that seed (its
 * server says so): it installs this as {@link Ranges#api()} and (re)starts the reader for that seed. {@link #stop()}
 * when it leaves: the reader ends, and every answer is empty again (as off a Ranges world; steady geysers still
 * play). {@link #knowWorld(long)} marks a seed as a Ranges world for {@link #readBuilt} on the server side (the
 * seed {@code start} is given is known too).
 *
 * <p><b>Threading</b> (as in Rust). Nothing here blocks: {@link #senses} and {@link #cells} hand back the newest answer
 * there is and post an ask when the place has moved {@value #MOVE} blocks (or a grid changed, or {@value
 * #AGAIN_SECONDS} s on while tiles under it weren't built). The asks are answered on a daemon thread of its own,
 * "ranges senses", at the lowest priority short of idle's ({@link Thread#MIN_PRIORITY}, Windows' THREAD_PRIORITY_LOWEST),
 * which marks itself {@link World#readOnly()}: it builds no tile of the map and waits for none, but reads only tiles
 * the game has built already. A read that met a tile not built is thrown away and asked again later; that thread then
 * ends and a fresh one carries on (its thread-local caches may hold some of the miss), from the supervising thread
 * "ranges reader". Only the newest place and each caller's newest grid are read when asks pile up.
 */
public final class MapRanges implements RangesApi {
    private static final Logger LOG = LoggerFactory.getLogger("ranges");

    /** How far the place moves before it is read again (blocks). */
    static final int MOVE = 10;
    /** How long before what was left unread (on tiles not built yet) is asked for again. */
    static final long AGAIN_SECONDS = 5;
    static final long AGAIN = AGAIN_SECONDS * 1_000_000_000L;

    private static final MapRanges INSTANCE = new MapRanges();
    private static final Set<Long> RANGES_WORLDS = ConcurrentHashMap.newKeySet();
    private static final Object LOCK = new Object();
    /** The seed of the Ranges world the client plays (null: none), and its reader's service. */
    private static Long seed;
    private static Service service;

    private MapRanges() {}

    /** The one instance (what {@link #start} installs). */
    public static MapRanges get() {
        return INSTANCE;
    }

    /** The client plays the Ranges world of {@code seed}: install this as the pack's API and read that world. */
    public static void start(long seed) {
        RANGES_WORLDS.add(seed);
        synchronized (LOCK) {
            if (MapRanges.seed == null || MapRanges.seed != seed) {
                close();
                MapRanges.seed = seed;
            }
        }
        if (Ranges.api() != INSTANCE) Ranges.install(INSTANCE);
    }

    /** The client left the Ranges world: the reader ends, and the answers are empty until the next {@link #start}. */
    public static void stop() {
        synchronized (LOCK) {
            close();
            seed = null;
        }
    }

    /** For {@link #readBuilt}: {@code seed} is a Ranges world's (the server's own generator says so). */
    public static void knowWorld(long seed) {
        RANGES_WORLDS.add(seed);
    }

    private static void close() {
        if (service != null) {
            service.close();
            service = null;
        }
    }

    // ---- the asks and the answers ----------------------------------------------------------------------------------

    private sealed interface Ask permits SensesAsk, CellsAsk, Close {}

    private record SensesAsk(long seed, int x, int z) implements Ask {}

    private record CellsAsk(long seed, int key, Grid grid) implements Ask {}

    private record Close() implements Ask {}

    private sealed interface Found permits SensesFound, NotYet, CellsFound {}

    private record SensesFound(long seed, Senses senses) implements Found {}

    /** The place's tiles aren't all built yet: asked again in a while. */
    private record NotYet(long seed) implements Found {}

    /** A grid read, and whether every cell asked for was (else asked again in a while). */
    private record CellsFound(long seed, int key, Cells cells, boolean all) implements Found {}

    /** Each caller's grid: the one asked for, whether it is on its way, the newest read, and when to ask again. */
    private static final class Asked {
        Grid grid;
        boolean onWay;
        Cells cells;
        long again;
        boolean hasAgain;

        Asked(Grid grid) {
            this.grid = grid;
        }
    }

    /** One world's reader: its channels, and what the callers have (Rust's {@code Service}). Guarded by LOCK. */
    private static final class Service {
        final long seed;
        final LinkedBlockingQueue<Ask> asks = new LinkedBlockingQueue<>();
        final ConcurrentLinkedQueue<Found> found = new ConcurrentLinkedQueue<>();
        volatile boolean closed;
        int[] asked;
        Senses senses;
        long again;
        boolean hasAgain;
        final Map<Integer, Asked> grids = new HashMap<>();

        Service(long seed) {
            this.seed = seed;
            Thread t = new Thread(this::worker, "ranges reader");
            t.setDaemon(true);
            t.start();
        }

        void close() {
            closed = true;
            asks.add(new Close());
        }

        /** The reader: answers on a thread of its own ({@code serve}); after a read that met an unbuilt tile, afresh. */
        void worker() {
            while (!closed) {
                boolean[] again = {false};
                Thread t = new Thread(() -> again[0] = serve(), "ranges senses");
                t.setDaemon(true);
                t.setPriority(Thread.MIN_PRIORITY);
                t.start();
                try {
                    t.join();
                } catch (InterruptedException e) {
                    return;
                }
                if (!again[0]) return;
            }
        }

        /**
         * Answers asks until closed (false), or until a read has met a tile not built (true: a fresh thread carries
         * on, its thread-local caches empty).
         */
        boolean serve() {
            World.readOnly();
            World world = null;
            try {
                while (!closed) {
                    Ask first = asks.take();
                    // everything waiting: only the newest place matters, and each caller's newest grid
                    List<Ask> all = new ArrayList<>();
                    all.add(first);
                    asks.drainTo(all);
                    SensesAsk place = null;
                    List<CellsAsk> grids = new ArrayList<>();
                    for (Ask ask : all) {
                        if (ask instanceof Close) return false;
                        if (ask instanceof SensesAsk s) place = s;
                        if (ask instanceof CellsAsk c) {
                            grids.removeIf(g -> g.key == c.key);
                            grids.add(c);
                        }
                    }
                    if (world == null) {
                        // (the table of maps is a lock worldgen takes too: not held at low priority)
                        Thread.currentThread().setPriority(Thread.NORM_PRIORITY);
                        world = World.of(seed);
                        Thread.currentThread().setPriority(Thread.MIN_PRIORITY);
                    }
                    if (place != null) {
                        long started = System.nanoTime();
                        long missed = World.misses();
                        Senses s = horizons.ranges.map.Senses.sensesIfBuilt(world, place.x, place.z);
                        if (World.misses() != missed) s = null;
                        slow("the senses", place.x, place.z, started);
                        found.add(s != null ? new SensesFound(seed, s) : new NotYet(seed));
                    }
                    for (CellsAsk g : grids) {
                        long started = System.nanoTime();
                        Cells cells = readGrid(world, g.grid);
                        slow(g.key == 1 ? "a climate grid" : "a grid", g.grid.cornerX(), g.grid.cornerZ(), started);
                        found.add(new CellsFound(seed, g.key, cells, allRead(cells, g.grid)));
                    }
                    if (World.misses() > 0) return !closed;
                }
            } catch (InterruptedException e) {
                return false;
            } catch (RuntimeException e) {
                LOG.warn("[ranges] the senses' reader stopped", e);
                return false;
            }
            return false;
        }
    }

    /** A grid's cells, each read only if the tiles under it are built; cells out of reach are null. */
    static Cells readGrid(World world, Grid g) {
        List<Cell> cells = new ArrayList<>(g.n() * g.n());
        for (int j = 0; j < g.n(); j++)
            for (int i = 0; i < g.n(); i++) {
                int x = g.cornerX() + i * g.size(), z = g.cornerZ() + j * g.size();
                double mx = (double) x + (double) g.size() / 2.0, mz = (double) z + (double) g.size() / 2.0;
                if (Math.hypot(mx - g.centreX(), mz - g.centreZ()) > g.reach()) {
                    cells.add(null);
                    continue;
                }
                long missed = World.misses();
                Cell cell = horizons.ranges.map.Senses.cellIfBuilt(world, x, z, g.size(), g.lattice());
                if (World.misses() != missed) cell = null;
                cells.add(cell);
            }
        return new Cells(g, Collections.unmodifiableList(cells));
    }

    /** Whether every cell within reach was read. */
    private static boolean allRead(Cells cells, Grid g) {
        int k = 0;
        for (int j = 0; j < g.n(); j++)
            for (int i = 0; i < g.n(); i++, k++) {
                double mx = (double) (g.cornerX() + i * g.size()) + (double) g.size() / 2.0;
                double mz = (double) (g.cornerZ() + j * g.size()) + (double) g.size() / 2.0;
                if (Math.hypot(mx - g.centreX(), mz - g.centreZ()) <= g.reach() && cells.cells().get(k) == null)
                    return false;
            }
        return true;
    }

    /** A read that took a while goes in the log, with where. */
    private static void slow(String what, int x, int z, long started) {
        double s = (System.nanoTime() - started) / 1e9;
        if (s >= 1.0) LOG.info("[ranges] {} round {} {} read in {} s (off the game's threads)", what, x, z,
                String.format("%.1f", s));
    }

    private interface WithService<T> {
        T apply(Service s);
    }

    /** {@code f} on the current world's service, its answers taken in first; null off a Ranges world. */
    private static <T> T with(WithService<T> f) {
        synchronized (LOCK) {
            if (seed == null) return null;
            if (service == null || service.seed != seed) {
                close();
                service = new Service(seed);
            }
            Service s = service;
            long now = System.nanoTime();
            for (Found found; (found = s.found.poll()) != null; ) {
                if (found instanceof SensesFound sf && sf.seed == s.seed) {
                    s.senses = sf.senses;
                    s.hasAgain = false;
                } else if (found instanceof NotYet ny && ny.seed == s.seed) {
                    s.again = now + AGAIN;
                    s.hasAgain = true;
                } else if (found instanceof CellsFound cf && cf.seed == s.seed) {
                    Asked e = s.grids.get(cf.key);
                    if (e != null && e.grid.equals(cf.cells.grid())) {
                        e.onWay = false;
                        e.cells = cf.cells;
                        e.hasAgain = !cf.all;
                        e.again = now + AGAIN;
                    }
                }
            }
            return f.apply(s);
        }
    }

    // ---- the API ---------------------------------------------------------------------------------------------------

    @Override
    public OptionalLong seed() {
        synchronized (LOCK) {
            return seed == null ? OptionalLong.empty() : OptionalLong.of(seed);
        }
    }

    @Override
    public Optional<Senses> senses(double x, double z) {
        return Optional.ofNullable(with(s -> {
            int ax = (int) Math.floor(x), az = (int) Math.floor(z);
            boolean moved = s.asked == null || Math.max(Math.abs(s.asked[0] - ax), Math.abs(s.asked[1] - az)) >= MOVE;
            boolean again = s.hasAgain && System.nanoTime() - s.again >= 0;
            if (moved || again) {
                s.asks.add(new SensesAsk(s.seed, ax, az));
                s.asked = new int[] {ax, az};
                s.hasAgain = false;
            }
            return s.senses;
        }));
    }

    @Override
    public Optional<Cells> cells(int key, Grid grid) {
        return Optional.ofNullable(with(s -> {
            Asked e = s.grids.computeIfAbsent(key, k -> new Asked(grid));
            boolean have = e.cells != null && e.cells.grid().equals(grid);
            boolean again = e.hasAgain && System.nanoTime() - e.again >= 0;
            if (!e.grid.equals(grid) || !e.onWay && (!have || again)) {
                e.grid = grid;
                e.onWay = true;
                e.hasAgain = false;
                s.asks.add(new CellsAsk(s.seed, key, grid));
            }
            return e.cells;
        }));
    }

    private static final horizons.ranges.map.Senses.Geysers GEYSERS = new horizons.ranges.map.Senses.Geysers();

    @Override
    public float geyser(BlockProperty blocks, Hot vent, double seconds) {
        synchronized (GEYSERS) {
            return GEYSERS.see(vent, seconds, p -> blocks.at(p[0], p[1], p[2], "potent_sulfur_state").orElse(null));
        }
    }

    @Override
    public boolean readBuilt(long seed, int x, int z, Runnable read) {
        if (!RANGES_WORLDS.contains(seed)) {
            read.run();
            return false;
        }
        return World.of(seed).readIfBuilt(x, z, read);
    }
}
