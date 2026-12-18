package horizons.packtests;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents;
import net.minecraft.core.BlockPos;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.TicketType;
import net.minecraft.world.level.ChunkPos;

/**
 * The server tick in a Ranges world (the Java side of Horizon's {@code --server-tick}): with the server's
 * {@code level-type=ranges:ranges} it keeps a ticking area of chunks loaded round a place that moves east one chunk
 * every 10 ticks from spawn (about a fast flight: new chunks, and in time new map tiles, are generated all along), and
 * times every server tick. After {@code pack_tests.warmup} ticks (default 200) it measures {@code pack_tests.ticks}
 * ticks (default 600, 30 s) and fails if any took over 50 ms. Worldgen runs on Minecraft's own worker threads; this
 * checks that nothing of the pack makes the server thread wait for it.
 *
 * <p>With Ranges loaded the place starts {@code pack_tests.lead} blocks (default {@link #LEAD}) west of a map-tile edge east
 * of spawn (Ranges' {@code TileAhead.edgeStart}, by reflection), and Ranges is told where it goes as for a player
 * ({@code TileAhead.ahead}), so the tile beyond is asked for, and its ~2 s build happens, while ticks are measured; the result says how many tiles were built during the run, and fails
 * if none was. {@code pack_tests.start=spawn} keeps the old start; {@code pack_tests.start=trial} starts
 * {@link #TRIAL_LEAD} blocks west of the trial chamber nearest spawn, so the area crosses it while ticks are timed (the
 * vanilla baseline, {@code runTickVanilla}, runs that way without the pack).
 *
 * <p><b>The pass rule.</b> Each tick over 50 ms is sampled (the server thread's stack 30 ms in) and sorted:
 * <ul>
 * <li><b>a trial chamber's wait</b>: vanilla's vault or trial spawner, ticking at the area's leading edge, reads the
 * block beside it ({@code updateNeighbourForOutputSignal}) in a chunk that has only just reached full level, and the
 * server thread waits for that chunk's generation ({@code ServerChunkCache.getChunk}), with no pack code on the server
 * thread. Vanilla's own behaviour: reported beside the vanilla baseline, not failed;</li>
 * <li><b>anything else</b> (the pack's code, a collector pause, a tick the sampler missed): a failure. A trial
 * chamber's wait with a collector pause in it fails when the pause is what took the tick past 50 ms.</li>
 * </ul>
 */
final class TickCheck {
    static final long LIMIT_NS = 50_000_000L;
    /**
     * How far west of the new tile's edge the place starts: Ranges asks for a tile 60 s of travel ahead (1,920 blocks
     * at this speed) and 4,096 map units round that, so from 6,800 blocks out the ask, and the build on Ranges' own
     * pool, fall in the timed ticks (travel 320 to 1,280 blocks).
     */
    static final int LEAD = 6800;
    /** How far west of a trial chamber a {@code pack_tests.start=trial} run starts (crossed at about the 200th timed tick). */
    static final int TRIAL_LEAD = 640;

    static void run(MinecraftServer server, String loaded) {
        int warmup = Integer.getInteger("pack_tests.warmup", 200);
        int ticks = Integer.getInteger("pack_tests.ticks", 600);
        int radius = Integer.getInteger("pack_tests.radius", 6);
        ServerLevel level = server.overworld();
        String generator = level.getChunkSource().getGenerator().getClass().getName();
        BlockPos spawn = level.getRespawnData().pos();
        String from = System.getProperty("pack_tests.start", "edge");
        int[] edge = !"edge".equals(from) ? null
                : (int[]) ranges("edgeStart", new Class<?>[] {long.class, int.class, int.class, int.class},
                        level.getSeed(), spawn.getX(), spawn.getZ(), Integer.getInteger("pack_tests.lead", LEAD));
        BlockPos trial = "trial".equals(from) ? nearestTrialChamber(level, spawn) : null;
        ChunkPos start = edge != null ? new ChunkPos(edge[0] >> 4, edge[1] >> 4)
                : trial != null ? new ChunkPos((trial.getX() - TRIAL_LEAD) >> 4, trial.getZ() >> 4)
                : new ChunkPos(spawn.getX() >> 4, spawn.getZ() >> 4);
        int[] tiles = {tilesBuilt(level.getSeed()), 0};
        long[] times = new long[ticks];
        long[] began = {0};
        int[] n = {0};
        ChunkPos[] held = {null};
        boolean[] done = {false};
        // Each tick past 30 ms: the server thread's stack, sorted (the pass rule, above); with PACK_TESTS_STACKS=1 the
        // stacks, and the busy threads', are printed too.
        boolean print = "1".equals(System.getenv("PACK_TESTS_STACKS"));
        List<String> stacks = java.util.Collections.synchronizedList(new ArrayList<>());
        java.util.Map<Integer, String> kind = new java.util.concurrent.ConcurrentHashMap<>();
        Thread[] serverThread = {null};
        long[] sampledFor = {-1};
        Thread sampler = new Thread(() -> {
            while (!done[0]) {
                try {
                    Thread.sleep(2);
                } catch (InterruptedException e) {
                    return;
                }
                long b = began[0];
                int tick = n[0] - warmup;
                Thread st = serverThread[0];
                if (st == null || b == 0 || sampledFor[0] == b || System.nanoTime() - b < 30_000_000L) continue;
                sampledFor[0] = b;
                StackTraceElement[] tr = st.getStackTrace();
                kind.put(tick, sort(tr));
                if (!print) continue;
                StringBuilder sb = new StringBuilder("slow tick " + tick + ":");
                for (int i = 0; i < Math.min(tr.length, 40); i++) sb.append("\n    at ").append(tr[i]);
                // and what the other threads are in meanwhile (worldgen, saving, loading)
                for (var e : Thread.getAllStackTraces().entrySet()) {
                    if (e.getKey() == st) continue;
                    StackTraceElement[] w = e.getValue();
                    boolean busy = false;
                    for (StackTraceElement f : w) busy |= f.getClassName().startsWith("horizons.") || f.getClassName().contains("ChunkMap")
                            || f.getClassName().contains("Storage") || f.getClassName().contains("ChunkGenerat");
                    if (!busy) continue;
                    sb.append("\n  thread ").append(e.getKey().getName()).append(":");
                    for (int i = 0; i < Math.min(w.length, 12); i++) sb.append("\n    at ").append(w[i]);
                }
                stacks.add(sb.toString());
            }
        }, "pack-tests tick sampler");
        sampler.setDaemon(true);
        sampler.start();
        // the collectors' pause time inside each tick over the limit (said with the result: a pause is not the pack's work)
        List<java.lang.management.GarbageCollectorMXBean> gcs = java.lang.management.ManagementFactory.getGarbageCollectorMXBeans();
        long[] gcAt = {0};
        List<String> slow = new ArrayList<>();
        List<String> slowKinds = new ArrayList<>();
        List<Double> slowMs = new ArrayList<>();
        ServerTickEvents.START_SERVER_TICK.register(s -> {
            serverThread[0] = Thread.currentThread();
            gcAt[0] = gcs.stream().mapToLong(g -> Math.max(0, g.getCollectionTime())).sum();
            if (done[0]) return;
            int t = n[0];
            if (t % 10 == 0) {
                ChunkPos next = new ChunkPos(start.x() + t / 10, start.z());
                level.getChunkSource().addTicketWithRadius(TicketType.FORCED, next, radius);
                if (held[0] != null) level.getChunkSource().removeTicketWithRadius(TicketType.FORCED, held[0], radius);
                held[0] = next;
                // as a player flying there would be: Ranges builds the map's tiles ahead of it (a chunk a 10 ticks east)
                if (t % 20 == 0) ranges("ahead", new Class<?>[] {MinecraftServer.class, double.class, double.class, double.class, double.class},
                        s, next.x() * 16.0 + 8.0, next.z() * 16.0 + 8.0, 1.6, 0.0);
            }
            began[0] = System.nanoTime();
        });
        ServerTickEvents.END_SERVER_TICK.register(s -> {
            if (done[0]) return;
            long took = System.nanoTime() - began[0];
            began[0] = 0;
            int t = n[0]++;
            // (tiles counted from the warm-up's end: a build said to be "during the run" happened while ticks were timed)
            if (t == warmup - 1) tiles[0] = tilesBuilt(level.getSeed());
            if (t >= warmup) times[t - warmup] = took;
            if (t >= warmup && took > LIMIT_NS) {
                long gc = gcs.stream().mapToLong(g -> Math.max(0, g.getCollectionTime())).sum() - gcAt[0];
                // (the sampler may still be writing this tick's kind: a moment's grace)
                String k = kind.get(t - warmup);
                for (int i = 0; k == null && i < 5; i++) {
                    try { Thread.sleep(1); } catch (InterruptedException e) { break; }
                    k = kind.get(t - warmup);
                }
                if (k == null) k = "unsampled";
                // a collector pause inside a trial chamber's wait fails the tick only when the pause is what took it past
                // the limit (the tick less the pause is within it); otherwise the wait alone was over the limit
                if (gc > 10 && TRIAL.equals(k) && took - gc * 1_000_000L <= LIMIT_NS)
                    k = "collector pause in a trial chamber's wait";
                slowKinds.add(k);
                slowMs.add(took / 1e6);
                slow.add(String.format("tick %d: %.1f ms, %s; collectors' pauses about %d ms", t - warmup, took / 1e6, k, gc));
            }
            if (n[0] == warmup + ticks) {
                done[0] = true;
                tiles[1] = tilesBuilt(level.getSeed());
                long[] sorted = times.clone();
                Arrays.sort(sorted);
                long over = Arrays.stream(times).filter(x -> x > LIMIT_NS).count();
                double mean = Arrays.stream(times).average().orElse(0) / 1e6;
                List<String> lines = new ArrayList<>();
                lines.add("tick " + loaded + "; generator " + generator + "; seed " + level.getSeed() + "; from chunk "
                        + start.x() + " " + start.z() + " east, radius " + radius);
                lines.add(String.format("ticks %d after %d warm-up: mean %.2f ms, p99 %.2f ms, max %.2f ms, over 50 ms: %d",
                        ticks, warmup, mean, sorted[(int) (ticks * 0.99) - 1] / 1e6, sorted[ticks - 1] / 1e6, over));
                if (edge != null) lines.add("map tiles built during the run: " + (tiles[1] - tiles[0]) + " (start "
                        + edge[0] + " " + edge[1] + ", " + Integer.getInteger("pack_tests.lead", LEAD) + " blocks west of a tile edge)");
                if (trial != null) lines.add("start " + start.x() * 16 + " " + start.z() * 16 + ", " + TRIAL_LEAD
                        + " blocks west of the trial chamber at " + trial.getX() + " " + trial.getZ());
                lines.addAll(slow);
                int waits = 0, other = 0;
                double waitMax = 0, waitSum = 0;
                for (int i = 0; i < slowKinds.size(); i++) {
                    if (TRIAL.equals(slowKinds.get(i))) {
                        waits++;
                        waitMax = Math.max(waitMax, slowMs.get(i));
                        waitSum += slowMs.get(i);
                    } else other++;
                }
                lines.add(String.format("trial-chamber waits (vanilla's, not failed): %d, max %.1f ms, mean %.1f ms", waits, waitMax,
                        waits == 0 ? 0.0 : waitSum / waits));
                lines.add("other ticks over 50 ms (failed): " + other);
                boolean newTile = edge == null || tiles[1] > tiles[0];
                lines.add(other > 0 ? "FAIL " + other + " ticks over 50 ms that are not a trial chamber's wait"
                        : !newTile ? "FAIL no map tile was built during the run" : "PASS");
                if (!stacks.isEmpty()) synchronized (stacks) { stacks.forEach(System.out::println); }
                Harness.finish(s, lines);
            }
        });
    }

    static final String TRIAL = "a trial chamber's wait";

    /** A slow tick's kind, from the server thread's stack (the pass rule, in the class's comment). */
    static String sort(StackTraceElement[] tr) {
        boolean pack = false, getChunk = false, signal = false, chamber = false;
        for (StackTraceElement f : tr) {
            String c = f.getClassName(), m = f.getMethodName();
            pack |= c.startsWith("horizons.");
            getChunk |= c.endsWith("ServerChunkCache") && m.equals("getChunk");
            signal |= m.equals("updateNeighbourForOutputSignal");
            chamber |= c.contains("VaultBlockEntity") || c.contains("TrialSpawner");
        }
        if (pack) return "the pack's code on the server thread";
        if (getChunk && signal && chamber) return TRIAL;
        return "other (" + (tr.length > 0 ? tr[Math.min(tr.length - 1, 8)] : "?") + ")";
    }

    /** The trial chamber nearest spawn (within 100 chunks), or null. */
    static BlockPos nearestTrialChamber(ServerLevel level, BlockPos spawn) {
        var structures = level.registryAccess().lookupOrThrow(net.minecraft.core.registries.Registries.STRUCTURE);
        var set = net.minecraft.core.HolderSet.direct(structures.getOrThrow(net.minecraft.world.level.levelgen.structure.BuiltinStructures.TRIAL_CHAMBERS));
        var found = level.getChunkSource().getGenerator().findNearestMapStructure(level, set, spawn, 100, false);
        return found == null ? null : found.getFirst();
    }

    /** A static of Ranges' TileAhead, by reflection (null without Ranges). */
    static Object ranges(String method, Class<?>[] types, Object... args) {
        try {
            return Class.forName("horizons.ranges.mc.TileAhead").getMethod(method, types).invoke(null, args);
        } catch (ReflectiveOperationException | LinkageError e) {
            return null;
        }
    }

    static int tilesBuilt(long seed) {
        Object n = ranges("tilesBuilt", new Class<?>[] {long.class}, seed);
        return n == null ? 0 : (Integer) n;
    }
}
