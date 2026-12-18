package horizons.ranges.mc;

import horizons.ranges.map.World;
import horizons.ranges.map.caves.deep.Deep;
import horizons.ranges.map.caves.deep.Reach;
import horizons.ranges.map.caves.deep.River;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Locale;
import java.util.PriorityQueue;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.tags.FluidTags;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.levelgen.Heightmap;

/**
 * The check that every way to an underground river leads to its water, on a real server (a render place of mode
 * {@code ways}: gradlew :ranges:runRender -PrenderSeed=N -PrenderPlaces=NAME,X,Z,HALF,ways). For each river whose
 * course starts in the square of half-side HALF round X Z, from the top of its sinkhole (the funnel's middle, a block
 * under the map's ground) and from each passage's top chamber, a search walks the real blocks a player can pass
 * (air, water, plants: not rock, not lava), six-way, until it meets the river's own water (a block of its channel at or
 * under its level). Writes {@code ways-NAME.txt}: a line a way, PASS with the walk's length or FAIL with what the
 * shaft's column and the channel under it hold; the last line PASS or FAIL for the whole.
 */
final class WaysCheck {
    private WaysCheck() {}

    /** The most blocks one search visits. */
    static final int LIMIT = 400_000;
    /** Each sinkhole's columns written out, pass or fail (-Dranges.ways.detail=true; a failed one's always). */
    static final boolean DETAIL = Boolean.getBoolean("ranges.ways.detail");

    /** Runs the check, a river a server task (a server's watchdog stops a task that runs a minute), then {@code done}. */
    static void run(MinecraftServer server, Render.Place p, Path out, Runnable done) {
        ServerLevel level = server.overworld();
        World w = World.of(level.getSeed());
        int h = p.size();
        List<String> lines = new ArrayList<>();
        lines.add(String.format(Locale.ROOT, "seed %d, rivers starting within %d of %d %d", level.getSeed(), h, p.x(), p.z()));
        IdentityHashMap<River, Boolean> seen = new IdentityHashMap<>();
        List<Deep> sites = new ArrayList<>();
        for (Deep s : Deep.sitesIn(w, p.x() - h, p.z() - h, p.x() + h, p.z() + h)) {
            if (!(s.plan instanceof River r) || seen.put(r, true) != null) continue;
            double[] a = r.points()[0];
            if (Math.abs(a[0] - p.x()) <= h && Math.abs(a[1] - p.z()) <= h) sites.add(s);
        }
        int[] counts = new int[4];
        long t0 = System.nanoTime();
        next(server, level, w, sites, 0, lines, counts, () -> {
            lines.add(String.format(Locale.ROOT, "%d rivers (%d high), %d ways, %d failed, %d closed by a geode, %.1f s", sites.size(), counts[2], counts[0], counts[1], counts[3],
                    (System.nanoTime() - t0) / 1e9));
            lines.add(counts[1] == 0 && counts[0] > 0 ? "PASS" : "FAIL");
            for (String l : lines) RangesMod.LOG.info("[mod ranges] ways check: {}", l);
            try {
                Files.createDirectories(out);
                Files.write(out.resolve("ways-" + p.name() + ".txt"), lines);
            } catch (IOException e) {
                RangesMod.LOG.error("[mod ranges] ways check {}: {}", p.name(), e.toString());
            }
            done.run();
        });
    }

    private static void next(MinecraftServer server, ServerLevel level, World w, List<Deep> sites, int i, List<String> lines, int[] counts,
            Runnable done) {
        if (i >= sites.size()) {
            done.run();
            return;
        }
        // (queued from a timer's thread, never run at once: each river its own task, the server ticking between)
        java.util.concurrent.CompletableFuture.delayedExecutor(10, java.util.concurrent.TimeUnit.MILLISECONDS, server).execute(() -> {
            one(level, w, sites.get(i), lines, counts);
            next(server, level, w, sites, i + 1, lines, counts, done);
        });
    }

    /** One river's ways: counts {ways, failed, high rivers, closed by a geode}. */
    private static void one(ServerLevel level, World w, Deep s, List<String> lines, int[] counts) {
        River r = (River) s.plan;
        double[] a = r.points()[0];
        int[] lv = r.levels();
        if (lv[0] > Deep.TOP) counts[2]++;
        lines.add(String.format(Locale.ROOT, "river at %d %d, levels %d..%d, box %d %d %d .. %d %d %d", (int) a[0], (int) a[1],
                lv[0], lv[lv.length - 1], s.min[0], s.min[1], s.min[2], s.max[0], s.max[1], s.max[2]));
        double[] sink = Reach.sink(r);
        if (sink != null) {
            counts[0]++;
            int x = (int) Math.floor(sink[0]), z = (int) Math.floor(sink[1]);
            int top = level.getChunk(x >> 4, z >> 4).getHeight(Heightmap.Types.MOTION_BLOCKING_NO_LEAVES, x & 15, z & 15);
            // (from inside the funnel, just under the map's ground: the whole shaft is walked)
            int[] start = startNear(level, x, (int) Math.floor(sink[2]) - 1, z);
            String res = walk(level, w, s, start);
            // (and the shaft itself open: a plug a walk finds a way round is still a plug)
            String plug = plugs(level, r, sink);
            if (!plug.isEmpty()) res = "FAIL (shaft plugged: " + plug + "); " + res;
            if (DETAIL || res.startsWith("FAIL")) {
                res += "; shaft column " + column(level, x, (int) sink[4] - 8, (int) sink[2] + 2, z);
                for (int[] dd : new int[][] {{1, 0}, {-1, 0}, {0, 1}, {0, -1}})
                    res += "; at " + (x + dd[0]) + " " + (z + dd[1]) + " " + column(level, x + dd[0], (int) sink[4] - 8, (int) sink[2] + 2, z + dd[1]);
            }
            if (res.startsWith("FAIL")) {
                counts[1]++;
                int[] wt = Reach.water(r, sink[0], sink[1]);
                res += "; channel at " + wt[0] + " " + wt[2] + " (level " + wt[1] + "): " + column(level, wt[0], wt[1] - 4, wt[1] + 3, wt[2]);
            }
            lines.add(String.format(Locale.ROOT, "  sinkhole %d %d (map ground %.0f, real top %d, bottom %d): %s", x, z, sink[2], top,
                    (int) sink[4], res));
        }
        int[][] tops = Reach.passageTops(r);
        double[][][] paths = r.ways() == null ? new double[0][][] : r.ways().paths();
        for (int k = 0; k < tops.length; k++) {
            int[] t = tops[k];
            counts[0]++;
            int[] start = startNear(level, t[0], t[1] + 1, t[2]);
            String res = walk(level, w, s, start);
            if (res.startsWith("FAIL")) {
                String closed = blocked(level, paths[k]);
                // (vanilla's geodes are kept off the ways, mc/Features: one closing a passage is a fault too, named apart)
                counts[1]++;
                if (closed.contains("amethyst") || closed.contains("smooth_basalt")) {
                    counts[3]++;
                    res = "FAIL (closed by a vanilla geode)" + res.substring(4);
                }
                res += "; " + closed;
                double[][] q = paths[k];
                int[] wt = Reach.water(r, q[0][0], q[2][0]);
                res += String.format(Locale.ROOT, "; foot %d %d %d; channel at %d %d (level %d): %s", (int) q[0][0], (int) Math.round(q[1][0]),
                        (int) q[2][0], wt[0], wt[2], wt[1], column(level, wt[0], wt[1] - 4, wt[1] + 6, wt[2]));
            }
            lines.add(String.format(Locale.ROOT, "  passage top %d %d %d: %s", t[0], t[1], t[2], res));
        }
    }

    private static BlockState at(ServerLevel level, BlockPos.MutableBlockPos pos, int x, int y, int z) {
        return level.getChunk(x >> 4, z >> 4).getBlockState(pos.set(x, y, z));
    }

    private static boolean passable(ServerLevel level, BlockPos.MutableBlockPos pos, int x, int y, int z) {
        BlockState s = at(level, pos, x, y, z);
        if (s.getFluidState().is(FluidTags.LAVA)) return false;
        return s.isAir() || s.getFluidState().is(FluidTags.WATER) || s.getCollisionShape(level, pos).isEmpty();
    }

    /** The open block nearest x y z (within 3 blocks), or x y z itself. */
    private static int[] startNear(ServerLevel level, int x, int y, int z) {
        BlockPos.MutableBlockPos pos = new BlockPos.MutableBlockPos();
        for (int r = 0; r <= 3; r++)
            for (int dy = -r; dy <= r; dy++)
                for (int dz = -r; dz <= r; dz++)
                    for (int dx = -r; dx <= r; dx++) {
                        if (Math.max(Math.abs(dy), Math.max(Math.abs(dx), Math.abs(dz))) != r) continue;
                        if (passable(level, pos, x + dx, y + dy, z + dz)) return new int[] {x + dx, y + dy, z + dz};
                    }
        return new int[] {x, y, z};
    }

    private static long key(int x, int y, int z) {
        return ((long) (x & 0x3FFFFFF) << 38) | ((long) (z & 0x3FFFFFF) << 12) | (y & 0xFFF);
    }

    /** A walk from start through passable blocks in the site's box, nearest the river's water first. */
    private static String walk(ServerLevel level, World w, Deep s, int[] start) {
        BlockPos.MutableBlockPos pos = new BlockPos.MutableBlockPos();
        if (!passable(level, pos, start[0], start[1], start[2]))
            return "FAIL (no open block at the start " + start[0] + " " + start[1] + " " + start[2] + ": " + name(at(level, pos, start[0], start[1], start[2])) + ")";
        River r = (River) s.plan;
        int lowest = s.min[1];
        int x0 = s.min[0] - 4, x1 = s.max[0] + 4, z0 = s.min[2] - 4, z1 = s.max[2] + 4;
        // (the search: a queue by the straight distance down to the river's water under the block, plus the walk so far)
        HashMap<Long, Integer> dist = new HashMap<>();
        PriorityQueue<long[]> q = new PriorityQueue<>((a, b) -> Long.compare(a[0], b[0]));
        dist.put(key(start[0], start[1], start[2]), 0);
        q.add(new long[] {0, start[0], start[1], start[2]});
        int[][] d = {{1, 0, 0}, {-1, 0, 0}, {0, 0, 1}, {0, 0, -1}, {0, -1, 0}, {0, 1, 0}};
        int highest = start[1] + 2;
        while (!q.isEmpty() && dist.size() < LIMIT) {
            long[] e = q.poll();
            int x = (int) e[1], y = (int) e[2], z = (int) e[3];
            int g = dist.get(key(x, y, z));
            Deep.Channel ch = Deep.channel(w, x, z);
            if (ch != null && y <= ch.level() && y > ch.level() - 6 && at(level, pos, x, y, z).getFluidState().is(FluidTags.WATER))
                return String.format(Locale.ROOT, "PASS (water at %d %d %d after %d blocks, %d searched)", x, y, z, g, dist.size());
            for (int[] dd : d) {
                int nx = x + dd[0], ny = y + dd[1], nz = z + dd[2];
                if (nx < x0 || nx > x1 || nz < z0 || nz > z1 || ny < lowest - 2 || ny > highest) continue;
                long k = key(nx, ny, nz);
                if (dist.containsKey(k) || !passable(level, pos, nx, ny, nz)) continue;
                dist.put(k, g + 1);
                int[] wt = Reach.water(r, nx, nz);
                long hgt = (long) (Math.abs(ny - wt[1]) + Math.hypot(nx - wt[0], nz - wt[2]));
                q.add(new long[] {g + 1 + hgt, nx, ny, nz});
            }
        }
        return "FAIL (no river water reached: " + dist.size() + " blocks searched" + (dist.size() >= LIMIT ? ", the limit" : "") + ")";
    }

    /** Along a passage's samples (from its foot up), the stretches where the block over its floor isn't open. */
    private static String blocked(ServerLevel level, double[][] path) {
        BlockPos.MutableBlockPos pos = new BlockPos.MutableBlockPos();
        StringBuilder sb = new StringBuilder("closed along it:");
        int n = 0;
        java.util.TreeSet<String> all = new java.util.TreeSet<>();
        for (int i = 0; i < path[0].length; i++) {
            int x = (int) Math.floor(path[0][i]), y = (int) Math.round(path[1][i]) + 1, z = (int) Math.floor(path[2][i]);
            if (passable(level, pos, x, y, z) || passable(level, pos, x, y + 1, z)) continue;
            all.add(name(at(level, pos, x, y, z)));
            if (n++ < 6) sb.append(' ').append(i).append('@').append(x).append(' ').append(y).append(' ').append(z).append('=')
                    .append(name(at(level, pos, x, y, z)));
        }
        return n == 0 ? "open all along its middle" : sb.append(" (").append(n).append(" of ").append(path[0].length).append(": ").append(all).append(")").toString();
    }

    /**
     * The heights at which the sinkhole's shaft (its funnel's floor down to the tunnel) is closed right across: none of
     * the blocks it plans open there is passable (air, a plant, water to swim). "" if none.
     */
    private static String plugs(ServerLevel level, River r, double[] sink) {
        BlockPos.MutableBlockPos pos = new BlockPos.MutableBlockPos();
        int x0 = (int) Math.floor(sink[0] - sink[3] - 2), z0 = (int) Math.floor(sink[1] - sink[3] - 2);
        int x1 = (int) Math.ceil(sink[0] + sink[3] + 2), z1 = (int) Math.ceil(sink[1] + sink[3] + 2);
        StringBuilder where = new StringBuilder();
        int n = 0;
        for (int y = (int) sink[4]; y < (int) Math.floor(sink[2]) - 1; y++) {
            int planned = 0, open = 0;
            java.util.TreeMap<String, Integer> names = new java.util.TreeMap<>();
            for (int z = z0; z <= z1; z++)
                for (int x = x0; x <= x1; x++) {
                    if (!Reach.sinkOpens(r, x, y, z)) continue;
                    planned++;
                    if (passable(level, pos, x, y, z)) open++;
                    else names.merge(name(at(level, pos, x, y, z)), 1, Integer::sum);
                }
            if (planned == 0 || open > 0) continue;
            if (n++ < 4) where.append(" y ").append(y).append(' ').append(names);
        }
        return n == 0 ? "" : n + " heights closed:" + where;
    }

    private static String name(BlockState s) {
        return BuiltInRegistries.BLOCK.getKey(s.getBlock()).getPath();
    }

    /** Column x z from y1 down to y0, runs of the same block: "name xN, ...". */
    private static String column(ServerLevel level, int x, int y0, int y1, int z) {
        BlockPos.MutableBlockPos pos = new BlockPos.MutableBlockPos();
        StringBuilder sb = new StringBuilder();
        String last = null;
        int run = 0, from = y1;
        for (int y = y1; y >= y0; y--) {
            BlockState s = at(level, pos, x, y, z);
            String n = name(s) + (s.getFluidState().isEmpty() || s.getFluidState().isSource() ? "" : "~");
            if (n.equals(last)) {
                run++;
                continue;
            }
            if (last != null) sb.append(from).append(':').append(last).append(run > 1 ? " x" + run : "").append(", ");
            last = n;
            run = 1;
            from = y;
        }
        sb.append(from).append(':').append(last).append(run > 1 ? " x" + run : "");
        return sb.toString();
    }
}
