package horizons.ranges.headless.checks;

import static horizons.ranges.headless.checks.EcologyGolden.bit;
import static horizons.ranges.headless.checks.EcologyGolden.f32;
import static horizons.ranges.headless.checks.EcologyGolden.f64;

import horizons.ranges.map.Column;
import horizons.ranges.map.Ecology;
import horizons.ranges.map.Peaks;
import horizons.ranges.map.Surface;
import java.util.ArrayList;
import java.util.List;

/**
 * The functions of a column alone (class, aridity, the temperature field, the volcano's cover, the snow line, the
 * alpine cooling, stony codes) on the full Rust columns, volcanoes and raised peaks included: the golden holds each
 * column's fields (made with the landforms on, which the Java World does not yet port), the check rebuilds the column
 * from them and asks the same.
 */
public final class EcologyColumnsCheck implements Check {
    @Override
    public String name() {
        return "ecology columns";
    }

    private static float f(String hex) {
        return Float.intBitsToFloat(Integer.parseUnsignedInt(hex, 16));
    }

    @Override
    public boolean run(List<String> out) throws Exception {
        List<String> want = EcologyGolden.read("ecology-columns.txt");
        List<String> got = new ArrayList<>(want.size());
        int volcanoes = 0;
        for (String line : want) {
            String[] p = line.split(" \\| ")[0].split(" ");
            int x = Integer.parseInt(p[0]), z = Integer.parseInt(p[1]);
            Column c = new Column();
            c.ground = f(p[2]);
            c.isle = p[3].equals("1");
            c.mushroom = p[4].equals("1");
            c.temperature = f(p[5]);
            c.humidity = f(p[6]);
            c.water = f(p[7]);
            c.bed = Integer.parseInt(p[8]);
            c.channel = Integer.parseInt(p[9]);
            c.toWater = f(p[10]);
            c.slope = f(p[11]);
            c.aspect = f(p[12]);
            c.toSea = f(p[13]);
            c.tier = f(p[14]);
            c.dryT = f(p[15]);
            c.dryH = f(p[16]);
            c.peak = Integer.parseInt(p[17]);
            c.volcano = new Peaks.At(f(p[18]), p[19].equals("1"), p[20].equals("none") ? Float.NaN : f(p[20]));
            c.bottom = f(p[21]);
            c.cut = p[22].equals("1");
            if (c.peak == 2) volcanoes++;
            int g = (int) c.ground;
            int chosen = c.peak == 1 ? -1 : Math.floorMod(x, 44);
            String lava = Float.isNaN(c.volcano.lava()) ? "none" : f32(c.volcano.lava());
            got.add(x + " " + z + " " + f32(c.ground) + " " + bit(c.isle) + " " + bit(c.mushroom) + " " + f32(c.temperature) + " "
                    + f32(c.humidity) + " " + f32(c.water) + " " + c.bed + " " + c.channel + " " + f32(c.toWater) + " "
                    + f32(c.slope) + " " + f32(c.aspect) + " " + f32(c.toSea) + " " + f32(c.tier) + " " + f32(c.dryT) + " "
                    + f32(c.dryH) + " " + c.peak + " " + f32(c.volcano.t()) + " " + bit(c.volcano.crater()) + " " + lava + " "
                    + f32(c.bottom) + " " + bit(c.cut) + " | " + Ecology.klass(c) + " " + f32(Ecology.aridity(c)) + " "
                    + bit(Ecology.arid(c)) + " " + f32(Ecology.fieldValue(c, chosen, g - 10)) + " "
                    + f32(Ecology.fieldValue(c, chosen, g - 20)) + " " + f64(Surface.volcanoCover(EcologyGolden.SEED, x, z, c))
                    + " " + f64(Surface.snowLine(c.temperature)) + " " + f64(Surface.alpineCooling(c.ground)) + " "
                    + bit(Surface.stony(Math.floorMod(x, 28))));
        }
        out.add("  ecology columns: " + want.size() + " columns, " + volcanoes + " on volcanoes");
        return EcologyGolden.compare(name(), "ecology-columns.txt", want, got, out);
    }
}
