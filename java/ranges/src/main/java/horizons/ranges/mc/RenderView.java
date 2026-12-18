package horizons.ranges.mc;

import java.awt.image.BufferedImage;
import java.io.IOException;
import java.nio.file.Path;
import javax.imageio.ImageIO;
import net.minecraft.core.BlockPos;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.tags.FluidTags;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.material.MapColor;

/**
 * A view from inside the world (Render's places of mode {@code view:YAW:PITCH}: {@code name,x,z,fov,y,view:yaw:pitch},
 * the eye at x y z, yaw in degrees as the game's (0 south, 90 west), pitch down positive): each pixel's ray walked block by
 * block through the real blocks to the first that isn't air, drawn in its map colour, shaded by the face it meets and
 * darkened with distance; water on the way tints it blue (falling water paler), lava glows. Lit evenly, as a lamp
 * would, not by the game's light: for seeing shapes, not mood. Writes {@code NAME.png}, 960 x 540.
 */
final class RenderView {
    private RenderView() {}

    static final int W = 960, H = 540;
    static final double FAR = 160.0;

    static void view(ServerLevel level, Render.Place p, Path dir) throws IOException {
        String[] f = p.mode().split(":");
        double yaw = Math.toRadians(Double.parseDouble(f[1])), pitch = Math.toRadians(Double.parseDouble(f[2]));
        double fov = Math.toRadians(p.size());
        double ex = p.x() + 0.5, ey = p.y() + 0.62, ez = p.z() + 0.5;
        // the game's look vector, and the screen's right and up
        double[] fw = {-Math.sin(yaw) * Math.cos(pitch), -Math.sin(pitch), Math.cos(yaw) * Math.cos(pitch)};
        double[] rt = {-Math.cos(yaw), 0.0, -Math.sin(yaw)};
        double[] up = {rt[1] * fw[2] - rt[2] * fw[1], rt[2] * fw[0] - rt[0] * fw[2], rt[0] * fw[1] - rt[1] * fw[0]};
        double t = Math.tan(fov / 2.0);
        BufferedImage img = new BufferedImage(W, H, BufferedImage.TYPE_INT_RGB);
        BlockPos.MutableBlockPos pos = new BlockPos.MutableBlockPos();
        for (int j = 0; j < H; j++)
            for (int i = 0; i < W; i++) {
                double sx = (2.0 * (i + 0.5) / W - 1.0) * t, sy = (1.0 - 2.0 * (j + 0.5) / H) * t * H / W;
                double dx = fw[0] + rt[0] * sx + up[0] * sy, dy = fw[1] + rt[1] * sx + up[1] * sy, dz = fw[2] + rt[2] * sx + up[2] * sy;
                double l = Math.sqrt(dx * dx + dy * dy + dz * dz);
                img.setRGB(i, j, ray(level, pos, ex, ey, ez, dx / l, dy / l, dz / l));
            }
        ImageIO.write(img, "png", dir.resolve(p.name() + ".png").toFile());
    }

    /** The colour a ray from e along d meets. */
    private static int ray(ServerLevel level, BlockPos.MutableBlockPos pos, double ex, double ey, double ez, double dx, double dy, double dz) {
        int x = (int) Math.floor(ex), y = (int) Math.floor(ey), z = (int) Math.floor(ez);
        int stepX = dx > 0 ? 1 : -1, stepY = dy > 0 ? 1 : -1, stepZ = dz > 0 ? 1 : -1;
        double tdx = Math.abs(1.0 / dx), tdy = Math.abs(1.0 / dy), tdz = Math.abs(1.0 / dz);
        double tx = (dx > 0 ? x + 1 - ex : ex - x) * tdx, ty = (dy > 0 ? y + 1 - ey : ey - y) * tdy, tz = (dz > 0 ? z + 1 - ez : ez - z) * tdz;
        double r = 0.0, g = 0.0, b = 0.0, left = 1.0, d = 0.0;
        int face = -1;
        while (d < FAR) {
            if (y < level.getMinY() || y >= level.getMaxY()) break;
            BlockState s = level.getChunk(x >> 4, z >> 4).getBlockState(pos.set(x, y, z));
            if (!s.isAir()) {
                if (s.getFluidState().is(FluidTags.WATER) && !s.isSolid()) {
                    // (water seen through: a tint each block, falling water paler)
                    boolean falling = !s.getFluidState().isSource();
                    int c = falling ? 0xB8D4F0 : 0x2858C0;
                    double a = falling ? 0.22 : 0.16;
                    double fog = Math.exp(-d / 70.0);
                    r += left * a * ((c >> 16) & 255) * fog;
                    g += left * a * ((c >> 8) & 255) * fog;
                    b += left * a * (c & 255) * fog;
                    left *= 1.0 - a;
                    if (left < 0.05) break;
                } else {
                    MapColor mc = s.getMapColor(level, pos);
                    int c = mc == null || mc == MapColor.NONE ? 0x707070 : mc.col;
                    boolean lava = s.getFluidState().is(FluidTags.LAVA);
                    double shade = lava ? 1.3 : face == 1 ? (dy < 0 ? 1.0 : 0.5) : face == 0 ? 0.8 : face == 2 ? 0.65 : 0.9;
                    double fog = lava ? 1.0 : Math.exp(-d / 70.0);
                    r += left * ((c >> 16) & 255) * shade * fog;
                    g += left * ((c >> 8) & 255) * shade * fog;
                    b += left * (c & 255) * shade * fog;
                    left = 0.0;
                    break;
                }
            }
            if (tx < ty && tx < tz) {
                x += stepX;
                d = tx;
                tx += tdx;
                face = 0;
            } else if (ty < tz) {
                y += stepY;
                d = ty;
                ty += tdy;
                face = 1;
            } else {
                z += stepZ;
                d = tz;
                tz += tdz;
                face = 2;
            }
        }
        if (left > 0.0) {
            // the sky (or the dark past FAR)
            int c = dy > -0.2 && d < FAR ? 0xA8C8EC : 0x080808;
            r += left * ((c >> 16) & 255);
            g += left * ((c >> 8) & 255);
            b += left * (c & 255);
        }
        return (int) Math.min(255, r) << 16 | (int) Math.min(255, g) << 8 | (int) Math.min(255, b);
    }
}
