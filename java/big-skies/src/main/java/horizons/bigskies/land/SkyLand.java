package horizons.bigskies.land;

import static horizons.bigskies.sim.Noise.smooth;

import horizons.bigskies.Falls;
import horizons.bigskies.sim.Climate;
import horizons.bigskies.sim.Noise;
import horizons.bigskies.sim.Regime;
import horizons.bigskies.sim.Sim;
import horizons.bigskies.world.LandAsk;
import horizons.bigskies.world.LandCell;
import horizons.bigskies.world.LandFall;
import horizons.bigskies.world.LandGrid;
import horizons.bigskies.world.LandVent;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.List;

/**
 * The land under the sky, from the pack's terrain mod (Ranges, docs/modpack-synergy.md): skies/mod/src/land.rs. What
 * Ranges' map says ({@link LandFeed}) becomes the weather's:
 *
 * <ul>
 *   <li>the climate grid's cells near the player take the land's own air (its temperature at sea level, its wetness
 *       with the rain shadows in it, its sea), and its ground: the high ground lifts the air on a windward slope into
 *       cloud and rain, and dries it in the lee; the snow line sets the freezing level; the arid country stays clear;
 *   <li>a grid of the valley floors round the player (128-block cells): the morning fog lies on the floors, however
 *       high, as deep as each valley is; a low mist fills the deep troughs and fjords on damp days; sea fog lies over
 *       a cold sea and its shore;
 *   <li>the geothermal vents' steam (and a geyser's eruption) for the shader's plumes, and the map's waterfalls for
 *       the falls' spray beyond the blocks the mod reads.
 * </ul>
 *
 * <p>Without the land (a world that isn't Ranges'), none of this is drawn and the weather is the biomes'.
 */
public final class SkyLand {
    private SkyLand() {}

    /** The valley floors' grid: its cells (blocks), cells a side (8 km across), and the lattice each is read on. */
    public static final int FLOOR_CELL = 128;
    public static final int FLOOR_N = 64;
    static final int FLOOR_LATTICE = 3;
    /** The floors' grid is moved in steps this long (blocks), so it is read again only after a walk. */
    static final int FLOOR_SNAP = 1024;
    /** How far round the player the climate's cells are the land's (blocks); further out they stay the biomes'. */
    static final double CLIMATE_REACH = 14_000.0;
    static final int CLIMATE_LATTICE = 4;

    /** Words in the shader's data: the floors (a head, then a word a cell) and the vents (a count and three spare, then VENT_WORDS floats each). */
    public static final int FLOORS_HEAD = 8;
    public static final int FLOORS_WORDS = FLOORS_HEAD + FLOOR_N * FLOOR_N;
    public static final int VENTS_MAX = 16;
    public static final int VENT_WORDS = 8;
    public static final int VENTS_WORDS = 4 + VENTS_MAX * VENT_WORDS;

    static {
        if (FLOORS_WORDS != Sim.FLOORS_WORDS || VENTS_WORDS != Sim.VENTS_WORDS) {
            throw new AssertionError("the land's words and the sim's differ");
        }
    }

    /** Vents further than this are not drawn (blocks). */
    static final float VENT_SEEN = 4500.0f;

    /** Rust's {@code f64::round() as i32}: half away from zero, saturating. */
    static int roundI(double v) {
        // (the fraction taken off exactly: floor(v + 0.5) rounds 0.49999999999999994 up, and odd values past 2^52)
        double a = Math.abs(v);
        double t = Math.floor(a);
        if (a - t >= 0.5) {
            t += 1.0;
        }
        return (int) Math.copySign(t, v);
    }

    /** Rust's {@code f32::round}: halves away from zero (floor(v + 0.5f) would round 0.49999997 and odd values past 2^23 up). */
    static float round(float v) {
        float a = Math.abs(v);
        float t = (float) Math.floor(a);
        if (a - t >= 0.5f) {
            t += 1.0f;
        }
        return Math.copySign(t, v);
    }

    /** Rust's {@code f32::clamp}: a negative zero stays one (Java's {@link Math#clamp} makes it 0.0), a NaN stays NaN. */
    static float clamp(float v, float lo, float hi) {
        if (v < lo) {
            v = lo;
        }
        if (v > hi) {
            v = hi;
        }
        return v;
    }

    /** Rust's {@code f32::max}: a NaN is passed over (Java's {@link Math#max} returns it). */
    static float max(float a, float b) {
        return Float.isNaN(a) ? b : Float.isNaN(b) ? a : Math.max(a, b);
    }

    /** Rust's {@code f32::min}. */
    static float min(float a, float b) {
        return Float.isNaN(a) ? b : Float.isNaN(b) ? a : Math.min(a, b);
    }

    /** The climate's grid, as the land should be read for it: the same cells as the biomes' ({@link Climate}). */
    public static LandAsk climateAsk(double originX, double originZ) {
        return new LandAsk(roundI(originX), roundI(originZ), (int) Sim.CLIMATE_CELL, Sim.CLIMATE_N, CLIMATE_LATTICE, CLIMATE_REACH);
    }

    /** The floors' grid round the player. */
    public static LandAsk floorsAsk(double px, double pz) {
        double half = FLOOR_CELL * (double) FLOOR_N / 2.0;
        return new LandAsk(roundI((px - half) / FLOOR_SNAP) * FLOOR_SNAP, roundI((pz - half) / FLOOR_SNAP) * FLOOR_SNAP,
                FLOOR_CELL, FLOOR_N, FLOOR_LATTICE, 1.0e9);
    }

    /** The climate's cells with the land's where it has been read (it must be the same grid): true if any were. */
    public static boolean applyClimate(Climate c, LandGrid g) {
        int n = Sim.CLIMATE_N;
        if (c.cells.length != n * n || g.n() != n || g.size() != (int) Sim.CLIMATE_CELL) {
            return false;
        }
        if (g.cornerX() != roundI(c.originX) || g.cornerZ() != roundI(c.originZ)) {
            return false;
        }
        c.land = new horizons.bigskies.sim.Land[n * n];
        boolean any = false;
        for (int k = 0; k < g.cells().size(); k++) {
            LandCell l = g.cells().get(k);
            if (l == null || k >= n * n) {
                continue;
            }
            any = true;
            // (the land's air is measured, not guessed from a biome's name: no smoothing of its own)
            c.cells[k] = new float[] {clamp(l.temperature(), -1.0f, 2.0f), clamp(l.wetness(), 0.0f, 1.0f),
                    clamp(l.sea(), 0.0f, 1.0f)};
            c.land[k] = new horizons.bigskies.sim.Land(l.mean(), l.high(), l.snowLine(), l.arid());
        }
        return any;
    }

    static LandCell cellAt(LandGrid g, int i, int j) {
        if (i < 0 || j < 0 || i >= g.n() || j >= g.n()) {
            return null;
        }
        int k = j * g.n() + i;
        return k < g.cells().size() ? g.cells().get(k) : null;
    }

    private static int q63(float v) {
        return (int) round(clamp(v, 0.0f, 1.0f) * 63.0f);
    }

    /**
     * One floor cell's word: its floor (y + 64, 12 bits; 0 for none), the fog's depth over it (blocks, 8 bits), how much
     * low mist it holds on a damp day (6 bits: deep troughs and fjords) and how much sea fog (6 bits: a cold sea and its
     * shore).
     */
    public static int floorWord(float floor, float depth, float mist, float sea) {
        int y = (int) clamp(round(floor + 64.0f), 1.0f, 4095.0f);
        int d = (int) clamp(round(depth), 0.0f, 255.0f);
        return y | d << 12 | q63(mist) << 20 | q63(sea) << 26;
    }

    /**
     * The floors' part of the shader's data, at {@code out[at..at + FLOORS_WORDS]}: a head (corner x, z, cell size,
     * cells a side, the sea fog's and the mist's amounts now, the highest fog top and the lowest fog floor), then a word
     * a cell ({@link #floorWord}). Empty (cells 0) without the land.
     */
    public static void writeFloors(int[] out, int at, LandGrid g, float seaFog, float mist) {
        Arrays.fill(out, at, at + FLOORS_WORDS, 0);
        if (g == null || g.n() != FLOOR_N) {
            return;
        }
        int n = g.n();
        float topMax = -Float.MAX_VALUE, botMin = Float.MAX_VALUE;
        float[] means = new float[49];
        for (int j = 0; j < n; j++) {
            for (int i = 0; i < n; i++) {
                LandCell c = cellAt(g, i, j);
                if (c == null) {
                    continue;
                }
                // the valley round the cell (about 900 blocks): its lowest floor and how high its sides stand (the
                // upper quartile of the cells' mean ground); the fog's top is level across the valley, the lowest
                // floor plus some of the valley's depth, so the fog fills the floor and laps up its sides
                float lows = Float.MAX_VALUE, seaNear = 0.0f;
                int m = 0;
                for (int dj = -3; dj <= 3; dj++) {
                    for (int di = -3; di <= 3; di++) {
                        LandCell q = cellAt(g, i + di, j + dj);
                        if (q != null) {
                            lows = min(lows, q.low());
                            means[m++] = q.mean();
                            float r = (float) Math.sqrt((float) (di * di + dj * dj));
                            if (r <= 2.9f) {
                                seaNear = max(seaNear, q.sea() * (1.0f - 0.3f * r / 2.9f));
                            }
                        }
                    }
                }
                Arrays.sort(means, 0, m);
                float sides = means[Math.min(m * 3 / 4, m - 1)];
                float depth = max(sides - c.low(), 0.0f);
                float top = lows + clamp(0.45f * (sides - lows), 6.0f, 60.0f);
                float fogDepth = max(top - c.low(), 0.0f);
                // low mist in the deep troughs and fjords (more over their water)
                float mistW = smooth(25.0f, 70.0f, depth) * (0.45f + 0.55f * min(c.water() * 4.0f, 1.0f));
                // sea fog over a cold sea and the low shore beside it
                float cold = 1.0f - smooth(0.35f, 0.8f, c.temperature());
                float lowShore = 1.0f - smooth(75.0f, 100.0f, c.low());
                float seaW = cold * max(c.sea(), 0.6f * seaNear * lowShore);
                out[at + FLOORS_HEAD + j * n + i] = floorWord(c.low(), fogDepth, mistW, seaW);
                topMax = max(topMax, c.low() + max(fogDepth, seaW > 0.0f ? 35.0f : 0.0f));
                botMin = min(botMin, c.low() - 10.0f);
            }
        }
        if (topMax < botMin) {
            return;
        }
        out[at] = g.cornerX();
        out[at + 1] = g.cornerZ();
        out[at + 2] = g.size();
        out[at + 3] = g.n();
        out[at + 4] = Float.floatToRawIntBits(seaFog);
        out[at + 5] = Float.floatToRawIntBits(mist);
        out[at + 6] = Float.floatToRawIntBits(topMax);
        out[at + 7] = Float.floatToRawIntBits(botMin);
    }

    /**
     * The vents' part of the shader's data, at {@code out[at..at + VENTS_WORDS]}: the nearest of them (within
     * VENT_SEEN), each x, y, z, size, kind (0 spring, 1 geyser, 2 steam vent, 3 fissure), how hard it plays, a seed,
     * and the site's kind (0 Yellowstone, 1 Iceland, 2 the Dead Sea).
     */
    public static void writeVents(int[] out, int at, List<LandVent> vents, double px, double pz) {
        Arrays.fill(out, at, at + VENTS_WORDS, 0);
        double seen = (double) VENT_SEEN * VENT_SEEN;
        List<LandVent> near = new ArrayList<>();
        for (LandVent v : vents) {
            if (d2(v, px, pz) < seen) {
                near.add(v);
            }
        }
        // (a stable sort, as Rust's sort_by)
        near.sort(Comparator.comparingDouble(v -> d2(v, px, pz)));
        if (near.size() > VENTS_MAX) {
            near = near.subList(0, VENTS_MAX);
        }
        out[at] = near.size();
        for (int k = 0; k < near.size(); k++) {
            LandVent v = near.get(k);
            int seed = Integer.remainderUnsigned(((int) Math.floor(v.x())) * 73_856_093 ^ ((int) Math.floor(v.z())) * 19_349_663, 1000);
            float[] vals = {v.x(), v.y(), v.z(), v.size(), (float) v.kind(), v.strength(), (float) seed, (float) v.site()};
            for (int i = 0; i < vals.length; i++) {
                out[at + 4 + k * VENT_WORDS + i] = Float.floatToRawIntBits(vals[i]);
            }
        }
    }

    private static double d2(LandVent v, double px, double pz) {
        double dx = v.x() - px, dz = v.z() - pz;
        return dx * dx + dz * dz;
    }

    /** The map's waterfalls as the falls' own, for their spray beyond the blocks read (falls.rs {@code write_with}). */
    public static List<Falls.Fall> mapFalls(List<LandFall> falls) {
        List<Falls.Fall> out = new ArrayList<>(falls.size());
        for (LandFall f : falls) {
            out.add(new Falls.Fall(f.x(), f.z(), f.y(), f.drop(), max(f.width(), 1.0f)));
        }
        return out;
    }

    /**
     * The low mist's amount now (0..1): damp air over the player, more in rain and under a grey sky, blown away by a
     * wind. {@code humidity} 0..1, {@code precip} and {@code layered} the sky overhead, {@code wind} m/s.
     */
    public static float mistAmount(float humidity, float precip, float layered, float wind) {
        return smooth(0.55f, 0.85f, humidity) * (0.3f + 0.7f * min(max(precip * 2.0f, layered), 1.0f))
                * (1.0f - smooth(6.0f, 14.0f, wind)) * 0.8f;
    }

    /**
     * Sea fog's amount now (0..1): on about a day in three of fair, clear or grey weather, thickest in the morning and
     * the evening, thinned by a breeze.
     */
    public static float seaFogAmount(long day, int seed, Regime regime, float hour, float wind) {
        boolean foggy = regime == Regime.CLEAR || regime == Regime.FAIR || regime == Regime.OVERCAST;
        int h = Noise.hash(seed ^ ((int) day * 0x9E37_79B9) ^ 0x5EA_F06);
        float roll = (float) Integer.toUnsignedLong(h) / (float) 0xFFFF_FFFFL;
        if (!foggy || roll > 0.33f) {
            return 0.0f;
        }
        // (hour 0 is sunrise as the mod counts it, 0.5 sunset)
        float morning = 1.0f - smooth(0.05f, 0.3f, hour);
        float evening = smooth(0.42f, 0.55f, hour) * (1.0f - smooth(0.7f, 0.85f, hour));
        return (0.45f + 0.55f * max(morning, evening)) * (1.0f - smooth(5.0f, 12.0f, wind)) * (0.6f + 1.2f * (0.33f - roll));
    }
}
