package horizons.bigskies.gametest;

import horizons.bigskies.client.render.SkyPass;
import java.awt.image.BufferedImage;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.screenshot.TestScreenshotOptions;
import org.joml.Matrix4f;

/**
 * Walking's view bob must move the sky, the near land and the far land together, as vanilla's own frame moves under
 * it. The bob goes into the level's projection where the game puts its own ({@link SkyPass#testBob}; DH reads the same
 * matrix), and each band of the picture is measured for how far it moved: the vertical shift that best matches it
 * between the still frame and the bobbed one, to a tenth of a pixel.
 * <ul>
 * <li>A pitch of 2 degrees (the bob's nod): every band moves as the camera's turn moves that row of the picture
 * (worked out from the projection), the sky with the land.</li>
 * <li>A drop of 0.1 block (the bob's dip): what is far off, the sky and DH's land, does not move; only what is near
 * moves, a little (as in vanilla).</li>
 * </ul>
 */
public final class BobCheck {
	public record Band(String name, int x0, int y0, int x1, int y1, boolean far) {
	}

	private static final float PITCH = 2.0f;
	private static final float DROP = 0.1f;
	/** Ticks between the frames: the still one, the nod, the dip, the still one again. */
	private static final int STEP = 3;

	private BobCheck() {
	}

	/** Report lines; the last says whether all held. Throws if not. */
	public static List<String> run(ClientGameTestContext context, String name, int w, int h, Band... bands) {
		SkyPass.testBob = null;
		context.waitTicks(STEP);
		BufferedImage still = shot(context, name + "_bob_still", w, h);
		Matrix4f proj = SkyPass.lastProjection();
		SkyPass.testBob = new Matrix4f().rotateX((float) Math.toRadians(PITCH));
		context.waitTicks(STEP);
		BufferedImage nod = shot(context, name + "_bob_pitch", w, h);
		SkyPass.testBob = new Matrix4f().translate(0f, -DROP, 0f);
		context.waitTicks(STEP);
		BufferedImage dip = shot(context, name + "_bob_drop", w, h);
		SkyPass.testBob = null;
		context.waitTicks(STEP);
		BufferedImage again = shot(context, name + "_bob_still_again", w, h);

		// the focal length in pixels, from the projection's y scale (1 / tan(fov / 2))
		double f = proj.m11() * h / 2.0;
		List<String> out = new ArrayList<>();
		out.add(String.format(Locale.ROOT, "%s view bob: shift of each band (pixels, + down; a %.0f-degree nod, then a %.1f-block dip; focal %.0f px):",
				name, PITCH, DROP, f));
		boolean ok = true;
		for (Band b : bands) {
			double centre = (b.y0 + b.y1) / 2.0;
			double theta = Math.atan((h / 2.0 - centre) / f);
			double want = h / 2.0 - f * Math.tan(theta + Math.toRadians(PITCH)) - centre;
			// the sky's own drift (the clouds move between frames), from the still frames at the start and the end,
			// taken off in proportion to the time
			double sDrift = shift(still, again, b);
			double sNod = shift(still, nod, b) - sDrift / 3.0, sDip = shift(still, dip, b) - sDrift * 2.0 / 3.0;
			boolean nodOk = Math.abs(sNod - want) <= 1.0 + 0.12 * Math.abs(want);
			boolean dipOk = !b.far || Math.abs(sDip) <= 0.35;
			ok &= nodOk && dipOk;
			out.add(String.format(Locale.ROOT, "  %-26s nod %6.2f (the camera's turn: %6.2f)%s   dip %5.2f%s   (own drift %5.2f)",
					b.name, sNod, want, nodOk ? "" : " WRONG", sDip, b.far ? (dipOk ? " (far: 0)" : " WRONG (far: 0)") : " (near)", sDrift));
		}
		out.add(name + " view bob: the sky, near land and far land move together: " + ok);
		if (!ok) {
			throw new AssertionError(String.join("\n", out));
		}
		return out;
	}

	private static BufferedImage shot(ClientGameTestContext context, String name, int w, int h) {
		return SkyGameTest.read(context.takeScreenshot(TestScreenshotOptions.of(name).withSize(w, h)));
	}

	/** The vertical shift (b's row minus a's) that best matches the band, to a tenth of a pixel. */
	static double shift(BufferedImage a, BufferedImage b, Band band) {
		int lo = -45, hi = 45;
		double[] err = new double[hi - lo + 1];
		int best = 0;
		for (int d = lo; d <= hi; d++) {
			double e = 0;
			int n = 0;
			for (int y = band.y0; y < band.y1; y++) {
				int y2 = y + d;
				if (y2 < 0 || y2 >= b.getHeight()) {
					continue;
				}
				for (int x = band.x0; x < band.x1; x++) {
					e += Math.abs(lum(a.getRGB(x, y)) - lum(b.getRGB(x, y2)));
					n++;
				}
			}
			err[d - lo] = n == 0 ? Double.MAX_VALUE : e / n;
			if (err[d - lo] < err[best]) {
				best = d - lo;
			}
		}
		double off = 0;
		if (best > 0 && best < err.length - 1) {
			double l = err[best - 1], c = err[best], r = err[best + 1];
			double den = l - 2 * c + r;
			off = den > 1e-9 ? 0.5 * (l - r) / den : 0;
		}
		return best + lo + off;
	}

	private static double lum(int p) {
		return 0.2126 * ((p >> 16) & 255) + 0.7152 * ((p >> 8) & 255) + 0.0722 * (p & 255);
	}
}
