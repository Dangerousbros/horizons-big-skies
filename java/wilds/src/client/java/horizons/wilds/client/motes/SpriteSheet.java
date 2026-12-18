package horizons.wilds.client.motes;

import com.mojang.blaze3d.platform.NativeImage;
import com.mojang.blaze3d.systems.RenderSystem;
import com.mojang.renderpearl.api.GpuFormat;
import com.mojang.renderpearl.api.commands.CommandEncoder;
import com.mojang.renderpearl.api.device.GpuDevice;
import com.mojang.renderpearl.api.textures.GpuTexture;
import com.mojang.renderpearl.api.textures.GpuTextureView;
import horizons.wilds.motes.Sprites;
import java.io.InputStream;
import java.nio.ByteBuffer;
import java.util.Optional;
import net.minecraft.client.Minecraft;
import net.minecraft.resources.Identifier;
import net.minecraft.server.packs.resources.Resource;
import net.minecraft.server.packs.resources.ResourceManager;

/**
 * The motes' sprite sheet ({@link Sprites}) as a texture for the motes' pass: drawn in code, its leaf cells the game's
 * own leaf particles where the resources have them (so a resource pack's leaves fall too, as on Horizon), uploaded
 * once, and again after {@link #reload} (the resources reloaded). On the render thread.
 *
 * <p>Sample the hard cells nearest and the soft ones ({@link Sprites#SOFT_FROM} on, past the leaves' and the beach's
 * cells) linear, as motes.wgsl did.
 */
public final class SpriteSheet {
	private static GpuTexture texture;
	private static GpuTextureView view;

	private SpriteSheet() {
	}

	/** The sheet's texture view, made (and uploaded) the first time. */
	public static GpuTextureView view() {
		if (view == null) {
			upload(withGameLeaves(Minecraft.getInstance().getResourceManager()));
		}
		return view;
	}

	/** The resources reloaded: the sheet is made again at its next use (the leaves may have changed). */
	public static void reload() {
		if (view != null) {
			view.close();
			texture.close();
		}
		view = null;
		texture = null;
	}

	private static void upload(byte[] rgba) {
		GpuDevice device = RenderSystem.getDevice();
		texture = device.createTexture(() -> "Wilds motes", GpuTexture.USAGE_COPY_DST | GpuTexture.USAGE_TEXTURE_BINDING,
				GpuFormat.RGBA8_UNORM, Sprites.WIDTH, Sprites.HEIGHT, 1, 1);
		view = device.createTextureView(texture);
		ByteBuffer data = ByteBuffer.allocateDirect(rgba.length);
		data.put(rgba).flip();
		CommandEncoder encoder = device.createCommandEncoder();
		encoder.writeToTexture(texture, data, 0, 0, 0, 0, Sprites.WIDTH, Sprites.HEIGHT);
	}

	/** The sheet with the game's leaf particles (textures/particle/*.png) in the leaf cells where it has them. */
	static byte[] withGameLeaves(ResourceManager resources) {
		byte[] sheet = Sprites.sheet();
		byte[] leaves = Sprites.leafArt(name -> read(resources, Identifier.withDefaultNamespace("textures/" + name + ".png")));
		int stride = Sprites.Leaf.COUNT * Sprites.CELL;
		for (int y = 0; y < Sprites.CELL; y++) {
			System.arraycopy(leaves, y * stride * 4, sheet, (y * Sprites.WIDTH + Sprites.Leaf.FROM * Sprites.CELL) * 4, stride * 4);
		}
		return sheet;
	}

	private static Sprites.Texture read(ResourceManager resources, Identifier id) {
		Optional<Resource> found = resources.getResource(id);
		if (found.isEmpty()) {
			return null;
		}
		try (InputStream in = found.get().open(); NativeImage image = NativeImage.read(in)) {
			int w = image.getWidth(), h = image.getHeight();
			byte[] rgba = new byte[w * h * 4];
			for (int y = 0; y < h; y++) {
				for (int x = 0; x < w; x++) {
					int argb = image.getPixel(x, y);
					int i = (y * w + x) * 4;
					rgba[i] = (byte) (argb >> 16);
					rgba[i + 1] = (byte) (argb >> 8);
					rgba[i + 2] = (byte) argb;
					rgba[i + 3] = (byte) (argb >>> 24);
				}
			}
			return new Sprites.Texture(w, h, rgba);
		} catch (Exception e) {
			return null;
		}
	}
}
