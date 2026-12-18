package horizons.ranges.mc;

import horizons.ranges.map.World;
import horizons.ranges.map.caves.deep.Deep;
import horizons.ranges.map.caves.deep.River;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.TicketType;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.block.state.BlockState;

/**
 * The supports check (gradlew :ranges:supportCheck, part of check; off unless the system property
 * {@code ranges.supportCheck} names a result file): a Ranges server at James's RC2 seed generates boxes round the places
 * where Ranges' caves, their restyle, the deep rivers' ways and the summits change the ground, and counts every block
 * whose own {@code canSurvive} is false (a plant over air or on the wrong block, a vine or lichen on nothing, a cane
 * with no water, a hanging root with nothing over it...). It must be zero. Each place loads its chunks to FULL in a
 * radius of {@link #R} chunks round its middle and counts the inner ones (radius R - 1: their neighbours all decorated),
 * every height.
 */
public final class SupportCheck {
    private SupportCheck() {}

    /** James's RC2 world (the floating grass at 2418 54 2040, ranges:oasis_caves). */
    public static final long SEED = 2121785244108835989L;
    static final int R = 3;

    record Place(String name, int x, int z) {}

    /**
     * The places at {@link #SEED} (found in James's RC2 save by their biomes, and by the map for the river): his spot by
     * an oasis pool, the desert caves, the crystal, mushroom and copper regions, vanilla's lush caves, a summit (jagged
     * peaks), and a deep river's sinkhole and a passage's top chamber (chosen from the map at the run).
     */
    static final List<Place> PLACES = List.of(
            new Place("james-oasis", 2418, 2040),
            new Place("desert-caves", 2488, 2200),
            new Place("crystal", 2664, 2312),
            new Place("mushroom", 264, 56),
            new Place("copper", 264, 392),
            new Place("lush", 1928, 2520),
            new Place("summit", -1064, -88));

    static void register() {
        String out = System.getProperty("ranges.supportCheck");
        if (out == null || out.isBlank()) return;
        Path file = Path.of(out);
        // (a stuck server never hangs the build: the process ends after 15 minutes, the result saying so)
        Thread dog = new Thread(() -> {
            try {
                Thread.sleep(900_000L);
            } catch (InterruptedException e) {
                return;
            }
            try {
                Files.write(file, List.of("FAIL: TIMEOUT after 900 s"));
            } catch (IOException ignored) {
            }
            Runtime.getRuntime().halt(2);
        }, "ranges supports watchdog");
        dog.setDaemon(true);
        dog.start();
        ServerLifecycleEvents.SERVER_STARTED.register(server -> {
            List<String> lines = new ArrayList<>();
            ServerLevel level = server.overworld();
            if (!(level.getChunkSource().getGenerator() instanceof RangesChunkGenerator g) || g.world() == null
                    || level.getSeed() != SEED) {
                finish(server, file, List.of("FAIL: not a Ranges world at seed " + SEED + " (" + level.getSeed() + ")"));
                return;
            }
            List<Place> places = new ArrayList<>(PLACES);
            places.addAll(riverPlaces(g.world()));
            lines.add("seed " + SEED + ", fixes " + (Supports.ON ? "on" : "off (ranges.supports=off)"));
            next(server, level, file, places, 0, lines, new long[1]);
        });
    }

    /** The deep river nearest 0 0 with a sinkhole: its sinkhole and its first passage's top chamber. */
    static List<Place> riverPlaces(World world) {
        River best = null;
        double bd = Double.MAX_VALUE;
        for (Deep s : Deep.sitesIn(world, -3000, -3000, 3000, 3000)) {
            if (!(s.plan instanceof River r) || r.ways() == null || r.ways().sinkAt() == null) continue;
            int[] k = r.ways().sinkAt();
            double d = Math.hypot(k[0], k[2]);
            if (d < bd && r.ways().passageEnds().length > 0) {
                bd = d;
                best = r;
            }
        }
        if (best == null) return List.of();
        int[] k = best.ways().sinkAt();
        int[] e = best.ways().passageEnds()[0];
        return List.of(new Place("river-sinkhole", k[0], k[2]), new Place("river-passage", e[3], e[5]));
    }

    private static void next(MinecraftServer server, ServerLevel level, Path file, List<Place> places, int i, List<String> lines,
            long[] total) {
        if (i >= places.size()) {
            lines.add("total " + total[0]);
            lines.add(total[0] == 0 ? "PASS" : "FAIL: " + total[0] + " unsupported blocks");
            finish(server, file, lines);
            return;
        }
        Place p = places.get(i);
        ChunkPos mid = new ChunkPos(p.x() >> 4, p.z() >> 4);
        long t0 = System.nanoTime();
        level.getChunkSource().addTicketAndLoadWithRadius(TicketType.FORCED, mid, R).thenRunAsync(() -> {
            Map<String, Integer> by = new TreeMap<>();
            List<String> where = new ArrayList<>();
            int n = 0;
            BlockPos.MutableBlockPos pos = new BlockPos.MutableBlockPos();
            int r = R - 1;
            int xa = (mid.x() - r) << 4, xb = ((mid.x() + r) << 4) + 15, za = (mid.z() - r) << 4, zb = ((mid.z() + r) << 4) + 15;
            for (int x = xa; x <= xb; x++)
                for (int z = za; z <= zb; z++)
                    for (int y = level.getMinY(); y < level.getMinY() + level.getHeight(); y++) {
                        BlockState s = level.getBlockState(pos.set(x, y, z));
                        if (!Supports.mayFail(s) || s.canSurvive(level, pos)) continue;
                        String name = BuiltInRegistries.BLOCK.getKey(s.getBlock()).getPath();
                        String under = BuiltInRegistries.BLOCK.getKey(level.getBlockState(pos.below()).getBlock()).getPath();
                        by.merge(name, 1, Integer::sum);
                        if (where.size() < 12) where.add(x + " " + y + " " + z + " " + name + " on " + under);
                        n++;
                    }
            total[0] += n;
            lines.add(String.format("%s %d %d (x %d..%d z %d..%d): %d unsupported %s (%.1f s)", p.name(), p.x(), p.z(), xa, xb, za, zb,
                    n, by, (System.nanoTime() - t0) / 1e9));
            for (String w : where) lines.add("  " + w);
            level.getChunkSource().removeTicketWithRadius(TicketType.FORCED, mid, R);
            next(server, level, file, places, i + 1, lines, total);
        }, server);
    }

    private static void finish(MinecraftServer server, Path file, List<String> lines) {
        try {
            if (file.getParent() != null) Files.createDirectories(file.getParent());
            Files.write(file, lines);
        } catch (IOException e) {
            RangesMod.LOG.error("[mod ranges] supports check: {}", e.toString());
        }
        lines.forEach(l -> RangesMod.LOG.info("[mod ranges] supports: {}", l));
        server.halt(false);
    }
}
