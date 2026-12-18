package horizons.packtests.headless;

import java.util.ArrayList;
import java.util.List;

/**
 * The mods without each other, headless: Big Skies and Horizon Wilds must load and answer, degraded, when Ranges (and
 * for Wilds, Big Skies) is absent. Run twice by Gradle:
 *
 * <ul>
 *   <li>{@code alone}: Big Skies and Wilds on the classpath without Ranges: their land and sky facades must answer
 *       "none" and empty, and no Ranges class may be asked for (a NoClassDefFoundError fails it);
 *   <li>{@code together}: all three: the bridges must link against the real API classes (a renamed method or record
 *       component fails it with a linkage error) and, through Ranges' stub, answer empty.
 * </ul>
 */
public final class Degraded {
    public static void main(String[] args) throws Exception {
        String mode = args[0];
        List<String> fails = new ArrayList<>();
        boolean ranges = present("horizons.ranges.api.RangesApi"), skies = present("horizons.bigskies.api.BigSkiesApi");
        System.out.println("degraded " + mode + ": horizons.ranges.api on classpath " + ranges + ", horizons.bigskies.api " + skies);
        if (mode.equals("alone")) {
            if (ranges) fails.add("Ranges is on the classpath of the 'alone' run");
            Alone.run(fails);
        } else {
            if (!ranges || !skies) fails.add("the 'together' run needs Ranges and Big Skies on the classpath");
            Together.run(fails);
        }
        fails.forEach(f -> System.out.println("  FAIL " + f));
        System.out.println(fails.isEmpty() ? "degraded " + mode + ": PASS" : "degraded " + mode + ": FAIL");
        if (!fails.isEmpty()) System.exit(1);
    }

    static boolean present(String cls) {
        try {
            Class.forName(cls, false, Degraded.class.getClassLoader());
            return true;
        } catch (ClassNotFoundException e) {
            return false;
        }
    }

    static void expect(List<String> fails, String what, Object got, Object want) {
        System.out.println("  " + what + ": " + got);
        if (!want.equals(got)) fails.add(what + ": got " + got + ", want " + want);
    }
}
