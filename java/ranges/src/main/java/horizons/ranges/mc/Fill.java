package horizons.ranges.mc;

import com.mojang.brigadier.exceptions.CommandSyntaxException;
import horizons.ranges.map.Arch;
import horizons.ranges.map.Column;
import horizons.ranges.map.Peaks;
import horizons.ranges.map.World;
import horizons.ranges.map.caves.Caves;
import horizons.ranges.map.caves.deep.Deep;
import java.util.ArrayList;
import java.util.EnumSet;
import java.util.List;
import java.util.concurrent.ConcurrentHashMap;
import net.minecraft.commands.arguments.blocks.BlockStateParser;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.tags.BlockTags;
import net.minecraft.world.level.StructureManager;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.chunk.ChunkAccess;
import net.minecraft.world.level.levelgen.Heightmap;
import net.minecraft.world.level.levelgen.structure.BoundingBox;
import net.minecraft.world.level.levelgen.structure.StructurePiece;
import net.minecraft.world.level.levelgen.structure.StructureStart;
import net.minecraft.world.level.levelgen.structure.structures.MineshaftStructure;

/**
 * A Ranges chunk's water made to agree with the map, as its terrain is generated (after vanilla's noise, aquifers,
 * surface and carvers): a port of terrain.rs {@code fill_proto}, {@code fill_proto_blocks}, {@code fill_caves},
 * {@code water_span} and {@code bed_block}, step for step.
 *
 * <ul>
 * <li>The ground near the water up to the map's height, where the density's 4-block lattice (or vanilla's caves and
 * carvers) left it under: the water then meets banks, beaches and a sea floor, not air.</li>
 * <li>The sea: water from its floor up to the sea's level, none of the lattice's ground over it; a stream: its channel
 * cut block by block, water from its bottom up to its level, air a couple of blocks over it, the dry ground beside made
 * up to its level.</li>
 * <li>Under all of it, SEAL solid blocks; the caves under the sea flooded and walled off in the columns beside.</li>
 * </ul>
 * Then the chunk's two worldgen heightmaps are made again from its blocks.
 */
public final class Fill {
    private Fill() {}

    static final double SHALLOW_SEA0 = 50.0, SHALLOW_SEA1 = 63.0;
    /** How deep the map's water fills at most, from its level down. */
    public static final int DEEPEST = 64;
    /** How many blocks over a stream's water are cleared. */
    static final int CLEAR_OVER = 2;
    /** How far under a stream's water the dry ground beside it may lie and still be made up to it (blocks). */
    static final int BANK_FILL = 2;
    /** How far from the map's water (blocks) the ground is made up to the map's height. */
    static final int NEAR_WATER = 3;
    /** And on the coast: within this far of the sea (blocks). */
    static final float COAST = 32.0f;
    /** How deep a gap under the map's height is made up on dry ground, and under water. */
    static final int FILL_DRY = 16, FILL_WET = 48;
    /** How many blocks under every water's floor are kept solid. */
    static final int SEAL = 6;
    /** How far the lattice's ground may stand over the map's, by a stream, and be cut down to it. */
    static final int OVERSHOOT = 8;
    /** A bank beside a stream the map has under this far over the water's surface is a block over it. */
    static final float LOW_BANK = 2.0f;

    private static final BlockState AIR = Blocks.AIR.defaultBlockState(), WATER = Blocks.WATER.defaultBlockState(),
            STONE = Blocks.STONE.defaultBlockState(), DIRT = Blocks.DIRT.defaultBlockState(),
            LAVA = Blocks.LAVA.defaultBlockState(), BASALT = Blocks.BASALT.defaultBlockState();

    /** The water a map column holds: {top, bottom} (the highest and lowest y of its blocks of water), or null where dry. */
    public static int[] waterSpan(Column c) {
        if (c.water <= Column.DRY || c.water <= c.bottom) {
            // shallow sea: vanilla's aquifers take the sea's level only where the surface lies 8 or more under it
            double ground = c.ground;
            if (ground < SHALLOW_SEA1 && ground >= SHALLOW_SEA0) {
                int top = (int) SHALLOW_SEA1 - 1, bottom = (int) Math.floor(ground) + 1;
                return bottom <= top ? new int[] {top, bottom} : null;
            }
            return null;
        }
        int top = (int) Math.ceil(c.water) - 1;
        int bottom = Math.max((int) Math.floor(c.bottom), top - DEEPEST);
        return bottom <= top ? new int[] {top, bottom} : null;
    }

    /** The block of a stream's bed ({@code Column.bed}), null for the ground's own. */
    static String bedBlock(int bed) {
        if (bed == World.GRAVEL) return "minecraft:gravel";
        if (bed == World.SAND) return "minecraft:sand";
        if (bed == World.CLAY) return "minecraft:clay";
        if (bed == World.MUD) return "minecraft:mud";
        if (bed == World.DIRT) return "minecraft:dirt";
        if (bed == World.COARSE_DIRT) return "minecraft:coarse_dirt";
        return null;
    }

    private static final ConcurrentHashMap<String, BlockState> STATES = new ConcurrentHashMap<>();

    /** A block state from {@code name[prop=value,...]} (air for an unknown name, said once). */
    public static BlockState state(String text) {
        BlockState s = STATES.get(text);
        if (s != null) return s;
        try {
            s = BlockStateParser.parseForBlock(BuiltInRegistries.BLOCK, text, false).blockState();
        } catch (CommandSyntaxException e) {
            World.warnOnce("ranges: unknown block " + text);
            s = AIR;
        }
        STATES.put(text, s);
        return s;
    }

    /** Heightmap's MOTION_BLOCKING test, less fluids: the Rust {@code blocks_motion_in_heightmap() && !has_fluid()}. */
    private static boolean solid(BlockState s) {
        return s.is(BlockTags.BLOCKS_MOTION_IN_HEIGHTMAP) && s.getFluidState().isEmpty();
    }

    private static boolean fluid(BlockState s) {
        return !s.getFluidState().isEmpty();
    }

    /** The chunk's blocks, read and set (a reusable position). */
    private static final class Blocks2 {
        final ChunkAccess chunk;
        final BlockPos.MutableBlockPos pos = new BlockPos.MutableBlockPos();

        Blocks2(ChunkAccess chunk) {
            this.chunk = chunk;
        }

        BlockState get(int x, int y, int z) {
            return chunk.getBlockState(pos.set(x, y, z));
        }

        void set(int x, int y, int z, BlockState s) {
            chunk.setBlockState(pos.set(x, y, z), s, 0);
        }

        void mark(int x, int y, int z) {
            chunk.markPosForPostProcessing(pos.set(x, y, z));
        }
    }

    /** The fill of a Ranges overworld chunk (terrain.rs {@code fill_proto}). */
    public static void fillProto(World world, ChunkAccess chunk, StructureManager structures) {
        fillProtoBlocks(world, chunk, structures);
        Heightmap.primeHeightmaps(chunk, EnumSet.of(Heightmap.Types.WORLD_SURFACE_WG, Heightmap.Types.OCEAN_FLOOR_WG));
    }

    private record Near(Column c, int[] span) {}

    private static void fillProtoBlocks(World world, ChunkAccess chunk, StructureManager structures) {
        Blocks2 b = new Blocks2(chunk);
        int x0 = chunk.getPos().getMinBlockX(), z0 = chunk.getPos().getMinBlockZ();
        int minY = chunk.getMinY(), maxY = chunk.getMinY() + chunk.getHeight() - 1;
        // the caves (both tiers), first: the crater and the water below still seal what lies under them
        fillCaves(world, chunk, structures, b, x0, z0, minY, maxY);
        // a volcano's crater cut block-exact (Peaks.craterColumn)
        boolean craterNear = false;
        for (int[] d : new int[][] {{0, 0}, {15, 0}, {0, 15}, {15, 15}, {8, 8}}) {
            Column c = world.cachedColumn(x0 + d[0], z0 + d[1]);
            if (c.peak == 2 && c.volcano.t() < 0.35f) craterNear = true;
        }
        if (craterNear) {
            for (int dz = 0; dz < 16; dz++)
                for (int dx = 0; dx < 16; dx++) {
                    int x = x0 + dx, z = z0 + dz;
                    Peaks.CraterColumn cc = Peaks.craterColumn(world, x, z);
                    if (cc == null) continue;
                    BlockState top = state(cc.top()), under = state(cc.under());
                    BlockState base = BASALT;
                    int floor = Math.clamp(cc.floor(), minY + Peaks.CraterColumn.SEAL, maxY - 1);
                    for (int y = floor - Peaks.CraterColumn.SEAL; y < floor - Peaks.CraterColumn.DEPTH; y++)
                        if (b.get(x, y, z).isAir()) b.set(x, y, z, base);
                    for (int y = floor - Peaks.CraterColumn.DEPTH; y < floor; y++) b.set(x, y, z, under);
                    b.set(x, floor, z, top);
                    int y = floor + 1;
                    if (cc.lavaTop() != null)
                        while (y <= Math.min(cc.lavaTop(), maxY)) b.set(x, y++, z, LAVA);
                    while (y <= Math.min(cc.clearTo(), maxY)) b.set(x, y++, z, AIR);
                }
        }
        // the map round the chunk (a ring NEAR_WATER wider): each column and its water
        final int R = NEAR_WATER, N = 16 + 2 * R;
        Near[] cols = new Near[N * N];
        boolean any = false;
        for (int j = 0; j < N; j++)
            for (int i = 0; i < N; i++) {
                Column c = world.cachedColumn(x0 + i - R, z0 + j - R);
                int[] span = waterSpan(c);
                any |= span != null || c.toSea < COAST || c.ground < 63.0f;
                cols[j * N + i] = new Near(c, span);
            }
        if (!any) return;
        for (int dz = 0; dz < 16; dz++)
            for (int dx = 0; dx < 16; dx++) column(world, b, cols, N, R, dx, dz, x0 + dx, z0 + dz, minY, maxY);
    }

    private static boolean isSea(Column c) {
        return (c.water <= Column.DRY || c.water <= c.bottom) && c.ground < 63.0f;
    }

    private static boolean streamWater(Column n) {
        return n.water > Column.DRY && n.water > n.bottom;
    }

    private static int runOver(Blocks2 b, int x, int y, int z, int most, int maxY) {
        int n = 0;
        for (int k = 1; k <= most + 1; k++) {
            if (y + k <= maxY && solid(b.get(x, y + k, z))) n++;
            else break;
        }
        return n <= most ? n : 0;
    }

    private static void column(World world, Blocks2 b, Near[] cols, int N, int R, int dx, int dz, int x, int z, int minY,
            int maxY) {
        int i = dx + R, j = dz + R;
        Near here = cols[j * N + i];
        Column c = here.c;
        int[] span = here.span;
        // an inner corner of a stream's water (water at one level on two sides at right angles, a stream's on one)
        if (span == null && !(c.hollowLo < c.hollowHi)) {
            Object[] ax = lower(side(cols, N, i - 1, j), side(cols, N, i + 1, j));
            Object[] az = lower(side(cols, N, i, j - 1), side(cols, N, i, j + 1));
            if (ax != null && az != null) {
                int[] a = (int[]) ax[0], bb = (int[]) az[0];
                if (((Boolean) ax[1] || (Boolean) az[1]) && a[0] == bb[0]) span = a[1] >= bb[1] ? a : bb;
            }
        }
        boolean sea = isSea(c);
        boolean wet = span != null || sea;
        boolean hollow = c.hollowLo < c.hollowHi;
        int target = Math.clamp(span == null ? (int) Math.ceil(c.ground) - 1 : span[1] - 1, minY + 1, maxY);
        boolean nearWet = false;
        for (int jj = j - R; jj <= j + R && !nearWet; jj++)
            for (int ii = i - R; ii <= i + R; ii++)
                if (cols[jj * N + ii].span != null) {
                    nearWet = true;
                    break;
                }
        boolean nearStream = false;
        for (int jj = j - 2; jj <= j + 2 && !nearStream; jj++)
            for (int ii = i - 2; ii <= i + 2; ii++) {
                Near n = cols[jj * N + ii];
                if (n.span != null && streamWater(n.c)) {
                    nearStream = true;
                    break;
                }
            }
        // a low bank right beside a stream's water stands a block over the water
        int streamBeside = Integer.MIN_VALUE;
        for (int[] d : new int[][] {{0, -1}, {0, 1}, {-1, 0}, {1, 0}}) {
            Near n = cols[(j + d[1]) * N + i + d[0]];
            if (n.span != null && streamWater(n.c)) streamBeside = Math.max(streamBeside, n.span[0]);
        }
        if (streamBeside != Integer.MIN_VALUE && !wet && c.ground < (float) (streamBeside + 1) + LOW_BANK)
            target = Math.min(target, streamBeside + 1);
        boolean arch = nearStream && Arch.near(world, x, z) != null;
        // 1. the ground made up to the map's height with its own blocks
        if ((nearWet || sea || c.toSea < COAST) && !hollow) {
            boolean besideWater = false;
            for (int jj = j - 1; jj <= j + 1; jj++)
                for (int ii = i - 1; ii <= i + 1; ii++) besideWater |= cols[jj * N + ii].span != null;
            int deepest = wet || besideWater ? FILL_WET : FILL_DRY;
            int found = Integer.MIN_VALUE;
            for (int y = target; y >= target - deepest; y--)
                if (y > minY && solid(b.get(x, y, z))) {
                    found = y;
                    break;
                }
            if (found == Integer.MIN_VALUE && (wet || besideWater) && target - SEAL > minY) found = target - SEAL;
            if (found != Integer.MIN_VALUE && found < target) {
                int ys = found;
                BlockState topS = solid(b.get(x, ys, z)) ? b.get(x, ys, z) : STONE;
                BlockState sub = solid(b.get(x, ys - 1, z)) ? b.get(x, ys - 1, z) : DIRT;
                for (int y = ys; y < target; y++) b.set(x, y, z, sub);
                boolean dryTop = !wet || (span == null && target >= 62);
                b.set(x, target, z, dryTop ? topS : sub);
            }
        }
        // 1b. beside a stream, the lattice's ground standing over the map's cut down to it, its top block kept on top
        if (nearStream && !arch && !wet && !hollow && solid(b.get(x, target, z))) {
            int n = runOver(b, x, target, z, OVERSHOOT, maxY);
            if (n > 0) {
                BlockState top = b.get(x, target + n, z);
                for (int y = target + 1; y <= target + n; y++) b.set(x, y, z, AIR);
                b.set(x, target, z, top);
            }
        }
        // 2. the sea: water from its floor up to its level, and none of the lattice's ground over it
        if (sea && !hollow) {
            for (int y = target + 1; y <= Math.min(62, maxY); y++)
                if (!fluid(b.get(x, y, z))) b.set(x, y, z, WATER);
            int y = 63;
            while (y <= Math.min(63 + 12, maxY) && solid(b.get(x, y, z))) b.set(x, y++, z, AIR);
        }
        if (span != null) {
            // 3. a stream's (or the shallow sea's) water, its bed under it, air over it
            int top = span[0], bottom = span[1];
            int under = bottom - 1;
            if (under >= minY && under <= maxY && b.get(x, under, z).is(BlockTags.BLOCKS_MOTION_IN_HEIGHTMAP)) {
                String bed = bedBlock(c.bed);
                if (bed != null) b.set(x, under, z, state(bed));
            }
            boolean topPlaced = false;
            for (int y = Math.min(top, maxY); y >= Math.max(bottom, minY); y--) {
                b.set(x, y, z, WATER);
                topPlaced |= y == top;
            }
            int over = sea || arch ? 0 : runOver(b, x, top, z, OVERSHOOT, maxY);
            for (int y = top + 1; y <= Math.min(top + Math.max(CLEAR_OVER, over), maxY); y++) {
                BlockState s = b.get(x, y, z);
                if (!s.isAir() && !fluid(s)) b.set(x, y, z, AIR);
            }
            boolean lowerNear = false;
            for (int[] d : new int[][] {{0, -1}, {0, 1}, {-1, 0}, {1, 0}}) {
                int[] s = cols[(j + d[1]) * N + i + d[0]].span;
                lowerNear |= s == null || s[0] < top;
            }
            if (topPlaced && lowerNear) b.mark(x, top, z);
        } else {
            // 4. dry ground beside a stream: up to the highest water beside it, where it's still a block or two under
            int level = Integer.MIN_VALUE;
            for (int[] d : new int[][] {{0, -1}, {0, 1}, {-1, 0}, {1, 0}}) {
                int[] s = cols[(j + d[1]) * N + i + d[0]].span;
                if (s != null) level = Math.max(level, s[0]);
            }
            if (level != Integer.MIN_VALUE && !hollow && !sea) {
                for (int y = Math.min(level, maxY); y >= Math.max(level - BANK_FILL, minY); y--) {
                    BlockState block = b.get(x, y, z);
                    if (fluid(block)) break;
                    if (block.is(BlockTags.BLOCKS_MOTION_IN_HEIGHTMAP)) {
                        for (int up = y + 1; up <= Math.min(level, maxY); up++) b.set(x, up, z, block);
                        break;
                    }
                }
            }
        }
        // 5. under the water, SEAL solid blocks under its floor
        if (wet && !hollow) {
            int floorTop = Math.min(span == null ? 62 : span[1] - 1, maxY);
            int f = Integer.MIN_VALUE;
            for (int y = floorTop; y >= floorTop - FILL_WET; y--)
                if (y > minY && solid(b.get(x, y, z))) {
                    f = y;
                    break;
                }
            if (f != Integer.MIN_VALUE) {
                for (int y = Math.max(f - SEAL, minY + 1); y < f; y++) {
                    BlockState s = b.get(x, y, z);
                    if (!solid(s) && !fluid(s)) b.set(x, y, z, STONE);
                }
                // 6. the caves under the sea flooded, as vanilla's aquifers flood them under deep sea
                if (sea)
                    for (int y = minY + 1; y < f - SEAL; y++)
                        if (b.get(x, y, z).isAir()) b.set(x, y, z, WATER);
            }
        }
        // 7. beside the sea, the dry caves under the sea's level walled off; a sea cave's floor takes the sea's water
        boolean besideSea = false;
        for (int jj = j - 1; jj <= j + 1; jj++)
            for (int ii = i - 1; ii <= i + 1; ii++) besideSea |= isSea(cols[jj * N + ii].c);
        if (!sea && besideSea) {
            for (int y = minY + 1; y <= Math.min(62, maxY); y++)
                if (b.get(x, y, z).isAir()) {
                    boolean intoHollow = hollow && (float) y >= (float) Math.floor(c.hollowLo) && (float) y < c.hollowHi;
                    b.set(x, y, z, intoHollow ? WATER : STONE);
                }
        }
    }

    /** A side's water: {span, whether it's a stream's}, or null. */
    private static Object[] side(Near[] cols, int N, int ii, int jj) {
        Near n = cols[jj * N + ii];
        return n.span == null ? null : new Object[] {n.span, streamWater(n.c)};
    }

    private static Object[] lower(Object[] a, Object[] b) {
        if (a != null && b != null) return ((int[]) a[0])[0] <= ((int[]) b[0])[0] ? a : b;
        return a != null ? a : b;
    }

    /** The caves' blocks in a chunk (Caves.fillChunk), through the chunk's own blocks, structures kept out. */
    private static void fillCaves(World world, ChunkAccess chunk, StructureManager structures, Blocks2 b, int x0, int z0,
            int minY, int maxY) {
        List<StructureStart> starts = structures == null ? List.of()
                : structures.startsForStructure(chunk.getPos().x(), chunk.getPos().z(), s -> true);
        int[] boxes = new int[starts.size() * 6];
        List<int[]> pieces = new ArrayList<>();
        int k = 0;
        for (StructureStart s : starts) {
            BoundingBox bb = s.getBoundingBox();
            boxes[k++] = bb.minX();
            boxes[k++] = bb.minY();
            boxes[k++] = bb.minZ();
            boxes[k++] = bb.maxX();
            boxes[k++] = bb.maxY();
            boxes[k++] = bb.maxZ();
            for (StructurePiece p : s.getPieces()) {
                BoundingBox pb = p.getBoundingBox();
                int m = 8;
                if (pb.maxX() >= x0 - m && pb.minX() <= x0 + 15 + m && pb.maxZ() >= z0 - m && pb.minZ() <= z0 + 15 + m)
                    // (a 7th value marks a mineshaft's piece: the rivers' ways cut through those, as vanilla's caves do)
                    pieces.add(new int[] {pb.minX(), pb.minY(), pb.minZ(), pb.maxX(), pb.maxY(), pb.maxZ(),
                            s.getStructure() instanceof MineshaftStructure ? 1 : 0});
            }
        }
        java.util.IdentityHashMap<BlockState, Caves.Cell> cells = new java.util.IdentityHashMap<>();
        Caves.Look look = (x, y, z) -> cells.computeIfAbsent(b.get(x, y, z),
                s -> Caves.cell(BuiltInRegistries.BLOCK.getKey(s.getBlock()).toString()));
        Caves.Set set = (x, y, z, d) -> b.set(x, y, z, state(d));
        Caves.Pour pour = b::mark;
        Caves.Chunk c = new Caves.Chunk(x0, z0, minY, maxY, look, set, pour, boxes);
        Deep.withPieces(pieces.toArray(new int[0][]), () -> {
            Caves.fillChunk(world, c);
            return null;
        });
    }
}
