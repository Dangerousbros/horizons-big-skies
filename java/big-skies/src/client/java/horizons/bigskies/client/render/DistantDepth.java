package horizons.bigskies.client.render;

/**
 * What Distant Horizons gives the sky's pass each frame, when it is installed and drawing (filled by
 * {@code horizons.bigskies.client.dh.DhCompat}, the one class that knows DH's API): its depth target, how its depth
 * runs, its near and far planes and how far its land reaches. Nothing here when DH is absent, and the pass
 * then reads Minecraft's depth alone, as before.
 */
public final class DistantDepth {
	private DistantDepth() {}

	/** DH's depth target this frame: a renderpearl GpuTexture or GpuTextureView, or null. */
	static volatile Object target;
	static volatile boolean zeroToOne, reversed;
	/**
	 * DH's projection's depth row (clip z = a * view z + b, clip w = -view z): a distance d along the view is stored as
	 * {@code -a + b / d} (in -1..1 when DH's depth runs so), so {@code d = b / (z + a)}. And DH's far plane, in blocks.
	 */
	public static volatile float projA, projB, far;
	/** How far DH's land reaches, in blocks (its render distance). */
	static volatile float reach;
	/** The render thread's frame count when DH last drew (SkyPass's frames). */
	static volatile long drawnAt = -1;

	/** For the gametest: DH's render events seen, the frames the pass used DH's depth, and what DH's target was. */
	public static volatile long events, used;
	public static volatile String targetKind = "none";

	/** For the gametest: ask for one frame's merged depth, read back as distances along the view. */
	public static volatile boolean probeWanted;
	public static volatile Probe probe;

	/** One frame's distances along the view (row 0 the top), the projection (before DH moved its far plane), the
	 * view rotation and the camera's place. */
	public record Probe(int w, int h, float[] along, org.joml.Matrix4f projection, org.joml.Matrix4f view, double[] pos, int dhW, int dhH, float[] dhRaw, String dhFormat) {}

	/** DH's render event, on the render thread: what it drew with this frame. */
	public static void drawn(Object depthTarget, boolean depthZeroToOne, boolean depthReversed, float a, float b, float farPlane,
			float reachBlocks) {
		target = depthTarget;
		events++;
		targetKind = depthTarget == null ? "null" : depthTarget.getClass().getName();
		zeroToOne = depthZeroToOne;
		reversed = depthReversed;
		projA = a;
		projB = b;
		// the projection's own far plane where it has one (depth 0 reversed, else 1), else the event's
		float zFar = depthReversed ? (depthZeroToOne ? 0f : -1f) : 1f;
		float f = b / (zFar + a);
		far = Float.isFinite(f) && f > 0f && f < 1e6f ? f : farPlane;
		reach = reachBlocks;
		drawnAt = SkyPass.frameCount();
	}

	/** Whether DH drew this frame (its event came after the pass's last frame). */
	static boolean thisFrame() {
		return target != null && drawnAt == SkyPass.frameCount();
	}
}
