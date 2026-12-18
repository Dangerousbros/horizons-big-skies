package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;

import horizons.wilds.env.Env;
import horizons.wilds.env.Habitat;
import horizons.wilds.env.Rivers;
import horizons.wilds.env.Rivers.Voices;
import horizons.wilds.env.Rivers.Water;
import java.util.Arrays;
import java.util.List;

/** env.rs's tests: the day's parts, the wind, the cast by night and day, the pack's land and sky, the streams heard. */
final class EnvCheck {
	private EnvCheck() {
	}

	static void run() {
		// the_day_has_its_parts
		float[] noon = Env.dayParts(6000), midnight = Env.dayParts(18_000);
		float[] dawn = Env.dayParts(23_300), dusk = Env.dayParts(12_700 + 24_000 * 3), negative = Env.dayParts(-18_000);
		check(noon[0] > 0.99f && midnight[0] < 0.01f && dawn[1] > 0.99f && dawn[2] < 0.01f && dusk[2] > 0.99f && dusk[1] < 0.01f
				&& negative[0] > 0.99f, "the day has its parts: noon, midnight, dawn, dusk, and after /time set to a negative clock");

		// the_wind_is_steady_from_tick_to_tick
		boolean ok = true;
		float[] last = Env.wind(1000.0, 0.0f, 0.0f, 0.0f);
		for (int i = 1; i < 2000; i++) {
			float[] now = Env.wind(1000.0 + i * 0.05, 0.0f, 0.0f, 0.0f);
			ok &= Math.abs(now[2] - last[2]) < 0.01f && Math.abs(now[3] - last[3]) < 0.05f;
			ok &= now[2] >= 0.0f && now[2] <= 1.0f && now[3] >= 0.0f && now[3] <= 1.0f;
			ok &= Math.abs(now[0] * now[0] + now[1] * now[1] - 1.0f) < 1e-4f;
			last = now;
		}
		check(ok, "the wind is steady from tick to tick, its speed and gust 0 to 1, its way a unit vector");

		// night_and_day_swap_the_cast
		Env day = new Env();
		day.habitat = Habitat.habitat("minecraft:forest");
		day.sun = 1.0f;
		Env night = day.copy();
		night.sun = 0.0f;
		Env cave = day.copy();
		cave.enclosed = 1.0f;
		Env storm = day.copy();
		storm.rain = 1.0f;
		storm.wetness = 1.0f;
		check(day.birds() > 0.3f && night.birds() == 0.0f && night.crickets() > 0.3f && day.crickets() == 0.0f
						&& night.fireflies() > 0.3f && day.fireflies() == 0.0f && day.pollen() > 0.3f && night.pollen() == 0.0f
						&& cave.birds() == 0.0f && cave.drips() > 0.0f && cave.dust() > 0.9f
						&& storm.birds() < 0.2f * day.birds() && storm.pollen() == 0.0f,
				"night and day swap the cast; a cave has drips and dust, a storm hushes the birds");

		// the_land_and_the_sky_of_the_pack_are_read
		Env startled = day.copy();
		startled.startle = 1.0f;
		Env swampDusk = new Env();
		swampDusk.habitat = Habitat.habitat("minecraft:swamp");
		swampDusk.sun = 0.3f;
		swampDusk.dusk = 1.0f;
		swampDusk.still = 1.0f;
		Env arid = new Env();
		arid.habitat = Habitat.habitat("minecraft:plains");
		arid.sun = 1.0f;
		arid.arid = 1.0f;
		Env notArid = arid.copy();
		notArid.arid = 0.0f;
		Env ice = new Env();
		ice.habitat = Habitat.habitat("minecraft:snowy_slopes");
		ice.ice = 1.0f;
		ice.windSpeed = 0.7f;
		ice.gust = 0.6f;
		ice.exposure = 0.8f;
		Env calm = ice.copy();
		calm.windSpeed = 0.1f;
		float[] gale = Env.skyWind(new float[] {0.0f, 2.0f}, 20.0f, 0.0f, 0.0f);
		check(startled.birds() < 0.2f * day.birds(), "a thunderclap hushes the birds");
		check(swampDusk.fireflies() > 0.6f && swampDusk.gnats() > 0.5f,
				"a swamp's fireflies are out at dusk (" + swampDusk.fireflies() + "); midges dance over still water (" + swampDusk.gnats() + ")");
		check(arid.dust() > 0.4f && arid.shimmer() > 0.9f && notArid.shimmer() < 0.2f, "the map's aridity brings the desert's dust and shimmer");
		check(ice.spindrift() > 0.8f && calm.spindrift() < 0.05f, "spindrift over the ice in a wind (" + ice.spindrift() + "), not in a calm");
		check(Math.abs(gale[1] - 1.0f) < 1e-5f && gale[2] > 0.99f && Env.skyWind(new float[] {1.0f, 0.0f}, 1.0f, 0.0f, 0.0f)[2] < 0.1f,
				"Big Skies' wind: a gale is a gale, calm is calm, and it blows the way the sky says");

		// every_stream_is_heard_by_its_size_and_flow
		ok = true;
		StringBuilder voices = new StringBuilder();
		float[][] cases = {{1.0f, 0}, {3.2f, 0}, {4.65f, 1}, {5.0f, 1}, {7.0f, 2}, {11.0f, 2}};
		for (float[] c : cases) {
			float[] v = at(c[0], 0.8f, 4.0f);
			int want = (int) c[1];
			ok &= loudest(v) == want && v[want] > 0.3f;
			voices.append(' ').append(c[0]).append("->").append(loudest(v));
		}
		check(ok, "every stream is heard at its bank in the voice of its size:" + voices);
		check(at(3.2f, 0.8f, 4.0f)[0] > at(1.0f, 0.8f, 4.0f)[0] && at(5.0f, 0.8f, 4.0f)[1] > at(4.0f, 0.8f, 4.0f)[1]
						&& at(6.0f, 2.0f, 4.0f)[2] > at(6.0f, 0.3f, 4.0f)[2] * 1.8f,
				"the bigger the louder within a voice, and the faster");
		check(at(1.5f, 0.8f, 40.0f)[0] < 0.1f * at(1.5f, 0.8f, 4.0f)[0] && at(11.0f, 0.8f, 60.0f)[2] > 0.3f,
				"a brook is a few blocks' sound, a big river is heard far off");
		Voices two = Rivers.streamVoices(List.of(
				new Water(2.0f, 0.8f, new float[] {1.0f, 0.0f}, 30.0f, 8.0f),
				new Water(2.0f, 0.8f, new float[] {0.0f, 1.0f}, 6.0f, 8.0f)));
		check(Arrays.equals(two.babble.dir, new float[] {0.0f, 1.0f}), "the loudest of each size, and the way to it");
		Env e = new Env();
		e.hearStreams(two, 1.0f);
		boolean heardAtOnce = e.babble == two.babble.level && Arrays.equals(e.babbleDir, new float[] {0.0f, 1.0f});
		e.hearStreams(new Voices(), 1.0f);
		check(heardAtOnce && e.babble == 0.0f && Arrays.equals(e.babbleDir, new float[] {0.0f, 1.0f}),
				"heard into the env at once, and a way kept while nothing is heard");
	}

	static float[] at(float width, float speed, float distance) {
		return Rivers.streamVoices(List.of(new Water(width, speed, new float[] {1.0f, 0.0f}, distance, 8.0f))).levels();
	}

	/** The voice heard most (the last of equals, as Rust's max_by). */
	static int loudest(float[] v) {
		int best = 0;
		for (int i = 1; i < 3; i++) {
			if (v[i] >= v[best]) {
				best = i;
			}
		}
		return best;
	}
}
