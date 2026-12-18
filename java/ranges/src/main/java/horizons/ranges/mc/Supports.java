package horizons.ranges.mc;

import java.util.ArrayDeque;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.world.level.EmptyBlockGetter;
import net.minecraft.world.level.WorldGenLevel;
import net.minecraft.world.level.block.LiquidBlock;
import net.minecraft.world.level.block.ScaffoldingBlock;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.chunk.ChunkAccess;
import net.minecraft.world.level.chunk.LevelChunkSection;
import net.minecraft.world.level.chunk.status.ChunkStatus;

/**
 * Nothing that needs holding up is left without it: a chunk's last decoration step (with the geothermal patches, the
 * last of Ranges' features) goes over the chunk's own blocks and takes away every plant or attached block whose own
 * {@code canSurvive} says it can't stay where it is (grass over a hole, a dead bush on sandstone, a vine on air), the
 * blocks that hung from it after it. A plant in water leaves its water.
 *
 * <p>Why it is needed: Ranges' caves are cut and lined in several passes that each read the blocks as they were, and
 * vanilla's carvers and caves run before the caves' fill. The oasis's lawn is laid only on rock, so a vanilla tunnel
 * under it left a tuft of grass over air (James's RC2 note at 2418 54 2040); the restyle turns a floor under a plant to
 * sandstone (planned before the plant is set); the desert's support sets sand over a hole in sandstone under its dead
 * bushes; and so on (docs/java-ranges.md). The pass is the one place that sees the finished blocks. It only takes away,
 * never opens the ground.
 */
public final class Supports {
    private Supports() {}

    /** Whether the sweep runs (off with the oasis floor's seal: the system property {@code ranges.supports=off}). */
    public static final boolean ON = horizons.ranges.map.caves.upper.Desert.SEAL_FLOOR;

    private static final Map<BlockState, Boolean> MAY_FAIL = new ConcurrentHashMap<>();

    /**
     * Whether a block may need something to hold it up (worth asking its {@code canSurvive}): not air, not a fluid,
     * not a full block, not scaffolding.
     */
    public static boolean mayFail(BlockState s) {
        Boolean b = MAY_FAIL.get(s);
        if (b != null) return b;
        // (not scaffolding: its canSurvive looks up to 7 blocks away, past the write radius; worldgen never sets it)
        b = !s.isAir() && !(s.getBlock() instanceof LiquidBlock) && !(s.getBlock() instanceof ScaffoldingBlock)
                && !s.isCollisionShapeFullBlock(EmptyBlockGetter.INSTANCE, BlockPos.ZERO);
        MAY_FAIL.put(s, b);
        return b;
    }

    /** Whether the block at pos is one that can't stay there. */
    public static boolean unsupported(WorldGenLevel level, BlockState s, BlockPos pos) {
        return mayFail(s) && !s.canSurvive(level, pos);
    }

    private static final Direction[] ALL = Direction.values();

    /**
     * The sweep at the end of chunk cx cz's decoration: the chunk itself, and each neighbour already decorated (its
     * features done). A chunk's features write into its neighbours too (a tree's crown, a mineshaft's corridor, a
     * boulder), after a neighbour decorated first has swept itself: a vine left on a leaf taken away, lichen on a
     * block a mineshaft made a cobweb. A neighbour not yet decorated sweeps itself at its own end.
     *
     * <p>Kept to vanilla's write radius: a chunk's decoration may read and write only the 3 x 3 of chunks round it
     * (26.4's WorldGenRegion logs "Detected unsafe terrain read" for a read two chunks off, and refuses a write there).
     * A block's {@code canSurvive} looks one block round it, so the sweep asks it only of blocks at least one block in
     * from the 3 x 3's edge ({@link #inner}): the whole of the chunk itself, and a neighbour but for its outer column of
     * blocks, away from the chunk. That column is swept by the chunk beside it on that side (the one whose writes could
     * have taken its support), at its own decoration, or by the neighbour itself. The sweep goes over all those blocks in
     * one queue, so what one chunk's removal unsupports in another is found whichever came first.
     */
    public static int sweepAround(WorldGenLevel level, int cx, int cz) {
        // which of the 3 x 3 are swept: the chunk, and its neighbours already decorated
        boolean[] on = new boolean[9];
        ArrayDeque<BlockPos> queue = new ArrayDeque<>();
        for (int dz = -1; dz <= 1; dz++)
            for (int dx = -1; dx <= 1; dx++) {
                boolean centre = dx == 0 && dz == 0;
                if (!centre && !level.hasChunk(cx + dx, cz + dz)) continue;
                ChunkAccess c = level.getChunk(cx + dx, cz + dz);
                if (!centre && !c.getPersistedStatus().isOrAfter(ChunkStatus.FEATURES)) continue;
                on[(dz + 1) * 3 + dx + 1] = true;
                collect(level, c, cx, cz, queue);
            }
        int taken = 0;
        while (!queue.isEmpty()) {
            BlockPos at = queue.poll();
            BlockState s = level.getBlockState(at);
            if (!mayFail(s) || s.canSurvive(level, at)) continue;
            // (a plant in water leaves its water; anything else, air)
            BlockState to = s.getFluidState().createLegacyBlock();
            level.setBlock(at, to, 2);
            if (!to.isAir()) level.getChunk(at).markPosForPostProcessing(at);
            taken++;
            // what it held: the blocks round it, in the swept chunks and in from the 3 x 3's edge
            for (Direction d : ALL) {
                BlockPos n = at.relative(d);
                if (!inner(cx, cz, n.getX(), n.getZ()) || level.isOutsideBuildHeight(n.getY())) continue;
                if (!on[((n.getZ() >> 4) - cz + 1) * 3 + (n.getX() >> 4) - cx + 1]) continue;
                BlockState ns = level.getBlockState(n);
                if (mayFail(ns) && !ns.canSurvive(level, n)) queue.add(n);
            }
        }
        return taken;
    }

    /**
     * Whether block x z lies at least one block in from the edge of the 3 x 3 of chunks round cx cz: its
     * {@code canSurvive}, looking one block round it, stays in the 3 x 3.
     */
    static boolean inner(int cx, int cz, int x, int z) {
        int x0 = ((cx - 1) << 4) + 1, x1 = ((cx + 2) << 4) - 2, z0 = ((cz - 1) << 4) + 1, z1 = ((cz + 2) << 4) - 2;
        return x >= x0 && x <= x1 && z >= z0 && z <= z1;
    }

    /** The chunk's unsupported blocks, in from the edge of the 3 x 3 round cx cz, onto the queue. */
    private static void collect(WorldGenLevel level, ChunkAccess chunk, int cx, int cz, ArrayDeque<BlockPos> queue) {
        int x0 = chunk.getPos().getMinBlockX(), z0 = chunk.getPos().getMinBlockZ();
        LevelChunkSection[] sections = chunk.getSections();
        BlockPos.MutableBlockPos p = new BlockPos.MutableBlockPos();
        for (int i = 0; i < sections.length; i++) {
            LevelChunkSection sec = sections[i];
            if (sec == null || sec.hasOnlyAir() || !sec.maybeHas(Supports::mayFail)) continue;
            int y0 = chunk.getSectionYFromSectionIndex(i) << 4;
            for (int ly = 0; ly < 16; ly++)
                for (int lz = 0; lz < 16; lz++)
                    for (int lx = 0; lx < 16; lx++) {
                        BlockState s = sec.getBlockState(lx, ly, lz);
                        if (!mayFail(s) || !inner(cx, cz, x0 + lx, z0 + lz)) continue;
                        p.set(x0 + lx, y0 + ly, z0 + lz);
                        if (!s.canSurvive(level, p)) queue.add(p.immutable());
                    }
        }
    }
}
