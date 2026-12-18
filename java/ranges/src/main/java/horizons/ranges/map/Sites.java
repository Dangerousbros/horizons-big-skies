package horizons.ranges.map;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * Sites for vanilla's surface structures in a Continents world (port of continents/sites.rs, from the branch
 * {@code claude/ranges-structure-sites}): whether a place suits a village, an outpost, a temple, an igloo..., asked of
 * the map alone (the ground's height and slope, the streams, lakes and sea), and, when a structure set's own spot in
 * its placement cell doesn't suit, a nearby one in the same cell that does.
 *
 * <p>Nothing here changes the terrain or the structures: the game still builds vanilla's structure, whole, from its own
 * data; Ranges only answers <em>where</em> ({@code horizons.ranges.mc.StructureSites}). A vanilla world never asks.
 *
 * <p>The question other mods can ask is {@link #judge} (and {@link #isGoodSite}): "is the ground round block x z a
 * good site for a structure of this kind?", with the measures it read ({@link Site}). {@link #choose} is the
 * placement's own use of it. docs/ranges-structure-sites.md (on that branch) has the measures behind the numbers.
 *
 * <p>Java addition: each function that reads the map also comes in a form taking {@link Columns} (where the columns
 * come from) instead of a {@link World}; the World forms read {@link World#cachedColumn}, as the Rust does. The parity
 * check feeds the map's columns without the landforms through it.
 */
public final class Sites {
    private Sites() {}

    /** Where a site's columns come from: {@code world::cachedColumn} in the game. The Column is never changed. */
    @FunctionalInterface
    public interface Columns {
        Column at(int x, int z);
    }

    /** The kinds of structure Ranges finds sites for (by their vanilla structure set). */
    public enum Kind {
        VILLAGE, OUTPOST, DESERT_PYRAMID, JUNGLE_TEMPLE, IGLOO, SWAMP_HUT, CAMP;

        public static final Kind[] ALL = {VILLAGE, OUTPOST, DESERT_PYRAMID, JUNGLE_TEMPLE, IGLOO, SWAMP_HUT, CAMP};

        /**
         * The kind whose sites Ranges chooses for a vanilla structure set, by the set's name; null for the others
         * (strongholds, mineshafts, trial chambers, ancient cities, the ocean's, ruined portals, trail ruins: left as
         * vanilla places them).
         */
        public static Kind ofSet(String set) {
            return switch (set) {
                case "minecraft:villages" -> VILLAGE;
                case "minecraft:pillager_outposts" -> OUTPOST;
                case "minecraft:desert_pyramids" -> DESERT_PYRAMID;
                case "minecraft:jungle_temples" -> JUNGLE_TEMPLE;
                case "minecraft:igloos" -> IGLOO;
                case "minecraft:swamp_huts" -> SWAMP_HUT;
                case "minecraft:abandoned_camp" -> CAMP;
                default -> null;
            };
        }

        /** The kind of a vanilla structure, by its name ({@code minecraft:village_taiga}...); null for the others. */
        public static Kind ofStructure(String name) {
            String n = name.startsWith("minecraft:") ? name.substring("minecraft:".length()) : name;
            if (n.startsWith("village_")) return VILLAGE;
            switch (n) {
                case "pillager_outpost": return OUTPOST;
                case "desert_pyramid": return DESERT_PYRAMID;
                case "jungle_pyramid": return JUNGLE_TEMPLE;
                case "igloo": return IGLOO;
                case "swamp_hut": return SWAMP_HUT;
                default: break;
            }
            if (n.startsWith("abandoned_camp")) return CAMP;
            return null;
        }

        /** Rust {@code Kind::name} ({@code "village"}...; Java's own {@code name()} is the constant's name). */
        public String id() {
            return switch (this) {
                case VILLAGE -> "village";
                case OUTPOST -> "outpost";
                case DESERT_PYRAMID -> "desert_pyramid";
                case JUNGLE_TEMPLE -> "jungle_temple";
                case IGLOO -> "igloo";
                case SWAMP_HUT -> "swamp_hut";
                case CAMP -> "camp";
            };
        }

        /** What a site of this kind needs (see {@link Rule}). */
        public Rule rule() {
            return switch (this) {
                // a village's houses stand within some 40 blocks of its centre: the ground there must be gentle, dry
                // and away from a drop. Its paths and outer houses reach about 83 (the median; 90% within 94): no
                // stream or still water out to 72, however the ground lies
                case VILLAGE -> new Rule(40, 12.0f, 0.32f, 0.75f, 6.0f, 14.0f, false, 7, 72, Float.MAX_VALUE);
                case OUTPOST -> new Rule(20, 9.0f, 0.35f, 0.8f, 4.0f, 14.0f, false, 5, 0, 0.0f);
                case DESERT_PYRAMID -> new Rule(14, 6.0f, 0.30f, 0.7f, 4.0f, 14.0f, false, 5, 0, 0.0f);
                case JUNGLE_TEMPLE -> new Rule(12, 8.0f, 0.40f, 0.9f, 4.0f, 16.0f, false, 5, 0, 0.0f);
                case IGLOO -> new Rule(8, 4.0f, 0.35f, 0.8f, 3.0f, 12.0f, false, 5, 0, 0.0f);
                // a swamp hut stands on its stilts in the swamp's water: only no stream's current under it
                case SWAMP_HUT -> new Rule(8, 5.0f, 0.35f, 0.8f, 0.0f, 12.0f, true, 5, 0, 0.0f);
                case CAMP -> new Rule(12, 6.0f, 0.35f, 0.8f, 4.0f, 12.0f, false, 5, 0, 0.0f);
            };
        }
    }

    /**
     * What a site of one kind needs, over the disc of {@code radius} blocks about its centre.
     *
     * @param radius the footprint's radius, blocks
     * @param spread the ground's height spread over it (highest less lowest), blocks, at most
     * @param slope its slope (rise over run): nine in ten of its points at most this, and none over {@code steepest}
     * @param dry how far all its points must be from water (a stream's edge, a lake, the sea), blocks
     * @param edge how far the ground may fall away just outside it (below its mean height): a cliff or a sea cliff's top
     * @param wet whether still water under it is allowed (a swamp hut's): a stream's channel never is
     * @param shift how far (chunks, each way) the start may move from vanilla's spot in its placement cell
     * @param reach an outer ring out to {@code reach} blocks (0: none), where a structure's outer pieces stand: no
     *     stream's channel and no still water in it, and the ground's spread over the whole disc at most
     *     {@code reachSpread}
     */
    public record Rule(int radius, float spread, float slope, float steepest, float dry, float edge, boolean wet,
            int shift, int reach, float reachSpread) {
        /** The outer ring's own rule, as a footprint: dry ground, no stream, the spread at most {@code reachSpread}. */
        Rule ring() {
            return new Rule(reach, reachSpread, Float.MAX_VALUE, Float.MAX_VALUE, 0.0f, Float.MAX_VALUE, false, shift, 0,
                    0.0f);
        }
    }

    /** What the map says about the ground round a site ({@link #survey}). All zero by default, as Rust's Default. */
    public static final class Site {
        /** The ground's mean height over the footprint, and its spread (highest less lowest). */
        public float mean, spread;
        /** The slope (rise over run) nine in ten of its points are under, and its steepest. */
        public float slope, steepest;
        /** The nearest water to any of its points, blocks (0: water in it). */
        public float toWater;
        /**
         * Whether a stream's channel (running water) crosses it, and whether any of it is under still water (a lake,
         * the sea, a marsh's pools).
         */
        public boolean stream, wet;
        /** How far the ground falls below {@code mean} just outside the footprint (its rim), at most. */
        public float edge;
        /**
         * How far the rim's mean height lies above {@code mean} (positive: in a hollow or a valley floor; negative: on
         * a knoll or a ridge).
         */
        public float hollow;
    }

    /** {@link #judge}'s answer: whether the site is good, and what the map says about it. */
    public record Judged(boolean good, Site site) {}

    /**
     * The lattice the samples lie on (blocks): world-aligned, so neighbouring sites share their columns (and the map's
     * per-thread column cache serves them).
     */
    static final int STEP = 8;

    private static final float TAU = (float) (2.0 * Math.PI);

    /** Rust's {@code f32::round} (half away from zero), cast to i32. */
    private static int roundI(float v) {
        return (int) Math.copySign(Math.floor(Math.abs((double) v) + 0.5), v);
    }

    private static boolean isWater(Column c) {
        return c.water > Column.DRY && c.water > c.bottom;
    }

    /** What the map says about the disc of {@code radius} blocks about block x z (and its rim, 16 blocks further out). */
    public static Site survey(World world, int x, int z, int radius) {
        return survey(world::cachedColumn, x, z, radius);
    }

    public static Site survey(Columns column, int x, int z, int radius) {
        long r2 = (long) radius * radius;
        int x0 = Math.floorDiv(x - radius, STEP), x1 = Math.floorDiv(x + radius, STEP) + 1;
        int z0 = Math.floorDiv(z - radius, STEP), z1 = Math.floorDiv(z + radius, STEP) + 1;
        float[] grounds = new float[(x1 - x0 + 1) * (z1 - z0 + 1) + 1];
        float[] slopes = new float[grounds.length];
        int n = 0;
        Site site = new Site();
        site.toWater = Float.MAX_VALUE;
        for (int gz = z0; gz <= z1; gz++) {
            for (int gx = x0; gx <= x1; gx++) {
                int px = gx * STEP, pz = gz * STEP;
                long dx = px - x, dz = pz - z;
                if (dx * dx + dz * dz > r2) continue;
                Column c = column.at(px, pz);
                boolean water = isWater(c);
                // (a stream's cut channel: its ground is its bed; the sea or a lake: the ground under the water)
                site.stream |= water && c.cut;
                site.wet |= water || c.ground < 62.5f;
                site.toWater = Math.min(site.toWater, water || c.ground < 62.5f ? 0.0f : c.toWater);
                grounds[n] = c.ground;
                slopes[n] = c.slope;
                n++;
            }
        }
        // (the centre, always: a footprint smaller than the lattice still reads its own ground)
        if (n == 0) {
            Column c = column.at(x, z);
            boolean water = isWater(c);
            site.stream = water && c.cut;
            site.wet = water || c.ground < 62.5f;
            site.toWater = site.wet ? 0.0f : c.toWater;
            grounds[n] = c.ground;
            slopes[n] = c.slope;
            n++;
        }
        float sum = 0.0f;
        float lo = Float.MAX_VALUE, hi = -Float.MAX_VALUE;
        for (int i = 0; i < n; i++) {
            float g = grounds[i];
            sum += g;
            lo = Math.min(lo, g);
            hi = Math.max(hi, g);
        }
        site.mean = sum / (float) n;
        site.spread = hi - lo;
        Arrays.sort(slopes, 0, n);
        site.steepest = slopes[n - 1];
        site.slope = slopes[Math.min((int) ((float) n * 0.9f), n - 1)];
        // the rim: 16 points round a circle 16 blocks outside the footprint
        float rim = (float) (radius + 16);
        float rimSum = 0.0f;
        site.edge = -Float.MAX_VALUE;
        for (int k = 0; k < 16; k++) {
            float a = (float) k * TAU / 16.0f;
            int px = x + roundI(rim * (float) Math.cos(a)), pz = z + roundI(rim * (float) Math.sin(a));
            // (on the lattice too, for the cache)
            Column c = column.at(Math.floorDiv(px, 4) * 4, Math.floorDiv(pz, 4) * 4);
            // the sea's surface, not its floor: a beach falling into the sea is no cliff
            float g = Math.max(c.ground, 62.0f);
            rimSum += g;
            site.edge = Math.max(site.edge, site.mean - g);
        }
        site.hollow = rimSum / 16.0f - site.mean;
        return site;
    }

    /**
     * A cheap first look at the disc {@code survey} reads: only its points on the 16-block lattice (every fourth of its
     * own, the same columns). A stream or water in them, water too near, their spread or their steepest slope already
     * past the rule fails the full survey too, so {@code choose} surveys in full only the candidates this lets through.
     */
    static boolean mayPass(Columns column, int x, int z, Rule rule) {
        final int coarse = 2 * STEP;
        int radius = rule.radius();
        long r2 = (long) radius * radius;
        int x0 = Math.floorDiv(x - radius, coarse), x1 = Math.floorDiv(x + radius, coarse) + 1;
        int z0 = Math.floorDiv(z - radius, coarse), z1 = Math.floorDiv(z + radius, coarse) + 1;
        float lo = Float.MAX_VALUE, hi = -Float.MAX_VALUE;
        for (int gz = z0; gz <= z1; gz++) {
            for (int gx = x0; gx <= x1; gx++) {
                int px = gx * coarse, pz = gz * coarse;
                long dx = px - x, dz = pz - z;
                if (dx * dx + dz * dz > r2) continue;
                Column c = column.at(px, pz);
                boolean water = isWater(c);
                boolean wet = water || c.ground < 62.5f;
                if ((water && c.cut) || (wet && !rule.wet()) || (wet ? 0.0f : c.toWater) < rule.dry()) return false;
                lo = Math.min(lo, c.ground);
                hi = Math.max(hi, c.ground);
                if (hi - lo > rule.spread() || c.slope > rule.steepest()) return false;
            }
        }
        return true;
    }

    /** Whether a surveyed site passes a kind's rule. */
    public static boolean passes(Site site, Rule rule) {
        return !site.stream
                && (rule.wet() || !site.wet)
                && site.toWater >= rule.dry()
                && site.spread <= rule.spread()
                && site.slope <= rule.slope()
                && site.steepest <= rule.steepest()
                && site.edge <= rule.edge();
    }

    /**
     * How good a passing site is (lower is better): level, gentle ground first; a little for a valley floor or a
     * terrace over a knoll or a ridge's top.
     */
    public static float score(Site site) {
        return site.spread + 12.0f * site.slope + 0.5f * Math.max(site.edge, 0.0f) + 0.25f * Math.max(-site.hollow, 0.0f);
    }

    /**
     * Whether the ground round block x z (a structure's centre) is a good site for a structure of {@code kind}, and
     * what the map says about it. The question another mod (Lost Realms Structures) can ask for its own structures, by
     * the nearest vanilla kind.
     */
    public static Judged judge(World world, Kind kind, int x, int z) {
        return judge(world::cachedColumn, kind, x, z);
    }

    public static Judged judge(Columns column, Kind kind, int x, int z) {
        Rule rule = kind.rule();
        Site site = survey(column, x, z, rule.radius());
        return new Judged(passes(site, rule) && ringPasses(column, x, z, rule), site);
    }

    /** Whether a rule's outer ring (if it has one) is clear round block x z. */
    static boolean ringPasses(Columns column, int x, int z, Rule rule) {
        if (rule.reach() <= rule.radius()) return true;
        Rule ring = rule.ring();
        return mayPass(column, x, z, ring) && passes(survey(column, x, z, ring.radius()), ring);
    }

    /** {@link #judge}'s answer alone. */
    public static boolean isGoodSite(World world, Kind kind, int x, int z) {
        return judge(world, kind, x, z).good();
    }

    public static boolean isGoodSite(Columns column, Kind kind, int x, int z) {
        return judge(column, kind, x, z).good();
    }

    /** Where a structure set's start goes in one placement cell (Rust's enum {@code Choice}). */
    public sealed interface Choice permits Choice.Keep, Choice.Move, Choice.Drop {
        /** Vanilla's chunk suits it. */
        record Keep() implements Choice {}

        /** That chunk doesn't, this one (chunk x z, in the same cell) does. */
        record Move(int x, int z) implements Choice {}

        /** No chunk near suits it: no start in this cell. */
        record Drop() implements Choice {}

        Keep KEEP = new Keep();
        Drop DROP = new Drop();
    }

    /** The block a structure started in chunk (cx, cz) is centred on, about: the chunk's middle. */
    public static int[] centre(int[] chunk) {
        return new int[] {chunk[0] * 16 + 8, chunk[1] * 16 + 8};
    }

    /**
     * Where the start of a structure of {@code kind} goes in its random-spread cell: vanilla's chunk {@code vanilla}
     * if it suits (or if it is in the sea, where vanilla's own biome check decides), else the best suitable chunk
     * within {@code rule.shift} of it (nearest first: the first ring holding any), every candidate kept to the cell's
     * own spread ({@code cell} its first chunk, {@code limit} = spacing - separation, so starts keep vanilla's
     * separation), else none.
     */
    public static Choice choose(World world, Kind kind, int[] cell, int limit, int[] vanilla) {
        return chooseBy(world::cachedColumn, kind.rule(), cell, limit, vanilla);
    }

    public static Choice choose(Columns column, Kind kind, int[] cell, int limit, int[] vanilla) {
        return chooseBy(column, kind.rule(), cell, limit, vanilla);
    }

    /** {@link #choose} by a rule of the caller's (the preview's measures try other rules). */
    public static Choice chooseBy(World world, Rule rule, int[] cell, int limit, int[] vanilla) {
        return chooseBy(world::cachedColumn, rule, cell, limit, vanilla);
    }

    /** The footprint alone (its score, NaN for failing); the outer ring, wider and dearer, is read only for the best. */
    private static float judgeAt(Columns column, Rule rule, int[] chunk) {
        int[] c = centre(chunk);
        if (!mayPass(column, c[0], c[1], rule)) return Float.NaN;
        Site site = survey(column, c[0], c[1], rule.radius());
        return passes(site, rule) ? score(site) : Float.NaN;
    }

    private static boolean ringClear(Columns column, Rule rule, int[] chunk) {
        int[] c = centre(chunk);
        return ringPasses(column, c[0], c[1], rule);
    }

    private record Passing(float score, int[] chunk) {}

    public static Choice chooseBy(Columns column, Rule rule, int[] cell, int limit, int[] vanilla) {
        if (!Float.isNaN(judgeAt(column, rule, vanilla)) && ringClear(column, rule, vanilla)) return Choice.KEEP;
        // vanilla's spot in the sea: its biome check turns the structure away there (no village in the ocean), so it
        // is left to vanilla, and no start is moved ashore where vanilla would have none
        int[] v = centre(vanilla);
        Column c = column.at(v[0], v[1]);
        if (c.ground < 62.5f && !isWater(c)) return Choice.KEEP;
        for (int ring = 1; ring <= rule.shift(); ring++) {
            List<Passing> passing = new ArrayList<>();
            for (int dz = -ring; dz <= ring; dz++) {
                for (int dx = -ring; dx <= ring; dx++) {
                    if (Math.abs(dx) != ring && Math.abs(dz) != ring) continue;
                    int[] at = {vanilla[0] + dx, vanilla[1] + dz};
                    int ox = at[0] - cell[0], oz = at[1] - cell[1];
                    if (!(ox >= 0 && ox < limit && oz >= 0 && oz < limit)) continue;
                    float s = judgeAt(column, rule, at);
                    if (!Float.isNaN(s)) passing.add(new Passing(s, at));
                }
            }
            // the best score whose outer ring is clear (a stable sort: of equal scores, the first found)
            passing.sort((a, b) -> Float.compare(a.score(), b.score()));
            for (Passing p : passing) {
                if (ringClear(column, rule, p.chunk())) return new Choice.Move(p.chunk()[0], p.chunk()[1]);
            }
        }
        return Choice.DROP;
    }

    /**
     * Vanilla's random-spread placement (RandomSpreadStructurePlacement.getPotentialStructureChunk, linear spread), for
     * the measures: the chunk the set {@code salt} with {@code spacing} and {@code separation} picks in cell (gx, gz).
     * The game uses its own; the check compares the two.
     */
    public static int[] potentialChunk(long seed, int salt, int spacing, int separation, int gx, int gz) {
        JavaRandom r = new JavaRandom((long) gx * 341873128712L + (long) gz * 132897987541L + seed + (long) salt);
        int limit = spacing - separation;
        int sx = r.nextInt(limit);
        int sz = r.nextInt(limit);
        return new int[] {gx * spacing + sx, gz * spacing + sz};
    }

    /** java.util.Random, as far as the placement needs it (kept as the Rust has it, rather than trusting the JDK's). */
    private static final class JavaRandom {
        private long state;

        JavaRandom(long seed) {
            state = (seed ^ 0x5DEECE66DL) & ((1L << 48) - 1);
        }

        int next(int bits) {
            state = (state * 0x5DEECE66DL + 0xBL) & ((1L << 48) - 1);
            return (int) (state >> (48 - bits));
        }

        int nextInt(int bound) {
            if ((bound & (bound - 1)) == 0) return (int) (((long) bound * (long) next(31)) >> 31);
            while (true) {
                int bits = next(31);
                int value = bits % bound;
                if (bits - value + (bound - 1) >= 0) return value;
            }
        }
    }

    /** One of vanilla's random-spread sets whose sites Ranges chooses (Rust's {@code SETS} tuples). */
    public record SpreadSet(Kind kind, int salt, int spacing, int separation) {}

    /** Vanilla's random-spread sets whose sites Ranges chooses: (kind, salt, spacing, separation), for the measures. */
    public static final SpreadSet[] SETS = {
        new SpreadSet(Kind.VILLAGE, 10387312, 34, 8),
        new SpreadSet(Kind.OUTPOST, 165745296, 32, 8),
        new SpreadSet(Kind.DESERT_PYRAMID, 14357617, 32, 8),
        new SpreadSet(Kind.IGLOO, 14357618, 32, 8),
        new SpreadSet(Kind.JUNGLE_TEMPLE, 14357619, 32, 8),
        new SpreadSet(Kind.SWAMP_HUT, 14357620, 32, 8),
        new SpreadSet(Kind.CAMP, 91231127, 37, 8),
    };
}
