package horizons.ranges.headless.checks;

import horizons.ranges.map.World;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;

/**
 * What the ecology checks share (not a check itself): the goldens made by java/ranges/rust-probe/ecology, their number
 * formats (f32 and f64 as their bits in hex, as the probe writes them), one world for all of them, and the line-by-line
 * comparison.
 */
final class EcologyGolden {
    private EcologyGolden() {}

    static final long SEED = 20261112L;
    static final long FNV0 = 0xcbf2_9ce4_8422_2325L;

    private static World world;

    /** One world for every ecology check (its column cache warm across them). */
    static synchronized World world() {
        if (world == null) world = World.of(SEED);
        return world;
    }

    static String f32(float v) {
        String s = Integer.toHexString(Float.floatToRawIntBits(v));
        return "00000000".substring(s.length()) + s;
    }

    static String f64(double v) {
        String s = Long.toHexString(Double.doubleToRawLongBits(v));
        return "0000000000000000".substring(s.length()) + s;
    }

    static String hex64(long v) {
        String s = Long.toHexString(v);
        return "0000000000000000".substring(s.length()) + s;
    }

    static int bit(boolean b) {
        return b ? 1 : 0;
    }

    static long fnv(long h, byte[] bytes) {
        for (byte b : bytes) {
            h ^= b & 0xFF;
            h *= 0x0100_0000_01b3L;
        }
        return h;
    }

    static long fnvInt(long h, int v) {
        for (int i = 0; i < 4; i++) {
            h ^= (v >>> (8 * i)) & 0xFF;
            h *= 0x0100_0000_01b3L;
        }
        return h;
    }

    static long fnv(long h, String s) {
        return fnv(h, s.getBytes(StandardCharsets.UTF_8));
    }

    /** A golden's lines, from {@code /goldens/NAME}. */
    static List<String> read(String name) throws IOException {
        try (InputStream in = EcologyGolden.class.getResourceAsStream("/goldens/" + name)) {
            if (in == null) throw new IOException("no golden /goldens/" + name);
            BufferedReader r = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8));
            List<String> out = new ArrayList<>();
            for (String line; (line = r.readLine()) != null;) out.add(line);
            return out;
        }
    }

    /**
     * Compares the lines made here with a golden's, reporting the first few that differ (and where in the line) and
     * the counts; true if every line matches.
     */
    static boolean compare(String check, String golden, List<String> want, List<String> got, List<String> out) {
        return compare(check, golden, want, got, out, 0);
    }

    /**
     * The same, letting an f32 (8 hex digits) differ from Rust's by up to {@code ulps} units in the last place: for
     * values made through f32 sin or cos, where the Windows C runtime's sinf/cosf (which Rust calls) is not always
     * correctly rounded and Java's is. Every other token, the bits of every rule's answer included, must match exactly;
     * the report says how many values were let through.
     */
    static boolean compare(String check, String golden, List<String> want, List<String> got, List<String> out, int ulps) {
        int bad = 0, near = 0;
        int n = Math.max(want.size(), got.size());
        for (int i = 0; i < n; i++) {
            String w = i < want.size() ? want.get(i) : "<missing>";
            String g = i < got.size() ? got.get(i) : "<missing>";
            if (w.equals(g)) continue;
            if (ulps > 0) {
                int k = within(w, g, ulps);
                if (k > 0) {
                    near += k;
                    continue;
                }
            }
            if (bad < 6) {
                String[] ws = w.split(" "), gs = g.split(" ");
                int field = 0;
                while (field < Math.min(ws.length, gs.length) && ws[field].equals(gs[field])) field++;
                out.add(String.format("  %s %s line %d field %d:%n    rust %s%n    java %s", check, golden, i + 1, field,
                        clip(w), clip(g)));
            }
            bad++;
        }
        out.add(String.format("  %s %s: %d lines, %d differ%s", check, golden, want.size(), bad,
                ulps > 0 ? String.format(" (%d f32 values within %d ulp of Rust's)", near, ulps) : ""));
        return bad == 0;
    }

    /** How many f32 tokens differ by at most {@code ulps} when every other token matches; 0 if the lines differ more. */
    private static int within(String w, String g, int ulps) {
        String[] ws = w.split("[ ,:]", -1), gs = g.split("[ ,:]", -1);
        if (ws.length != gs.length) return 0;
        int near = 0;
        for (int i = 0; i < ws.length; i++) {
            if (ws[i].equals(gs[i])) continue;
            if (ws[i].length() != 8 || gs[i].length() != 8) return 0;
            try {
                int a = Integer.parseUnsignedInt(ws[i], 16), b = Integer.parseUnsignedInt(gs[i], 16);
                if ((a ^ b) < 0 || Math.abs((long) a - b) > ulps) return 0;
            } catch (NumberFormatException e) {
                return 0;
            }
            near++;
        }
        return near;
    }

    private static String clip(String s) {
        return s.length() > 400 ? s.substring(0, 400) + "..." : s;
    }
}
