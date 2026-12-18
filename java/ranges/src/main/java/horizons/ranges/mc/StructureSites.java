package horizons.ranges.mc;

import horizons.ranges.map.Sites;
import horizons.ranges.map.Sites.Choice;
import horizons.ranges.map.Sites.Kind;
import horizons.ranges.map.World;
import java.util.IdentityHashMap;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.locks.ReentrantLock;
import net.minecraft.core.Holder;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.LevelReader;
import net.minecraft.world.level.chunk.ChunkGenerator;
import net.minecraft.world.level.chunk.ChunkGeneratorStructureState;
import net.minecraft.world.level.levelgen.structure.StructureSet;
import net.minecraft.world.level.levelgen.structure.placement.RandomSpreadStructurePlacement;
import net.minecraft.world.level.levelgen.structure.placement.StructurePlacement;

/**
 * Vanilla's surface structures in a Ranges world: where their starts go (port of the engine glue
 * ranges/native/structure_sites.rs and hooks/structure_site.rs, branch {@code claude/ranges-structure-sites}).
 *
 * <p>Vanilla's random-spread placement picks one chunk in each cell of a structure set. For the sets {@link Sites}
 * knows (villages, pillager outposts, desert pyramids, jungle temples, igloos, swamp huts, abandoned camps) Ranges keeps
 * that chunk if the ground round it suits the structure, moves the start to a nearby chunk of the same cell that does,
 * or leaves the cell without one ({@link Sites#choose}). The structure itself is vanilla's, built whole from its own
 * data; the terrain is untouched.
 *
 * <p>The hooks (mixins in {@code horizons.ranges.mc.mixin}, config {@code ranges.mixins.json}):
 * <ul>
 *   <li>{@code ChunkGenerator.createState}: a state made by a {@link RangesChunkGenerator} is bound to it
 *       ({@link #bind}); every other state stays unbound, so a vanilla world never reaches the rest.</li>
 *   <li>{@code RandomSpreadStructurePlacement.isPlacementChunk}: generation's question, "is chunk x z this set's chunk
 *       in its cell?", answered from the cell's choice ({@link #isPlacementChunk}). Vanilla's frequency and exclusion
 *       zone checks then run as usual at the chunk the start takes, so an outpost keeps its distance from a village
 *       where Ranges put it.</li>
 *   <li>{@code ChunkGenerator.getNearestGeneratedStructure} (random spread, {@code /locate} and explorer maps): the
 *       chunk it looks at in each cell is the chosen one ({@link #locate}), so it finds the starts generation makes.</li>
 * </ul>
 *
 * <p>{@code RANGES_STRUCTURE_SITES=off} in the environment (or {@code -Dranges.structureSites=off}) leaves vanilla's
 * placement as it is.
 */
public final class StructureSites {
    private StructureSites() {}

    private static final boolean ON;

    static {
        String env = System.getenv("RANGES_STRUCTURE_SITES");
        String prop = System.getProperty("ranges.structureSites");
        ON = !"off".equals(env == null ? null : env.trim()) && !"off".equals(prop == null ? null : prop.trim());
    }

    /** Whether Ranges chooses the sites (on unless turned off, see the class comment). */
    public static boolean on() {
        return ON;
    }

    /** What a ChunkGeneratorStructureState carries (the duck the state's mixin adds). */
    public interface Bound {
        Binding ranges$sites();

        void ranges$sites(Binding binding);
    }

    /** A Ranges generator's state: the generator, and the kind of each of its random-spread placements. */
    public record Binding(RangesChunkGenerator generator, Map<StructurePlacement, Kind> kinds) {
        World world() {
            return generator.world();
        }
    }

    /**
     * Binds a structure state just made by {@code generator}: in a Ranges world only (by the generator's class), with
     * the kind of each random-spread set Ranges finds sites for, by the set's name. Called from ChunkGenerator.createState.
     */
    public static void bind(ChunkGenerator generator, ChunkGeneratorStructureState state) {
        if (!(generator instanceof RangesChunkGenerator ranges) || !(state instanceof Bound bound)) return;
        Map<StructurePlacement, Kind> kinds = new IdentityHashMap<>();
        for (Holder<StructureSet> set : state.possibleStructureSets()) {
            if (!(set.value().placement() instanceof RandomSpreadStructurePlacement placement)) continue;
            set.unwrapKey().ifPresent(key -> {
                Kind kind = Kind.ofSet(key.identifier().toString());
                if (kind != null) kinds.put(placement, kind);
            });
        }
        bound.ranges$sites(new Binding(ranges, kinds));
    }

    private static Binding binding(ChunkGeneratorStructureState state) {
        return state instanceof Bound b ? b.ranges$sites() : null;
    }

    // ---- the choices made ------------------------------------------------------------------------------------------

    /**
     * The choices made, by (seed, kind, cell): a cell is judged once (the placement is asked about the same chunks over
     * and over: every chunk generated asks each set, exclusion zones ask about whole squares). Each cell has its own
     * slot: the first thread to ask judges it, and the others asking at the same time wait for its answer.
     */
    private record Key(long seed, Kind kind, int cx, int cz) {}

    private static final class Slot {
        final ReentrantLock lock = new ReentrantLock();
        volatile Choice choice;
    }

    /** More than this many cells kept: all are forgotten (a cell asked about again is judged again). */
    private static final int CELLS = 1 << 18;
    private static final ConcurrentHashMap<Key, Slot> CHOICES = new ConcurrentHashMap<>();

    /** The choice already made for a cell, or null. */
    private static Choice known(long seed, Kind kind, int[] cell) {
        Slot slot = CHOICES.get(new Key(seed, kind, cell[0], cell[1]));
        return slot == null ? null : slot.choice;
    }

    /**
     * Where the start of a structure of {@code kind} goes in its cell (the cell's first chunk {@code cell}, {@code limit}
     * = spacing - separation, vanilla's own chunk {@code vanilla}): {@link Sites#choose}, judged once per cell. Null
     * where the map couldn't be read (a thread reading only, past the built tiles): vanilla's answer then, nothing kept.
     * {@code readOnly}: read only tiles already built, and never wait for another thread judging the same cell (the
     * server thread: never a tile built or waited for there).
     */
    static Choice choice(World world, Kind kind, int[] cell, int limit, int[] vanilla, boolean readOnly) {
        Key key = new Key(world.seed(), kind, cell[0], cell[1]);
        Slot slot = CHOICES.get(key);
        if (slot == null) {
            if (CHOICES.size() >= CELLS) CHOICES.clear();
            slot = CHOICES.computeIfAbsent(key, k -> new Slot());
        }
        Choice known = slot.choice;
        if (known != null) return known;
        // (the server thread never waits for another thread's judging, which may be building a tile)
        if (readOnly) {
            if (!slot.lock.tryLock()) return null;
        } else {
            slot.lock.lock();
        }
        try {
            if (slot.choice != null) return slot.choice;
            Choice[] chosen = new Choice[1];
            if (readOnly) {
                int[] c = Sites.centre(vanilla);
                if (!world.readIfBuilt(c[0], c[1], () -> chosen[0] = Sites.choose(world, kind, cell, limit, vanilla))) return null;
            } else {
                long missed = World.misses();
                chosen[0] = Sites.choose(world, kind, cell, limit, vanilla);
                // (left unjudged: the next thread to ask judges it again)
                if (World.misses() != missed) return null;
            }
            slot.choice = chosen[0];
            return chosen[0];
        } finally {
            slot.lock.unlock();
        }
    }

    /** The cell's first chunk for chunk x z of a set with this spacing. */
    private static int[] cell(int cx, int cz, int spacing) {
        return new int[] {Math.floorDiv(cx, spacing) * spacing, Math.floorDiv(cz, spacing) * spacing};
    }

    // ---- the hooks ---------------------------------------------------------------------------------------------------

    /**
     * RandomSpreadStructurePlacement.isPlacementChunk in a Ranges world: whether chunk x z is where this set's start
     * goes in its cell. Null for vanilla's own answer: a vanilla world, a set Ranges leaves alone, sites off, or the
     * map not read. A chunk further than the kind's shift from vanilla's is answered at once, without the map.
     */
    public static Boolean isPlacementChunk(ChunkGeneratorStructureState state, RandomSpreadStructurePlacement placement,
            int cx, int cz) {
        if (!ON) return null;
        Binding b = binding(state);
        if (b == null) return null;
        Kind kind = b.kinds().get(placement);
        if (kind == null) return null;
        World world = b.world();
        if (world == null) return null;
        ChunkPos spot = placement.getPotentialStructureChunk(state.getLevelSeed(), cx, cz);
        int shift = kind.rule().shift();
        if (Math.abs(cx - spot.x()) > shift || Math.abs(cz - spot.z()) > shift) return false;
        int spacing = placement.spacing();
        Choice choice = choice(world, kind, cell(cx, cz, spacing), spacing - placement.separation(),
                new int[] {spot.x(), spot.z()}, false);
        if (choice == null) return null;
        return switch (choice) {
            case Choice.Keep k -> cx == spot.x() && cz == spot.z();
            case Choice.Move m -> cx == m.x() && cz == m.z();
            case Choice.Drop d -> false;
        };
    }

    /**
     * The chunk {@code /locate} (ChunkGenerator.getNearestGeneratedStructure, random spread) looks at in a cell whose
     * vanilla chunk is {@code vanilla}: the chosen one where the start moved, vanilla's otherwise (a dropped cell: its
     * chunk holds no start, and the search goes on). It runs on the server thread, which never builds a map tile: a
     * cell not judged yet is judged here only if the map round it is built; else vanilla's chunk is looked at, and the
     * search finds the start there only if it was kept (it never reports a structure that isn't generated).
     */
    public static ChunkPos locate(LevelReader level, RandomSpreadStructurePlacement placement, ChunkPos vanilla) {
        if (!ON || !(level instanceof ServerLevel server)) return vanilla;
        Binding b = binding(server.getChunkSource().getGeneratorState());
        if (b == null) return vanilla;
        Kind kind = b.kinds().get(placement);
        World world = b.world();
        if (kind == null || world == null) return vanilla;
        int spacing = placement.spacing();
        int[] cell = cell(vanilla.x(), vanilla.z(), spacing);
        Choice choice = known(world.seed(), kind, cell);
        if (choice == null) {
            choice = choice(world, kind, cell, spacing - placement.separation(), new int[] {vanilla.x(), vanilla.z()}, true);
        }
        return choice instanceof Choice.Move m ? new ChunkPos(m.x(), m.z()) : vanilla;
    }

    // ---- for other mods ----------------------------------------------------------------------------------------------

    /**
     * For other mods (Lost Realms Structures): whether the ground round block x z is a good site for a structure of
     * {@code kind} in this generator's world, and what the map says about it ({@link Sites#judge}). Null in a vanilla
     * world or before the generator is bound. Reads (and may build) map tiles: a worldgen thread's question.
     */
    public static Sites.Judged judge(ChunkGenerator generator, Kind kind, int x, int z) {
        if (!(generator instanceof RangesChunkGenerator ranges)) return null;
        World world = ranges.world();
        return world == null ? null : Sites.judge(world, kind, x, z);
    }

    /** {@link #judge}'s answer alone; null in a vanilla world. */
    public static Boolean isGoodSite(ChunkGenerator generator, Kind kind, int x, int z) {
        Sites.Judged j = judge(generator, kind, x, z);
        return j == null ? null : j.good();
    }
}
