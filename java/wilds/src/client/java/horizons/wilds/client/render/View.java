package horizons.wilds.client.render;

import net.minecraft.client.renderer.state.level.CameraRenderState;
import org.joml.Matrix4f;

/**
 * The view the world was drawn with this frame: the camera's place, and the matrix from a place relative to the
 * camera to the screen (the level's projection, view bob included, times the camera's turn), and its inverse.
 * render.rs's {@code Globals.view_proj} and {@code inv_view_proj}.
 */
public record View(double x, double y, double z, Matrix4f viewProj, Matrix4f invViewProj, int width, int height,
		float yaw, float pitch) {
	static View of(CameraRenderState camera, Matrix4f projection, int width, int height) {
		Matrix4f vp = new Matrix4f(projection).mul(camera.viewRotationMatrix);
		Matrix4f inv = new Matrix4f(vp).invert();
		return new View(camera.pos.x, camera.pos.y, camera.pos.z, vp, inv, width, height, camera.yRot, camera.xRot);
	}
}
