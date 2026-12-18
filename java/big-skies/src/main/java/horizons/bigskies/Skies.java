package horizons.bigskies;

import static horizons.bigskies.sim.Noise.hash;
import static horizons.bigskies.sim.Noise.smooth;

import horizons.bigskies.api.Heard;
import horizons.bigskies.api.Weather;
import horizons.bigskies.land.LandFeed;
import horizons.bigskies.land.SkyLand;
import horizons.bigskies.sim.Climate;
import horizons.bigskies.sim.Kind;
import horizons.bigskies.sim.Noise;
import horizons.bigskies.sim.Raster;
import horizons.bigskies.sim.Regime;
import horizons.bigskies.sim.Sample;
import horizons.bigskies.sim.Sim;
import horizons.bigskies.sim.SimSystem;
import horizons.bigskies.sim.StormForm;
import horizons.bigskies.sim.Strike;
import horizons.bigskies.sim.Thunder;
import horizons.bigskies.world.BiomeClimate;
import horizons.bigskies.world.ColumnBlocks;
import horizons.bigskies.world.Heightmap;
import horizons.bigskies.world.LandGrid;
import java.io.IOException;
import java.math.BigDecimal;
import java.math.RoundingMode;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.List;
import java.util.Optional;
import java.util.regex.Pattern;

/**
 * Big Skies (Horizon Skies): regional dynamic weather (skies/mod/src/lib.rs).
 *
 * <p>The mod keeps a simulation of weather systems that live and drift across the world round the player (sim.rs), at
 * the real world's scale (a block is a metre), draws them into a grid of cells 65 kilometres across, and hands the
 * grid to a pass (skies_half and skies_join, the port of shaders/skies.wgsl) that draws a physically based sky,
 * volumetric clouds, distant rain shafts, rainbows, cloud shadows, lightning and valley fog over the world. Vanilla's
 * own weather follows whatever is overhead, so the rain you stand in, its sound and snow in the cold are vanilla's.
 *
 * <p>The world's biomes, asked of its generator for 50 kilometres round (the server half's climate read), shape the
 * weather: how wet and warm the air is over them, and so what clouds form, and the freezing level, above which what
 * falls is snow. With Ranges installed, Ranges' map shapes it too ({@link SkyLand}, land.rs).
 *
 * <p>As on Horizon this runs on the client, once a client tick, for the player's own sky (Q7: each player runs their
 * own sky). It talks to the game only through {@link SkiesHost}.
 */
public final class Skies {
    /** Ticks between grid redraws; the shader carries the clouds on with the wind in between. */
    static final long RASTER_EVERY = 20;
    /** Grid rows drawn a tick: the grid takes eight ticks to draw. */
    static final int RASTER_ROWS = 16;
    /** How far away thunder is heard, metres. */
    public static final double THUNDER_RANGE = 12_000.0;
    /** Seconds a rainbow lingers after the rain stops. */
    static final float RAINBOW_FOR = 150.0f;
    /**
     * Ticks the vanilla weather Skies sets lasts (2 minutes), and how often it is set again while the sky runs (every
     * minute). Short, so a world left while it rains (the game quit, the mod off) does not keep the rain for hours.
     */
    static final long VANILLA_FOR = 2400;
    static final long VANILLA_RENEW = 1200;
    /** The weather's file in a world's folder, and the player's own settings' in the mod's. */
    static final String WORLD_FILE = "sky.dat";
    static final String SETTINGS = "settings";

    enum Vanilla { CLEAR, RAIN, THUNDER }

    private final SkiesHost host;
    public Sim sim;
    final int[] words;
    double originX, originZ;
    /** Sim time when the grid was drawn. */
    double rasterAt;
    /** The grid being drawn, and when it was begun. */
    Raster pending;
    double pendingAt;
    long ticks;
    float sinceTick;
    /**
     * Every frame time so far, hashed: the one thing that differs between first runs (a new world's clock and spawn
     * are much the same each time).
     */
    int jitter;
    boolean on = true;
    boolean passLive;
    boolean started;
    /** The world whose weather this is, and whether the player is in it now. */
    SkiesHost.World world;
    boolean here;
    Vanilla vanilla;
    /** Keep vanilla's weather in step with the sky overhead. */
    boolean sync = true;
    double[] player;
    float yaw;
    long dayTime;
    float fog, fogLift;
    /** The coming morning's fog, forced on (the morning's number; -1 none). */
    long fogForced = -1;
    /** Tonight's northern lights, forced on (the night's number; -1 none). */
    long auroraForced = -1;
    /** The northern lights' strength as the shader has it, eased toward tonight's. */
    float aurora;
    int quality = 1;
    /** Seconds of rainbow left after rain stopped here. */
    float rainbow;
    /** Whether the ground round the player is snowy (so vanilla snows here), 0..1. */
    float snowy;
    /** A climate query on its way: the grid's corner, and the tick it was asked (climateAskedAt -1: none). */
    double climateAskedX, climateAskedZ;
    long climateAskedAt = -1;
    /** The tick the climate was last asked for. */
    long climateAt;
    /** The last climate had cells the world couldn't say yet (Ranges' map not built there): asked again sooner. */
    boolean climatePartial;
    Falls falls = new Falls();
    /** The rain-cover map on its way: its corner, and the tick it was asked (-1 none); and the corner the shader has. */
    int coverAskedX, coverAskedZ;
    long coverAskedAt = -1;
    int[] coverAt;
    /** What the game's own lighting was last told about the sky, eased toward the sky now. */
    float[] lit;
    /** The land's grids as last applied (their change count), the floors' grid, the map's falls, the vents' strength as last sent, and the thunder heard lately. */
    long landGrids;
    LandGrid floors;
    List<Falls.Fall> mapFalls = new ArrayList<>();
    float[] ventsSent = new float[0];
    final List<Heard> heard = new ArrayList<>();
    /** The land from Ranges (null without it). */
    private final LandFeed land;

    public Skies(SkiesHost host, LandFeed land) {
        this.host = host;
        this.land = land == null ? LandFeed.NONE : land;
        this.words = new int[Sim.DATA];
        this.sim = new Sim(1);
        int[] vol = Noise.volume(0x5C1E_5C1E);
        System.arraycopy(vol, 0, words, Sim.NOISE_AT, vol.length);
        byte[] s = host.load(SETTINGS);
        if (s != null) {
            loadSettings(s);
        }
        SkiesHost.Clock c = host.clock();
        int seed = (c == null ? 0 : (int) c.gameTime()) ^ 0x5EED_5C1E;
        sim = new Sim(hash(seed));
    }

    static void say(SkiesHost host, String text) {
        host.say(text);
    }

    /** The compass point toward dx dz (+x east, +z south). */
    static String compass(double dx, double dz) {
        double a = Math.toDegrees(StrictMath.atan2(dz, dx));
        a = (a + 360.0 + 22.5) % 360.0;
        String[] n = {"east", "south-east", "south", "south-west", "west", "north-west", "north", "north-east"};
        return n[((int) (a / 45.0)) % 8];
    }

    /** A held wind's direction in words, from the degrees it blows from (0 east, 90 south, 180 west, 270 north). */
    static String windFrom(float deg) {
        deg = remEuclid(deg, 360.0f);
        double r = Math.toRadians(deg);
        String name = compass(StrictMath.cos(r), StrictMath.sin(r));
        float off = Math.min(deg % 45.0f, 45.0f - deg % 45.0f);
        return off < 0.5f ? name : name + " (" + fixed(deg, 0) + " degrees)";
    }

    /**
     * Rust's {@code {:.N}} for a float: the exact binary value rounded half to even, as Rust's formatter does (Java's
     * {@code %.Nf} rounds the shortest decimal half up), and a minus sign on any negative, a negative zero's too.
     */
    public static String fixed(double v, int places) {
        if (Double.isNaN(v)) {
            return "NaN";
        }
        if (Double.isInfinite(v)) {
            return v > 0 ? "inf" : "-inf";
        }
        String s = new BigDecimal(Math.abs(v)).setScale(places, RoundingMode.HALF_EVEN).toPlainString();
        return Math.copySign(1.0, v) < 0 ? "-" + s : s;
    }

    /** Rust's {@code {}} for an f64: the shortest decimal that reads back the same, never in exponent form. */
    public static String display(double v) {
        if (Double.isNaN(v)) {
            return "NaN";
        }
        if (Double.isInfinite(v)) {
            return v > 0 ? "inf" : "-inf";
        }
        String s = new BigDecimal(Double.toString(Math.abs(v))).stripTrailingZeros().toPlainString();
        return Math.copySign(1.0, v) < 0 ? "-" + s : s;
    }

    /** Rust's {@code {}} for an f32. */
    public static String display(float v) {
        if (Float.isNaN(v)) {
            return "NaN";
        }
        if (Float.isInfinite(v)) {
            return v > 0 ? "inf" : "-inf";
        }
        String s = new BigDecimal(Float.toString(Math.abs(v))).stripTrailingZeros().toPlainString();
        return Math.copySign(1.0f, v) < 0 ? "-" + s : s;
    }

    /** Rust's {@code clamp}: a negative zero stays one (Java's {@link Math#clamp} makes it 0.0), a NaN stays NaN. */
    static double clamp(double v, double lo, double hi) {
        if (v < lo) {
            v = lo;
        }
        if (v > hi) {
            v = hi;
        }
        return v;
    }

    static float clamp(float v, float lo, float hi) {
        if (v < lo) {
            v = lo;
        }
        if (v > hi) {
            v = hi;
        }
        return v;
    }

    /** Rust's {@code f64 as u32}: saturating, NaN and negatives 0. */
    static int asU32(double v) {
        if (!(v > 0.0)) {
            return 0;
        }
        if (v >= 4294967295.0) {
            return -1;
        }
        return (int) (long) v;
    }

    /** "A" or "An" before a word. */
    static String aOrAn(String word) {
        return !word.isEmpty() && "aeiouAEIOU".indexOf(word.charAt(0)) >= 0 ? "An" : "A";
    }

    static float remEuclid(float v, float m) {
        float r = v % m;
        return r < 0 ? r + m : r;
    }

    float dayFraction() {
        return (dayTime % 24000) / 24000.0f;
    }

    /**
     * Valley fog: (amount, lift). It gathers in the small hours on some mornings (likelier after clear or rainy days,
     * rare under an overcast) and lifts off the valleys in the two hours after sunrise.
     */
    float[] fogNow() {
        float f = dayFraction();
        long morning = (dayTime + 12000) / 24000;
        Regime eve = sim.regimeOf(morning - 1);
        float roll = (hash(sim.seed ^ ((int) morning * 0x9E37_79B1)) & 0xffff) / 65536.0f;
        boolean foggy = fogForced == morning || roll < eve.fogChance();
        if (!foggy) {
            return new float[]{0.0f, 0.0f};
        }
        if (f >= 0.5f) {
            return new float[]{smooth(0.6f, 0.86f, f), 0.0f};
        }
        return new float[]{1.0f - smooth(0.07f, 0.15f, f), smooth(0.0f, 0.14f, f)};
    }

    /** Heaped cloud builds through the morning, peaks in the afternoon and sinks away in the evening. */
    float convection() {
        float f = dayFraction();
        return f < 0.62f ? smooth(0.04f, 0.3f, f) * (1.0f - smooth(0.48f, 0.62f, f)) : 0.0f;
    }

    // ---- saving --------------------------------------------------------------------------------------------------

    byte[] encode() {
        Sim s = sim;
        // (a 55-byte head and 57 bytes a system; Rust's 64 + 52 a system was only the Vec's first capacity)
        ByteBuffer b = ByteBuffer.allocate(64 + s.systems.size() * 57).order(ByteOrder.LITTLE_ENDIAN);
        b.put("SKY2".getBytes());
        b.putInt(s.seed);
        b.putDouble(s.time);
        b.putDouble(s.driftX);
        b.putDouble(s.driftZ);
        b.putFloat(s.speed);
        if (s.windFix != null) {
            b.put((byte) 1).putFloat(s.windFix[0]).putFloat(s.windFix[1]);
        } else {
            b.put((byte) 0).putFloat(0.0f).putFloat(0.0f);
        }
        b.put((byte) (s.regimeFix == null ? 255 : s.regimeFix.index()));
        b.putInt(quality);
        b.put((byte) (sync ? 1 : 0));
        b.putInt(s.systems.size());
        for (SimSystem y : s.systems) {
            b.put((byte) y.kind.ordinal());
            b.putDouble(y.x).putDouble(y.z);
            for (float v : new float[]{y.r, y.stretch, y.angle, y.age, y.life, y.power, y.base, y.vx, y.vz}) {
                b.putFloat(v);
            }
            b.putInt(y.seed);
        }
        return Arrays.copyOf(b.array(), b.position());
    }

    void save() {
        byte[] b = encode();
        if (here && world != null) {
            // (written beside, then moved over, so a crash mid-write keeps the last whole one)
            Path dir = world.dir();
            try {
                Files.createDirectories(dir);
                Path part = dir.resolve(WORLD_FILE + ".part");
                Files.write(part, b);
                Files.move(part, dir.resolve(WORLD_FILE), StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
            } catch (IOException | RuntimeException e) {
                // (a world that can't be written, read-only or on a full disk: the sky runs on unsaved, said once)
                if (!saidUnsaved) {
                    saidUnsaved = true;
                    host.warn("the weather was not saved in " + dir + ": " + e);
                }
            }
        }
        saveSettings();
    }

    private boolean saidUnsaved;

    /** The player's own settings, the same in every world: the sky's quality and whether vanilla's weather follows it. */
    void saveSettings() {
        ByteBuffer b = ByteBuffer.allocate(9).order(ByteOrder.LITTLE_ENDIAN);
        b.put("SET1".getBytes()).putInt(quality).put((byte) (sync ? 1 : 0));
        host.store(SETTINGS, b.array());
    }

    boolean loadSettings(byte[] b) {
        if (b.length != 9 || !new String(b, 0, 4).equals("SET1")) {
            return false;
        }
        ByteBuffer r = ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN);
        r.position(4);
        quality = Math.min(r.getInt(), 2);
        if (quality < 0) {
            quality = 2;
        }
        sync = r.get() != 0;
        return true;
    }

    /** The weather saved in {@code b}, into the sim (the quality and sync saved with it are older installs'). */
    boolean load(byte[] b) {
        try {
            ByteBuffer r = ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN);
            byte[] magic = new byte[4];
            r.get(magic);
            if (!new String(magic).equals("SKY2")) {
                return false;
            }
            Sim s = new Sim(r.getInt());
            s.time = finite(r.getDouble());
            s.driftX = finite(r.getDouble());
            s.driftZ = finite(r.getDouble());
            s.speed = clamp((float) finite(r.getFloat()), 0.0f, 60.0f);
            int wf = r.get() & 0xff;
            float wa = (float) finite(r.getFloat()), ws = (float) finite(r.getFloat());
            s.windFix = wf == 1 ? new float[]{wa, ws} : null;
            int rf = r.get() & 0xff;
            s.regimeFix = rf < Regime.REGIMES.length ? Regime.REGIMES[rf] : null;
            r.getInt(); // quality (kept in the settings now)
            r.get(); // sync
            int n = r.getInt();
            for (int k = 0; k < Math.min(Integer.toUnsignedLong(n), 400); k++) {
                Kind kind = Kind.fromU8(r.get() & 0xff);
                double x = r.getDouble(), z = r.getDouble();
                float[] v = new float[9];
                for (int i = 0; i < 9; i++) {
                    v[i] = r.getFloat();
                }
                int seed = r.getInt();
                boolean ok = Double.isFinite(x) && Double.isFinite(z) && v[0] > 0.0f && v[4] > 0.0f;
                for (float f : v) {
                    ok &= Float.isFinite(f);
                }
                if (!ok) {
                    return false;
                }
                SimSystem y = new SimSystem(kind, x, z, v[0], v[1], v[2], v[3], v[4], v[5], v[6], seed, v[7], v[8]);
                y.strikeIn = 5.0f;
                y.told = true;
                s.systems.add(y);
            }
            s.rng = new Noise.Rng(hash(s.seed ^ asU32(s.time)) | 1);
            sim = s;
            return true;
        } catch (RuntimeException e) {
            return false;
        }
    }

    private static double finite(double v) {
        if (!Double.isFinite(v)) {
            throw new IllegalStateException("not finite");
        }
        return v;
    }

    /**
     * Follows the player from world to world. Out of a world, the weather is saved and the sky stops; in another world
     * than the one in hand, its own weather is loaded from its folder, or a fresh sky begun. True while the player is
     * in the world whose weather this is.
     */
    boolean followWorld() {
        SkiesHost.World now = host.world();
        if (now == null) {
            if (here) {
                save();
                here = false;
                stopPass();
            }
            return false;
        }
        if (!now.equals(world)) {
            if (here) {
                save();
            }
            stopPass();
            enterWorld(now);
        }
        here = true;
        return true;
    }

    /** Everything of the last world dropped, the player's own settings kept, and {@code w}'s weather loaded; none saved there yet: a fresh sky, as a first run. */
    void enterWorld(SkiesHost.World w) {
        Arrays.fill(words, 0, Sim.NOISE_AT, 0);
        Arrays.fill(words, Sim.FALLS_AT, words.length, 0);
        sim = new Sim(1);
        originX = originZ = 0;
        rasterAt = 0;
        pending = null;
        sinceTick = 0;
        passLive = false;
        vanilla = null;
        player = null;
        dayTime = 0;
        fog = fogLift = 0;
        fogForced = auroraForced = -1;
        aurora = 0;
        rainbow = 0;
        snowy = 0;
        climateAskedAt = -1;
        climateAt = 0;
        climatePartial = false;
        falls = new Falls();
        coverAskedAt = -1;
        coverAt = null;
        lit = null;
        landGrids = 0;
        floors = null;
        mapFalls = new ArrayList<>();
        ventsSent = new float[0];
        heard.clear();
        boolean saved = false;
        try {
            Path f = w.dir().resolve(WORLD_FILE);
            if (Files.exists(f)) {
                saved = load(Files.readAllBytes(f));
            }
        } catch (IOException e) {
            saved = false;
        }
        started = saved;
        world = w;
    }

    void startPass() {
        passLive = true;
        host.setPass(true);
        pushParams();
    }

    void stopPass() {
        if (passLive) {
            host.setPass(false);
            host.setLighting(null);
            passLive = false;
            lit = null;
        }
        releaseVanilla();
        host.publishWeather(null);
    }

    /** True while the pass draws. */
    public boolean drawing() {
        return passLive;
    }

    /**
     * The sky has stopped: if the last weather Skies set was rain or thunder, vanilla gets a clear spell of its own
     * length and its own cycle after it. Weather Skies did not set is left alone, and a clear Skies set simply runs out
     * (VANILLA_FOR).
     */
    void releaseVanilla() {
        if (vanilla == Vanilla.RAIN || vanilla == Vanilla.THUNDER) {
            host.runCommands(List.of("weather clear"));
        }
        vanilla = null;
    }

    /**
     * The land from Ranges (land.rs): the grids asked for and applied, the floors' fog and the vents written for the
     * shader, the map's falls beside the ones in the blocks; and the weather here published. True if the data changed
     * in a way the shader should have now (a geyser's eruption).
     */
    boolean landStep() {
        if (player == null) {
            return false;
        }
        double px = player[0], pz = player[2];
        Climate.Centre centre = sim.climate.centre();
        land.ask(centre != null ? SkyLand.climateAsk(sim.climate.originX, sim.climate.originZ) : null, SkyLand.floorsAsk(px, pz));
        land.feed(host);
        LandFeed.State l = land.state();
        boolean fresh = l.grids() != landGrids;
        if (fresh) {
            landGrids = l.grids();
            if (l.climate() != null && SkyLand.applyClimate(sim.climate, l.climate())) {
                raster();
            }
            floors = l.floors();
        }
        Sample hereS = sim.at(px, pz);
        float[] w = sim.wind();
        float wa = w[0], ws = w[1];
        float humidity = sim.humidity(px, pz);
        float mist = SkyLand.mistAmount(humidity, hereS.precip, hereS.layered, ws);
        Sim.Regimes rg = sim.regimes();
        Regime regime = rg.f() < 0.5f ? rg.today() : rg.tomorrow();
        float hour = (float) (sim.day - Math.floor(sim.day));
        float seaFog = SkyLand.seaFogAmount(dayTime / 24000, sim.seed, regime, hour, ws);
        if (fresh || ticks % 20 == 3) {
            SkyLand.writeFloors(words, Sim.FLOORS_AT, floors, seaFog, mist);
        }
        SkyLand.writeVents(words, Sim.VENTS_AT, l.vents(), px, pz);
        // a geyser's eruption is sent to the shader as it plays, not only when the grid is drawn again
        float[] strength = new float[l.vents().size()];
        for (int i = 0; i < strength.length; i++) {
            strength[i] = l.vents().get(i).strength();
        }
        boolean surge = strength.length != ventsSent.length;
        for (int i = 0; !surge && i < strength.length; i++) {
            surge = Math.abs(strength[i] - ventsSent[i]) > 0.08f;
        }
        boolean send = surge && ticks % 3 == 0;
        if (send) {
            ventsSent = strength;
        }
        List<Falls.Fall> more = SkyLand.mapFalls(l.falls());
        boolean changed = more.size() != mapFalls.size();
        for (int i = 0; !changed && i < more.size(); i++) {
            changed = more.get(i).x != mapFalls.get(i).x || more.get(i).z != mapFalls.get(i).z;
        }
        if (changed) {
            mapFalls = more;
            falls.writeWith(mapFalls, new double[]{px, pz}, words, Sim.FALLS_AT);
        }
        // the weather here, for Horizon Wilds
        double now = sim.real;
        heard.removeIf(h -> now - h.at() >= 20.0);
        float freezingLevel = sim.freezingLevel(px, pz);
        float snow = snowHere();
        host.publishWeather(new Weather((float) StrictMath.cos(wa), (float) StrictMath.sin(wa), ws, hereS.precip, snow, hereS.storm,
                hereS.cov, fog * (1.0f - fogLift), seaFog, freezingLevel, List.copyOf(heard), now));
        return send;
    }

    /** Toward the sun (x east, y up), as vanilla turns it through the day. */
    float[] sunDir() {
        float f = remEuclid((dayTime % 24000) / 24000.0f - 0.25f, 1.0f);
        float g = 0.5f - (float) StrictMath.cos(f * (float) Math.PI) / 2.0f;
        float a = (f * 2.0f + g) / 3.0f * (float) (Math.PI * 2);
        return new float[]{(float) -StrictMath.sin(a), (float) StrictMath.cos(a)};
    }

    /**
     * What the game's own lighting (a player's shader pack, when one is on) is told about the sky: how much of the sun's
     * (or the moon's) light gets through the clouds between it and the player, and the sky's colours. Kept as on
     * Horizon for a later Iris bridge (Q9); nothing reads it on Java yet.
     */
    void pushLighting() {
        if (player == null) {
            return;
        }
        double px = player[0], py = player[1], pz = player[2];
        float[] s = sunDir();
        float sx = s[0], sy = s[1];
        float lx = sy > 0.0f ? sx : -sx, ly = sy > 0.0f ? sy : -sy;
        float bg = sim.background()[0];
        Sample hereS = sim.at(px, pz);
        // where the line toward the light crosses the cloud base (no further than 8 km)
        double rise = Math.max(hereS.base - py, 200.0);
        double reach = clamp(rise * (double) (lx / Math.max(ly, 0.12f)), -8000.0, 8000.0);
        Sample toward = sim.at(px + reach, pz);
        float thick = smooth(0.0f, 2500.0f, toward.top - toward.base);
        // the scattered cumulus of the day covers part of the sky everywhere
        float cov = 1.0f - (1.0f - toward.cov) * (1.0f - bg * 0.6f);
        float opacity = Math.max(0.6f + 0.35f * thick, toward.storm);
        float direct = (1.0f - cov * opacity) * (1.0f - 0.35f * toward.high) * (1.0f - 0.3f * hereS.precip);
        float day = smooth(-0.1f, 0.3f, sy);
        float low = smooth(0.35f, 0.0f, Math.abs(sy)) * smooth(-0.15f, 0.02f, sy);
        float[] zenith = mix3(new float[]{0.02f, 0.035f, 0.065f}, new float[]{0.36f, 0.54f, 0.76f}, day);
        float[] horizon = mix3(new float[]{0.06f, 0.08f, 0.10f}, new float[]{0.84f, 0.88f, 0.90f}, day);
        horizon = mix3(horizon, new float[]{0.80f, 0.66f, 0.55f}, low * 0.5f);
        zenith = mix3(zenith, new float[]{0.32f, 0.40f, 0.52f}, low * 0.5f);
        float over = 1.0f - (1.0f - hereS.cov) * (1.0f - bg * 0.3f);
        float grey = (0.2126f * horizon[0] + 0.7152f * horizon[1] + 0.0722f * horizon[2]) * 0.8f * (1.0f - 0.55f * hereS.storm);
        float[] cloud = {grey * 0.97f, grey, grey * 1.04f};
        horizon = mix3(horizon, cloud, over);
        zenith = mix3(zenith, cloud, over * 0.95f);
        float[] target = {direct, horizon[0], horizon[1], horizon[2], zenith[0], zenith[1], zenith[2]};
        if (lit == null) {
            lit = target;
        } else {
            // a twentieth of the way a tick: most of the way in a second
            for (int i = 0; i < 7; i++) {
                lit[i] += (target[i] - lit[i]) * 0.12f;
            }
        }
        float[] out = lit.clone();
        out[0] = clamp(out[0], 0.0f, 1.0f);
        host.setLighting(out);
    }

    private static float[] mix3(float[] a, float[] b, float t) {
        return new float[]{a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t};
    }

    /** The pass's sixteen floats (lib.rs push_params), with the time since the tick carried on. */
    void pushParams() {
        double dt = Math.min(sinceTick, 0.1f) * sim.rate();
        double now = sim.time + dt;
        float[] w = sim.wind();
        float wa = w[0], ws = w[1];
        double wx = (float) StrictMath.cos(wa) * ws, wz = (float) StrictMath.sin(wa) * ws;
        double since = now - rasterAt;
        double real = sim.real + Math.min(sinceTick, 0.1f);
        float strikeX = 0, strikeZ = 0, strikeAge = 99, strikeSeed = 0;
        Strike k = sim.strike;
        if (k != null) {
            strikeX = (float) k.x();
            strikeZ = (float) k.z();
            strikeAge = (float) (real - k.at());
            strikeSeed = (float) (Integer.toUnsignedLong(k.seed()) >>> 8);
        }
        float bow = clamp(rainbow / RAINBOW_FOR, 0.0f, 1.0f);
        host.setParams(new float[]{
                (float) originX,
                (float) originZ,
                (float) (wx * since),
                (float) (wz * since),
                (float) remEuclid(sim.driftX + wx * dt, Sim.DRIFT_WRAP),
                (float) remEuclid(sim.driftZ + wz * dt, Sim.DRIFT_WRAP),
                (float) (now % 20000.0),
                // the moon's phase (0 full, as vanilla counts them) and the valley fog
                ((dayTime / 24000) % 8) + fog * 0.999f,
                strikeX,
                strikeZ,
                strikeAge,
                strikeSeed,
                fogLift,
                ws,
                // quality in the whole part, the lingering rainbow in the fraction
                quality + bow * 0.99f,
                wa,
        });
    }

    private static double remEuclid(double v, double m) {
        double r = v % m;
        return r < 0 ? r + m : r;
    }

    /** Starts redrawing the grid; each tick draws a band of it, and the whole goes to the shader when done. */
    void raster() {
        if (player == null) {
            return;
        }
        pending = sim.rasterBegin(player[0], player[2]);
        pendingAt = sim.time;
    }

    void rasterStep() {
        if (pending == null) {
            return;
        }
        Raster r = pending;
        sim.convection = convection();
        if (!sim.rasterRows(r, RASTER_ROWS, fog, words)) {
            return;
        }
        pending = null;
        originX = r.originX;
        originZ = r.originZ;
        rasterAt = pendingAt;
        // for the shader's own rain close by: snow or rain, and how fast the weather runs (it falls in real time)
        words[Sim.WORDS + 9] = Float.floatToRawIntBits(snowHere());
        words[Sim.WORDS + 10] = Float.floatToRawIntBits(sim.rate());
        float a = auroraTonight();
        aurora += (a - aurora) * 0.35f;
        words[Sim.WORDS + 14] = Float.floatToRawIntBits(aurora);
        host.setData(words);
        if (!passLive) {
            startPass();
        }
    }

    /** How much what falls here is snow, 0..1: above the freezing level, or where snow lies on the ground. */
    float snowHere() {
        if (player == null || sim.climate.cells.length == 0) {
            return snowy;
        }
        double level = sim.freezingLevel(player[0], player[2]);
        return Math.max(snowy, smooth(-20.0f, 20.0f, (float) (player[1] - level)));
    }

    /**
     * The northern lights over the player tonight, 0..1: on about one night in four, where the lowland air is cold
     * (taiga, tundra, the frozen north; a mountain's own cold does not count), stronger some nights than others. The
     * shader shows them only in the dark, and clouds hide them.
     */
    float auroraTonight() {
        long night = (dayTime + 12000) / 24000;
        if (auroraForced == night) {
            return 1.0f;
        }
        if (player == null || sim.climate.cells.length == 0) {
            return 0.0f;
        }
        float cold = smooth(0.5f, 0.2f, sim.air(player[0], player[2])[0]);
        int h = hash(sim.seed ^ hash((int) night ^ 0xA0_5EA1));
        if ((h & 0xffff) / 65535.0f > 0.27f) {
            return 0.0f;
        }
        return cold * (0.45f + 0.55f * ((h >>> 16) & 0xff) / 255.0f);
    }

    /** Vanilla weather follows the sky overhead (with some give, so the edge of a shower does not flicker). */
    void syncVanilla() {
        if (player == null) {
            return;
        }
        Sample hereS = sim.at(player[0], player[2]);
        Vanilla was = vanilla == null ? Vanilla.CLEAR : vanilla;
        boolean raining = was == Vanilla.RAIN || was == Vanilla.THUNDER;
        boolean rain = raining ? hereS.precip > 0.14f : hereS.precip > 0.26f;
        boolean thunder = rain && (was == Vanilla.THUNDER ? hereS.storm > 0.3f : hereS.storm > 0.5f);
        // snow above the freezing level where vanilla's biome would rain: the shader's snow, and vanilla quiet
        boolean silent = rain && snowy < 0.3f && snowHere() > 0.5f;
        Vanilla want = silent ? Vanilla.CLEAR : thunder ? Vanilla.THUNDER : rain ? Vanilla.RAIN : Vanilla.CLEAR;
        // (renewed every minute, so it outlasts nothing: after the game quits or the mod is gone, the world's own
        // weather is back within VANILLA_FOR)
        boolean renew = ticks % VANILLA_RENEW == 5;
        if (vanilla != want || renew) {
            if (vanilla != null && vanilla != want && raining && want == Vanilla.CLEAR && !silent) {
                // the shower has passed: a rainbow, if the sun is out behind you
                rainbow = RAINBOW_FOR;
            }
            vanilla = want;
            String cmd = switch (want) {
                case CLEAR -> "clear";
                case RAIN -> "rain";
                case THUNDER -> "thunder";
            };
            host.runCommands(List.of("weather " + cmd + " " + VANILLA_FOR));
        }
    }

    /**
     * Thunder, softened by distance: the crack and roar of a strike close by, a long grumble a few kilometres off, a low
     * rumble at the edge of hearing, and nothing further away.
     */
    void thunder() {
        if (player == null) {
            return;
        }
        double px = player[0], py = player[1], pz = player[2];
        double now = sim.real;
        List<Thunder> due = new ArrayList<>();
        List<Thunder> wait = new ArrayList<>();
        for (Thunder t : sim.thunder) {
            (t.due() <= now ? due : wait).add(t);
        }
        sim.thunder = wait;
        for (Thunder t : due) {
            double dx = t.x() - px, dz = t.z() - pz;
            double d = Math.max(Math.sqrt(dx * dx + dz * dz), 1.0);
            if (d > THUNDER_RANGE) {
                continue;
            }
            // 0 overhead .. 1 at the edge of hearing
            float far = (float) (d / THUNDER_RANGE);
            double ax = px + dx / d * 3.0, ay = py + 2.0, az = pz + dz / d * 3.0;
            float vol = Math.max(1.3f * (float) StrictMath.exp(-(float) d / 2600.0f), 0.07f * (1.0f - far));
            // distance takes the top off the sound: further thunder is lower
            float pitch = 0.95f - 0.42f * smooth(0.0f, 1.0f, (float) Math.sqrt(far));
            host.playSound("minecraft:entity.lightning_bolt.thunder", ax, ay, az, vol, pitch);
            heard.add(new Heard((float) d, vol, now));
            if (heard.size() > 8) {
                heard.remove(0);
            }
            if (d < 900.0) {
                host.playSound("minecraft:entity.lightning_bolt.impact", ax, ay, az, Math.max(1.2f - (float) d / 900.0f, 0.3f), 0.9f + 0.2f * (1.0f - far));
            }
        }
    }

    /**
     * Whether it snows rather than rains here, from the ground round the player: snow and ice lie where it is cold
     * enough to snow. Asked every few seconds, answered a tick or two later.
     */
    void lookForSnow(List<ColumnBlocks> answers) {
        final int tag = 0x5_0057;
        for (ColumnBlocks ans : answers) {
            if (ans.tag() != tag) {
                continue;
            }
            boolean[] cold = new boolean[ans.palette().size()];
            for (int i = 0; i < cold.length; i++) {
                String n = ans.palette().get(i);
                cold[i] = n.contains("snow") || n.endsWith("ice");
            }
            int seen = 0;
            for (Integer b : ans.bases()) {
                if (b != null) {
                    seen++;
                }
            }
            seen = Math.max(seen, 1);
            int n = 0;
            int[] blocks = ans.blocks();
            for (int c = 0; c < blocks.length; c += 2) {
                boolean any = false;
                for (int k = c; k < Math.min(c + 2, blocks.length); k++) {
                    any |= blocks[k] >= 0 && blocks[k] < cold.length && cold[blocks[k]];
                }
                if (any) {
                    n++;
                }
            }
            snowy = (float) n / seen;
        }
        if (ticks % 100 == 30 && player != null) {
            int x = (int) Math.floor(player[0]), z = (int) Math.floor(player[2]);
            int[] cols = new int[25 * 2];
            int c = 0;
            for (int i = -2; i <= 2; i++) {
                for (int j = -2; j <= 2; j++) {
                    cols[c++] = x + i * 6;
                    cols[c++] = z + j * 6;
                }
            }
            host.readColumns(tag, cols, Heightmap.WORLD_SURFACE, 1, 1);
        }
    }

    /**
     * What keeps the rain off round the player, for the shader's rain close by (which stops at each column's height on
     * the motion-blocking heightmap, as vanilla's does): asked every second, and at once when the player nears the
     * map's edge or leaves it (a teleport); answered a tick or two later.
     */
    void lookForCover(List<ColumnBlocks> answers) {
        final int tag = 0x5_C0E5;
        int n = Sim.COVER_N;
        for (ColumnBlocks ans : answers) {
            if (ans.tag() != tag || coverAskedAt < 0) {
                continue;
            }
            int ox = coverAskedX, oz = coverAskedZ;
            coverAskedAt = -1;
            if (ans.bases().length != n * n) {
                continue;
            }
            int at = Sim.COVER_AT;
            words[at] = ox;
            words[at + 1] = oz;
            words[at + 2] = 1;
            for (int i = 0; i < n * n; i++) {
                Integer b = ans.bases()[i];
                words[at + 4 + i] = b == null ? Integer.MIN_VALUE : b;
            }
            coverAt = new int[]{ox, oz};
            if (passLive) {
                host.setData(words);
            }
        }
        if (player == null) {
            return;
        }
        int x = (int) Math.floor(player[0]), z = (int) Math.floor(player[2]);
        if (coverAskedAt >= 0) {
            if (ticks - coverAskedAt < 100) {
                return;
            }
            // never answered
            coverAskedAt = -1;
        }
        // the player within 20 blocks of the map's middle: the rain drawn reaches about 30 blocks out
        boolean off = coverAt == null || Math.max(Math.abs(x - coverAt[0] - n / 2), Math.abs(z - coverAt[1] - n / 2)) > 12;
        if (!(off || ticks % 20 == 7)) {
            return;
        }
        if (off) {
            // until the new map comes, the old one would put the roofs in the wrong places: no rain drawn close by
            words[Sim.COVER_AT + 2] = 0;
        }
        int ox = x - n / 2, oz = z - n / 2;
        int[] cols = new int[n * n * 2];
        int c = 0;
        for (int j = 0; j < n; j++) {
            for (int i = 0; i < n; i++) {
                cols[c++] = ox + i;
                cols[c++] = oz + j;
            }
        }
        host.readColumns(tag, cols, Heightmap.MOTION_BLOCKING, 1, 0);
        coverAskedX = ox;
        coverAskedZ = oz;
        coverAskedAt = ticks;
    }

    /**
     * Asks the world for the climate round the player: when there is none, the player has gone far from where it was
     * asked, or every few minutes (another world). Answered a tick or two later.
     */
    void askClimate() {
        final int tag = 0x5_C11A;
        for (BiomeClimate ans : host.pollClimate()) {
            if (ans.tag() != tag || climateAskedAt < 0) {
                continue;
            }
            climateAskedAt = -1;
            sim.climate = Climate.fromAnswer(climateAskedX, climateAskedZ, ans.biomes(), ans.temperatures(), ans.downfalls(), ans.columns());
            climatePartial = Arrays.asList(ans.columns()).contains(null);
            raster();
        }
        if (climateAskedAt >= 0) {
            // (the server reads the grid a slice a tick: give it two minutes)
            if (ticks - climateAskedAt < 2400) {
                return;
            }
            // never answered
            climateAskedAt = -1;
        }
        if (player == null) {
            return;
        }
        double px = player[0], pz = player[2];
        long since = ticks - climateAt;
        Climate.Centre c0 = sim.climate.centre();
        boolean far = c0 == null || Math.max(Math.abs(px - c0.x()), Math.abs(pz - c0.z())) > 16_000.0;
        // (cells the world couldn't say yet: again in 30 s)
        long again = climatePartial ? 600 : 3000;
        if (!(far && since > 100 || since > again)) {
            return;
        }
        int n = Sim.CLIMATE_N;
        double c = Sim.CLIMATE_CELL;
        double ox = roundHalfAway(px / c) * c - c * n / 2.0;
        double oz = roundHalfAway(pz / c) * c - c * n / 2.0;
        int[] cols = new int[n * n * 2];
        int k = 0;
        for (int j = 0; j < n; j++) {
            for (int i = 0; i < n; i++) {
                cols[k++] = (int) (ox + (i + 0.5) * c);
                cols[k++] = (int) (oz + (j + 0.5) * c);
            }
        }
        host.readClimate(tag, cols);
        climateAskedX = ox;
        climateAskedZ = oz;
        climateAskedAt = ticks;
        climateAt = ticks;
    }

    /** Rust's f64::round: half away from zero. */
    static double roundHalfAway(double v) {
        // (the fraction taken off exactly: floor(v + 0.5) would round 0.49999999999999994 up, and odd values past 2^52)
        double a = Math.abs(v);
        double t = Math.floor(a);
        if (a - t >= 0.5) {
            t += 1.0;
        }
        return Math.copySign(t, v);
    }

    /** A word in chat when a storm or front is on its way. */
    void tell() {
        if (player == null) {
            return;
        }
        double px = player[0], pz = player[2];
        float[] w = sim.wind();
        float wx = (float) StrictMath.cos(w[0]) * w[1], wz = (float) StrictMath.sin(w[0]) * w[1];
        double speed = Math.max(sim.rate(), 0.01f);
        for (SimSystem s : sim.systems) {
            if (s.told || !(s.kind == Kind.STORM || s.kind == Kind.FRONT) || s.envelope() < 0.4f) {
                continue;
            }
            double dx = s.x - px, dz = s.z - pz;
            double d = Math.sqrt(dx * dx + dz * dz);
            if (d > 30_000.0 || d < s.r) {
                continue;
            }
            double closing = -((double) (wx + s.vx) * dx + (double) (wz + s.vz) * dz) / d;
            if (closing < 1.0) {
                continue;
            }
            s.told = true;
            double edge = s.r * (s.kind == Kind.FRONT ? 1.5 : 0.8);
            double eta = Math.ceil(Math.max(d - edge, 0.0) / closing / speed / 60.0);
            String what = s.kind == Kind.STORM ? "A thunderstorm" : "A rain front";
            say(host, what + " " + fixed(d / 1000.0, 0) + " km to the " + compass(dx, dz) + ", heading this way (about " + display(eta) + " min)");
            break;
        }
    }

    String status() {
        if (player == null) {
            return "No player";
        }
        double px = player[0], pz = player[2];
        Sample hereS = sim.at(px, pz);
        float[] w = sim.wind();
        // (the f32 cosine and sine, widened, as Rust's `wa.cos() as f64`)
        String from = compass(-(double) (float) StrictMath.cos(w[0]), -(double) (float) StrictMath.sin(w[0]));
        Sim.Regimes rg = sim.regimes();
        List<String> lines = new ArrayList<>();
        lines.add("Today " + rg.today().label() + ", tomorrow " + rg.tomorrow().label() + ". Overhead: cloud "
                + fixed(hereS.cov * 100.0f, 0) + "% (base " + fixed(hereS.base, 0) + " m), rain " + fixed(hereS.precip * 100.0f, 0)
                + "%, storm " + fixed(hereS.storm * 100.0f, 0) + "%. Wind from the " + from + " at " + fixed(w[1], 0) + " m/s. "
                + sim.systems.size() + " systems.");
        record Near(double d, SimSystem s, String dir) {}
        List<Near> near = new ArrayList<>();
        for (SimSystem s : sim.systems) {
            if (s.kind != Kind.FAIR && s.envelope() > 0.15f) {
                double dx = s.x - px, dz = s.z - pz;
                near.add(new Near(Math.sqrt(dx * dx + dz * dz), s, compass(dx, dz)));
            }
        }
        near.sort(Comparator.comparingDouble(Near::d));
        for (Near n : near.subList(0, Math.min(4, near.size()))) {
            float a = n.s().age / n.s().life;
            String stage = a < 0.2f ? "growing" : a < 0.72f ? "mature" : "dying";
            lines.add(n.s().label() + " (" + stage + ") " + fixed(n.d() / 1000.0, 0) + " km " + n.dir());
        }
        if (sim.climate.cells.length != 0) {
            float[] air = sim.air(px, pz);
            float warmth = air[0], sea = air[1];
            float wet = sim.humidity(px, pz);
            String airs = warmth < 0.15f ? "freezing" : warmth < 0.5f ? "cold" : warmth < 0.95f ? "mild" : warmth < 1.5f ? "warm" : "hot";
            String damp = wet > 0.62f ? "humid" : wet < 0.38f ? "dry" : "fair";
            String over = sea > 0.5f ? ", over the sea" : "";
            float level = sim.freezingLevel(px, pz);
            lines.add("Air " + airs + " and " + damp + over + "; snow above about y " + fixed(level, 0));
        }
        if (auroraTonight() > 0.05f) {
            lines.add("Northern lights tonight, low in the north once it is dark");
        }
        if (fog > 0.01f) {
            lines.add("Valley fog " + fixed(fog * 100.0f, 0) + "%" + (fogLift > 0.01f ? ", lifting" : ""));
        }
        return String.join("\n", lines);
    }

    /** A system of {@code kind}, {@code dist} metres upwind (so the wind brings it over), or right overhead with dist 0. */
    String summon(Kind kind, double dist, StormForm form) {
        if (player == null) {
            throw new CommandError("No player");
        }
        double px = player[0], pz = player[2];
        float[] wd = sim.windDir();
        double x = px - wd[0] * dist, z = pz - wd[1] * dist;
        float phase = dist <= 0.0 ? 0.35f : 0.12f;
        sim.add(kind, x, z, phase);
        double ws = Math.max(sim.wind()[1], 0.5f);
        String name = kind.label();
        if (!sim.systems.isEmpty()) {
            SimSystem s = sim.systems.get(sim.systems.size() - 1);
            s.told = true;
            // a storm of the form asked for: another seed until it is
            if (form != null) {
                int k = 0;
                while (s.stormForm() != form && k < 256) {
                    s.seed = hash(s.seed + 0x9E37_79B9);
                    k++;
                }
            }
            name = s.label();
            // it lives long enough to reach you and pass over
            float need = (float) (dist / ws) * 1.4f + 900.0f;
            if (s.life * (1.0f - phase) < need) {
                s.life = need / (1.0f - phase);
                s.age = s.life * phase;
            }
        }
        raster();
        if (dist > 0.0) {
            return aOrAn(name) + " " + name + " is building " + fixed(dist / 1000.0, 0) + " km to the " + compass(x - px, z - pz)
                    + "; the wind brings it over in about " + fixed(Math.max(dist / ws / Math.max(sim.rate(), 0.01f) / 60.0, 0.1), 0) + " min";
        }
        return aOrAn(name) + " " + name + " right overhead";
    }

    // ---- the hooks -----------------------------------------------------------------------------------------------

    /** lib.rs {@code tick}: once a client tick (the snapshot read from the host). */
    public void tick() {
        ticks++;
        sinceTick = 0.0f;
        if (!followWorld()) {
            return;
        }
        SkiesHost.Player p = host.player();
        boolean overworld = p != null && p.dimension().equals("minecraft:overworld");
        player = p == null ? null : new double[]{p.x(), p.y(), p.z()};
        yaw = p == null ? 0 : p.yaw();
        SkiesHost.Clock c = host.clock();
        if (c != null) {
            dayTime = c.dayTime();
        }
        sim.day = dayTime / 24000.0;
        sim.convection = convection();
        if (player == null) {
            return;
        }
        double px = player[0], pz = player[2];
        if (!on || !overworld) {
            stopPass();
            return;
        }
        if (!started) {
            // A first run: seeded now, from the frame times of the title and loading screens, the world's clock and
            // the player's place (every install would otherwise share one sequence of days).
            started = true;
            long clock = c == null ? 0 : c.gameTime();
            long place = clock ^ Double.doubleToRawLongBits(px) ^ Long.rotateLeft(Double.doubleToRawLongBits(pz), 29);
            int seed = hash(jitter) ^ (int) place ^ (int) (place >>> 32);
            sim = new Sim(hash(seed ^ 0x5EED_5C1E));
            sim.day = dayTime / 24000.0;
            sim.convection = convection();
            sim.populate(px, pz);
        } else if (ticks % 100 == 0 && sim.emptyAround(px, pz)) {
            // far from where the sky was
            sim.climate = new Climate();
            climateAt = 0;
            sim.populate(px, pz);
            raster();
        }
        float[] f = fogNow();
        fog = f[0];
        fogLift = f[1];
        rainbow = Math.max(rainbow - 0.05f, 0.0f);
        sim.step(0.05f, px, pz);
        if (pending == null && (ticks % RASTER_EVERY == 0 || !passLive)) {
            raster();
        }
        rasterStep();
        if (passLive) {
            pushLighting();
        }
        thunder();
        // (the answers to every column query come back together)
        List<ColumnBlocks> answers = host.pollColumns();
        lookForSnow(answers);
        lookForCover(answers);
        if (falls.step(answers, player[0], player[1], player[2], ticks,
                a -> host.readColumns(a.tag(), a.columns(), a.heightmap(), a.below(), a.above()))) {
            falls.writeWith(mapFalls, new double[]{px, pz}, words, Sim.FALLS_AT);
        }
        List<Falls.Particle> cmds = falls.particles(player[0], player[1], player[2], ticks);
        if (!cmds.isEmpty()) {
            host.particles(cmds);
        }
        askClimate();
        if (landStep() && passLive && pending == null) {
            host.setData(words);
        }
        if (sync && ticks % 20 == 5) {
            syncVanilla();
        }
        if (ticks % 100 == 50) {
            tell();
        }
        if (ticks % 1200 == 0) {
            save();
        }
    }

    /** lib.rs {@code frame}: once a frame, with the seconds since the last. */
    public void frame(float seconds) {
        sinceTick += seconds;
        if (!started) {
            jitter = hash(jitter ^ Float.floatToRawIntBits(seconds));
        }
        if (passLive) {
            pushParams();
        }
    }

    /** A command refused, its words for the player in red. */
    public static final class CommandError extends RuntimeException {
        public CommandError(String message) {
            super(message, null, false, false);
        }
    }

    /** Whether the weather is a world's here: out of one, only the player's own settings change. */
    public boolean inWorld() {
        return here;
    }

    /**
     * lib.rs {@code command}: {@code /skies <args>}. The answer for chat (empty: none); a {@link CommandError} for a
     * refusal.
     */
    public Optional<String> command(String args) {
        // (Rust's split_whitespace: split on Unicode white space, no empty words)
        String[] it = Arrays.stream(args.split("(?U)\\s+")).filter(s -> !s.isEmpty()).toArray(String[]::new);
        int[] at = {1};
        String sub = it.length > 0 ? it[0] : "status";
        java.util.function.Supplier<String> next = () -> at[0] < it.length ? it[at[0]++] : null;
        if (!here && !List.of("status", "forecast", "state", "quality", "sync", "on", "off").contains(sub)) {
            throw new CommandError("The weather belongs to a world: join one first");
        }
        String r = switch (sub) {
            case "status", "forecast" -> status();
            case "storm", "shower", "front", "fair", "overcast", "deck" -> {
                Kind kind = switch (sub) {
                    case "storm" -> Kind.STORM;
                    case "shower" -> Kind.SHOWER;
                    case "front" -> Kind.FRONT;
                    case "overcast", "deck" -> Kind.DECK;
                    default -> Kind.FAIR;
                };
                String arg = next.get();
                // a storm's form: one great cell, a cluster, a squall line, or a lone pulse storm
                StormForm form = arg == null ? null : switch (arg) {
                    case "cell" -> StormForm.CELL;
                    case "cluster" -> StormForm.CLUSTER;
                    case "line", "squall" -> StormForm.LINE;
                    case "pulse" -> StormForm.PULSE;
                    default -> null;
                };
                if (form != null) {
                    arg = next.get();
                }
                // distances in kilometres
                double km;
                if ("here".equals(arg)) {
                    km = 0.0;
                } else {
                    Double v = num(arg);
                    km = v != null ? v : switch (kind) {
                        case FRONT, DECK -> 30.0;
                        case STORM -> 16.0;
                        default -> 8.0;
                    };
                }
                yield summon(kind, clamp(km, 0.0, 45.0) * 1000.0, kind == Kind.STORM ? form : null);
            }
            case "clear" -> {
                sim.systems.removeIf(s -> s.kind != Kind.FAIR);
                sim.regimeFix = Regime.CLEAR;
                raster();
                yield "Cleared the sky; the weather stays clear (/skies weather auto to let the days run on)";
            }
            case "weather", "mood", "day" -> {
                String v = next.get();
                if (v == null || v.equals("auto")) {
                    sim.regimeFix = null;
                    Sim.Regimes rg = sim.regimes();
                    yield "The days run their course: today " + rg.today().label() + ", tomorrow " + rg.tomorrow().label();
                }
                Regime reg = switch (v) {
                    case "calm", "settled" -> Regime.CLEAR;
                    case "mixed" -> Regime.SHOWERY;
                    case "stormy", "wild" -> Regime.THUNDERY;
                    default -> Regime.parse(v);
                };
                if (reg == null) {
                    throw new CommandError("/skies weather auto|clear|fair|showery|thundery|overcast|rainy");
                }
                sim.regimeFix = reg;
                yield "The weather holds " + reg.label() + " (systems come and go to match)";
            }
            case "wind" -> {
                String from = next.get(), speedArg = next.get();
                if (from == null || from.equals("auto")) {
                    sim.windFix = null;
                    yield "The wind follows the weather";
                }
                float deg = switch (asciiLower(from)) {
                    case "e", "east" -> 0.0f;
                    case "s", "south" -> 90.0f;
                    case "w", "west" -> 180.0f;
                    case "n", "north" -> 270.0f;
                    default -> {
                        Float v = parseFloat(asciiLower(from));
                        if (v == null) {
                            throw new CommandError("/skies wind auto | <from: n|e|s|w|degrees> [speed m/s]");
                        }
                        yield v;
                    }
                };
                // "from the west" blows towards the east
                // (f32's to_radians: times PI / 180 worked in f32)
                float toward = (deg + 180.0f) * ((float) Math.PI / 180.0f);
                Float sp = parseFloat(speedArg);
                float speed = clamp(sp != null ? sp : 8.0f, 0.0f, 40.0f);
                sim.windFix = new float[]{toward, speed};
                yield "Wind held from " + windFrom(deg) + " at " + fixed(speed, 0) + " m/s";
            }
            case "speed", "timelapse" -> {
                Double n = num(next.get());
                float v = (float) clamp(n != null ? n : 1.0, 0.0, 60.0);
                sim.speed = v;
                yield "Weather runs at " + display(v) + "x";
            }
            case "dawn" -> {
                // the small hours of a foggy morning, to watch the fog lift
                long target = dayTime / 24000 * 24000 + 22600;
                fogForced = (target + 12000) / 24000;
                host.runCommands(List.of("time set " + target));
                yield "Set the clock to just before dawn on a foggy morning; watch the valleys from high ground";
            }
            case "aurora" -> {
                // tonight's, or by day the coming night's (a night's number runs from its dusk to the next dusk)
                auroraForced = (dayTime + 12000) / 24000 + (dayTime % 24000 < 12000 ? 1 : 0);
                yield "The northern lights tonight, low in the north once it is dark (clouds hide them)";
            }
            case "fog" -> {
                fogForced = (dayTime + 12000) / 24000;
                yield "The coming morning will be foggy";
            }
            case "falls", "waterfalls" -> {
                if (player == null) {
                    throw new CommandError("No player");
                }
                if (falls.near.isEmpty()) {
                    yield "No waterfalls within about 140 blocks (water falling " + Falls.MIN_DROP + " or more into a pool)";
                }
                List<String> lines = new ArrayList<>();
                for (Falls.Fall f : falls.near) {
                    double dx = f.x - player[0], dz = f.z - player[2];
                    lines.add("a " + fixed(f.drop, 0) + "-block fall, " + fixed(f.width, 0) + " wide, into the pool at "
                            + fixed((float) Math.floor(f.x), 0) + " " + fixed(f.pool, 0) + " " + fixed((float) Math.floor(f.z), 0)
                            + " (" + fixed(Math.sqrt(dx * dx + dz * dz), 0) + " blocks " + compass(dx, dz) + ")");
                }
                yield String.join("\n", lines);
            }
            case "rainbow" -> {
                rainbow = RAINBOW_FOR;
                yield "A rainbow, if the sun is out and low enough behind you";
            }
            case "bolt" -> {
                // a strike where you look, dist metres away (default 2000), with its thunder
                SkiesHost.Player p = host.player();
                if (p == null) {
                    throw new CommandError("No player");
                }
                Double n = num(next.get());
                double dist = clamp(n != null ? n : 2000.0, 20.0, 30_000.0);
                double y = Math.toRadians(p.yaw());
                double x = p.x() - StrictMath.sin(y) * dist, z = p.z() + StrictMath.cos(y) * dist;
                int seed = hash((int) ticks ^ sim.seed);
                sim.strike = new Strike(x, z, sim.real, seed);
                sim.thunder.add(new Thunder(sim.real + dist / 343.0, x, z));
                pushParams();
                yield "";
            }
            case "sync" -> {
                sync = !"off".equals(next.get());
                releaseVanilla();
                yield "Vanilla weather " + (sync ? "follows" : "no longer follows") + " the sky overhead";
            }
            case "quality" -> {
                String q = next.get();
                quality = "low".equals(q) ? 0 : "high".equals(q) ? 2 : 1;
                yield "Sky quality: " + new String[]{"low", "medium", "high"}[quality];
            }
            case "state" -> {
                // what the settings screen shows: the values the commands above set and keep
                String weather = sim.regimeFix == null ? "auto" : sim.regimeFix.label();
                // (f32's to_degrees: times 180 / PI as an f32)
                String wind = sim.windFix == null ? "auto"
                        : fixed(remEuclid(sim.windFix[0] * (float) (180.0 / Math.PI) - 180.0f, 360.0f), 1) + ":" + fixed(sim.windFix[1], 1);
                yield "weather=" + weather + " wind=" + wind + " speed=" + display(sim.speed) + " sync=" + (sync ? "on" : "off")
                        + " quality=" + new String[]{"low", "medium", "high"}[Math.min(quality, 2)];
            }
            case "off" -> {
                on = false;
                stopPass();
                yield "Big Skies paused (vanilla's weather, clouds and fog are back)";
            }
            case "on" -> {
                on = true;
                yield "Big Skies running";
            }
            case "reset" -> {
                if (player == null) {
                    throw new CommandError("No player");
                }
                int seed = sim.seed;
                double day = sim.day, time = sim.time, real = sim.real, dx = sim.driftX, dz = sim.driftZ;
                sim = new Sim(hash(seed ^ (int) ticks));
                sim.day = day;
                sim.time = time;
                sim.real = real;
                sim.driftX = dx;
                sim.driftZ = dz;
                sim.convection = convection();
                sim.populate(player[0], player[2]);
                raster();
                yield "A fresh sky";
            }
            default -> throw new CommandError("/skies status | storm [cell|cluster|line|pulse] [km|here] | shower | front | overcast | fair | clear | weather auto|clear|fair|showery|thundery|overcast|rainy | wind auto|<from> [m/s] | speed <x> | dawn | fog | aurora | rainbow | falls | bolt [m] | sync on|off | quality low|medium|high | on | off | reset");
        };
        if (List.of("weather", "mood", "day", "wind", "speed", "timelapse", "quality", "sync", "clear").contains(sub)) {
            save();
        }
        return r.isEmpty() ? Optional.empty() : Optional.of(r);
    }

    /**
     * The decimal numbers Rust's {@code parse::<f64>} and {@code parse::<f32>} take (besides "inf" and "nan", which are
     * refused anyway): Java's own parsers take more (hex, a "d" or "f" after, spaces round).
     */
    private static final Pattern RUST_FLOAT = Pattern.compile("[+-]?(\\d+\\.?\\d*|\\.\\d+)([eE][+-]?\\d+)?");

    /** A number as Rust's {@code parse::<f64>} took it, finite only ("nan" and "inf" would poison the saved weather). */
    static Double num(String s) {
        if (s == null || !RUST_FLOAT.matcher(s).matches()) {
            return null;
        }
        double v = Double.parseDouble(s);
        return Double.isFinite(v) ? v : null;
    }

    /** A number as Rust's {@code parse::<f32>} took it (straight to f32, not through f64), finite only. */
    static Float parseFloat(String s) {
        if (s == null || !RUST_FLOAT.matcher(s).matches()) {
            return null;
        }
        float v = Float.parseFloat(s);
        return Float.isFinite(v) ? v : null;
    }

    /** Rust's {@code to_ascii_lowercase}: A to Z only. */
    static String asciiLower(String s) {
        StringBuilder b = new StringBuilder(s.length());
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            b.append(c >= 'A' && c <= 'Z' ? (char) (c + 32) : c);
        }
        return b.toString();
    }
}
