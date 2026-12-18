package horizons.ranges.headless.checks;

import static horizons.ranges.headless.checks.EcologyGolden.bit;
import static horizons.ranges.headless.checks.EcologyGolden.f32;

import horizons.ranges.map.Ecology;
import horizons.ranges.map.Trees;
import horizons.ranges.map.World;
import java.util.ArrayList;
import java.util.List;

/**
 * The stands (tests/trees.rs {@code stands_follow_the_land}) against Rust: each stand's fields, vanilla's share
 * (stockChance) and every tree form's (treeChance) on a grid; and the test's invariants (shares within 0..1, no
 * share where the stand has no biome, none on stony ground but the hardy kinds).
 */
public final class EcologyStandsCheck implements Check {
    @Override
    public String name() {
        return "ecology stands";
    }

    static String standLine(Ecology.Stand s) {
        return s.biome + " " + f32(s.grove) + " " + f32(s.edge) + " " + f32(s.old) + " " + f32(s.wet) + " " + f32(s.exposed)
                + " " + f32(s.ridge) + " " + f32(s.alpine) + " " + bit(s.warm) + " " + bit(s.cold) + " " + bit(s.stony) + " "
                + bit(s.burnt) + " " + f32(s.patch) + " " + f32(s.sea) + " " + bit(s.snowy);
    }

    @Override
    public boolean run(List<String> out) throws Exception {
        World world = EcologyGolden.world();
        List<String> got = new ArrayList<>();
        boolean ok = true;
        int groves = 0, stands = 0;
        for (int z = -4500; z <= 4500; z += 173)
            for (int x = -4500; x <= 4500; x += 173) {
                Ecology.Stand st = Ecology.stand(world, x, z);
                StringBuilder forms = new StringBuilder();
                for (int i = 0; i < Trees.FORMS.length; i++) {
                    float p = Ecology.treeChance(i, st);
                    if (p != 0.0f) {
                        if (forms.length() > 0) forms.append(',');
                        forms.append(i).append(':').append(f32(p));
                    }
                    if (!(p >= 0.0f && p <= 1.0f)) ok = false;
                    if (st.biome < 0 && p != 0.0f) ok = false;
                    Trees.Kind kind = Trees.FORMS[i].kind();
                    if (st.stony && p > 0.0f && kind != Trees.Kind.SHRUB && kind != Trees.Kind.KRUMMHOLZ
                            && kind != Trees.Kind.WINDSWEPT && kind != Trees.Kind.LANDMARK)
                        ok = false;
                }
                float stock = Ecology.stockChance(st);
                if (!(stock >= 0.0f && stock <= 1.0f)) ok = false;
                if (st.biome >= 0) stands++;
                if (st.grove > 0.5f) groves++;
                got.add(x + " " + z + " " + standLine(st) + " " + f32(stock) + " " + forms);
            }
        out.add("  ecology stands: " + stands + " land stands, " + groves + " in groves; invariants " + (ok ? "hold" : "BROKEN"));
        return EcologyGolden.compare(name(), "ecology-stands.txt", EcologyGolden.read("ecology-stands.txt"), got, out) & ok;
    }
}
