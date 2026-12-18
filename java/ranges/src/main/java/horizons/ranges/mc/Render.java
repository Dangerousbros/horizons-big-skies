package horizons.ranges.mc;

import java.awt.image.BufferedImage;
import java.io.BufferedWriter;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import javax.imageio.ImageIO;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.TicketType;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.levelgen.Heightmap;
import net.minecraft.world.level.material.MapColor;

/**
 * Renders of the generated world for the hand-over (not a test; off unless the system property {@code ranges.render}
 * names an output folder: gradlew :ranges:runRender). Once the server has started it loads each place's chunks to
 * FULL and writes, for a top-down place, {@code java-NAME.png} (each column's top block in its map colour, shaded by
 * the height to the north-west, water tinted by its depth), and for a cave, {@code java-NAME-dump.txt} ("x y z name"
 * for every block but stone and deepslate, the format ranges-preview's {@code inside dump} draws). Then it stops the
 * server.
 */
public final class Render {
    private Render() {}

    /** A place: top-down ({@code top}), a cave's dump ({@code cave}), or a deep river's reach ({@code flood}, RenderCaves). */
    record Place(String name, int x, int z, int size, int y, String mode) {}

    /** Seed 20261112's places, as ranges-preview's {@code places} and {@code peaks} name them. */
    static final List<Place> DEFAULT = List.of(
            new Place("coast", -192, -4416, 384, 0, "top"),
            new Place("mountains", 289, -1317, 512, 0, "top"),
            new Place("river-mouth", 4249, 1511, 384, 0, "top"),
            new Place("volcanic-island", 5610, 1072, 512, 0, "top"),
            new Place("cave", -1466, -806, 192, 58, "cave"));

    static void register() {
        String out = System.getProperty("ranges.render");
        if (out == null) return;
        if (System.getProperty("ranges.render.out") != null) out = System.getProperty("ranges.render.out");
        List<Place> places = places(System.getProperty("ranges.render.places"));
        Path dir = Path.of(out);
        ServerLifecycleEvents.SERVER_STARTED.register(server -> next(server, dir, places, 0));
    }

    /**
     * The places to render: {@link #DEFAULT}, or those {@code spec} names ({@code gradlew :ranges:runRender
     * -PrenderPlaces=... -PrenderSeed=...}), split by ';', each one of:
     * <ul>
     * <li>{@code name:x:z:size}: top-down, with its columns' tops dumped ({@code java-NAME-tops.txt});</li>
     * <li>{@code name,x,z,size,mode}: mode {@code top}, {@code cave} (y 58), {@code flood} (RenderCaves) or {@code locate}
     * (LocateCheck: size is the search's radius) or {@code ways} (WaysCheck: size is the square's half-side);</li>
     * <li>{@code name,x,z,fov,y,view:yaw:pitch}: a view from the eye at x y z (RenderView);</li>
     * <li>{@code name,x,z,size,y,cave}: cave {@code true} (a 192 x 128 x 192 box round x y z) or {@code false}
     * (top-down).</li>
     * </ul>
     */
    static List<Place> places(String spec) {
        if (spec == null || spec.isBlank()) return DEFAULT;
        List<Place> out = new java.util.ArrayList<>();
        for (String one : spec.split(";")) {
            one = one.trim();
            if (!one.contains(",")) {
                String[] f = one.split(":");
                out.add(new Place(f[0], Integer.parseInt(f[1]), Integer.parseInt(f[2]), Integer.parseInt(f[3]), 0, "tops"));
                continue;
            }
            String[] f = one.split(",");
            int x = Integer.parseInt(f[1]), z = Integer.parseInt(f[2]), size = Integer.parseInt(f[3]);
            if (f.length >= 6) {
                String mode = f[5].equals("true") ? "cave" : f[5].equals("false") ? "top" : f[5];
                out.add(new Place(f[0], x, z, size, Integer.parseInt(f[4]), mode));
            } else {
                out.add(new Place(f[0], x, z, size, 58, f[4]));
            }
        }
        return List.copyOf(out);
    }

    private static void next(MinecraftServer server, Path out, List<Place> places, int i) {
        if (i >= places.size()) {
            RangesMod.LOG.info("[mod ranges] render: done");
            server.halt(false);
            return;
        }
        Place p = places.get(i);
        if (p.mode().equals("locate")) {
            // (the check of /ranges locate from x z, size its radius: LocateCheck)
            LocateCheck.run(server, p, out, () -> next(server, out, places, i + 1));
            return;
        }
        if (p.mode().equals("ways")) {
            // (every way to the rivers starting in the square, walked down to the water on the real blocks: WaysCheck)
            WaysCheck.run(server, p, out, () -> next(server, out, places, i + 1));
            return;
        }
        if (p.mode().startsWith("view:")) {
            // (a view from inside the world, the eye at x y z: RenderView; its chunks loaded as the rays reach them)
            try {
                Files.createDirectories(out);
                RenderView.view(server.overworld(), p, out);
            } catch (IOException e) {
                RangesMod.LOG.error("[mod ranges] render {}: {}", p.name(), e.toString());
            }
            next(server, out, places, i + 1);
            return;
        }
        ServerLevel level = server.overworld();
        ChunkPos mid = new ChunkPos(p.x() >> 4, p.z() >> 4);
        int r = p.size() / 32 + 1;
        long t0 = System.nanoTime();
        level.getChunkSource().addTicketAndLoadWithRadius(TicketType.FORCED, mid, r).thenRunAsync(() -> {
            try {
                Files.createDirectories(out);
                switch (p.mode()) {
                    case "cave" -> dump(level, p, out.resolve("java-" + p.name() + "-dump.txt"));
                    case "flood" -> RenderCaves.flood(level, p, out);
                    case "tops" -> {
                        top(level, p, out.resolve("java-" + p.name() + ".png"));
                        tops(level, p, out.resolve("java-" + p.name() + "-tops.txt"));
                    }
                    default -> top(level, p, out.resolve("java-" + p.name() + ".png"));
                }
                RangesMod.LOG.info("[mod ranges] render {}: {} chunks round {} {} in {} s", p.name(), (2 * r + 1) * (2 * r + 1),
                        p.x(), p.z(), String.format("%.1f", (System.nanoTime() - t0) / 1e9));
            } catch (IOException e) {
                RangesMod.LOG.error("[mod ranges] render {}: {}", p.name(), e.toString());
            }
            level.getChunkSource().removeTicketWithRadius(TicketType.FORCED, mid, r);
            next(server, out, places, i + 1);
        }, server);
    }

    private static void top(ServerLevel level, Place p, Path file) throws IOException {
        int n = p.size(), x0 = p.x() - n / 2, z0 = p.z() - n / 2;
        int[][] h = new int[n + 1][n + 1];
        for (int j = 0; j <= n; j++)
            for (int i = 0; i <= n; i++) h[j][i] = level.getHeight(Heightmap.Types.OCEAN_FLOOR, x0 + i - 1, z0 + j - 1);
        BufferedImage img = new BufferedImage(n, n, BufferedImage.TYPE_INT_RGB);
        BlockPos.MutableBlockPos pos = new BlockPos.MutableBlockPos();
        for (int j = 0; j < n; j++)
            for (int i = 0; i < n; i++) {
                int x = x0 + i, z = z0 + j;
                int top = level.getHeight(Heightmap.Types.WORLD_SURFACE, x, z) - 1;
                int floor = h[j + 1][i + 1] - 1;
                BlockState s = level.getBlockState(pos.set(x, top, z));
                int rgb;
                if (!s.getFluidState().isEmpty() && floor < top) {
                    // water (or lava) over the floor: the floor's colour under a tint as deep as the water
                    BlockState f = level.getBlockState(pos.set(x, floor, z));
                    int base = color(level, f, pos);
                    int fluid = color(level, s, pos.set(x, top, z));
                    double a = Math.min(0.85, 0.35 + (top - floor) * 0.04);
                    rgb = blend(base, fluid, a);
                } else {
                    rgb = color(level, s, pos);
                }
                double shade = 1.0 + (h[j + 1][i + 1] - h[j][i]) * 0.08;
                img.setRGB(i, j, scale(rgb, Math.max(0.55, Math.min(1.3, shade))));
            }
        ImageIO.write(img, "png", file.toFile());
    }

    /**
     * Each column's ground ("x z y name": its top block under the trees, plants and snow layers) and what is seen on
     * it ("y name": the top block of all), for the measures of a place's surface.
     */
    private static void tops(ServerLevel level, Place p, Path file) throws IOException {
        int n = p.size(), x0 = p.x() - n / 2, z0 = p.z() - n / 2;
        BlockPos.MutableBlockPos pos = new BlockPos.MutableBlockPos();
        try (BufferedWriter w = Files.newBufferedWriter(file)) {
            for (int z = z0; z < z0 + n; z++)
                for (int x = x0; x < x0 + n; x++) {
                    int seen = level.getHeight(Heightmap.Types.WORLD_SURFACE, x, z) - 1;
                    int y = level.getHeight(Heightmap.Types.MOTION_BLOCKING_NO_LEAVES, x, z) - 1;
                    BlockState s = level.getBlockState(pos.set(x, y, z));
                    while (y > level.getMinY() && (s.is(net.minecraft.tags.BlockTags.LOGS) || s.is(net.minecraft.tags.BlockTags.LEAVES)
                            || s.getCollisionShape(level, pos).isEmpty() || !s.getFluidState().isEmpty() && !s.isSolid()))
                        s = level.getBlockState(pos.set(x, --y, z));
                    w.write(x + " " + z + " " + y + " " + BuiltInRegistries.BLOCK.getKey(s.getBlock()).getPath() + " " + seen + " "
                            + BuiltInRegistries.BLOCK.getKey(level.getBlockState(pos.set(x, seen, z)).getBlock()).getPath() + "\n");
                }
        }
    }

    private static int color(ServerLevel level, BlockState s, BlockPos pos) {
        MapColor c = s.getMapColor(level, pos);
        return c == null || c == MapColor.NONE ? 0x000000 : c.col;
    }

    private static int blend(int a, int b, double t) {
        int r = (int) (((a >> 16) & 255) * (1 - t) + ((b >> 16) & 255) * t);
        int g = (int) (((a >> 8) & 255) * (1 - t) + ((b >> 8) & 255) * t);
        int bl = (int) ((a & 255) * (1 - t) + (b & 255) * t);
        return r << 16 | g << 8 | bl;
    }

    private static int scale(int rgb, double f) {
        int r = Math.min(255, (int) (((rgb >> 16) & 255) * f));
        int g = Math.min(255, (int) (((rgb >> 8) & 255) * f));
        int b = Math.min(255, (int) ((rgb & 255) * f));
        return r << 16 | g << 8 | b;
    }

    /** The box ranges-preview's map view reads: 192 x 128 x 192 round the eye. */
    private static void dump(ServerLevel level, Place p, Path file) throws IOException {
        BlockPos.MutableBlockPos pos = new BlockPos.MutableBlockPos();
        try (BufferedWriter w = Files.newBufferedWriter(file)) {
            for (int y = p.y() - 48; y < p.y() + 80; y++)
                for (int z = p.z() - 96; z < p.z() + 96; z++)
                    for (int x = p.x() - 96; x < p.x() + 96; x++) {
                        BlockState s = level.getBlockState(pos.set(x, y, z));
                        String name = BuiltInRegistries.BLOCK.getKey(s.getBlock()).toString();
                        if (name.equals("minecraft:stone") || name.equals("minecraft:deepslate")) continue;
                        w.write(x + " " + y + " " + z + " " + name + "\n");
                    }
        }
    }
}
