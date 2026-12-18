package horizons.ranges.map;

/**
 * One tile of the map (port of tile.rs's Tile): 16 km square, 512 x 512 cells of 32 blocks. Primitive arrays only;
 * immutable once built, so any thread may read it.
 */
public final class Tile {
    public static final int N = 512;
    public static final double CELL = 32.0;
    public static final double SIZE = N * CELL;
    public static final float STREAM_CELLS = 14.0f;
    public static final double INCISE = 34.0;
    public static final double REACH = 60.0;
    public static final double FADE = 10.0;
    public static final float FALL = 4.0f;

    /** A piece's fields, interleaved (PS floats each). */
    public static final int PS = 12;
    public static final int AX = 0, AZ = 1, BX = 2, BZ = 3, LEVEL = 4, HALF = 5, DEPTH = 6, STEP = 7, WALL = 8,
            NOTCH = 9, BACK = 10, PLAIN = 11;
    /** A link's fields: first, last (piece indices), cell, down, order (ints); lo, hi boxes, area, speed (floats). */
    public static final int LI = 5, LF = 6;

    public float[] height, toSea, eased, calm, trough, temperature, humidity, continentalness, erosion, weirdness;
    public int[] receivers;
    public float[] area;
    public int[] basin;
    public float[] pieces;
    public int pieceCount;
    public int[] linkInts;
    public float[] linkFloats;
    public int linkCount;
    public int[] linkOf;
    public int[] start;
    public int[] index;
    public float[] falls;

    public int linkFirst(int k) { return linkInts[k * LI]; }
    public int linkLast(int k) { return linkInts[k * LI + 1]; }
    public int linkDown(int k) { return linkInts[k * LI + 3]; }
    public float linkSpeed(int k) { return linkFloats[k * LF + 5]; }

    /** Whether link k's box (where its cones may reach) holds the point. */
    public boolean linkHolds(int k, double x, double z) {
        float fx = (float) x, fz = (float) z;
        int o = k * LF;
        float[] f = linkFloats;
        return !(fx < f[o] || fx > f[o + 2] || fz < f[o + 1] || fz > f[o + 3]);
    }

    public static int cellAt(double x, double z) {
        return at(z) * N + at(x);
    }

    private static int at(double v) {
        return (int) Ops.clamp(Ops.round(v / CELL + (N / 2)), 0.0, N - 1);
    }

    // ---- climate by latitude --------------------------------------------------------------------------------------

    static final double LATITUDE0 = 12_000.0, LATITUDE1 = 0.7;
    static final double COAST_MILD = 0.35, COAST_REACH = 600.0, REGION = 0.38, REGION_PERIOD = 1800.0;
    public static final double LAPSE = 230.0;
    static final double WARM_FOOT = 0.16;

    public static double latitude(double z) {
        double v = Ops.remEuclid(z / (2.0 * LATITUDE0) + 0.25, 1.0);
        return LATITUDE1 * (1.0 - 4.0 * Math.abs(v - 0.5));
    }

    // ---- channels --------------------------------------------------------------------------------------------------

    static final float TRICKLE = 25.0f, WIDEN = 2.2f;

    public static float halfWidth(float cells) {
        return 0.5f * Math.min(1.0f + WIDEN * (float) Math.log(Math.max(cells / TRICKLE, 1.0f)), 12.0f);
    }

    public static float depthOf(float half) {
        float w = 2.0f * half;
        if (w < 3.5f) return 1.0f;
        if (w < 6.5f) return 2.0f;
        return Math.round(Math.max(2.0f, Math.min(4.0f, 2.0f + 0.5f * (w - 6.5f))));
    }

    public static double riseOver(double d, double half, double plain) {
        double floor = 2.0 + 1.5 * half + plain;
        if (d <= half) return 0.0;
        if (d < half + floor) return 0.15 + 0.95 * (d - half) / floor;
        double x = d - half - floor;
        return 1.1 + 1.4 * Math.min(x, 8.0) + 0.8 * Math.max(x - 8.0, 0.0);
    }

    public static double reachFade(double d) {
        double fade = Ops.clamp((d - (REACH - FADE)) / FADE, 0.0, 1.0);
        return 400.0 * fade * fade;
    }

    static final float NOTCH0 = 2.0f;
    static final double NOTCH1 = 4.0;

    /**
     * A piece's cone at a point (tile.rs `cone`): returns its value; out[0] = distance from its line, out[1] = how far
     * along it.
     */
    public static double cone(float[] pc, int o, double x, double z, double[] out) {
        double ax = pc[o + AX], az = pc[o + AZ];
        double dx = pc[o + BX] - ax, dz = pc[o + BZ] - az;
        double len2 = Math.max(dx * dx + dz * dz, 1e-9);
        double along = ((x - ax) * dx + (z - az) * dz) / len2;
        double t = Ops.clamp(along, 0.0, 1.0);
        double d = Ops.hypot(x - ax - t * dx, z - az - t * dz);
        out[0] = d;
        out[1] = along;
        if (d >= REACH) return Double.POSITIVE_INFINITY;
        double half = pc[o + HALF];
        double v = pc[o + LEVEL] + riseOver(d, half, pc[o + PLAIN]);
        double ahead = along * Math.sqrt(len2);
        double behind = along < 0.0 ? pc[o + WALL] * Math.min(-ahead / 1.0, 1.0) : 0.0;
        float pn = pc[o + NOTCH];
        double notch = pn >= NOTCH0 && d > half ? pn * Ops.clamp(NOTCH1 + half - ahead - pc[o + BACK], 0.0, 1.0) : 0.0;
        v += Math.max(behind, notch);
        return v + reachFade(d);
    }
}
