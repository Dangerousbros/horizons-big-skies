package horizons.bigskies.server;

import horizons.bigskies.BigSkiesMod;
import horizons.bigskies.land.Land;
import horizons.bigskies.net.SkiesNet;
import horizons.bigskies.world.Wire;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.file.Path;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents;
import net.fabricmc.fabric.api.networking.v1.ServerPlayNetworking;
import net.minecraft.core.Holder;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.permissions.Permissions;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.biome.NoiseBiomeResolver;
import net.minecraft.world.level.storage.LevelResource;

/**
 * Big Skies' server half (skies/native/glue.rs, its server side): each player's requests, served on the tick of
 * their level, and the answers sent back as the channel allows.
 *
 * <ul>
 *   <li>7, which world this is: a key from its seed and folder (answer 13); a window in this game takes the folder
 *       ({@link #WORLDS}) to keep the sky in;
 *   <li>0, commands: the world's weather (vanilla's, kept in step with the sky overhead) from the world's host only;
 *       and, on Java, {@code time set} from an operator ({@code /skies dawn}; Horizon's server half took only weather);
 *   <li>5, a climate read: the biome at each column at sea level from the level's generator (loaded or not), read a
 *       slice a tick (CLIMATE_BUDGET), with each biome's temperature and downfall (answer 12). With Ranges, a
 *       Continents map is read only where it is built, so no map tile is built on the server thread.
 * </ul>
 *
 * <p>Column reads (3) are not served here on Java: the window reads the blocks round the player from its own loaded
 * chunks (so the falls, the rain's cover and the snow work on a server without Big Skies too).
 */
public final class SkiesServer {
    /** The server thread's time each level tick for the climate's answers. */
    static final long CLIMATE_BUDGET_NANOS = 400_000;

    /**
     * The worlds whose server runs in this game (singleplayer, a LAN host), by key: the folder in each where the sky is
     * kept ({@code <world>/big_skies}). A key not here is a server elsewhere.
     */
    public static final Map<String, Path> WORLDS = new ConcurrentHashMap<>();

    /** Each player's requests, in the order they came (from the network thread). */
    private static final Map<UUID, ArrayDeque<byte[]>> WORK = new ConcurrentHashMap<>();
    /** Answers waiting, by player. */
    private static final Map<UUID, ArrayDeque<byte[]>> ANSWERS = new LinkedHashMap<>();
    /** Climate reads under way. */
    private static final ArrayDeque<ClimateJob> CLIMATE = new ArrayDeque<>();

    private SkiesServer() {}

    /** A climate read being answered: the biome at each column, read so far. */
    static final class ClimateJob {
        final UUID player;
        final String dimension;
        final int tag, offset, total;
        final int[] columns;
        final List<Holder<Biome>> found = new ArrayList<>();

        ClimateJob(UUID player, String dimension, int tag, int offset, int total, int[] columns) {
            this.player = player;
            this.dimension = dimension;
            this.tag = tag;
            this.offset = offset;
            this.total = total;
            this.columns = columns;
        }
    }

    public static void register() {
        ServerPlayNetworking.registerGlobalReceiver(SkiesNet.Work.TYPE, (payload, context) -> {
            UUID id = context.player().getUUID();
            synchronized (WORK) {
                WORK.computeIfAbsent(id, k -> new ArrayDeque<>()).add(payload.data());
            }
        });
        ServerTickEvents.END_LEVEL_TICK.register(SkiesServer::levelTick);
        ServerTickEvents.END_SERVER_TICK.register(server -> {
            if (server.getPlayerList().getPlayers().isEmpty()) {
                CLIMATE.clear();
                ANSWERS.clear();
            }
        });
    }

    /** glue.rs {@code level_tick}: the requests of the players in this level, in order, and the answers that fit. */
    static void levelTick(ServerLevel level) {
        MinecraftServer server = level.getServer();
        List<ServerPlayer> players = server.getPlayerList().getPlayers();
        // (the world's host: the first to join. Only theirs keeps the world's weather; anyone may read.)
        UUID host = players.isEmpty() ? null : players.getFirst().getUUID();
        String dimension = level.dimension().identifier().toString();
        for (ServerPlayer p : level.players()) {
            ArrayDeque<byte[]> work;
            synchronized (WORK) {
                work = WORK.remove(p.getUUID());
            }
            if (work == null) {
                continue;
            }
            for (byte[] batch : work) {
                Wire.Reader r = new Wire.Reader(batch);
                try {
                    if (r.u8() != 9) {
                        continue;
                    }
                    while (r.more()) {
                        int n = r.u32();
                        byte[] request = r.take(n);
                        try {
                            serve(level, p, p.getUUID().equals(host), dimension, request);
                        } catch (Wire.Short | IllegalArgumentException e) {
                            BigSkiesMod.LOG.warn("[mod big_skies] a bad request");
                        }
                    }
                } catch (Wire.Short e) {
                    // (a batch cut short: the rest dropped)
                }
            }
        }
        // the climate, a slice a tick (the reads of players gone dropped)
        CLIMATE.removeIf(j -> players.stream().noneMatch(p -> p.getUUID().equals(j.player)));
        climateSlices(level, dimension);
        // answers leave for the players in this level
        for (ServerPlayer p : level.players()) {
            ArrayDeque<byte[]> q = ANSWERS.remove(p.getUUID());
            if (q == null) {
                continue;
            }
            for (byte[] m : q) {
                if (m.length > 30_000) {
                    BigSkiesMod.LOG.warn("[mod big_skies] an answer of {} bytes left out", m.length);
                    continue;
                }
                if (ServerPlayNetworking.canSend(p, SkiesNet.Answer.TYPE)) {
                    ServerPlayNetworking.send(p, new SkiesNet.Answer(m));
                }
            }
        }
    }

    static void answer(UUID player, byte[] message) {
        ANSWERS.computeIfAbsent(player, k -> new ArrayDeque<>()).add(message);
    }

    /** Whether {@code line} is {@code time set <ticks>} (from {@code /skies dawn}), the one other command Java takes. */
    static boolean timeCommand(String line) {
        String[] w = line.replaceFirst("^/+", "").trim().split("\\s+");
        if (w.length != 3 || !w[0].equals("time") || !w[1].equals("set")) {
            return false;
        }
        try {
            return Long.parseLong(w[2]) >= 0;
        } catch (NumberFormatException e) {
            return false;
        }
    }

    static void serve(ServerLevel level, ServerPlayer player, boolean hostPlayer, String dimension, byte[] request) {
        Wire.Reader r = new Wire.Reader(request);
        MinecraftServer server = level.getServer();
        switch (r.u8()) {
            case 7 -> {
                // which world this is: a key from its seed and folder (a new world in an old one's folder is another
                // world), and its folder for a window in this game
                Path dir = server.getWorldPath(LevelResource.ROOT).toAbsolutePath().normalize();
                String key = Wire.worldKey(server.overworld().getSeed(), dir.toString());
                WORLDS.put(key, dir.resolve(BigSkiesMod.ID));
                answer(player.getUUID(), new Wire.Writer(13).str(key).done());
            }
            case 0 -> {
                // the world's weather, as the console runs it: the host's only, and only weather; the clock for an
                // operator
                boolean op = player.permissions().hasPermission(Permissions.COMMANDS_GAMEMASTER);
                for (String line : r.strs()) {
                    boolean weather = hostPlayer && Wire.weatherCommand(line);
                    boolean time = op && timeCommand(line);
                    if (weather || time) {
                        server.getCommands().performPrefixedCommand(
                                server.createCommandSourceStack(level).withSuppressedOutput(), line.replaceFirst("^/+", "").trim());
                    }
                }
            }
            case 5 -> {
                int tag = r.u32(), offset = r.u32(), total = r.u32();
                int[] columns = r.columns();
                // read a slice a tick; the same read asked again takes the old one's place
                UUID id = player.getUUID();
                CLIMATE.removeIf(j -> j.player.equals(id) && j.tag == tag && j.offset == offset);
                CLIMATE.add(new ClimateJob(id, dimension, tag, offset, total, columns));
            }
            default -> throw new IllegalArgumentException("unknown request");
        }
    }

    /**
     * The climate reads of the players in this level, a slice of their points this tick (CLIMATE_BUDGET, at least one
     * point), each answered once all its points are read.
     */
    static void climateSlices(ServerLevel level, String dimension) {
        long started = System.nanoTime();
        long seed = level.getSeed();
        NoiseBiomeResolver resolver = null;
        while (true) {
            ClimateJob job = null;
            for (Iterator<ClimateJob> it = CLIMATE.iterator(); it.hasNext(); ) {
                ClimateJob j = it.next();
                if (j.dimension.equals(dimension)) {
                    job = j;
                    it.remove();
                    break;
                }
            }
            if (job == null) {
                return;
            }
            if (resolver == null) {
                resolver = level.getChunkSource().getGenerator().getBiomeSource()
                        .createUncachedResolver(level.getChunkSource().randomState());
            }
            NoiseBiomeResolver res = resolver;
            while (job.found.size() < job.columns.length / 2) {
                int k = job.found.size();
                int x = job.columns[2 * k], z = job.columns[2 * k + 1];
                @SuppressWarnings("unchecked")
                Holder<Biome>[] got = new Holder[1];
                // (with Ranges, a Continents map is read only where it is built: none here yet is none, asked again)
                boolean mine = Land.readBuilt(seed, x, z, () -> got[0] = res.getNoiseBiome(x >> 2, 63 >> 2, z >> 2));
                job.found.add(mine ? got[0] : null);
                if (System.nanoTime() - started >= CLIMATE_BUDGET_NANOS) {
                    break;
                }
            }
            if (job.found.size() < job.columns.length / 2) {
                CLIMATE.addFirst(job);
                return;
            }
            climateAnswer(job);
            if (System.nanoTime() - started >= CLIMATE_BUDGET_NANOS) {
                return;
            }
        }
    }

    /** A climate read's answer (kind 12): the biomes met, each one's temperature and downfall, and the biome of each column (0xffff: none). */
    static void climateAnswer(ClimateJob job) {
        List<String> names = new ArrayList<>();
        List<float[]> info = new ArrayList<>();
        Map<String, Integer> seen = new HashMap<>();
        int[] out = new int[job.found.size()];
        for (int i = 0; i < out.length; i++) {
            Holder<Biome> b = job.found.get(i);
            String name = b == null ? null : b.unwrapKey().map(k -> k.identifier().toString()).orElse(null);
            if (name == null) {
                out[i] = 0xffff;
                continue;
            }
            Integer index = seen.get(name);
            if (index == null) {
                index = names.size();
                names.add(name);
                info.add(new float[] {b.value().getBaseTemperature(), downfall(b.value())});
                seen.put(name, index);
            }
            out[i] = index;
        }
        Wire.Writer w = new Wire.Writer(12).u32(job.tag).u32(job.offset).u32(job.total).strs(names);
        for (float[] td : info) {
            w.f32(td[0]).f32(td[1]);
        }
        w.u32(out.length);
        for (int b : out) {
            w.u16(b);
        }
        answer(job.player, w.done());
    }

    private static Field climateSettings;
    private static Method downfall;

    /** A biome's downfall (Biome.ClimateSettings is private in 26.4; the game ships unobfuscated, so read by name). */
    static float downfall(Biome b) {
        try {
            if (climateSettings == null) {
                Field f = Biome.class.getDeclaredField("climateSettings");
                f.setAccessible(true);
                Method m = f.getType().getDeclaredMethod("downfall");
                m.setAccessible(true);
                downfall = m;
                climateSettings = f;
            }
            return (float) downfall.invoke(climateSettings.get(b));
        } catch (ReflectiveOperationException | RuntimeException e) {
            return 0.5f;
        }
    }
}
