package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;

import horizons.wilds.Wind;
import horizons.wilds.WindMath;
import horizons.wilds.env.Env;

/**
 * wind.rs's tests of the wind's state and maths (the leaves' are motes.Leaves'): the gusts travel downwind and wrap
 * unseen, and without Big Skies the weather says how hard it blows.
 */
final class WindCheck {
	private WindCheck() {
	}

	static void run() {
		// the_gusts_travel_downwind_at_about_the_winds_speed
		float[] dir = {0.6f, 0.8f};
		float worst = 0.0f;
		for (int i = 0; i < 200; i++) {
			float[] p = {100.0f + i * 1.7f, 300.0f - i * 0.9f};
			float now = WindMath.gustField(p, dir, 50.0f, 10.0f);
			float later = WindMath.gustField(new float[] {p[0] + dir[0] * 12.0f, p[1] + dir[1] * 12.0f}, dir, 62.0f, 10.0f);
			worst = Math.max(worst, Math.abs(now - later));
		}
		int strong = 0, lull = 0;
		for (int i = 0; i < 2000; i++) {
			float g = WindMath.gustField(new float[] {(i % 50) * 3.1f, (i / 50) * 2.3f}, dir, 0.0f, 0.0f);
			strong += g > 0.7f ? 1 : 0;
			lull += g < 0.2f ? 1 : 0;
		}
		float a = WindMath.gustField(new float[] {10.0f, 20.0f}, dir, WindMath.TRAVEL_WRAP - 0.001f, 3.0f);
		float b = WindMath.gustField(new float[] {10.0f, 20.0f}, dir, 0.0f, 3.0f);
		check(worst < 1e-3f && strong > 150 && lull > 300 && Math.abs(a - b) < 2e-3f && Math.abs(WindMath.gustSpeed(0.5f) - 10.0f) < 1e-6f,
				"the gusts travel downwind (mismatch " + worst + "), gusts " + strong + " and lulls " + lull + " both, the wrap unseen");

		// the_weather_says_how_hard_it_blows_without_big_skies
		Env clear = new Env();
		clear.gust = 1.0f;
		Env rain = clear.copy();
		rain.rain = 1.0f;
		Env storm = rain.copy();
		storm.thunder = 1.0f;
		Env sky = clear.copy();
		sky.windSpeed = 0.66f;
		float r = Wind.strength(rain, false);
		check(Wind.strength(clear, false) <= 0.1f && r >= 0.25f && r < 0.5f && Wind.strength(storm, false) > 0.75f
				&& Wind.strength(sky, true) == 0.66f, "without Big Skies the weather says how hard it blows; with it, the sky's");

		// the air's velocity: downwind in a gale, nearly nothing in still air (wind.rs Air::velocity_at)
		WindMath.Air gale = WindMath.Air.of(storm, false).at(0.0f, 0.0f);
		float down = 0.0f;
		for (int i = 0; i < 100; i++) {
			float[] v = gale.velocityAt(i * 3.3, 70.0, i * 1.9);
			down += v[0] * gale.dirX() + v[2] * gale.dirZ();
		}
		float[] still = new WindMath.Air(1.0f, 0.0f, 0.0f, 0.5f, 0.0f, 0.0f).velocityAt(5.0, 70.0, 5.0);
		check(down / 100.0f > 5.0f && still[0] == 0.0f && still[1] == 0.0f, "the air carries downwind in a gale (" + down / 100.0f + " blocks a second), not in still air");
	}
}
