package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;
import static horizons.wilds.headless.HeadlessCheck.say;

import horizons.wilds.Wind;
import horizons.wilds.WindMath;
import java.util.Locale;

/** The sway maths (WindMath, the Java twin of wind.glsl) and the wind API. */
final class SwayCheck {
	private SwayCheck() {
	}

	static void run() {
		float[] o = new float[3];
		float dirX = 0.6f, dirZ = 0.8f;

		// feet stay rooted, for every kind of plant (not leaves), place, time and wind
		float worstFoot = 0;
		for (int kind : new int[]{WindMath.KIND_PLANT, WindMath.KIND_TALL_LOWER}) {
			for (int i = 0; i < 4000; i++) {
				WindMath.Air air = new WindMath.Air(dirX, dirZ, (i % 11) / 10.0f, (i % 7) / 6.0f, i * 1.7f, i * 0.37f);
				WindMath.sway(i * 0.61f % 1024, 64, i * 0.29f % 1024, kind, i % 4, 0.0f, air, o);
				worstFoot = Math.max(worstFoot, Math.abs(o[0]) + Math.abs(o[1]) + Math.abs(o[2]));
			}
		}
		check(worstFoot == 0.0f, "a plant's foot never moves (largest foot offset " + worstFoot + ")");

		// tops lean downwind, more as it blows harder; calm air only a faint sway
		float prev = -1;
		boolean rising = true;
		StringBuilder leans = new StringBuilder();
		float calmMax = 0, maxReach = 0;
		for (float strength : new float[]{0.0f, 0.2f, 0.5f, 0.8f, 1.0f}) {
			double down = 0;
			int n = 0;
			for (int i = 0; i < 3000; i++) {
				WindMath.Air air = new WindMath.Air(dirX, dirZ, strength, 0.5f, i * 0.9f % WindMath.TRAVEL_WRAP, i * 0.05f);
				WindMath.sway((i * 7.13f) % 1024, 64, (i * 3.71f) % 1024, WindMath.KIND_PLANT, 0, 1.0f, air, o);
				down += o[0] * dirX + o[2] * dirZ;
				n++;
				float reach = (float) Math.hypot(o[0], o[2]);
				maxReach = Math.max(maxReach, reach);
				if (strength == 0.0f) {
					calmMax = Math.max(calmMax, reach);
				}
			}
			float mean = (float) (down / n);
			leans.append(String.format(Locale.ROOT, " %.1f->%.3f", strength, mean));
			if (mean <= prev) {
				rising = false;
			}
			prev = mean;
		}
		say("  mean downwind lean of a grass top (blocks) by strength:" + leans);
		check(rising, "the mean lean grows with the wind's strength");
		check(prev > 0.25f, "in a gale a grass top leans well over (" + prev + " blocks)");
		check(calmMax < 0.08f, "in still air a top only sways faintly, as in Wilds (at most " + calmMax + " blocks)");
		check(maxReach <= WindMath.MAX_REACH + 1e-4f, "a one-block plant never leans past " + WindMath.MAX_REACH + " blocks (" + maxReach + ")");

		// it moves from frame to frame (the gametest sees this as changed pixels)
		WindMath.Air t0 = new WindMath.Air(dirX, dirZ, 0.6f, 0.5f, 100, 10.0f);
		WindMath.Air t1 = new WindMath.Air(dirX, dirZ, 0.6f, 0.5f, 100 + WindMath.gustSpeed(0.6f) * 0.15f, 10.15f);
		float[] a = new float[3], b = new float[3];
		WindMath.sway(10.3f, 64, 20.7f, WindMath.KIND_PLANT, 0, 1.0f, t0, a);
		WindMath.sway(10.3f, 64, 20.7f, WindMath.KIND_PLANT, 0, 1.0f, t1, b);
		float moved = (float) Math.hypot(a[0] - b[0], a[2] - b[2]);
		check(moved > 0.005f, String.format(Locale.ROOT, "a grass top moves %.3f blocks in 3 ticks in a fresh breeze", moved));

		// a two-block plant stays joined: the lower half's top is where the upper half's foot is
		float worstJoin = 0;
		for (int i = 0; i < 2000; i++) {
			WindMath.Air air = new WindMath.Air(dirX, dirZ, (i % 10) / 9.0f, 0.4f, i * 2.3f, i * 0.11f);
			float x = (i * 5.3f) % 1024, z = (i * 9.1f) % 1024;
			WindMath.sway(x, 65, z, WindMath.KIND_TALL_LOWER, 0, 1.0f, air, a);
			WindMath.sway(x, 65, z, WindMath.KIND_TALL_UPPER, 0, 0.0f, air, b);
			worstJoin = Math.max(worstJoin, Math.abs(a[0] - b[0]) + Math.abs(a[1] - b[1]) + Math.abs(a[2] - b[2]));
		}
		check(worstJoin == 0.0f, "two-block plants stay joined at the middle (largest gap " + worstJoin + ")");

		// leaves tremble a little, as a function of the place alone (shared corners move together)
		float leafMax = 0;
		for (int i = 0; i < 2000; i++) {
			WindMath.Air air = new WindMath.Air(dirX, dirZ, (i % 10) / 9.0f, 1.0f, i * 2.3f, i * 0.11f);
			WindMath.sway(i % 37, 70 + i % 5, i % 23, WindMath.KIND_LEAVES, 1, i % 2, air, a);
			WindMath.sway(i % 37, 70 + i % 5, i % 23, WindMath.KIND_LEAVES, 1, (i + 1) % 2, air, b);
			leafMax = Math.max(leafMax, (float) Math.sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2]));
			if (a[0] != b[0] || a[1] != b[1] || a[2] != b[2]) {
				leafMax = 99;
			}
		}
		check(leafMax < 0.15f, "leaves tremble at most about two texels (0.15 blocks) even in a gale, and a corner moves the same for every leaf block sharing it (" + leafMax + ")");

		// the gusts travel downwind at gustSpeed: the field moved along by the travel is the same field
		float worstGust = 0;
		for (int i = 0; i < 1000; i++) {
			float x = i * 1.37f % 900, z = i * 2.11f % 900, d = 7.5f;
			float g0 = WindMath.gust(x, z, dirX, dirZ, 50.0f, 3.0f);
			float g1 = WindMath.gust(x + dirX * d, z + dirZ * d, dirX, dirZ, 50.0f + d, 3.0f);
			worstGust = Math.max(worstGust, Math.abs(g0 - g1));
		}
		check(worstGust < 1e-3f, "a gust is carried downwind with the travel (largest mismatch " + worstGust + ")");

		// the API a server or weather system would call
		Wind.set(90.0f, 0.6f);
		Wind.frame(1_000_000_000L);
		Wind.frame(1_050_000_000L);
		float[] w = new float[4], c = new float[4];
		Wind.uniforms(w, c);
		check(Math.abs(w[0] + 1.0f) < 1e-5f && Math.abs(w[1]) < 1e-5f && Math.abs(w[2] - 0.6f) < 1e-6f && c[2] == 1.0f,
				String.format(Locale.ROOT, "Wind.set(90 deg, 0.6) gives the shader dir (%.2f, %.2f), strength %.2f, on", w[0], w[1], w[2]));
		check(c[1] > 0, "the gusts' travel advances with the frames (" + c[1] + " blocks)");
		Wind.setEnabled(false);
		Wind.uniforms(w, c);
		check(c[2] == 0.0f, "Wind.setEnabled(false) switches it off in the shader (no chunk rebuild)");
		Wind.setEnabled(true);
		Wind.clear();

		// RC1 (James): too hard a bend, and plants swaying under the land. Each kind bends as Horizon's undergrowth
		// (habitat.rs Species.sway: grass 1, fern 0.8, flowers 0.5, bushes 0.25 to 0.35), and none moves out of the sky
		WindMath.Air gale = new WindMath.Air(dirX, dirZ, 0.8f, 0.6f, 0.0f, 3.0f);
		float[] reach = new float[4];
		for (int stiff = 0; stiff < 4; stiff++) {
			WindMath.sway(100, 64, 200, WindMath.KIND_PLANT, stiff, 1.0f, gale, o);
			reach[stiff] = (float) Math.hypot(o[0], o[2]);
		}
		float[] horizon = {1.0f, 0.8f, 0.5f, 0.3f};
		boolean asHorizon = true;
		for (int s = 0; s < 4; s++) {
			asHorizon &= Math.abs(reach[s] / reach[0] - horizon[s]) < 0.01f;
		}
		check(asHorizon, String.format(Locale.ROOT, "grass, a fern, a flower and a bush bend as Horizon's undergrowth (tops %.3f, %.3f, %.3f, %.3f blocks in a stiff wind: 1, %.2f, %.2f, %.2f of the grass's)",
				reach[0], reach[1], reach[2], reach[3], reach[1] / reach[0], reach[2] / reach[0], reach[3] / reach[0]));
		check(WindMath.open(0.0f) == 0.0f && WindMath.open(5.0f) == 0.0f && WindMath.open(11.0f) == 1.0f && WindMath.open(15.0f) == 1.0f
						&& WindMath.open(8.0f) > 0.3f && WindMath.open(8.0f) < 0.7f,
				"no sway without the sky's light (a cave: 0 at sky light 0 to 5), the whole of it in the open (11 to 15)");

		// RC2 (James): after landing from a flight the plants wobbled hard, sped up. The place's wind is stronger up
		// high and eases back after landing; the clock times a changing rate spun the sway. Now its phases are run up as
		// it goes: an hour in, a grass top moves no faster while the wind eases from a gale to light airs than it does
		// in a steady gale
		Wind.clear();
		Wind.setEnabled(true);
		Wind.follow(new WindMath.Air(dirX, dirZ, 1.0f, 0.5f, 0.0f, 0.0f));
		long now = 0L, frame = 16_666_667L;
		for (int k = 0; k < 60 * 3500; k++) {
			Wind.frame(now += frame);
		}
		float steady = topSpeed(now, frame, 60 * 3)[0];
		now += 60L * 3 * frame;
		Wind.follow(new WindMath.Air(dirX, dirZ, 0.15f, 0.5f, 0.0f, 0.0f));
		float[] easing = topSpeed(now, frame, 60 * 4);
		check(easing[0] <= steady * 1.05f, String.format(Locale.ROOT,
				"a grass top moves no faster as the wind eases from a gale to light airs an hour in (%.2f blocks a second at most) than in a steady gale (%.2f)",
				easing[0], steady));
		// (the leaves likewise)
		check(easing[1] <= topSpeedLeaves * 1.05f + 0.01f, String.format(Locale.ROOT,
				"a leaf corner too (%.2f blocks a second at most easing, %.2f steady)", easing[1], topSpeedLeaves));
		Wind.unfollow();
		Wind.clear();
	}

	private static float topSpeedLeaves;

	/** The fastest a grass top and a leaf corner move (blocks a second) over {@code frames} frames from {@code now}. */
	private static float[] topSpeed(long now, long frame, int frames) {
		float[] a = new float[3], b = new float[3], la = new float[3], lb = new float[3];
		float most = 0.0f, mostLeaf = 0.0f;
		Wind.frame(now += frame);
		WindMath.sway(100.3f, 64.0f, 200.7f, WindMath.KIND_PLANT, 0, 1.0f, Wind.air(), a);
		WindMath.sway(100.0f, 70.0f, 200.0f, WindMath.KIND_LEAVES, 1, 1.0f, Wind.air(), la);
		for (int k = 0; k < frames; k++) {
			Wind.frame(now += frame);
			WindMath.sway(100.3f, 64.0f, 200.7f, WindMath.KIND_PLANT, 0, 1.0f, Wind.air(), b);
			WindMath.sway(100.0f, 70.0f, 200.0f, WindMath.KIND_LEAVES, 1, 1.0f, Wind.air(), lb);
			most = Math.max(most, (float) Math.sqrt(sq(b[0] - a[0]) + sq(b[1] - a[1]) + sq(b[2] - a[2])) * 60.0f);
			mostLeaf = Math.max(mostLeaf, (float) Math.sqrt(sq(lb[0] - la[0]) + sq(lb[1] - la[1]) + sq(lb[2] - la[2])) * 60.0f);
			float[] s = a; a = b; b = s;
			s = la; la = lb; lb = s;
		}
		if (topSpeedLeaves == 0.0f) {
			topSpeedLeaves = mostLeaf;
		}
		return new float[] {most, mostLeaf};
	}

	private static float sq(float v) {
		return v * v;
	}
}
