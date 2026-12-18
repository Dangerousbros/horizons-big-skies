package horizons.ranges.mc;

import horizons.ranges.map.Locate;
import horizons.ranges.map.World;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.TreeMap;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.TicketType;
import net.minecraft.tags.BlockTags;
import net.minecraft.tags.FluidTags;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.block.state.BlockState;

/**
 * The check of {@code /ranges locate} on a real server (a render place of mode {@code locate}: gradlew
 * :ranges:runRender -PrenderSeed=N -PrenderPlaces=NAME,X,Z,RADIUS,locate): from column X Z, each kind is looked for as
 * the command does (on its thread, the answer handed to the server thread), the chunks round the answer are generated,
 * and the real blocks are read: whether a player can stand at the answer, and whether its mark is what the answer
 * says (an opening to the sky, a pool's water, a cave's floor, a crater, ice). Writes {@code locate-NAME.txt}; a line
 * with FAIL for a kind found but not as claimed.
 */
final class LocateCheck {
    private LocateCheck() {}

    static void run(MinecraftServer server, Render.Place p, Path out, Runnable done) {
        ServerLevel level = server.overworld();
        World w = World.of(level.getSeed());
        List<String> lines = new ArrayList<>();
        lines.add(String.format(Locale.ROOT, "seed %d from %d %d, radius %d", level.getSeed(), p.x(), p.z(), p.size()));
        next(server, level, w, p, out, lines, 0, done);
    }

    private static void next(MinecraftServer server, ServerLevel level, World w, Render.Place p, Path out, List<String> lines,
            int i, Runnable done) {
        Locate.Kind[] kinds = Locate.Kind.values();
        if (i >= kinds.length) {
            try {
                Files.createDirectories(out);
                Files.write(out.resolve("locate-" + p.name() + ".txt"), lines);
            } catch (IOException e) {
                RangesMod.LOG.error("[mod ranges] locate check: {}", e.toString());
            }
            done.run();
            return;
        }
        Locate.Kind kind = kinds[i];
        BlockPos from = new BlockPos(p.x(), 80, p.z());
        Commands.search(server, w, kind, from, p.size(), a -> {
            if (a.found() == null) {
                log(lines, String.format(Locale.ROOT, "%-16s none within %d (%d ms)", kind.word, p.size(), a.millis()));
                next(server, level, w, p, out, lines, i + 1, done);
                return;
            }
            Locate.Found f = a.found();
            ChunkPos mid = new ChunkPos(f.x() >> 4, f.z() >> 4);
            int r = 2 + (int) Math.ceil(Math.hypot(f.mark()[0] - f.x(), f.mark()[2] - f.z()) / 16.0);
            level.getChunkSource().addTicketAndLoadWithRadius(TicketType.FORCED, mid, r).thenRunAsync(() -> {
                int y = Commands.settle(level, f);
                String stand = stand(level, f.x(), y, f.z());
                String mark = mark(level, f);
                boolean ok = stand.startsWith("ok") && mark.startsWith("ok");
                log(lines, String.format(Locale.ROOT, "%-16s %s at %d %d %d (map y %d), %.0f away, %d ms: %s; stand %s; mark %d %d %d %s %s",
                        kind.word, ok ? "PASS" : "FAIL", f.x(), y, f.z(), f.y(), f.distance(), a.millis(), f.what(), stand,
                        f.mark()[0], f.mark()[1], f.mark()[2], f.expect(), mark));
                level.getChunkSource().removeTicketWithRadius(TicketType.FORCED, mid, r);
                next(server, level, w, p, out, lines, i + 1, done);
            }, server);
        });
    }

    private static void log(List<String> lines, String line) {
        lines.add(line);
        RangesMod.LOG.info("[mod ranges] locate check: {}", line);
    }

    private static BlockState at(ServerLevel level, int x, int y, int z) {
        return level.getBlockState(new BlockPos(x, y, z));
    }

    private static String name(BlockState s) {
        return BuiltInRegistries.BLOCK.getKey(s.getBlock()).getPath();
    }

    private static boolean open(BlockState s) {
        return !s.isSolid() && !s.getFluidState().is(FluidTags.LAVA);
    }

    private static String stand(ServerLevel level, int x, int y, int z) {
        BlockState feet = at(level, x, y, z), head = at(level, x, y + 1, z), under = at(level, x, y - 1, z);
        boolean ok = open(feet) && open(head) && (under.isSolid() || under.getFluidState().is(FluidTags.WATER));
        return (ok ? "ok" : "BAD") + " (" + name(under) + " / " + name(feet) + " / " + name(head) + ")";
    }

    private static String mark(ServerLevel level, Locate.Found f) {
        int x = f.mark()[0], y = f.mark()[1], z = f.mark()[2];
        switch (f.expect()) {
            case WATER -> {
                for (int dy = -2; dy <= 2; dy++)
                    for (int dz = -1; dz <= 1; dz++)
                        for (int dx = -1; dx <= 1; dx++) {
                            BlockState s = at(level, x + dx, y + dy, z + dz);
                            if (!s.getFluidState().isEmpty()) return "ok (" + name(s) + " at " + (x + dx) + " " + (y + dy) + " " + (z + dz) + ")";
                        }
                return "BAD (no fluid round it: " + name(at(level, x, y, z)) + ")";
            }
            case AIR -> {
                BlockState s = at(level, x, y, z), h = at(level, x, y + 1, z);
                return (open(s) && open(h) ? "ok" : "BAD") + " (" + name(s) + " / " + name(h) + ")";
            }
            case CAVE -> {
                BlockState s = at(level, x, y, z);
                boolean openHere = s.isAir() || s.getFluidState().is(FluidTags.WATER);
                int roof = Integer.MIN_VALUE;
                for (int yy = y + 1; yy <= y + 60; yy++) if (at(level, x, yy, z).isSolid()) {
                    roof = yy;
                    break;
                }
                return (openHere && roof != Integer.MIN_VALUE ? "ok" : "BAD") + " (" + name(s) + ", roof at " + (roof == Integer.MIN_VALUE ? "none" : roof) + ")";
            }
            case SKY -> {
                // (the opening's middle, or a block beside it: a shaft wanders a block)
                for (int[] d : new int[][] {{0, 0}, {1, 0}, {-1, 0}, {0, 1}, {0, -1}}) {
                    int solid = Integer.MIN_VALUE;
                    for (int yy = y; yy < level.getMaxY(); yy++) {
                        BlockState s = at(level, x + d[0], yy, z + d[1]);
                        // (a tree's crown over the opening does not close it)
                        if (s.isSolid() && !s.is(BlockTags.LEAVES) && !s.is(BlockTags.LOGS)) solid = yy;
                    }
                    if (solid == Integer.MIN_VALUE) {
                        int bottom = y;
                        while (bottom > level.getMinY() && !at(level, x + d[0], bottom - 1, z + d[1]).isSolid()) bottom--;
                        return "ok (open to the sky from y " + bottom + " at " + (x + d[0]) + " " + (z + d[1]) + ")";
                    }
                }
                return "BAD (solid over it)";
            }
            case BELOW -> {
                int top = level.getMaxY();
                while (top > level.getMinY() && at(level, x, top, z).isAir()) top--;
                return (top < y ? "ok" : "BAD") + " (top " + name(at(level, x, top, z)) + " at " + top + ")";
            }
            case ICE -> {
                // (the column, and how many of the 9 x 9 round it are topped with ice or snow)
                String here = null;
                int iced = 0;
                for (int dz = -4; dz <= 4; dz++)
                    for (int dx = -4; dx <= 4; dx++) {
                        int top = level.getMaxY();
                        while (top > level.getMinY() && !at(level, x + dx, top, z + dz).isSolid()) top--;
                        for (int yy = top + 1; yy >= top - 4; yy--) {
                            String n = name(at(level, x + dx, yy, z + dz));
                            if (n.contains("ice") || n.contains("snow")) {
                                iced++;
                                if (dx == 0 && dz == 0) here = n + " at " + yy;
                                break;
                            }
                        }
                    }
                // (its column iced, or a good share round it: a glacier's rock outcrops stand through the ice here and there)
                boolean ok = here != null || iced >= 20;
                return (ok ? "ok (" : "BAD (") + (here != null ? here : "none in its column") + "; " + iced + " of 81 round it)";
            }
            default -> {
                // the top blocks round it, for the record
                TreeMap<String, Integer> tops = new TreeMap<>();
                for (int dz = -6; dz <= 6; dz++)
                    for (int dx = -6; dx <= 6; dx++) {
                        int top = level.getMaxY();
                        while (top > level.getMinY() && !at(level, f.x() + dx, top, f.z() + dz).isSolid()) top--;
                        tops.merge(name(at(level, f.x() + dx, top, f.z() + dz)), 1, Integer::sum);
                    }
                return "ok (tops round it: " + tops + ")";
            }
        }
    }
}
