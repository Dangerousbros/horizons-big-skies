package horizons.wilds.land.ranges;

import horizons.ranges.api.CaveSense;
import horizons.ranges.api.Hot;
import horizons.ranges.api.Ranges;
import horizons.wilds.land.Land;
import horizons.wilds.land.Senses;
import horizons.wilds.land.Shore;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;

/** The bridge to Ranges' API. Loaded only when Ranges is installed ({@link horizons.wilds.land.Land}). */
public final class FromRanges {
    private FromRanges() {}

    /** The last answer read and what it was made into (so the same answer gives the same object back). */
    private static horizons.ranges.api.Senses lastRead;
    private static Senses lastMade;

    public static Optional<Shore> here(double x, double z) {
        return Ranges.api().senses(x, z)
                .map(s -> new Shore(s.exposure(), s.toSea(), s.cliffs(), s.still(), s.aridity()));
    }

    public static synchronized Optional<Senses> senses(double x, double z) {
        Optional<horizons.ranges.api.Senses> read = Ranges.api().senses(x, z);
        if (read.isEmpty()) {
            return Optional.empty();
        }
        horizons.ranges.api.Senses s = read.get();
        if (s != lastRead) {
            lastMade = made(s);
            lastRead = s;
        }
        return Optional.of(lastMade);
    }

    private static Senses made(horizons.ranges.api.Senses s) {
        List<Senses.Stream> streams = new ArrayList<>();
        for (var st : s.streams()) {
            streams.add(new Senses.Stream(st.x(), st.y(), st.z(), st.speed(), st.width()));
        }
        List<Senses.Fall> falls = new ArrayList<>();
        for (var f : s.falls()) {
            falls.add(new Senses.Fall(f.x(), f.y(), f.z(), f.drop(), f.width()));
        }
        List<Senses.Vent> vents = new ArrayList<>();
        for (Hot v : s.vents()) {
            Senses.Kind kind = switch (v.vent()) {
                case SPRING -> Senses.Kind.SPRING;
                case GEYSER -> Senses.Kind.GEYSER;
                case STEAM -> Senses.Kind.STEAM;
                case FISSURE -> Senses.Kind.FISSURE;
            };
            vents.add(new Senses.Vent(v.x(), v.y(), v.z(), kind, v.size(), v.site(), v));
        }
        List<Senses.Volcano> volcanoes = new ArrayList<>();
        for (var v : s.volcanoes()) {
            volcanoes.add(new Senses.Volcano(v.x(), v.z(), v.crater(), v.rim(), v.lava(), v.distance()));
        }
        List<Senses.RiverPoint> rivers = new ArrayList<>();
        CaveSense cave = s.cave();
        if (cave != null) {
            for (CaveSense.RiverPoint p : cave.rivers()) {
                rivers.add(new Senses.RiverPoint(p.x(), p.y(), p.z(), p.width(), p.speed()));
            }
        }
        float[] seaDir = s.seaDir() == null ? new float[2] : s.seaDir().clone();
        int[] corner = s.flow() == null ? new int[2] : s.flow().corner().clone();
        List<float[]> points = s.flow() == null ? List.of() : s.flow().points();
        return new Senses(s.exposure(), s.toSea(), seaDir, s.cliffs(), s.still(), s.aridity(), s.ice(), s.onIce(), streams,
                falls, vents, volcanoes, rivers, corner, points);
    }

    public static float geyser(Senses.Vent vent, double seconds, Land.BlockProperty blocks) {
        if (!(vent.handle() instanceof Hot hot)) {
            return 0.0f;
        }
        return Ranges.api().geyser((x, y, z, p) -> blocks.at(x, y, z, p), hot, seconds);
    }
}
