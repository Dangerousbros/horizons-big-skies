package horizons.bigskies.client;

import horizons.bigskies.BigSkiesMod;
import horizons.bigskies.Falls;
import horizons.bigskies.Skies;
import horizons.bigskies.SkiesHost;
import horizons.bigskies.api.BigSkies;
import horizons.bigskies.api.BigSkiesApi;
import horizons.bigskies.api.Weather;
import horizons.bigskies.client.render.SkyPass;
import horizons.bigskies.land.LandFeed;
import horizons.bigskies.net.SkiesNet;
import horizons.bigskies.server.SkiesServer;
import horizons.bigskies.world.BiomeClimate;
import horizons.bigskies.world.ColumnBlocks;
import horizons.bigskies.world.Heightmap;
import horizons.bigskies.world.Wire;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.TreeMap;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayNetworking;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.ChatFormatting;
import net.minecraft.client.CloudStatus;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.core.BlockPos;
import net.minecraft.core.particles.ParticleType;
import net.minecraft.core.particles.SimpleParticleType;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import net.minecraft.sounds.SoundEvent;
import net.minecraft.sounds.SoundSource;
import net.minecraft.util.RandomSource;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.chunk.status.ChunkStatus;

/**
 * Big Skies' client half on Fabric (skies/native/glue.rs, its window side, and the SDK it gave the mod): the game as
 * {@link Skies} sees it ({@link SkiesHost}), the work for the server half and its answers, which world this is and where
 * its sky is kept, and the game's own clouds, fog and weather turned off while the sky draws.
 *
 * <p>Runs on the client thread only.
 */
public final class SkiesGlue implements SkiesHost {
    /** Ticks the window waits for the server half to say which world it is before taking it for a server without Big Skies. */
    static final long WORLD_WAIT = 200;
    static final String NO_SERVER_HALF = "server-without-big-skies";
    /** The file that says Skies turned the game's clouds off, and the clouds' mode to bring back. */
    static final String VANILLA_SKY = "vanilla-sky.txt";

    private static SkiesGlue instance;

    final Path dataDir = FabricLoader.getInstance().getConfigDir().resolve(BigSkiesMod.ID);
    public final Skies skies;
    private final RandomSource random = RandomSource.create();
    private long ticks;
    private World world;
    /** The client level last loaded, and the tick the server half was asked which world it is (0: asked, not yet timed). */
    private ClientLevel level;
    private long worldAsked = -1;
    private final ArrayDeque<byte[]> out = new ArrayDeque<>();
    private final List<ColumnBlocks> columns = new ArrayList<>();
    private final List<BiomeClimate> climate = new ArrayList<>();
    private final Map<Integer, ClimateParts> climateParts = new TreeMap<>();
    /** Whether the game's clouds are off for the sky (null: not yet read from VANILLA_SKY). */
    private Boolean vanillaOff;
    private volatile Weather weather;
    private long lastFrame = -1;

    /** A climate read coming back in pieces. */
    static final class ClimateParts {
        int total, got;
        final List<String> biomes = new ArrayList<>();
        final List<Float> temperatures = new ArrayList<>(), downfalls = new ArrayList<>();
        final Map<String, Integer> index = new HashMap<>();
        Integer[] columns;
    }

    private SkiesGlue(LandFeed land) {
        this.skies = new Skies(this, land);
    }

    public static SkiesGlue get() {
        return instance;
    }

    /** At start: the glue, and the sky's weather offered to the pack in place of the stub. */
    public static SkiesGlue start(LandFeed land) {
        instance = new SkiesGlue(land);
        SkiesGlue g = instance;
        BigSkies.install(new BigSkiesApi() {
            @Override
            public Optional<Weather> weather() {
                return Optional.ofNullable(g.weather);
            }
        });
        ClientPlayNetworking.registerGlobalReceiver(SkiesNet.Answer.TYPE, (payload, context) -> g.fromServer(payload.data()));
        return g;
    }

    // ---- the hooks --------------------------------------------------------------------------------------------------

    /** The end of each client tick. */
    /** Whether Distant Horizons is installed (its fog is then turned off while the sky draws its own). */
    private static final boolean DISTANT_HORIZONS = net.fabricmc.loader.api.FabricLoader.getInstance().isModLoaded("distanthorizons");

    public void tick(Minecraft mc) {
        ClientLevel now = mc.level;
        if (now != level) {
            if (level != null) {
                leave();
            }
            level = now;
            if (now != null) {
                join();
            }
        }
        if (level == null) {
            // (out of a world: the sky saves its weather there and stops)
            skies.tick();
            vanillaSky(false);
            if (DISTANT_HORIZONS) {
                horizons.bigskies.client.dh.DhCompat.skyDraws(false);
            }
            return;
        }
        ticks++;
        if (worldAsked == 0) {
            worldAsked = ticks;
        } else if (worldAsked > 0 && ticks > worldAsked + WORLD_WAIT) {
            worldAsked = -1;
            if (world == null) {
                world = new World(NO_SERVER_HALF, dataDir.resolve("worlds").resolve(NO_SERVER_HALF));
            }
        }
        // /skies from the server's command tree (the console, a command block): the host's sky runs it (glue.rs tick)
        for (String line; (line = horizons.bigskies.server.SkiesConsole.HEARD.poll()) != null; ) {
            String args = line.equals("skies") ? "" : line.substring("skies ".length()).trim();
            try {
                skies.command(args).ifPresent(t -> chat(Component.literal(t)));
            } catch (Skies.CommandError e) {
                chat(Component.literal(e.getMessage()).withStyle(net.minecraft.ChatFormatting.RED));
            }
        }
        skies.tick();
        flushWork();
        boolean draws = skies.drawing() && !horizons.bigskies.client.render.ShaderPacks.inUse();
        vanillaSky(draws);
        if (DISTANT_HORIZONS) {
            horizons.bigskies.client.dh.DhCompat.skyDraws(draws);
        }
    }

    /** Each frame, before the level is drawn. */
    public void frame() {
        long t = System.nanoTime();
        float seconds = lastFrame < 0 ? 0.0f : Math.min((t - lastFrame) / 1.0e9f, 1.0f);
        lastFrame = t;
        skies.frame(seconds);
        ClientLevel l = level;
        if (l != null) {
            SkyPass.setDayTime(l.getOverworldClockTime());
        }
    }

    private void join() {
        out.clear();
        columns.clear();
        climate.clear();
        climateParts.clear();
        // which world this is, from the server half (answer 13), timed from the next tick
        worldAsked = 0;
        out.add(new Wire.Writer(7).done());
    }

    private void leave() {
        out.clear();
        climateParts.clear();
        worldAsked = -1;
        world = null;
        SkyPass.setLive(false);
    }

    // ---- SkiesHost --------------------------------------------------------------------------------------------------

    @Override
    public Player player() {
        LocalPlayer p = Minecraft.getInstance().player;
        if (p == null || level == null) {
            return null;
        }
        return new Player(p.getX(), p.getY(), p.getZ(), p.getYRot(), p.getXRot(), level.dimension().identifier().toString());
    }

    @Override
    public Clock clock() {
        ClientLevel l = level;
        return l == null ? null : new Clock(l.getGameTime(), l.getOverworldClockTime());
    }

    @Override
    public World world() {
        return level == null ? null : world;
    }

    @Override
    public void say(String text) {
        chat(Component.literal("[Big Skies] ").withStyle(ChatFormatting.GRAY).append(Component.literal(text).withStyle(ChatFormatting.WHITE)));
    }

    static void chat(Component line) {
        Minecraft mc = Minecraft.getInstance();
        mc.gui.hud.getChat().addClientSystemMessage(line);
    }

    @Override
    public void runCommands(List<String> commands) {
        for (int i = 0; i < commands.size(); i += 64) {
            out.add(new Wire.Writer(0).strs(commands.subList(i, Math.min(i + 64, commands.size()))).done());
        }
    }

    @Override
    public void playSound(String event, double x, double y, double z, float volume, float pitch) {
        ClientLevel l = level;
        Identifier id = Identifier.tryParse(event);
        if (l == null || id == null) {
            return;
        }
        l.playLocalSound(x, y, z, SoundEvent.createVariableRangeEvent(id), SoundSource.WEATHER, volume, pitch, false);
    }

    @Override
    public void particles(List<Falls.Particle> particles) {
        ClientLevel l = level;
        if (l == null) {
            return;
        }
        for (Falls.Particle p : particles) {
            ParticleType<?> type = BuiltInRegistries.PARTICLE_TYPE.getValue(Identifier.withDefaultNamespace(p.name()));
            if (!(type instanceof SimpleParticleType simple)) {
                continue;
            }
            // as vanilla's /particle (ServerLevel.sendParticles): a count of 0 is one particle moving dx dy dz at
            // speed; more are spread round the point with random motion
            if (p.count() == 0) {
                l.addParticle(simple, p.x(), p.y(), p.z(), p.dx() * p.speed(), p.dy() * p.speed(), p.dz() * p.speed());
                continue;
            }
            for (int i = 0; i < p.count(); i++) {
                double x = p.x() + random.nextGaussian() * p.dx();
                double y = p.y() + random.nextGaussian() * p.dy();
                double z = p.z() + random.nextGaussian() * p.dz();
                l.addParticle(simple, x, y, z, random.nextGaussian() * p.speed(), random.nextGaussian() * p.speed(),
                        random.nextGaussian() * p.speed());
            }
        }
    }

    /**
     * world::read_columns, read from the window's own loaded chunks (Horizon asked its server half; on Java the blocks
     * round the player are all loaded here, so this works on any server): answered at the next poll. Each column's
     * base is one above its highest block on {@code heightmap} (none where it isn't loaded), then {@code below + above}
     * blocks from {@code below} under it, bottom first, as indexes into a palette of block names.
     */
    @Override
    public void readColumns(int tag, int[] cols, Heightmap heightmap, int below, int above) {
        ClientLevel l = level;
        if (l == null) {
            return;
        }
        below = Math.min(below, 64);
        above = Math.min(above, 64);
        int span = below + above;
        int n = cols.length / 2;
        List<String> palette = new ArrayList<>();
        Map<BlockState, Integer> seen = new HashMap<>();
        Map<String, Integer> names = new HashMap<>();
        Integer[] bases = new Integer[n];
        int[] blocks = new int[n * span];
        BlockPos.MutableBlockPos pos = new BlockPos.MutableBlockPos();
        net.minecraft.world.level.levelgen.Heightmap.Types type = switch (heightmap) {
            case WORLD_SURFACE -> net.minecraft.world.level.levelgen.Heightmap.Types.WORLD_SURFACE;
            case MOTION_BLOCKING -> net.minecraft.world.level.levelgen.Heightmap.Types.MOTION_BLOCKING;
            case MOTION_BLOCKING_NO_LEAVES -> net.minecraft.world.level.levelgen.Heightmap.Types.MOTION_BLOCKING_NO_LEAVES;
            case OCEAN_FLOOR -> net.minecraft.world.level.levelgen.Heightmap.Types.OCEAN_FLOOR;
        };
        int air = index(palette, names, seen, net.minecraft.world.level.block.Blocks.AIR.defaultBlockState());
        LevelChunk chunk = null;
        int cx = Integer.MIN_VALUE, cz = Integer.MIN_VALUE;
        for (int i = 0; i < n; i++) {
            int x = cols[2 * i], z = cols[2 * i + 1];
            if (x >> 4 != cx || z >> 4 != cz) {
                cx = x >> 4;
                cz = z >> 4;
                chunk = l.getChunkSource().getChunk(cx, cz, ChunkStatus.FULL, false);
            }
            Arrays.fill(blocks, i * span, i * span + span, air);
            if (chunk == null) {
                continue;
            }
            int base = height(chunk, type, x, z, pos);
            bases[i] = base;
            int bottom = chunk.getMinY(), top = chunk.getMaxY();
            for (int j = 0; j < span; j++) {
                int y = base - below + j;
                if (y < bottom || y > top) {
                    continue;
                }
                blocks[i * span + j] = index(palette, names, seen, chunk.getBlockState(pos.set(x, y, z)));
            }
        }
        columns.add(new ColumnBlocks(tag, List.copyOf(palette), bases, blocks, new int[n * 3]));
    }

    /** One above the highest block of the column on {@code type}; the client keeps all but the ocean floor's, found under the surface. */
    static int height(LevelChunk chunk, net.minecraft.world.level.levelgen.Heightmap.Types type, int x, int z, BlockPos.MutableBlockPos pos) {
        int surface = chunk.getHeight(net.minecraft.world.level.levelgen.Heightmap.Types.WORLD_SURFACE, x & 15, z & 15);
        if (type.sendToClient()) {
            return chunk.getHeight(type, x & 15, z & 15);
        }
        for (int y = surface - 1; y >= chunk.getMinY(); y--) {
            if (type.isOpaque().test(chunk.getBlockState(pos.set(x, y, z)))) {
                return y + 1;
            }
        }
        return chunk.getMinY();
    }

    private static int index(List<String> palette, Map<String, Integer> names, Map<BlockState, Integer> seen, BlockState s) {
        Integer i = seen.get(s);
        if (i != null) {
            return i;
        }
        String name = BuiltInRegistries.BLOCK.getKey(s.getBlock()).toString();
        i = names.get(name);
        if (i == null) {
            i = palette.size();
            palette.add(name);
            names.put(name, i);
        }
        seen.put(s, i);
        return i;
    }

    @Override
    public List<ColumnBlocks> pollColumns() {
        List<ColumnBlocks> v = List.copyOf(columns);
        columns.clear();
        return v;
    }

    /** world::read_climate: to the server half, split as glue.rs splits it. */
    @Override
    public void readClimate(int tag, int[] cols) {
        int n = cols.length / 2;
        int parts = Math.max(1, (n + Wire.READ_COLUMNS - 1) / Wire.READ_COLUMNS);
        for (int p = 0; p < parts; p++) {
            int start = p * Wire.READ_COLUMNS, end = Math.min(start + Wire.READ_COLUMNS, n);
            Wire.Writer w = new Wire.Writer(5).u32(tag).u32(start).u32(n).u32(end - start);
            for (int i = start; i < end; i++) {
                w.i32(cols[2 * i]).i32(cols[2 * i + 1]);
            }
            out.add(w.done());
        }
    }

    @Override
    public List<BiomeClimate> pollClimate() {
        List<BiomeClimate> v = List.copyOf(climate);
        climate.clear();
        return v;
    }

    @Override
    public byte[] load(String name) {
        try {
            Path f = dataDir.resolve(name);
            return Files.exists(f) ? Files.readAllBytes(f) : null;
        } catch (IOException e) {
            return null;
        }
    }

    @Override
    public void store(String name, byte[] bytes) {
        try {
            Files.createDirectories(dataDir);
            Files.write(dataDir.resolve(name), bytes);
        } catch (IOException e) {
            warn(name + " not written: " + e);
        }
    }

    @Override
    public void setData(int[] words) {
        SkyPass.setData(words);
    }

    @Override
    public void setParams(float[] params) {
        SkyPass.setParams(params);
    }

    @Override
    public void setPass(boolean on) {
        SkyPass.setLive(on);
    }

    private static volatile float[] lit;

    /** What the sky last told the game's lighting (Skies.pushLighting: direct light, horizon rgb, zenith rgb), or null. */
    public static float[] lighting() {
        return lit;
    }

    @Override
    public void setLighting(float[] l) {
        lit = l;
    }

    @Override
    public void publishWeather(Weather w) {
        weather = w;
    }

    @Override
    public void warn(String text) {
        BigSkiesMod.LOG.warn("[mod big_skies] {}", text);
    }

    // ---- the wire ---------------------------------------------------------------------------------------------------

    /** The work waiting goes to the server half, packed into as few messages as fit (kind 9). */
    private void flushWork() {
        if (out.isEmpty() || Minecraft.getInstance().getConnection() == null) {
            return;
        }
        if (!ClientPlayNetworking.canSend(SkiesNet.Work.TYPE)) {
            // (a server without the mod never takes it: keep the newest only)
            while (out.size() > 256) {
                out.poll();
            }
            return;
        }
        while (!out.isEmpty()) {
            java.io.ByteArrayOutputStream batch = new java.io.ByteArrayOutputStream();
            batch.write(9);
            int taken = 0;
            while (!out.isEmpty()) {
                byte[] m = out.peek();
                if (taken > 0 && batch.size() + 4 + m.length > Wire.MESSAGE) {
                    break;
                }
                batch.write(m.length);
                batch.write(m.length >>> 8);
                batch.write(m.length >>> 16);
                batch.write(m.length >>> 24);
                batch.writeBytes(m);
                out.poll();
                taken++;
            }
            ClientPlayNetworking.send(new SkiesNet.Work(batch.toByteArray()));
        }
    }

    /** Answers from the server half (on the client thread). */
    void fromServer(byte[] data) {
        Wire.Reader r = new Wire.Reader(data);
        try {
            switch (r.u8()) {
                case 12 -> {
                    int tag = r.u32(), offset = r.u32(), total = r.u32();
                    List<String> names = r.strs();
                    float[] t = new float[names.size()], d = new float[names.size()];
                    for (int i = 0; i < names.size(); i++) {
                        t[i] = r.f32();
                        d[i] = r.f32();
                    }
                    int n = r.u32();
                    ClimateParts e = climateParts.computeIfAbsent(tag, k -> {
                        ClimateParts c = new ClimateParts();
                        c.total = total;
                        c.columns = new Integer[total];
                        return c;
                    });
                    int[] map = new int[names.size()];
                    for (int i = 0; i < names.size(); i++) {
                        Integer at = e.index.get(names.get(i));
                        if (at == null) {
                            at = e.biomes.size();
                            e.biomes.add(names.get(i));
                            e.temperatures.add(t[i]);
                            e.downfalls.add(d[i]);
                            e.index.put(names.get(i), at);
                        }
                        map[i] = at;
                    }
                    for (int i = 0; i < n; i++) {
                        int b = r.u16();
                        int k = offset + i;
                        if (k >= 0 && k < e.total) {
                            e.columns[k] = b < map.length ? map[b] : null;
                        }
                    }
                    e.got += n;
                    if (e.got >= e.total) {
                        climateParts.remove(tag);
                        float[] ts = new float[e.biomes.size()], ds = new float[e.biomes.size()];
                        for (int i = 0; i < ts.length; i++) {
                            ts[i] = e.temperatures.get(i);
                            ds[i] = e.downfalls.get(i);
                        }
                        climate.add(new BiomeClimate(tag, List.copyOf(e.biomes), ts, ds, e.columns));
                    }
                }
                case 13 -> {
                    // which world this is: its folder, when its server runs in this game; else one of the mod's own
                    String key = r.str();
                    Path dir = worldFolder(key, SkiesServer.WORLDS.get(key), dataDir);
                    if (dir != null) {
                        worldAsked = -1;
                        world = new World(key, dir);
                    }
                }
                default -> {}
            }
        } catch (Wire.Short e) {
            warn("a bad answer from the server half");
        }
    }

    /**
     * commands.rs {@code world_folder}: where the sky of the world named {@code key} is kept: {@code local}, the world's
     * own folder, when its server runs in this game; else {@code worlds/<key>} in the mod's own folder. Null for a key
     * that is not one (1 to 32 hex digits): a server elsewhere may send anything, and the key becomes a folder's name.
     */
    static Path worldFolder(String key, Path local, Path dataDir) {
        if (key.isEmpty() || key.length() > 32 || !key.chars().allMatch(c -> Character.digit(c, 16) >= 0 && c < 128)) {
            return null;
        }
        return local != null ? local : dataDir.resolve("worlds").resolve(key);
    }

    // ---- the game's own sky -----------------------------------------------------------------------------------------

    /**
     * The game's own clouds: off while the sky's pass draws, back on when it stops; only on a change, so an option the
     * player sets by hand meanwhile stays; saved at once, with a file saying Skies did it, so they come back after a
     * crash or with the mod gone. (Vanilla's fog and rain drawing are held off by mixins while the pass is live, so
     * they need no option.)
     */
    void vanillaSky(boolean sky) {
        Path marker = dataDir.resolve(VANILLA_SKY);
        boolean off = vanillaOff != null ? vanillaOff : Files.exists(marker);
        vanillaOff = off;
        if (off == sky) {
            return;
        }
        Minecraft mc = Minecraft.getInstance();
        if (sky) {
            CloudStatus was = mc.options.cloudStatus().get();
            String clouds = was == CloudStatus.OFF ? "true" : was.getSerializedName();
            try {
                Files.createDirectories(dataDir);
                Files.writeString(marker, "renderClouds=" + clouds + "\n");
            } catch (IOException e) {
                warn(VANILLA_SKY + " not written: " + e);
            }
            mc.options.cloudStatus().set(CloudStatus.OFF);
            BigSkiesMod.LOG.info("[mod big_skies] the game's clouds, fog and weather off while the sky draws its own");
        } else {
            String clouds = "true";
            try {
                for (String l : Files.readAllLines(marker)) {
                    if (l.startsWith("renderClouds=")) {
                        String c = l.substring("renderClouds=".length()).trim();
                        if (!c.isEmpty() && !c.equals("false")) {
                            clouds = c;
                        }
                    }
                }
            } catch (IOException e) {
                // (none kept: fancy)
            }
            mc.options.cloudStatus().set(clouds.equals("fast") ? CloudStatus.FAST : CloudStatus.FANCY);
            try {
                Files.deleteIfExists(marker);
            } catch (IOException e) {
                warn(VANILLA_SKY + " not removed: " + e);
            }
            BigSkiesMod.LOG.info("[mod big_skies] the game's clouds, fog and weather back on");
        }
        mc.options.save();
        vanillaOff = sky;
    }
}
