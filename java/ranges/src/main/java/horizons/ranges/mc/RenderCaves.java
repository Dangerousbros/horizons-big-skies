package horizons.ranges.mc;

import horizons.ranges.map.World;
import horizons.ranges.map.caves.deep.Deep;
import horizons.ranges.map.caves.deep.River;
import java.awt.image.BufferedImage;
import java.io.IOException;
import java.nio.file.Path;
import java.util.BitSet;
import javax.imageio.ImageIO;
import net.minecraft.core.BlockPos;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.tags.FluidTags;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.levelgen.Heightmap;
import net.minecraft.world.level.material.MapColor;

/**
 * The cave renders (Render's {@code flood} places): how near the caves round a place come to a deep river. From the open
 * blocks (air, water, anything a player can pass) of a real server's chunks round the place, a flood walks out
 * six-way from the air over every deep river's water, up to LIMIT blocks, and stops at the open sky. Drawn as:
 *
 * <ul>
 *   <li>{@code NAME.png}, a plan: each column's nearest block to the river by that walk, coloured by the walk (blue
 *       near, through green and yellow, to red at LIMIT), the caves it doesn't reach in grey;
 *   <li>{@code NAME-side.png}, a section along x through the place's z, 9 blocks thick, coloured the same (the river's
 *       water blue), other caves grey, the rock in its own colour darkened, the sky pale;
 *   <li>{@code NAME-ways.png}, the passages of the river under the place's middle unrolled (see {@link #ways}).
 * </ul>
 *
 * The log gets the numbers: open blocks (and those over y 0) by the walk, the highest, and whether the sky is reached.
 */
final class RenderCaves {
    private RenderCaves() {}

    static final int Y0 = -60, Y1 = 220;

    static void flood(ServerLevel level, Render.Place p, Path dir) throws IOException {
        int n = p.size(), x0 = p.x() - n / 2, z0 = p.z() - n / 2, ny = Y1 - Y0;
        World world = World.of(level.getSeed());
        BitSet open = new BitSet(n * n * ny), water = new BitSet(n * n * ny);
        // (sky: the first height over the ground, leaves and all, that a column's flood doesn't enter)
        int[] sky = new int[n * n];
        BlockPos.MutableBlockPos pos = new BlockPos.MutableBlockPos();
        for (int j = 0; j < n; j++)
            for (int i = 0; i < n; i++) {
                int x = x0 + i, z = z0 + j;
                LevelChunk c = level.getChunk(x >> 4, z >> 4);
                int top = c.getHeight(Heightmap.Types.MOTION_BLOCKING_NO_LEAVES, x & 15, z & 15);
                sky[j * n + i] = top;
                for (int y = Y0; y < Math.min(top + 1, Y1); y++) {
                    BlockState s = c.getBlockState(pos.set(x, y, z));
                    boolean w = s.getFluidState().is(FluidTags.WATER);
                    boolean lava = s.getFluidState().is(FluidTags.LAVA);
                    if (lava || (!w && !s.isAir() && !s.getCollisionShape(level, pos).isEmpty())) continue;
                    int k = idx(n, i, j, y - Y0);
                    open.set(k);
                    if (w) water.set(k);
                }
            }
        // the seeds: the air over each deep river's water; the flood walks out from them, LIMIT blocks at most
        byte[] dist = new byte[n * n * ny];
        int[] queue = new int[1 << 23];
        int head = 0, tail = 0;
        for (int j = 0; j < n; j++)
            for (int i = 0; i < n; i++) {
                Deep.Channel ch = Deep.channel(world, x0 + i, z0 + j);
                if (ch == null) continue;
                int y = ch.level() + 1 - Y0;
                int k = idx(n, i, j, y);
                if (y >= 0 && y < ny && open.get(k) && dist[k] == 0) {
                    dist[k] = 1;
                    queue[tail++ & (queue.length - 1)] = k;
                }
            }
        long[] within = new long[LIMIT / 32 + 1], over0 = new long[LIMIT / 32 + 1];
        int maxY = Integer.MIN_VALUE, skyAt = -1;
        int[] d = {1, -1, n, -n, n * n, -n * n};
        while (head != tail) {
            int k = queue[head++ & (queue.length - 1)];
            int at = (dist[k] & 255) - 1;
            int y = k / (n * n), r = k % (n * n), j = r / n, i = r % n;
            within[at / 32]++;
            if (y + Y0 >= 0) over0[at / 32]++;
            maxY = Math.max(maxY, y + Y0);
            if (at >= LIMIT) continue;
            for (int q = 0; q < 6; q++) {
                if (q == 0 && i == n - 1 || q == 1 && i == 0 || q == 2 && j == n - 1 || q == 3 && j == 0) continue;
                if (q == 4 && y == ny - 1 || q == 5 && y == 0) continue;
                int m = k + d[q];
                if (!open.get(m) || dist[m] != 0) continue;
                // (not out over the ground: the open sky is reached, not flooded)
                int mi = m % (n * n);
                if ((m / (n * n)) + Y0 >= sky[mi]) {
                    if (skyAt < 0) skyAt = at + 1;
                    continue;
                }
                dist[m] = (byte) (at + 2);
                if (tail - head >= queue.length) throw new IllegalStateException("flood queue full");
                queue[tail++ & (queue.length - 1)] = m;
            }
        }
        // the caves over y 0 in the box (under the ground), for scale
        long under = 0;
        for (int j = 0; j < n; j++)
            for (int i = 0; i < n; i++)
                for (int y = -Y0; y < Math.min(sky[j * n + i] - Y0, ny); y++) if (open.get(idx(n, i, j, y))) under++;
        StringBuilder sb = new StringBuilder();
        long all = 0, up = 0;
        for (int b = 0; b < within.length; b++) {
            all += within[b];
            up += over0[b];
            sb.append(String.format(" <%d: %d (%d over y 0);", Math.min((b + 1) * 32, LIMIT + 1), all, up));
        }
        RangesMod.LOG.info("[mod ranges] render {}: open blocks within a walk of the deep river's water:{} highest y {}, sky {}; "
                + "{} open blocks over y 0 under the ground in the box", p.name(), sb, all == 0 ? "-" : maxY,
                skyAt < 0 ? "not reached" : "reached after " + skyAt + " blocks", under);
        // the plan: each column's nearest block to the river (by the walk), coloured by that distance
        BufferedImage plan = new BufferedImage(n, n, BufferedImage.TYPE_INT_RGB);
        for (int j = 0; j < n; j++)
            for (int i = 0; i < n; i++) {
                int best = Integer.MAX_VALUE, caves = 0;
                for (int y = 0; y < ny; y++) {
                    int k = idx(n, i, j, y);
                    if (dist[k] != 0) best = Math.min(best, (dist[k] & 255) - 1);
                    else if (open.get(k) && y + Y0 < sky[j * n + i] - 1 && y + Y0 <= 60) caves++;
                }
                int rgb;
                if (best != Integer.MAX_VALUE) rgb = ramp(best);
                else rgb = caves > 0 ? grey(0x30 + Math.min(caves, 24) * 3) : 0x101010;
                plan.setRGB(i, j, rgb);
            }
        ImageIO.write(plan, "png", dir.resolve(p.name() + ".png").toFile());
        // the section along x through z, 9 deep (the nearest block in the slab)
        int jz = p.z() - z0, t = 4, top = Y0;
        for (int i = 0; i < n; i++) top = Math.max(top, sky[jz * n + i] + 6);
        top = Math.min(top, Y1 - 1);
        int h = top - Y0;
        BufferedImage side = new BufferedImage(n, h, BufferedImage.TYPE_INT_RGB);
        for (int y = 0; y < h; y++)
            for (int i = 0; i < n; i++) {
                int rgb = -1;
                for (int dz = 0; dz <= t && rgb < 0; dz++)
                    for (int sgn = -1; sgn <= 1 && rgb < 0; sgn += 2) {
                        int j = jz + sgn * dz;
                        if (j < 0 || j >= n) continue;
                        int k = idx(n, i, j, y);
                        if (dist[k] != 0) {
                            int base = water.get(k) ? 0x3070FF : ramp((dist[k] & 255) - 1);
                            rgb = scale(base, 1.0 - 0.1 * dz);
                        }
                    }
                if (rgb < 0) {
                    int k = idx(n, i, jz, y), yy = y + Y0;
                    if (yy >= sky[jz * n + i]) rgb = 0xB8D8F0;
                    else if (water.get(k)) rgb = 0x203060;
                    else if (open.get(k)) rgb = 0x505050;
                    else {
                        BlockState s = level.getBlockState(pos.set(x0 + i, yy, p.z()));
                        MapColor c = s.getMapColor(level, pos);
                        rgb = scale(c == null || c == MapColor.NONE ? 0x606060 : c.col, 0.4);
                    }
                }
                side.setRGB(i, h - 1 - y, rgb);
            }
        ImageIO.write(side, "png", dir.resolve(p.name() + "-side.png").toFile());
        ways(level, world, p, dir, x0, z0, n, ny, open, water, dist, sky);
    }

    /**
     * {@code NAME-ways.png}: each of the passages (Ways) of the deep river under the place's middle, unrolled: a
     * section that follows the passage's course from 16 blocks inside the tunnel to its end, 7 blocks thick, one under
     * another, y -50 to 60. Coloured as the side view. (The course is the plan's, so a render with the ways off shows
     * the same sections as they were.)
     */
    private static void ways(ServerLevel level, World world, Render.Place p, Path dir, int x0, int z0, int n, int ny,
            BitSet open, BitSet water, byte[] dist, int[] sky) throws IOException {
        double[][][] paths = null;
        for (Deep s : Deep.sitesIn(world, p.x(), p.z(), p.x(), p.z()))
            if (s.plan instanceof River r && r.ways() != null) paths = r.ways().paths();
        if (paths == null || paths.length == 0) return;
        int lead = 16, ya = -50, yb = 60, h = yb - ya + 1, gap = 3, w = 0;
        for (double[][] q : paths) w = Math.max(w, q[0].length + lead);
        BufferedImage img = new BufferedImage(w, paths.length * (h + gap), BufferedImage.TYPE_INT_RGB);
        BlockPos.MutableBlockPos pos = new BlockPos.MutableBlockPos();
        for (int k = 0; k < paths.length; k++) {
            double[] px = paths[k][0], pz = paths[k][2];
            int m = px.length;
            for (int u = 0; u < m + lead; u++) {
                // the course's point and heading (back into the tunnel before its start)
                int i = Math.max(u - lead, 0), i2 = Math.min(i + 1, m - 1), i1 = i2 == i ? Math.max(i - 1, 0) : i;
                double dx = px[i2] - px[i1], dz = pz[i2] - pz[i1], l = Math.max(Math.hypot(dx, dz), 1e-9);
                dx /= l;
                dz /= l;
                double cx = px[i] + (u < lead ? (u - lead) * dx : 0.0), cz = pz[i] + (u < lead ? (u - lead) * dz : 0.0);
                for (int y = ya; y <= yb; y++) {
                    int rgb = -1;
                    for (int t = 0; t <= 3 && rgb < 0; t++)
                        for (int sgn = -1; sgn <= 1 && rgb < 0; sgn += 2) {
                            int bx = (int) Math.floor(cx - dz * t * sgn), bz = (int) Math.floor(cz + dx * t * sgn);
                            int i0 = bx - x0, j0 = bz - z0;
                            if (i0 < 0 || i0 >= n || j0 < 0 || j0 >= n) continue;
                            int kk = idx(n, i0, j0, y - Y0);
                            if (dist[kk] != 0) rgb = scale(water.get(kk) ? 0x3070FF : ramp((dist[kk] & 255) - 1), 1.0 - 0.1 * t);
                        }
                    if (rgb < 0) {
                        int bx = (int) Math.floor(cx), bz = (int) Math.floor(cz), i0 = bx - x0, j0 = bz - z0;
                        if (i0 < 0 || i0 >= n || j0 < 0 || j0 >= n) rgb = 0;
                        else {
                            int kk = idx(n, i0, j0, y - Y0);
                            if (y >= sky[j0 * n + i0]) rgb = 0xB8D8F0;
                            else if (water.get(kk)) rgb = 0x203060;
                            else if (open.get(kk)) rgb = 0x505050;
                            else {
                                BlockState s = level.getBlockState(pos.set(bx, y, bz));
                                MapColor c = s.getMapColor(level, pos);
                                rgb = scale(c == null || c == MapColor.NONE ? 0x606060 : c.col, 0.4);
                            }
                        }
                    }
                    img.setRGB(u, k * (h + gap) + (yb - y), rgb);
                }
            }
            // y 0 marked at the left edge
            for (int u = 0; u < 3; u++) img.setRGB(u, k * (h + gap) + yb, 0xFFFFFF);
        }
        ImageIO.write(img, "png", dir.resolve(p.name() + "-ways.png").toFile());
    }


    /** How far (blocks walked, six-way) the flood goes from the river's water. */
    static final int LIMIT = 250;

    private static int idx(int n, int i, int j, int y) {
        return (y * n + j) * n + i;
    }

    /** Blue at 0 blocks' walk, cyan, green, yellow, to red at LIMIT. */
    private static int ramp(int v) {
        double t = Math.max(0.0, Math.min(1.0, v / (double) LIMIT));
        double[][] stops = {{0.1, 0.2, 0.9}, {0.0, 0.8, 0.9}, {0.2, 0.85, 0.2}, {0.95, 0.9, 0.1}, {0.95, 0.15, 0.1}};
        double f = t * (stops.length - 1);
        int a = Math.min((int) f, stops.length - 2);
        double u = f - a;
        int r = (int) (255 * (stops[a][0] + (stops[a + 1][0] - stops[a][0]) * u));
        int g = (int) (255 * (stops[a][1] + (stops[a + 1][1] - stops[a][1]) * u));
        int b = (int) (255 * (stops[a][2] + (stops[a + 1][2] - stops[a][2]) * u));
        return r << 16 | g << 8 | b;
    }

    private static int grey(int v) {
        v = Math.min(v, 255);
        return v << 16 | v << 8 | v;
    }

    private static int scale(int rgb, double f) {
        int r = Math.min(255, (int) (((rgb >> 16) & 255) * f));
        int g = Math.min(255, (int) (((rgb >> 8) & 255) * f));
        int b = Math.min(255, (int) ((rgb & 255) * f));
        return r << 16 | g << 8 | b;
    }
}
