package horizons.packtests;

import java.util.List;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.TicketType;
import net.minecraft.world.level.ChunkPos;

/**
 * The proof's pre-generation timer (java-proof/ranges-java pregen.ps1): every chunk within {@code pack_tests.radius}
 * (default 24, so 49 x 49) of chunk {@code pack_tests.cx}, {@code pack_tests.cz} to FULL, timed. Not a pass or fail
 * test: gradlew :pack-tests:runPregen prints chunks a second.
 */
final class Pregen {
    static void run(MinecraftServer server, String loaded) {
        int radius = Integer.getInteger("pack_tests.radius", 24);
        int cx = Integer.getInteger("pack_tests.cx", 0), cz = Integer.getInteger("pack_tests.cz", 0);
        ServerLevel level = server.overworld();
        String gen = level.getChunkSource().getGenerator().getClass().getSimpleName();
        int side = 2 * radius + 1;
        long t0 = System.nanoTime();
        level.getChunkSource().addTicketAndLoadWithRadius(TicketType.PLAYER_LOADING, new ChunkPos(cx, cz), radius)
                .whenComplete((r, e) -> server.execute(() -> {
                    double secs = (System.nanoTime() - t0) / 1e9;
                    Harness.finish(server, List.of(String.format(
                            "pregen %s; %s: %d x %d chunks round %d %d in %.2f s = %.0f chunks/s; error %s; threads %d",
                            loaded, gen, side, side, cx, cz, secs, side * side / secs, e,
                            Runtime.getRuntime().availableProcessors())));
                }));
    }
}
