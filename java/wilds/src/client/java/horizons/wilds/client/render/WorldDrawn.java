package horizons.wilds.client.render;

import com.mojang.blaze3d.pipeline.RenderTarget;
import com.mojang.blaze3d.systems.RenderSystem;
import com.mojang.logging.LogUtils;
import com.mojang.renderpearl.api.commands.CommandEncoder;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.state.level.CameraRenderState;
import org.joml.Matrix4f;
import org.slf4j.Logger;

/**
 * Wilds' passes over the world's picture, once a frame, after the world is drawn and before the hand (render.rs's
 * {@code world_drawn}). Called from {@code GameRendererMixin}. Each pass keeps its own GPU objects; any failure
 * switches that pass off for the session with one log line, and the game draws on unchanged.
 */
public final class WorldDrawn {
	private static final Logger LOG = LogUtils.getLogger();
	/** Frames the passes ran (for the gametest). */
	private static long frames;
	private static boolean broken;

	private WorldDrawn() {
	}

	public static void frame(CameraRenderState camera, Matrix4f projection) {
		if (broken) {
			return;
		}
		Minecraft mc = Minecraft.getInstance();
		if (mc.level == null || !camera.initialized) {
			return;
		}
		RenderTarget main = mc.gameRenderer.mainRenderTarget();
		if (main.getColorTexture() == null || main.getDepthTexture() == null) {
			return;
		}
		try {
			View view = View.of(camera, projection, main.width, main.height);
			CommandEncoder encoder = RenderSystem.getDevice().createCommandEncoder();
			horizons.wilds.client.FrameStats.frame(System.nanoTime());
			// (lib.rs `frame`: the place moved on a frame, and what to draw handed to the renderer)
			horizons.wilds.client.WildsClient.frame(view);
			PassTimer.begin(encoder);
			try {
				Render.draw(encoder, main, view, Render.FRAME);
			} finally {
				DistantWater.endFrame();
			}
			PassTimer.end(encoder);
			frames++;
		} catch (Throwable t) {
			broken = true;
			LOG.error("Wilds: its passes over the world failed and are off for this session", t);
		}
	}

	public static long frames() {
		return frames;
	}

	public static boolean broken() {
		return broken;
	}

	/** Called on the render thread only. */
	static void assertRenderThread() {
		RenderSystem.assertOnRenderThread();
	}
}
