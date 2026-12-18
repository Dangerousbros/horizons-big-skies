package horizons.wilds.client;

import horizons.wilds.ShaderPatcher;
import horizons.wilds.Wind;
import horizons.wilds.WindMath;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;

/** Writes Wilds' three vec4s into Sodium's terrain uniform block (see ShaderPatcher for the layout). */
public final class WildsUniforms {
	private static final float[] WIND = new float[4];
	private static final float[] CLOCK = new float[5];
	private static volatile double camX, camY, camZ;
	private static boolean warned;

	private WildsUniforms() {
	}

	public static void camera(double x, double y, double z) {
		camX = x;
		camY = y;
		camZ = z;
	}

	/** The shader is patched and reads these. */
	public static boolean live() {
		return Compat.working();
	}

	/**
	 * Called from Sodium's record write; {@code start} is where its block begins in {@code buffer}.
	 *
	 * <p>By then Sodium's {@code Std140Builder.get()} has flipped the buffer, so its limit is the 200 bytes Sodium
	 * wrote. The buffer is a mapped view of the whole 256-byte slot the shader reads, so Wilds writes past the limit,
	 * up to the capacity. (Checking the limit instead was the bug that kept the plants still: every frame was
	 * skipped and the shader read zeros.)
	 */
	public static void write(ByteBuffer buffer, int start) {
		if (!Compat.working()) {
			return;
		}
		Wind.uniforms(WIND, CLOCK);
		if (!put(buffer, start, WIND, CLOCK, camX, camY, camZ) && !warned) {
			warned = true;
			Compat.LOG.warn("[Wilds] Sodium's uniform slot is too small ({} bytes from {}): the wind can't reach the shader.",
					buffer.capacity(), start);
		}
	}

	/**
	 * Writes the three vec4s at {@code start + 208} onward, ignoring the buffer's position and limit (only its
	 * capacity counts). Returns false and writes nothing if the buffer is too small. Pure, for the headless check.
	 */
	public static boolean put(ByteBuffer buffer, int start, float[] wind4, float[] clock4, double camX, double camY, double camZ) {
		if (buffer.capacity() < start + ShaderPatcher.END) {
			return false;
		}
		ByteBuffer b = buffer.duplicate().clear().order(ByteOrder.nativeOrder());
		put4(b, start + ShaderPatcher.OFFSET_WIND, wind4[0], wind4[1], wind4[2], wind4[3]);
		put4(b, start + ShaderPatcher.OFFSET_CLOCK, clock4[0], clock4[1], clock4[2], clock4[3]);
		float wrap = WindMath.PLACE_WRAP;
		put4(b, start + ShaderPatcher.OFFSET_CAMERA, (float) Math.floorMod((long) Math.floor(camX), (long) wrap) + (float) (camX - Math.floor(camX)),
				(float) camY, (float) Math.floorMod((long) Math.floor(camZ), (long) wrap) + (float) (camZ - Math.floor(camZ)),
				clock4.length > 4 ? clock4[4] : 0.0f);
		return true;
	}

	private static void put4(ByteBuffer b, int at, float x, float y, float z, float w) {
		b.putFloat(at, x);
		b.putFloat(at + 4, y);
		b.putFloat(at + 8, z);
		b.putFloat(at + 12, w);
	}
}
