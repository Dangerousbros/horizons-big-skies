package horizons.packtests;

import java.util.ArrayList;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.CompletableFuture;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.TicketType;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.block.entity.BlockEntity;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.chunk.LevelChunkSection;
import net.minecraft.world.level.chunk.status.ChunkStatus;

/**
 * The vanilla-unchanged probe (the Java side of Horizon's {@code features_probe} 24/24): on a vanilla world (the
 * server's {@code level-type=minecraft:normal}, seed 20261112) it generates a fixed set of 24 chunks to FULL, one
 * after another, and fingerprints each: every block state, every biome cell and every block entity's place and type.
 * Vanilla's own decoration across chunk borders follows thread timing (two runs of vanilla alone differed in 12 of
 * 24 chunks), so each chunk's neighbourhood is decorated in a fixed order ({@link #load}), and the server runs
 * with one worldgen thread ({@code max.bg.threads=1}) for its start-up too.
 * The Gradle task {@code vanillaUnchanged} runs it twice, with the pack's three mods and without, and needs all 24 the
 * same. (Entities are left out: they are saved and loaded apart from the chunk, and their UUIDs are random.)
 */
final class ChunkHashes {
    /** 20 overworld chunks from spawn out to 16 km, all kinds of ground; 2 in the Nether, 2 in the End. */
    static final int[][] OVERWORLD = {
        {0, 0}, {5, -3}, {-8, 12}, {20, 20}, {-30, 7}, {40, -25}, {64, 0}, {0, 64}, {-64, -64}, {100, 37},
        {-120, 80}, {150, -150}, {200, 10}, {-200, -30}, {12, 250}, {-7, -300}, {300, 300}, {-450, -410},
        {600, -650}, {1000, 1000},
    };
    static final int[][] NETHER = {{0, 0}, {30, -20}};
    static final int[][] END = {{100, 100}, {-90, 120}};

    static void run(MinecraftServer server, String loaded) {
        List<Object[]> jobs = new ArrayList<>();
        for (int[] c : OVERWORLD) jobs.add(new Object[] {Level.OVERWORLD, c});
        for (int[] c : NETHER) jobs.add(new Object[] {Level.NETHER, c});
        for (int[] c : END) jobs.add(new Object[] {Level.END, c});
        List<String> lines = new ArrayList<>();
        lines.add("hash seed " + server.overworld().getSeed() + "; " + loaded);
        long t0 = System.nanoTime();
        CompletableFuture<Void> chain = CompletableFuture.completedFuture(null);
        for (Object[] job : jobs) {
            @SuppressWarnings("unchecked")
            ResourceKey<Level> dim = (ResourceKey<Level>) job[0];
            int[] c = (int[]) job[1];
            chain = chain.thenCompose(v -> load(server, dim, c)).thenAccept(line -> lines.add(line));
        }
        chain.whenComplete((v, e) -> server.execute(() -> {
            if (e != null) lines.add("FAIL " + e);
            else lines.add(String.format("DONE %d chunks in %.1f s", jobs.size(), (System.nanoTime() - t0) / 1e9));
            Harness.finish(server, lines);
        }));
    }

    /**
     * Generates one chunk and hands back its line (dimension, x, z, hash), in a fixed order: first its 3 x 3 block of
     * chunks is taken to FEATURES one chunk at a time, west to east and north to south, each waiting for the last
     * (a chunk's FEATURES step needs only TERRAIN round it, so no other decoration runs meanwhile), then the chunk to
     * FULL (which needs its neighbours at FEATURES: all done). Every feature that can reach into the chunk is then
     * placed, always in the same order, and it is read before it has ever ticked.
     */
    private static CompletableFuture<String> load(MinecraftServer server, ResourceKey<Level> dim, int[] c) {
        ServerLevel level = server.getLevel(dim);
        CompletableFuture<?> chain = CompletableFuture.completedFuture(null);
        for (int dz = -1; dz <= 1; dz++)
            for (int dx = -1; dx <= 1; dx++) {
                int x = c[0] + dx, z = c[1] + dz;
                chain = chain.thenCompose(v -> onServer(server,
                        () -> level.getChunkSource().getChunkFuture(x, z, ChunkStatus.FEATURES, true)));
            }
        return chain
                .thenCompose(v -> onServer(server, () -> level.getChunkSource()
                        .addTicketAndLoadWithRadius(TicketType.PLAYER_LOADING, new ChunkPos(c[0], c[1]), 0)))
                .thenCompose(v -> onServer(server, () -> {
                    LevelChunk chunk = level.getChunk(c[0], c[1]);
                    if ((c[0] + "," + c[1]).equals(System.getProperty("pack_tests.dump"))) dump(chunk, dim);
                    return CompletableFuture.completedFuture(
                            String.format("%s %d %d %016x", dim.identifier(), c[0], c[1], hash(chunk)));
                }));
    }

    /** Runs {@code start} on the server thread and hands back the future it starts. */
    private static <T> CompletableFuture<T> onServer(MinecraftServer server,
            java.util.function.Supplier<CompletableFuture<T>> start) {
        CompletableFuture<T> out = new CompletableFuture<>();
        server.execute(() -> start.get().whenComplete((r, e) -> {
            if (e != null) out.completeExceptionally(e);
            else out.complete(r);
        }));
        return out;
    }

    private static final Map<BlockState, String> NAMES = new IdentityHashMap<>();

    static long hash(LevelChunk chunk) {
        long h = 0xcbf2_9ce4_8422_2325L;
        LevelChunkSection[] sections = chunk.getSections();
        for (LevelChunkSection s : sections) {
            for (int y = 0; y < 16; y++)
                for (int z = 0; z < 16; z++)
                    for (int x = 0; x < 16; x++) {
                        BlockState b = s.getBlockState(x, y, z);
                        h = str(h, NAMES.computeIfAbsent(b, BlockState::toString));
                    }
            for (int y = 0; y < 4; y++)
                for (int z = 0; z < 4; z++)
                    for (int x = 0; x < 4; x++)
                        h = str(h, s.getBiome(x, y, z).unwrapKey().map(k -> k.identifier().toString()).orElse("?"));
        }
        Map<Long, String> entities = new TreeMap<>();
        for (Map.Entry<BlockPos, BlockEntity> e : chunk.getBlockEntities().entrySet())
            entities.put(e.getKey().asLong(), String.valueOf(BuiltInRegistries.BLOCK_ENTITY_TYPE.getKey(e.getValue().getType())));
        for (Map.Entry<Long, String> e : entities.entrySet()) h = str(str(h, Long.toString(e.getKey())), e.getValue());
        return h;
    }

    /** For finding what differs: every block, biome cell and block entity of a chunk, one a line. */
    private static void dump(LevelChunk chunk, ResourceKey<Level> dim) {
        List<String> out = new ArrayList<>();
        int minY = chunk.getMinY();
        LevelChunkSection[] sections = chunk.getSections();
        for (int i = 0; i < sections.length; i++)
            for (int y = 0; y < 16; y++)
                for (int z = 0; z < 16; z++)
                    for (int x = 0; x < 16; x++)
                        out.add(x + " " + (minY + i * 16 + y) + " " + z + " " + sections[i].getBlockState(x, y, z));
        for (int i = 0; i < sections.length; i++)
            for (int y = 0; y < 4; y++)
                for (int z = 0; z < 4; z++)
                    for (int x = 0; x < 4; x++)
                        out.add("biome " + x + " " + (i * 4 + y) + " " + z + " " + sections[i].getBiome(x, y, z).unwrapKey());
        chunk.getBlockEntities().forEach((p, e) -> out.add("entity " + p + " " + e.getType()));
        try {
            java.nio.file.Files.write(java.nio.file.Path.of("dump.txt"), out);
        } catch (java.io.IOException e) {
            e.printStackTrace();
        }
    }

    private static long str(long h, String s) {
        for (int i = 0; i < s.length(); i++) {
            h ^= s.charAt(i);
            h *= 0x0100_0000_01b3L;
        }
        h ^= 0xFF;
        return h * 0x0100_0000_01b3L;
    }
}
