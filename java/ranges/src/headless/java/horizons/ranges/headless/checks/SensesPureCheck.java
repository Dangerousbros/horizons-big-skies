package horizons.ranges.headless.checks;

import horizons.ranges.api.Eruption;
import horizons.ranges.api.Hot;
import horizons.ranges.api.Vent;
import horizons.ranges.map.Ecology;
import horizons.ranges.map.Senses;
import horizons.ranges.map.Surface;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/**
 * senses.rs's own arithmetic against Rust, to the bit (goldens/senses-pure.txt): {@code vanilla_temperature} over the
 * map's range, {@code geyser} over eruptions and times, and the pack's geyser watch ({@code Geysers}) through the play
 * of tests/senses.rs `a_geyser_plays_as_its_block_erupts` (whose asserts are checked too); and, on every Rust column of
 * the geothermal table, {@code wetness}, {@code sea_level}, the temperature told, the snow line and ecology's
 * {@code aridity} and {@code class} (the geothermal kinds come from those two).
 */
public final class SensesPureCheck implements Check {
    @Override
    public String name() {
        return "senses arithmetic";
    }

    @Override
    public boolean run(List<String> out) throws Exception {
        List<String> want = GeothermalGoldens.lines("senses-pure.txt"), got = new ArrayList<>();
        for (int i = -110; i <= 110; i++) {
            float t = (float) i / 100.0f;
            got.add("vt " + GeothermalGoldens.h32(t) + " " + GeothermalGoldens.h32(Senses.vanillaTemperature(t)));
        }
        double[] begins = {0.0, 3.0};
        double[] ends = {Double.NaN, 1.0, 2.5, 7.0};
        for (double b : begins)
            for (double e : ends) {
                double now = -1.0;
                while (now < 40.0) {
                    Eruption er = new Eruption(b, Double.isNaN(e) ? Double.NaN : b + e);
                    got.add(String.join(" ", "geyser", GeothermalGoldens.h64(b),
                            Double.isNaN(e) ? "none" : GeothermalGoldens.h64(b + e), GeothermalGoldens.h64(now),
                            GeothermalGoldens.h32(Senses.geyser(er, now))));
                    now += 0.37;
                }
            }
        Hot v = new Hot(1234.6f, 101.0f, -567.2f, Vent.GEYSER, 6.0f, 0, false);
        String[] state = {"dormant"};
        Senses.Geysers g = new Senses.Geysers();
        Object[][] script = {{"dormant", 10.0}, {"erupting", 20.0}, {"erupting", 20.75}, {"erupting", 21.5},
                {"erupting", 23.0}, {"erupting", 23.0}, {"dormant", 24.0}, {"dormant", 26.0}, {"dormant", 28.0},
                {"dormant", 38.0}, {"dormant", 60.0}, {null, 70.0}, {"erupting", 80.0}, {"erupting", 82.0},
                {"dormant", 5.0}};
        float[] seen = new float[script.length];
        for (int i = 0; i < script.length; i++) {
            state[0] = (String) script[i][0];
            double t = (Double) script[i][1];
            seen[i] = g.see(v, t, p -> p[0] == 1234 && p[1] == 97 && p[2] == -568 ? state[0] : null);
            got.add(String.join(" ", "see", state[0] == null ? "none" : state[0], GeothermalGoldens.h64(t),
                    GeothermalGoldens.h32(seen[i])));
        }
        boolean ok = GeothermalGoldens.same("senses-pure.txt", want, got, out);
        // the Rust test's asserts
        boolean asserts = seen[0] == 0.0f && seen[1] < 0.05f && seen[2] > 0.3f && seen[3] > 0.99f && seen[4] > 0.99f
                && seen[5] == seen[4] && seen[6] > 0.9f && seen[7] < 0.8f && Math.abs(seen[8] - 0.25f) < 0.01f
                && seen[9] < 0.25f && seen[9] > 0.05f && seen[10] == 0.0f && seen[11] == 0.0f && seen[12] < 0.05f
                && seen[13] > 0.99f && seen[14] == 0.0f
                && new Senses.Geysers().see(new Hot(1234.6f, 101.0f, -567.2f, Vent.GEYSER, 6.0f, 0, true), 0.0, p -> null) == 1.0f;
        if (!asserts) out.add("  the geyser play of tests/senses.rs fails its asserts");
        float last = -Float.MAX_VALUE;
        boolean rising = true;
        for (int i = -100; i <= 100; i++) {
            float t = Senses.vanillaTemperature((float) i / 100.0f);
            rising &= t >= last;
            last = t;
        }
        rising &= Senses.vanillaTemperature(-0.6f) < 0.15f && Senses.vanillaTemperature(0.0f) >= 0.6f
                && Senses.vanillaTemperature(0.0f) < 0.9f && Senses.vanillaTemperature(0.9f) >= 1.9f;
        if (!rising) out.add("  vanilla temperatures don't follow the bands (tests/senses.rs)");

        // the column arithmetic on every Rust column of the table
        int n = 0, bad = 0;
        for (Map.Entry<Long, GeothermalGoldens.Dumped> e : GeothermalGoldens.table().entrySet()) {
            GeothermalGoldens.Dumped d = e.getValue();
            n++;
            boolean same = Float.compare(Ecology.aridity(d.c()), d.aridity()) == 0 && Ecology.klass(d.c()) == d.cls()
                    && Float.compare(Senses.wetness(d.c()), d.wetness()) == 0
                    && Float.compare(Senses.seaLevel(d.c()), d.seaLevel()) == 0
                    && Float.compare(Senses.vanillaTemperature(Senses.seaLevel(d.c())), d.vanilla()) == 0
                    && Float.compare((float) Surface.snowLine(d.c().temperature), d.snowLine()) == 0;
            if (!same && bad++ < 4)
                out.add(String.format("  column %d %d: Java aridity %s class %d wetness %s; Rust %s %d %s", (int) (e.getKey() >> 32),
                        (int) (long) e.getKey(), Ecology.aridity(d.c()), Ecology.klass(d.c()), Senses.wetness(d.c()),
                        d.aridity(), d.cls(), d.wetness()));
        }
        out.add(String.format("  %d lines of senses.rs's arithmetic %s; %d columns' climate %s", got.size(),
                ok ? "exact" : "DIFFER", n, bad == 0 ? "exact" : bad + " DIFFER"));
        return ok && asserts && rising && bad == 0 && n > 0;
    }
}
