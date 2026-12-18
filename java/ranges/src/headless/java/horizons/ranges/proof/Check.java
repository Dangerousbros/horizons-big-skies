package horizons.ranges.proof;

import horizons.ranges.map.Ops;

/** Spot values of the building blocks (the Rust's `ranges-preview jcheck`). */
public final class Check {
    public static void main(String[] a) {
        long s = 20261112L;
        long m = Ops.mix(s, 0, 0, 0x5EA1A4DL);
        System.out.println("mix " + Long.toUnsignedString(m));
        Ops.Rng rng = new Ops.Rng(m);
        System.out.println("rng " + Long.toUnsignedString(rng.nextU64()) + " " + rng.f64() + " " + rng.normal());
        rng = new Ops.Rng(m);
        double[] big = Ops.smoothNoise(rng, 512, 16.384, 2.5, 4, 0.55);
        System.out.println("big " + big[0] + " " + big[1000] + " " + big[200000]);
        System.out.println("fbm " + Ops.fbm(s ^ 0x57A1L, 123.5, -77.25, 600.0, 2) + " " + Ops.perlin(7, -3.3, 9.9));
        boolean[] land = new boolean[512 * 512];
        for (int c = 0; c < land.length; c++) land[c] = big[c] > 0.0;
        double[] d = Ops.distance(land, 512);
        double sum = 0;
        for (double v : d) sum += v;
        System.out.println("dist " + d[1000] + " " + d[200000] + " " + sum);
        double[] g = Ops.gaussian(big, 512, 7.0);
        System.out.println("gauss " + g[1000] + " " + g[200000]);
        System.out.println("pct " + Ops.percentile(big.clone(), big.length, 0.3));
    }
}
