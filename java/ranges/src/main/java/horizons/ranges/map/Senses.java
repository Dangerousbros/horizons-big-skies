package horizons.ranges.map;

import horizons.ranges.api.Cell;
import horizons.ranges.api.Eruption;
import horizons.ranges.api.Fall;
import horizons.ranges.api.Flow;
import horizons.ranges.api.Hot;
import horizons.ranges.api.Shore;
import horizons.ranges.api.Stream;
import horizons.ranges.api.Vent;
import horizons.ranges.api.Volcano;
import horizons.ranges.map.caves.Caves;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.function.Function;

/**
 * Port of continents/senses.rs: what the map says round a place, for the other mods of the pack
 * (docs/modpack-synergy.md): Big Skies' weather and Horizon Wilds' ambience read the terrain here rather than guessing
 * it from the biome under the player.
 *
 * <p>Nothing here changes the terrain: it only reads the map (columns, tiles, glaciers, geothermal sites), and is
 * called off the game's threads (the API's reader, {@code horizons.ranges.api.MapRanges}), since a tile can take
 * seconds to build the first time.
 *
 * <p>Rust's own types here (Senses, Stream, Fall, Hot, Vent, Shore, Volcano, Flow, Cell, Eruption) are the API's
 * records in {@code horizons.ranges.api}, which the other mods read: this class builds them directly. Rust's
 * {@code Option<f32>} for a volcano's lava is NaN; a flow point off a stream is null; an eruption still playing has
 * {@code ended} NaN.
 */
public final class Senses {
    private Senses() {}

    static final float SEA = 63.0f;
    /** Streams are looked for this far round (blocks), on a lattice this fine. */
    static final int STREAM_REACH = 176;
    static final int STREAM_STEP = 8;
    /** Streams told, nearest first. */
    static final int STREAMS = 8;
    /** Falls and geothermal vents: how far they are told. */
    public static final double FALL_REACH = 1500.0;
    public static final double VENT_REACH = 3000.0;
    /** Volcanoes: how far they are told (their smoke stands high, seen from far). */
    public static final double VOLCANO_REACH = 3000.0;
    static final int FALLS = 12;
    static final int VENTS = 48;
    /** The least drop that is a waterfall here (Big Skies' own, falls.rs MIN_DROP). */
    static final float MIN_DROP = 10.0f;
    public static final int FLOW_STEP = 4;
    public static final int FLOW_N = 21;

    /**
     * How far round a place {@code senses} reads the map (blocks): the vents' sites (their middles within VENT_REACH
     * and a site's radius, under 200, and what is read round them) and the falls (FALL_REACH and the 400 kept round
     * them).
     */
    public static final double SENSES_REACH = VENT_REACH + 800.0;

    static boolean isNone(int channel) {
        return channel == -1;
    }

    /** The shore at a column at the waterline (dry land beside the sea). */
    public static Shore shoreAt(World world, int x, int z) {
        Column c = world.cachedColumn(x, z);
        if (c.ground >= SEA + 8.0f) return Shore.CLIFF;
        int b = Ecology.surface(world, x, z, c);
        if (b == Ecology.B.SNOWY_BEACH.ordinal() || b == Ecology.B.SNOWY_TAIGA.ordinal()
                || b == Ecology.B.SNOWY_PLAINS.ordinal())
            return Shore.SNOW;
        if (Surface.slope(world, x, z) >= Surface.STEEP) return Shore.ROCK;
        switch ((int) Surface.landCover(world, x, z)) {
            case 4, 16:
                return Shore.SAND;
            case 15:
                return Shore.RED_SAND;
            case 3:
                return Shore.SHINGLE;
            case 5, 6:
                return Shore.MUD;
            case -1: {
                // (the biome's own ground: a beach's or a desert's sand, the badlands' red sand, a mangrove's mud)
                if (b == Ecology.B.BEACH.ordinal() || b == Ecology.B.DESERT.ordinal()) return Shore.SAND;
                if (b == Ecology.B.BADLANDS.ordinal()) return Shore.RED_SAND;
                if (b == Ecology.B.MANGROVE_SWAMP.ordinal()) return Shore.MUD;
                return Shore.ROCK;
            }
            default:
                return Shore.ROCK;
        }
    }

    /** How the water runs at stream column q (world column x z): {current x, current z, roughness}, or null. */
    static float[] flowAt(World world, Column q, int x, int z) {
        if (!wet(q) || sea(q) || isNone(q.channel)) return null;
        float cx = q.currentX, cz = q.currentZ;
        float speed = hypot(cx, cz);
        if (speed < 0.05f) return null;
        // (how far its surface falls over the next 4 blocks downstream: a riffle, a rapid, a cascade)
        float dx = cx / speed * 4.0f, dz = cz / speed * 4.0f;
        Column below = world.cachedColumn(x + (int) Ops.round(dx), z + (int) Ops.round(dz));
        float fall = wet(below) && !sea(below) ? Math.max((q.water - below.water) / 4.0f, 0.0f) : 0.0f;
        float rough = Math.min(smooth(0.02f, 0.2f, fall) + 0.6f * smooth(0.8f, 2.2f, speed), 1.0f);
        return new float[] {cx, cz, rough};
    }

    /** Rust's f32::hypot, computed in double (exact squares) and rounded once. */
    static float hypot(float a, float b) {
        return (float) Math.sqrt((double) a * a + (double) b * b);
    }

    private static final float[] AT_T = {-1.0f, -0.7f, -0.3f, 0.025f, 0.375f, 0.775f};
    private static final float[] AT_V = {-0.5f, 0.0f, 0.25f, 0.75f, 0.95f, 2.0f};

    /**
     * Vanilla's biome temperature for the map's temperature (vanilla's multi-noise parameter, -1 to 1): at the middle
     * of each of its bands, that band's biomes' temperature, joined in straight lines.
     */
    public static float vanillaTemperature(float t) {
        if (t <= AT_T[0]) return AT_V[0];
        for (int i = 0; i + 1 < AT_T.length; i++) {
            float a = AT_T[i], va = AT_V[i], b = AT_T[i + 1], vb = AT_V[i + 1];
            if (t <= b) return va + (vb - va) * (t - a) / (b - a);
        }
        return AT_V[AT_V.length - 1];
    }

    /** The map's temperature brought to sea level: the map cools its zones with the tier's height (tile LAPSE). */
    public static float seaLevel(Column c) {
        return c.temperature + Math.max(c.tier, 0.0f) / (float) Tile.LAPSE;
    }

    /** How wet the land is, 0 to 1, from the map's humidity, dry in the arid country. */
    public static float wetness(Column c) {
        float w = clamp((c.humidity + 0.6f) / 1.4f, 0.0f, 1.0f);
        float a = Ecology.aridity(c);
        return a > -0.1f ? Math.min(w, clamp(0.1f - a, 0.0f, 1.0f) * 0.6f) : w;
    }

    static float clamp(float v, float lo, float hi) {
        return v < lo ? lo : (v > hi ? hi : v);
    }

    /** Open water in the column: over the ground, or in a channel cut into it (from {@code bottom} up to water). */
    static boolean wet(Column c) {
        return c.water > Column.DRY && (c.water > c.ground + 0.5f || c.bottom > Column.DRY && c.bottom < c.water - 0.5f);
    }

    static boolean sea(Column c) {
        return c.toSea <= 0.0f || (c.water > Column.DRY && c.ground < SEA - 2.0f && c.toSea < 8.0f);
    }

    /** The tile holding the map point of world column x z (null where none is there to read). */
    static Tile tileOf(World world, int x, int z) {
        double[] p = world.mapPoint(x, z);
        int tx = (int) Math.floor((p[0] + Tile.SIZE / 2.0) / Tile.SIZE);
        int tz = (int) Math.floor((p[1] + Tile.SIZE / 2.0) / Tile.SIZE);
        return world.tile(tx, tz);
    }

    /** The area a channel drains (km2), from its tile's link. */
    static float areaOf(World world, int x, int z, int channel) {
        if (isNone(channel)) return 0.0f;
        Tile t = tileOf(world, x, z);
        if (t == null || channel < 0 || channel >= t.linkCount) return 0.0f;
        return t.linkFloats[channel * Tile.LF + 4];
    }

    /** A stream's width (blocks) for the area it drains (km2). */
    static float widthFor(float area) {
        return Math.min(1.0f + 14.0f * (float) Math.sqrt(Math.max(area, 0.0f)), 24.0f);
    }

    static float smooth(float a, float b, float x) {
        float t = clamp((x - a) / (b - a), 0.0f, 1.0f);
        return t * t * (3.0f - 2.0f * t);
    }

    /** {@code senses} if every tile it reads is built, else null: for the pack's reader, which builds no tile. */
    public static horizons.ranges.api.Senses sensesIfBuilt(World world, int x, int z) {
        return world.builtRound(x, z, SENSES_REACH) ? senses(world, x, z) : null;
    }

    /** {@code cell} if every tile it reads is built, else null (as {@code sensesIfBuilt}). */
    public static Cell cellIfBuilt(World world, int x, int z, int size, int n) {
        double half = (double) size / 2.0;
        int mx = x + size / 2, mz = z + size / 2;
        return world.builtRound(mx, mz, half * Math.sqrt(2.0)) ? cell(world, x, z, size, n) : null;
    }

    private static float ring(World world, int x, int z, double r) {
        int n = 12;
        float sum = 0.0f;
        for (int k = 0; k < n; k++) {
            double a = (double) k * (2.0 * Math.PI) / (double) n;
            sum += world.cachedColumn(x + (int) (r * Math.cos(a)), z + (int) (r * Math.sin(a))).ground;
        }
        return sum / (float) n;
    }

    private record Found(float d, int channel, Stream stream) {}

    /** The place round column x z. */
    public static horizons.ranges.api.Senses senses(World world, int x, int z) {
        Column c = world.cachedColumn(x, z);
        float temperature = vanillaTemperature(seaLevel(c));
        float wetness = wetness(c);
        float aridity = Ecology.aridity(c);
        float snowLine = (float) Surface.snowLine(c.temperature);

        // how it stands: over the mean of rings at 24, 64 and 160 blocks
        float near = ring(world, x, z, 24.0), mid = ring(world, x, z, 64.0), far = ring(world, x, z, 160.0);
        float rise = 0.5f * (c.ground - near) + 0.3f * (c.ground - mid) + 0.2f * (c.ground - far);
        float exposure = smooth(-6.0f, 24.0f, rise);

        // ice: a 5 x 5 lattice 10 blocks apart
        int iced = 0, n = 0;
        for (int j = -2; j <= 2; j++)
            for (int i = -2; i <= 2; i++) {
                double t = Glaciers.ice(world, x + i * 10, z + j * 10).t();
                n += 1;
                if (t > 0.0) iced += 1;
            }
        float ice = (float) iced / (float) n;
        boolean onIce = Glaciers.ice(world, x, z).t() > 0.0;

        // the sea: the way the distance to it falls, and the coast's cliffs along that way
        float[] seaDir = {0.0f, 0.0f};
        float cliffs = 0.0f;
        Shore shore = Shore.NONE;
        int shoreClass = 0;
        if (c.toSea < 160.0f) {
            float gx = world.cachedColumn(x + 8, z).toSea - world.cachedColumn(x - 8, z).toSea;
            float gz = world.cachedColumn(x, z + 8).toSea - world.cachedColumn(x, z - 8).toSea;
            float len = hypot(gx, gz);
            if (len > 1e-3f) seaDir = new float[] {-gx / len, -gz / len};
            float cliff = 0.0f;
            float[] rays = {-0.5f, 0.0f, 0.5f};
            for (float turn : rays) {
                float cs = (float) Math.cos(turn), sn = (float) Math.sin(turn);
                float dirX = seaDir[0] * cs - seaDir[1] * sn, dirZ = seaDir[0] * sn + seaDir[1] * cs;
                float lastLand = c.ground;
                float t = 0.0f;
                while (t < c.toSea + 24.0f) {
                    Column q = world.cachedColumn(x + (int) (dirX * t), z + (int) (dirZ * t));
                    if (sea(q)) {
                        if (lastLand >= SEA + 8.0f) cliff += 1.0f;
                        // (the shore straight ahead: the last dry column before the sea's water, a block at a time
                        // from a little back, for the map's to_sea is 0 on the beach's seaward edge too)
                        if (turn == 0.0f) {
                            float b = Math.max(t - 3.0f, 0.0f);
                            float end = t + 24.0f;
                            while (b < end) {
                                float bb = b + 1.0f;
                                if (shoreWet(world.cachedColumn(x + (int) (dirX * bb), z + (int) (dirZ * bb)))) break;
                                b += 1.0f;
                            }
                            int lx = x + (int) (dirX * b), lz = z + (int) (dirZ * b);
                            Column l = world.cachedColumn(lx, lz);
                            if (b < end && !shoreWet(l) && l.water <= Column.DRY) {
                                shore = shoreAt(world, lx, lz);
                                shoreClass = Ecology.klass(l) & 0xFF;
                            }
                        }
                        break;
                    }
                    lastLand = q.ground;
                    t += 3.0f;
                }
            }
            cliffs = cliff / (float) rays.length;
        }

        // streams and still water: a lattice round the place, each channel once (its water nearest the place)
        List<Found> streams = new ArrayList<>();
        float still = 0.0f, stillN = 0.0f;
        int r = STREAM_REACH / STREAM_STEP;
        for (int j = -r; j <= r; j++)
            for (int i = -r; i <= r; i++) {
                int qx = x + i * STREAM_STEP, qz = z + j * STREAM_STEP;
                float d = (float) Math.sqrt((float) (i * i + j * j)) * (float) STREAM_STEP;
                if (d > (float) STREAM_REACH) continue;
                Column q = world.cachedColumn(qx, qz);
                boolean wet = wet(q);
                if (d <= 32.0f) {
                    stillN += 1.0f;
                    if (wet && !sea(q) && hypot(q.currentX, q.currentZ) < 0.05f) still += 1.0f;
                }
                if (!wet || sea(q) || isNone(q.channel)) continue;
                float speed = hypot(q.currentX, q.currentZ);
                if (speed < 0.05f) continue;
                Stream found = new Stream((float) qx, q.water, (float) qz, 0.0f, speed, 0.0f);
                int at = -1;
                for (int k = 0; k < streams.size(); k++)
                    if (streams.get(k).channel == q.channel) {
                        at = k;
                        break;
                    }
                if (at < 0) streams.add(new Found(d, q.channel, found));
                else if (streams.get(at).d > d) streams.set(at, new Found(d, q.channel, found));
            }
        still = stillN > 0.0f ? Math.min(still / stillN * 2.5f, 1.0f) : 0.0f;
        streams.sort((a, b) -> Float.compare(a.d, b.d));
        List<Stream> told = new ArrayList<>();
        for (int k = 0; k < Math.min(STREAMS, streams.size()); k++) {
            Found f = streams.get(k);
            Stream st = f.stream;
            float area = areaOf(world, (int) st.x(), (int) st.z(), f.channel);
            told.add(new Stream(st.x(), st.y(), st.z(), area, st.speed(), widthFor(area)));
        }

        // the water's flow round the place, for its foam
        int half = (FLOW_N / 2) * FLOW_STEP;
        List<float[]> points = new ArrayList<>(FLOW_N * FLOW_N);
        for (int k = 0; k < FLOW_N * FLOW_N; k++) {
            int qx = x - half + (k % FLOW_N) * FLOW_STEP, qz = z - half + (k / FLOW_N) * FLOW_STEP;
            points.add(flowAt(world, world.cachedColumn(qx, qz), qx, qz));
        }
        Flow flow = new Flow(new int[] {x - half, z - half}, java.util.Collections.unmodifiableList(points));

        List<Fall> falls = fallsNear(world, x, z, FALL_REACH);
        List<Hot> vents = ventsNear(world, x, z, VENT_REACH);
        List<Volcano> volcanoes = volcanoesNear(world, x, z, VOLCANO_REACH);
        horizons.ranges.api.CaveSense cave = caveSense(Caves.sense(world, x, z));
        return new horizons.ranges.api.Senses(x, z, c.ground, c.water, temperature, wetness, aridity, snowLine, ice,
                onIce, exposure, c.trough, c.toSea, seaDir, cliffs, shore, shoreClass, still, List.copyOf(told), flow,
                falls, vents, volcanoes, cave);
    }

    private static boolean shoreWet(Column q) {
        return q.ground < SEA && q.water <= Column.DRY && q.toSea <= 0.0f;
    }

    /** The volcanoes within {@code reach} of column x z, nearest first. */
    public static List<Volcano> volcanoesNear(World world, int x, int z, double reach) {
        double[] p0 = world.mapPoint(x, z);
        List<Volcano> out = new ArrayList<>();
        for (Peaks.Peak p : Peaks.volcanoesNear(world, p0[0], p0[1], reach * 1.1)) {
            double[] w = world.unwarp(p.x(), p.z());
            double distance = Ops.hypot(w[0] - (double) x, w[1] - (double) z);
            if (distance <= reach)
                out.add(new Volcano((float) w[0], (float) w[1], (float) p.crater(), (float) Peaks.rimOf(p),
                        (float) p.lava(), p.kind() == Peaks.Kind.ISLAND, (float) distance));
        }
        out.sort((a, b) -> Float.compare(a.distance(), b.distance()));
        return List.copyOf(out);
    }

    private record Near<T>(double d, T v) {}

    /** The map's waterfalls (tile falls) with their foot within {@code reach} of column x z, nearest first. */
    public static List<Fall> fallsNear(World world, int x, int z, double reach) {
        double[] p = world.mapPoint(x, z);
        double px = p[0], pz = p[1];
        List<Near<Fall>> out = new ArrayList<>();
        double half = Tile.SIZE / 2.0;
        int t0x = (int) Math.floor((px - reach + half) / Tile.SIZE), t1x = (int) Math.floor((px + reach + half) / Tile.SIZE);
        int t0z = (int) Math.floor((pz - reach + half) / Tile.SIZE), t1z = (int) Math.floor((pz + reach + half) / Tile.SIZE);
        for (int tz = t0z; tz <= t1z; tz++)
            for (int tx = t0x; tx <= t1x; tx++) {
                Tile t = world.tile(tx, tz);
                if (t == null || t.falls == null) continue;
                double cx = (double) tx * Tile.SIZE, cz = (double) tz * Tile.SIZE;
                for (int k = 0; k + 3 < t.falls.length; k += 4) {
                    float f0 = t.falls[k], f1 = t.falls[k + 1], f2 = t.falls[k + 2], f3 = t.falls[k + 3];
                    double mx = cx + (double) f0, mz = cz + (double) f1;
                    // (the map's warp moves a point under 200 blocks: far ones are left before the costly unwarp)
                    if (Ops.hypot(mx - px, mz - pz) > reach + 400.0 || f3 < MIN_DROP) continue;
                    double[] w = world.unwarp(mx, mz);
                    double d = Ops.hypot(w[0] - (double) x, w[1] - (double) z);
                    if (d > reach) continue;
                    Column lip = world.cachedColumn((int) w[0], (int) w[1]);
                    float width = Math.min(widthFor(areaOf(world, (int) w[0], (int) w[1], lip.channel)), 16.0f);
                    out.add(new Near<>(d, new Fall((float) w[0], f2 - f3, (float) w[1], f3, width)));
                }
            }
        out.sort((a, b) -> Double.compare(a.d, b.d));
        List<Fall> told = new ArrayList<>();
        for (int k = 0; k < Math.min(FALLS, out.size()); k++) told.add(out.get(k).v);
        return List.copyOf(told);
    }

    /** The geothermal vents of the sites within {@code reach} of column x z, nearest first. */
    public static List<Hot> ventsNear(World world, int x, int z, double reach) {
        int cells = (int) Math.ceil(reach / (double) Geothermal.CELL) + 1;
        int cx = Math.floorDiv(x, Geothermal.CELL), cz = Math.floorDiv(z, Geothermal.CELL);
        List<Near<Hot>> out = new ArrayList<>();
        for (int dz = -cells; dz <= cells; dz++)
            for (int dx = -cells; dx <= cells; dx++) {
                // (a cell all further than the reach and a site's radius holds no vent told here: not read at all)
                double x0 = (double) ((cx + dx) * Geothermal.CELL), z0 = (double) ((cz + dz) * Geothermal.CELL);
                double span = Geothermal.CELL;
                double nearX = Ops.clamp((double) x - x0, 0.0, span) + x0 - (double) x;
                double nearZ = Ops.clamp((double) z - z0, 0.0, span) + z0 - (double) z;
                if (Ops.hypot(nearX, nearZ) > reach + 400.0) continue;
                Geothermal.Site site = Geothermal.site(world, cx + dx, cz + dz);
                if (site == null) continue;
                double d = Ops.hypot(site.x - (double) x, site.z - (double) z);
                if (d > reach + site.r) continue;
                int kind = site.kind == Geothermal.Kind.YELLOWSTONE ? 0 : site.kind == Geothermal.Kind.ICELAND ? 1 : 2;
                int before = out.size();
                for (Geothermal.Pool p : site.pools) {
                    boolean geyser = p.form() == Geothermal.Form.GEYSER;
                    boolean hot = p.hot() || p.form() == Geothermal.Form.MAGMA || p.form() == Geothermal.Form.MUD_POT;
                    if (!hot && !geyser || p.form() == Geothermal.Form.LAKE) continue;
                    Vent vent = geyser ? Vent.GEYSER : Vent.SPRING;
                    push(out, x, z, p.x(), p.z(), (float) p.level() + 1.0f, vent, (float) (2.0 * p.r()), kind,
                            geyser && p.continuous());
                }
                for (double[] v : site.steam) {
                    float g = world.cachedColumn((int) v[0], (int) v[1]).ground;
                    push(out, x, z, v[0], v[1], g, Vent.STEAM, 2.0f, kind, false);
                }
                for (Geothermal.Fissure f : site.fissures) {
                    double mx = (f.ax() + f.bx()) / 2.0, mz = (f.az() + f.bz()) / 2.0;
                    push(out, x, z, mx, mz, (float) f.level(), Vent.FISSURE, (float) Ops.hypot(f.ax() - f.bx(), f.az() - f.bz()),
                            kind, false);
                }
                // a site with no vents of its own (a cold one) still steams faintly at its middle
                if (out.size() == before && kind != 2) {
                    double sd = Ops.hypot(site.x - (double) x, site.z - (double) z);
                    out.add(new Near<>(sd, new Hot((float) site.x, (float) site.ground + 1.0f, (float) site.z, Vent.STEAM,
                            (float) site.r * 0.3f, kind, false)));
                }
            }
        out.sort((a, b) -> Double.compare(a.d, b.d));
        List<Hot> told = new ArrayList<>();
        for (int k = 0; k < Math.min(VENTS, out.size()); k++) told.add(out.get(k).v);
        return List.copyOf(told);
    }

    private static void push(List<Near<Hot>> out, int x, int z, double px, double pz, float y, Vent vent, float size,
            int kind, boolean steady) {
        double d = Ops.hypot(px - (double) x, pz - (double) z);
        out.add(new Near<>(d, new Hot((float) px, y, (float) pz, vent, size, kind, steady)));
    }

    /**
     * How hard a geyser plays at {@code now} after the eruption its block was last seen in (null: never seen erupting):
     * up in a second and a half as the block erupts, 1 while it plays, falling away over four seconds when it stops,
     * and a tail of steam for twenty after. Between eruptions, 0.
     */
    public static float geyser(Eruption e, double now) {
        if (e == null) return 0.0f;
        double v;
        if (Double.isNaN(e.ended())) {
            v = smooth64(0.0, 1.5, now - e.began());
        } else {
            double end = e.ended();
            double peak = smooth64(0.0, 1.5, end - e.began());
            double after = now - end;
            v = peak * (after < 4.0 ? 1.0 - 0.75 * smooth64(0.0, 4.0, after) : 0.25 * (1.0 - smooth64(4.0, 24.0, after)));
        }
        return (float) v;
    }

    private static double smooth64(double a, double b, double v) {
        double k = Ops.clamp((v - a) / (b - a), 0.0, 1.0);
        return k * k * (3.0 - 2.0 * k);
    }

    /**
     * The geysers' own blocks, as watched for the pack (senses.rs {@code Geysers}): the game erupts a geyser by its
     * potent sulfur block (its state turns {@code erupting} for a few seconds), and the sky's column and the
     * ambience's roar follow what that block is seen doing, so there is one clock, the game's. Not thread-safe: the
     * API keeps one behind a lock.
     */
    public static final class Geysers {
        private static final class Seen {
            /** The height its block was found at (null: not yet), the eruption last seen (null: none), last asked. */
            Integer y;
            Eruption e;
            double last;
        }

        private final HashMap<Long, Seen> seen = new HashMap<>();

        /**
         * How hard the geyser {@code v} plays at {@code now}, from {@code read}: the {@code potent_sulfur_state} of
         * the block at a place ({x, y, z}; null where there is no such block, or nothing loaded). Asked twice at the
         * same {@code now}, the same answer.
         */
        public float see(Hot v, double now, Function<int[], String> read) {
            if (v.steady()) return 1.0f;
            if (seen.size() > 64) seen.values().removeIf(e -> !(Math.abs(now - e.last) < 120.0));
            int x = (int) Math.floor(v.x()), z = (int) Math.floor(v.z());
            long key = ((long) x << 32) | (z & 0xffffffffL);
            Seen e = seen.get(key);
            if (e == null) {
                e = new Seen();
                e.last = now;
                seen.put(key, e);
            }
            e.last = now;
            // the world's clock ran back (another world, a reload): what was seen no longer holds
            if (e.e != null && now + 1.0 < e.e.began()) e.e = null;
            String state = e.y != null ? read.apply(new int[] {x, e.y, z}) : null;
            if (state == null) {
                // the sulfur sits four under the vent's top (v.y is the water's level + 1); look a little round it
                int top = (int) Math.floor(v.y());
                for (int y = top; y >= top - 9; y--) {
                    String s = read.apply(new int[] {x, y, z});
                    if (s != null) {
                        e.y = y;
                        state = s;
                        break;
                    }
                }
            }
            boolean playing = "erupting".equals(state) || "continuous".equals(state);
            boolean open = e.e != null && Double.isNaN(e.e.ended());
            if (playing) {
                if (!open) e.e = new Eruption(now, Double.NaN);
            } else if (open) {
                e.e = new Eruption(e.e.began(), now);
            }
            return geyser(e.e, now);
        }
    }

    /** The square of {@code size} blocks with its north-west corner at x z, read on an n x n lattice. */
    public static Cell cell(World world, int x, int z, int size, int n) {
        float step = (float) size / (float) n;
        float low = Float.MAX_VALUE, high = -Float.MAX_VALUE, snowLine = Float.MAX_VALUE;
        float mean = 0, seaShare = 0, water = 0, temperature = 0, wetness = 0, arid = 0;
        float count = (float) (n * n);
        for (int j = 0; j < n; j++)
            for (int i = 0; i < n; i++) {
                int qx = x + (int) (((float) i + 0.5f) * step), qz = z + (int) (((float) j + 0.5f) * step);
                Column q = world.cachedColumn(qx, qz);
                float top = wet(q) ? q.water : q.ground;
                if (sea(q)) top = SEA;
                low = Math.min(low, top);
                high = Math.max(high, top);
                mean += top / count;
                if (sea(q)) seaShare += 1.0f / count;
                if (wet(q)) water += 1.0f / count;
                temperature += vanillaTemperature(seaLevel(q)) / count;
                wetness += (sea(q) ? 0.75f : wetness(q)) / count;
                snowLine = Math.min(snowLine, (float) Surface.snowLine(q.temperature));
                if (Ecology.aridity(q) >= 0.0f) arid += 1.0f / count;
            }
        return new Cell(low, mean, high, seaShare, water, temperature, wetness, snowLine, arid);
    }

    /** The caves' sense as the API gives it (the same lists, in the API's records). */
    static horizons.ranges.api.CaveSense caveSense(Caves.Sense s) {
        return new horizons.ranges.api.CaveSense(
                s.lakes.stream().map(l -> new horizons.ranges.api.CaveSense.Lake(l.x(), l.y(), l.z(), l.reach())).toList(),
                s.falls.stream().map(f -> new horizons.ranges.api.CaveSense.Drop(f.x(), f.y(), f.z(), f.drop())).toList(),
                s.openings.stream().map(o -> new horizons.ranges.api.CaveSense.Opening(o.x(), o.y(), o.z(), o.size(), o.fx(), o.fy(), o.fz())).toList(),
                s.rivers.stream().map(r -> new horizons.ranges.api.CaveSense.RiverPoint(r.x(), r.y(), r.z(), r.width(), r.speed())).toList());
    }
}
