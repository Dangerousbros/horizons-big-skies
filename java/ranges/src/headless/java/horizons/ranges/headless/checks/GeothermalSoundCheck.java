package horizons.ranges.headless.checks;

import horizons.ranges.map.Column;
import horizons.ranges.map.Geothermal;
import horizons.ranges.map.Placed;
import horizons.ranges.map.World;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * The asserts of tests/geothermal.rs `patches_are_rare_large_and_sound`, on the covered sites (built from Rust's
 * columns, GeothermalGoldens): each patch's size and kit, a geyser or spring in every hot one, and its blocks sound on
 * the ground under it raised by 0 and by 6 (no water or lava with air or snow beside or under it; every geyser water
 * over potent sulfur over magma, or over lava if continuous; no pool at the foot of a shaft). The ground here is this
 * tree's map's (without the landforms yet), so these are the Rust test's invariants on another ground, not a parity.
 */
public final class GeothermalSoundCheck implements Check {
    @Override
    public String name() {
        return "geothermal patches sound";
    }

    private static long key(int x, int y, int z) {
        return ((long) (x & 0x3FFFFF) << 42) | ((long) (y & 0xFFFFF) << 22) | (z & 0x3FFFFF);
    }

    /** One site's blocks on the map's ground raised by lift; adds faults to out; returns geysers found. */
    static int sound(World world, Geothermal.Site s, int lift, List<String> out) {
        long seed = world.seed();
        int r = (int) (s.r * 1.4) + 2;
        Map<Long, String> blocks = new HashMap<>();
        Map<Long, Integer> ground = new HashMap<>();
        for (int z = (int) s.z - r; z <= (int) s.z + r; z++)
            for (int x = (int) s.x - r; x <= (int) s.x + r; x++) {
                Column c = world.cachedColumn(x, z);
                int g = (int) Math.floor(c.ground) + lift;
                ground.put(GeothermalGoldens.key(x, z), g);
                for (Placed p : Geothermal.column(seed, s, x, z, g, true, c.toWater)) blocks.put(key(x, p.y(), z), p.block());
            }
        java.util.function.BiFunction<int[], Void, String> at = (p, v) -> {
            String b = blocks.get(key(p[0], p[1], p[2]));
            if (b != null) return b;
            Integer g = ground.get(GeothermalGoldens.key(p[0], p[2]));
            if (g == null) return "ground";
            return p[1] <= g ? "ground" : "minecraft:air";
        };
        int geysers = 0, faults = 0;
        for (Map.Entry<Long, String> e : blocks.entrySet()) {
            long k = e.getKey();
            int x = (int) (k << 0 >> 42), y = (int) (k << 22 >> 44), z = (int) (k << 42 >> 42);
            String b = e.getValue();
            if (b.startsWith("minecraft:potent_sulfur")) {
                geysers++;
                String up = at.apply(new int[] {x, y + 1, z}, null), down = at.apply(new int[] {x, y - 1, z}, null);
                boolean ok = up.equals("minecraft:water") && (down.equals("minecraft:magma_block") || down.equals("minecraft:lava"))
                        && b.contains("continuous") == down.equals("minecraft:lava");
                if (!ok && faults++ < 3) out.add("  geyser at " + x + " " + y + " " + z + ": " + b + " under " + up + " over " + down);
            }
            boolean fluid = b.equals("minecraft:lava") || b.equals("minecraft:water") || b.startsWith("minecraft:bubble_column");
            if (!fluid) continue;
            int[][] ds = {{1, 0, 0}, {-1, 0, 0}, {0, 0, 1}, {0, 0, -1}, {0, -1, 0}};
            for (int[] d : ds) {
                String n = at.apply(new int[] {x + d[0], y + d[1], z + d[2]}, null);
                if ((n.equals("minecraft:air") || n.equals("minecraft:snow")) && faults++ < 3)
                    out.add(String.format("  %s at %d %d %d runs out into %d %d %d (%s, %s, lift %d)", b, x, y, z, x + d[0],
                            y + d[1], z + d[2], s.kind.name(), s.kit, lift));
            }
        }
        // no pool at the foot of a shaft: 4 blocks out from its edge the ground stands at most 5 over its water
        for (Geothermal.Pool p : s.pools)
            for (int k = 0; k < 16; k++) {
                double a = (double) k * 2.0 * Math.PI / 16.0;
                double t = 0.0;
                while (t < p.r() * 1.6 && Geothermal.poolOut(seed, p, p.x() + t * Math.cos(a), p.z() + t * Math.sin(a)) < 4.0) t += 0.5;
                int x = (int) (p.x() + t * Math.cos(a)), z = (int) (p.z() + t * Math.sin(a));
                Integer g0 = ground.get(GeothermalGoldens.key(x, z));
                int top = g0 == null ? Integer.MIN_VALUE : g0;
                for (int y = top + 19; y >= p.level() - 10; y--)
                    if (!at.apply(new int[] {x, y, z}, null).equals("minecraft:air")) {
                        top = y;
                        break;
                    }
                boolean apart = true;
                for (Geothermal.Pool q : s.pools)
                    if (!(Geothermal.poolOut(seed, q, x, z) > 2.0)) apart = false;
                for (Geothermal.Pillar pl : s.pillars)
                    if (Math.hypot(pl.x() - x, pl.z() - z) < pl.r() + 1.0) apart = false;
                if (apart && top > p.level() + 5 && faults++ < 3)
                    out.add(String.format("  a %s pool at %.0f %d %.0f in a shaft: ground %d at %d %d (lift %d)", p.form(), p.x(),
                            p.level(), p.z(), top, x, z, lift));
            }
        return faults > 0 ? -1 : geysers;
    }

    @Override
    public boolean run(List<String> out) throws Exception {
        World world = World.of(GeothermalGoldens.SEED);
        List<GeothermalGoldens.Cell> cells = GeothermalGoldens.cells();
        List<Geothermal.Site> sites = new ArrayList<>();
        GeothermalGoldens.onRust(world, () -> {
            for (GeothermalGoldens.Cell c : cells) {
                Geothermal.Site s = GeothermalGoldens.siteOf(world, c);
                if (s != null) sites.add(s);
            }
            return null;
        });
        boolean ok = GeothermalGoldens.noneMissing(out);
        int geysers = 0;
        for (Geothermal.Site s : sites) {
            if (!s.lone) {
                boolean dead = s.kind == Geothermal.Kind.DEAD_SEA;
                boolean size = dead ? s.r >= 120.0 && s.r <= 200.0 : s.r >= 24.0 && s.r <= 40.0;
                boolean kit = s.kit.size() >= 1 && s.kit.size() <= 7;
                boolean hot = dead || s.pools.stream().anyMatch(p -> p.form() == Geothermal.Form.GEYSER
                        || (s.kind == Geothermal.Kind.YELLOWSTONE && p.form() == Geothermal.Form.PRISMATIC));
                if (!(size && kit && hot)) {
                    ok = false;
                    out.add(String.format("  a %s patch at %.0f %.0f: r %.0f, kit %s", s.kind.name(), s.x, s.z, s.r, s.kit));
                }
            }
            for (int lift : new int[] {0, 6}) {
                int g = sound(world, s, lift, out);
                if (g < 0) ok = false;
                else if (lift == 0) geysers += g;
            }
        }
        out.add(String.format("  %d patches, %d geysers: %s", sites.size(), geysers, ok ? "sound" : "NOT SOUND"));
        return ok;
    }
}
