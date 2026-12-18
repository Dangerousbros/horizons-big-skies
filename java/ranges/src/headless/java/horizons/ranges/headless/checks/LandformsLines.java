package horizons.ranges.headless.checks;

import horizons.ranges.map.Column;
import horizons.ranges.map.Landform;
import horizons.ranges.map.Ops;
import horizons.ranges.map.Peaks;
import horizons.ranges.map.World;
import java.io.BufferedReader;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;

/**
 * The landforms checks' shared lines: each written exactly as the Rust probe (java/ranges/rust-probe/landforms/main.rs)
 * writes it, floats quantised to 1/1024, so a check compares a golden's line with the Java's as text.
 */
final class LandformsLines {
    private LandformsLines() {}

    static final long SEED = 20261112L;

    /** The golden's lines, its comment lines dropped. */
    static List<String> golden(String name) throws Exception {
        List<String> lines = new ArrayList<>();
        try (InputStream in = LandformsLines.class.getResourceAsStream("/goldens/" + name)) {
            if (in == null) throw new IllegalStateException("no golden " + name);
            BufferedReader r = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8));
            for (String l; (l = r.readLine()) != null;) if (!l.startsWith("#") && !l.isEmpty()) lines.add(l);
        }
        return lines;
    }

    static long q(double v) {
        return (long) Ops.round(v * 1024.0);
    }

    static String qn(double v) {
        return Double.isNaN(v) ? "-" : Long.toString(q(v));
    }

    /** The world column nearest a map point (the probe's {@code world_col}). */
    static int[] worldCol(World world, double mx, double mz) {
        double[] w = world.unwarp(mx, mz);
        return new int[] {(int) Ops.round(w[0]), (int) Ops.round(w[1])};
    }

    static String col(int x, int z, Column c) {
        return "col " + x + " " + z + " " + q(c.ground) + " " + q(c.water) + " " + q(c.bottom) + " " + q(c.temperature)
                + " " + q(c.humidity) + " " + q(c.continentalness) + " " + q(c.erosion) + " " + q(c.weirdness) + " "
                + q(c.toWater) + " " + q(c.slope) + " " + q(c.aspect) + " " + q(c.toSea) + " " + q(c.tier) + " "
                + q(c.raised) + " " + q(c.dryT) + " " + q(c.dryH) + " " + q(c.hollowLo) + " " + q(c.hollowHi) + " "
                + q(c.trough) + " " + q(c.currentX) + " " + q(c.currentZ) + " | " + (c.cut ? 1 : 0) + " " + c.bed + " "
                + c.channel + " " + (c.isle ? 1 : 0) + " " + (c.mushroom ? 1 : 0) + " " + c.peak + " | "
                + q(c.volcano.t()) + " " + (c.volcano.crater() ? 1 : 0) + " " + qn(c.volcano.lava());
    }

    static String site(Landform.Site s) {
        return "site " + s.kind().label().replace(' ', '_') + " " + (s.landmark() ? 1 : 0) + " " + q(s.x()) + " "
                + q(s.z()) + " " + q(s.r()) + " " + q(s.h()) + " " + q(s.base()) + " " + q(s.level()) + " "
                + q(s.dirX()) + " " + q(s.dirZ()) + " " + q(s.reach()) + " " + Long.toUnsignedString(s.seed());
    }

    static String peak(Peaks.Peak p) {
        return "peak " + p.kind() + " " + q(p.x()) + " " + q(p.z()) + " " + q(p.rise()) + " " + q(p.reach()) + " "
                + p.faces() + " " + q(p.turn()) + " " + q(p.ridge()) + " " + q(p.foot()) + " " + q(p.crater()) + " "
                + q(p.depth()) + " " + qn(p.lava());
    }

    /** Compares a golden line with the Java's; reports the first few that differ. */
    static final class Tally {
        final String what;
        final List<String> out;
        int lines, bad;

        Tally(String what, List<String> out) {
            this.what = what;
            this.out = out;
        }

        void see(String want, String got) {
            lines++;
            if (!want.equals(got)) {
                if (bad < 4) out.add("  " + what + " differs:\n    rust " + want + "\n    java " + got);
                bad++;
            }
        }

        boolean done(long t0) {
            out.add(String.format("%s: %d of %d lines match Rust%s (%.1f s)", what, lines - bad, lines,
                    bad == 0 ? "" : " (" + bad + " DIFFER)", (System.nanoTime() - t0) / 1e9));
            return bad == 0 && lines > 0;
        }
    }
}
