package horizons.ranges.mc.client;

/**
 * The rivers drawn running (flow.rs, Q6): the map's current round the player over a {@code size} x {@code size} grid
 * of cells {@code step} blocks wide from x z, an (x, z) pair of blocks a second a cell, row by row; and the deep caves'
 * rivers' current over the same grid (empty where none runs), for water at or under {@link #DEEP_Y}. The fluid
 * renderer's flow ({@code FlowingFluidMixin}) turns a still source's sprite downstream where a river runs.
 */
public record FlowMap(int x, int z, int step, int size, float[] flow, float[] deep) {
    /** Slower than this (blocks a second), the water is drawn still, as before. */
    public static final float MIN_SPEED = 0.2f;
    /** Water at or under this height takes the deep rivers' current, and none of a river's over it. */
    public static final int DEEP_Y = -9;

    private static volatile FlowMap current;

    public static FlowMap get() {
        return current;
    }

    static void set(FlowMap map) {
        current = map;
    }

    /** The current at x z (bilinear between the cells' middles), or null outside the grid. */
    public float[] at(double x, double z) {
        return sample(flow, x, z);
    }

    public float[] deepAt(double x, double z) {
        return deep.length == 0 ? null : sample(deep, x, z);
    }

    private float[] sample(float[] f, double x, double z) {
        double st = Math.max(step, 1);
        double u = (x - this.x) / st - 0.5, v = (z - this.z) / st - 0.5;
        int n = size;
        if (!(u >= -0.5 && v >= -0.5 && u < n - 0.5 && v < n - 0.5)) return null;
        int i0 = (int) Math.floor(u), j0 = (int) Math.floor(v);
        float fu = (float) (u - i0), fv = (float) (v - j0);
        float[] out = new float[2];
        for (int k = 0; k < 2; k++) {
            float a = cell(f, i0, j0, k), b = cell(f, i0 + 1, j0, k), c = cell(f, i0, j0 + 1, k), d = cell(f, i0 + 1, j0 + 1, k);
            float top = a + (b - a) * fu, bottom = c + (d - c) * fu;
            out[k] = top + (bottom - top) * fv;
        }
        return out;
    }

    private float cell(float[] f, int i, int j, int k) {
        i = Math.clamp(i, 0, size - 1);
        j = Math.clamp(j, 0, size - 1);
        int idx = (j * size + i) * 2 + k;
        return idx < f.length ? f[idx] : 0f;
    }

    /** Whether a river runs (at MIN_SPEED or more) within pad of the box x0..x1, z0..z1. */
    public boolean runsNear(int x0, int z0, int x1, int z1, int pad) {
        int st = Math.max(step, 1);
        if (x1 + pad < x || z1 + pad < z || x0 - pad >= x + st * size || z0 - pad >= z + st * size) return false;
        int i0 = Math.clamp(Math.floorDiv(x0 - pad - x, st), 0, size - 1), i1 = Math.clamp(Math.floorDiv(x1 + pad - x, st), 0, size - 1);
        int j0 = Math.clamp(Math.floorDiv(z0 - pad - z, st), 0, size - 1), j1 = Math.clamp(Math.floorDiv(z1 + pad - z, st), 0, size - 1);
        for (int j = j0; j <= j1; j++)
            for (int i = i0; i <= i1; i++) {
                int k = (j * size + i) * 2;
                for (float[] f : new float[][] {flow, deep})
                    if (k + 1 < f.length && Math.hypot(f[k], f[k + 1]) >= MIN_SPEED) return true;
            }
        return false;
    }

    /**
     * The flow the renderer gives a still water source at x y z where a river runs: as flow.rs, each neighbour
     * downstream looks one to six steps of eight lower ({@code round(toward * 6)}), and vanilla's sum of the
     * neighbours' drops, normalised; null where the water is drawn still as before.
     */
    public static double[] sourceFlow(int x, int y, int z) {
        FlowMap map = current;
        if (map == null) return null;
        float[] here = y <= DEEP_Y ? map.deepAt(x + 0.5, z + 0.5) : map.at(x + 0.5, z + 0.5);
        if (here == null) return null;
        float fx = here[0], fz = here[1];
        float speed = (float) Math.hypot(fx, fz);
        if (speed < MIN_SPEED) return null;
        // north, east, south, west
        float[][] dirs = {{0f, -1f}, {1f, 0f}, {0f, 1f}, {-1f, 0f}};
        double vx = 0, vz = 0;
        for (float[] d : dirs) {
            float steps = Math.round((d[0] * fx + d[1] * fz) / speed * 6.0f);
            if (steps < 1f) continue;
            float drop = Math.min(steps, 7f) / 9f;
            vx += d[0] * drop;
            vz += d[1] * drop;
        }
        double len = Math.hypot(vx, vz);
        return len == 0 ? null : new double[] {vx / len, vz / len};
    }
}
