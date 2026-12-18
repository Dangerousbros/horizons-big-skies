package horizons.ranges.headless.checks;

import horizons.ranges.map.Column;
import horizons.ranges.map.Ops;
import horizons.ranges.map.Placed;
import horizons.ranges.map.Species.Cell;
import horizons.ranges.map.World;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;

/**
 * Shared by the detail's checks (not a check itself): the Rust probe's goldens (java/ranges/rust-probe/detail), its
 * made-up `look`, and its hash.
 */
final class DetailParity {
    private DetailParity() {}

    static final long SEED = 20261112L;

    static List<String> lines(String name) throws IOException {
        var in = DetailParity.class.getResourceAsStream("/goldens/" + name);
        if (in == null) throw new IOException("no golden " + name);
        List<String> out = new ArrayList<>();
        try (BufferedReader r = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8))) {
            for (String l; (l = r.readLine()) != null; ) if (!l.isBlank() && !l.startsWith("#")) out.add(l.strip());
        }
        return out;
    }

    /** The probe's made-up world (main.rs `fake`). */
    static Cell fake(World world, int x, int y, int z) {
        Column c = world.cachedColumn(x, z);
        int g = (int) Math.floor(c.ground);
        long h = Ops.mix3(0xDE7A11L, x, z);
        if (y <= g) {
            if (Long.remainderUnsigned(h, 150) == 0 && y > g - 30) return Cell.AIR;
            if (y == g) {
                long k = (h >>> 8) % 8;
                return k <= 4 ? Cell.SOIL : k == 5 ? Cell.SAND : k == 6 ? Cell.STONE : Cell.OTHER;
            }
            return Cell.STONE;
        }
        if (c.water > Column.DRY && (float) y < c.water) return Cell.WATER;
        if (c.ground < 62.0f && c.toSea <= 0.0f && y < 63) return Cell.WATER;
        if (y == g + 1) {
            long k = (h >>> 16) % 10;
            return k <= 2 ? Cell.PLANT : k == 3 ? Cell.LEAVES : Cell.AIR;
        }
        if (y == g + 2 && (h >>> 24) % 25 == 0) return Cell.LOG;
        return Cell.AIR;
    }

    static final long FNV0 = 0xcbf29ce484222325L, P = 0x100000001b3L;

    static long fnvI(long h, int v) {
        for (int i = 0; i < 4; i++) {
            h ^= (v >>> (8 * i)) & 0xFF;
            h *= P;
        }
        return h;
    }

    static long fnvL(long h, long v) {
        for (int i = 0; i < 8; i++) {
            h ^= (v >>> (8 * i)) & 0xFF;
            h *= P;
        }
        return h;
    }

    static long fnvS(long h, String s) {
        for (byte b : s.getBytes(StandardCharsets.UTF_8)) {
            h ^= b & 0xFF;
            h *= P;
        }
        h ^= 0xFF;
        return h * P;
    }

    static long fnvD(long h, double v) {
        return fnvL(h, Double.doubleToRawLongBits(v));
    }

    static long planHash(List<Placed> plan) {
        long h = FNV0;
        for (Placed p : plan) h = fnvS(fnvI(fnvI(fnvI(h, p.x()), p.y()), p.z()), p.block());
        return h;
    }
}
