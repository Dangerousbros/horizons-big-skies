package horizons.packtests;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import net.fabricmc.api.ModInitializer;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.server.MinecraftServer;

/**
 * The whole-pack test harness: a server-side mod with no effect unless the system property {@code pack_tests.mode} is
 * set (the Gradle run configurations in this module set it). Each mode runs once the dedicated server has started,
 * writes {@code pack-tests-result.txt} in the run folder and stops the server:
 *
 * <ul>
 *   <li>{@code hash}: {@link ChunkHashes}, the vanilla-unchanged probe;
 *   <li>{@code tick}: {@link TickCheck}, the server tick in a Ranges world;
 *   <li>{@code pregen}: {@link Pregen}, the proof's pre-generation timer.
 * </ul>
 *
 * A watchdog ends the process (exit 2, with TIMEOUT in the result) if a mode has not finished in
 * {@code pack_tests.timeout} seconds, so a stuck server can never hang the build.
 */
public final class Harness implements ModInitializer {
    static final Path RESULT = Path.of("pack-tests-result.txt");

    @Override
    public void onInitialize() {
        String mode = System.getProperty("pack_tests.mode");
        if (mode == null) return;
        try {
            Files.deleteIfExists(RESULT);
        } catch (IOException e) {
            throw new RuntimeException(e);
        }
        watchdog(Integer.getInteger("pack_tests.timeout", 900));
        ServerLifecycleEvents.SERVER_STARTED.register(server -> {
            List<String> mods = new ArrayList<>();
            for (String id : new String[] {"ranges", "big_skies", "wilds"})
                if (FabricLoader.getInstance().isModLoaded(id)) mods.add(id);
            String loaded = "mods: " + (mods.isEmpty() ? "none of the pack" : String.join(" ", mods));
            System.out.println("[pack-tests] " + mode + "; " + loaded);
            switch (mode) {
                case "hash" -> ChunkHashes.run(server, loaded);
                case "tick" -> TickCheck.run(server, loaded);
                case "pregen" -> Pregen.run(server, loaded);
                default -> finish(server, List.of("FAIL unknown mode " + mode));
            }
        });
    }

    /** Writes the result and stops the server (on the server thread). */
    static void finish(MinecraftServer server, List<String> lines) {
        try {
            Files.write(RESULT, lines);
        } catch (IOException e) {
            e.printStackTrace();
        }
        lines.forEach(l -> System.out.println("[pack-tests] " + l));
        server.halt(false);
    }

    private static void watchdog(int seconds) {
        Thread t = new Thread(() -> {
            try {
                Thread.sleep(seconds * 1000L);
            } catch (InterruptedException e) {
                return;
            }
            try {
                Files.write(RESULT, List.of("TIMEOUT after " + seconds + " s"));
            } catch (IOException ignored) {
            }
            System.out.println("[pack-tests] TIMEOUT after " + seconds + " s: ending the process");
            Runtime.getRuntime().halt(2);
        }, "pack-tests watchdog");
        t.setDaemon(true);
        t.start();
    }
}
