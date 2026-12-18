package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;

import horizons.wilds.env.Rivers;
import horizons.wilds.env.Rivers.Columns;
import horizons.wilds.env.Rivers.Fall;
import horizons.wilds.env.Rivers.Voices;
import horizons.wilds.env.Rivers.Water;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;

/** rivers.rs's tests: the beds by width at equal power, the seed's rivers, gorges, falls and the blocks' streams. */
final class RiversCheck {
	private RiversCheck() {
	}

	static final float[] EYE = {0.5f, 65.6f, 0.5f};

	static Columns land(int side, Rivers.Paint paint) {
		return Columns.painted(side, paint);
	}

	/** A straight river {@code width} blocks wide running north-south, its near bank {@code off} blocks east of the listener. */
	static Columns river(int width, int off, byte kind) {
		return land(80, (x, z) -> x >= off && x < off + width ? kind : Rivers.DRY);
	}

	static float power(float[] t) {
		return t[0] * t[0] + t[1] * t[1] + t[2] * t[2];
	}

	static float widest(Columns c) {
		float w = 0.0f;
		for (Water s : Rivers.blockStreams(c, EYE)) {
			w = Math.max(w, s.width());
		}
		return w;
	}

	static void run() {
		final float body = Rivers.BODY;
		// each_width_has_its_tier_at_equal_power
		boolean ok = Arrays.equals(Rivers.tiers(3.0f), new float[] {1, 0, 0}) && Arrays.equals(Rivers.tiers(4.65f), new float[] {0, 1, 0})
				&& Arrays.equals(Rivers.tiers(7.0f), new float[] {0, body, 1});
		for (float w : new float[] {3.4f, 3.8f, 4.0f, 4.4f, 4.6f, 4.7f, 5.0f}) {
			ok &= Math.abs(power(Rivers.tiers(w)) - 1.0f) < 1e-5f;
		}
		for (float w : new float[] {5.4f, 5.7f, 6.0f, 11.0f}) {
			float p = power(Rivers.tiers(w));
			ok &= p >= 1.0f && p < 1.26f;
		}
		check(ok, "each width has its tier at equal power (no dip through a crossing; the rush's body under a roar at most 1 dB)");

		// the_seed_s_rivers_fall_in_their_beds
		float[] t = Rivers.tiers(3.75f);
		ok = t[0] > 0.8f && t[1] < 0.6f && t[2] == 0.0f;
		t = Rivers.tiers(5.27f);
		ok &= t[0] == 0.0f && t[1] > 0.8f && t[2] >= 0.3f && t[2] < 0.6f;
		ok &= Rivers.tiers(6.16f)[2] > 0.99f;
		ok &= Arrays.equals(Rivers.tiers(6.77f), new float[] {0, body, 1}) && Arrays.equals(Rivers.tiers(13.23f), Rivers.tiers(6.77f));
		ok &= Arrays.equals(Rivers.tiers(2.7f * Rivers.gorge(0.0f, 2.7f)), new float[] {1, 0, 0});
		ok &= Arrays.equals(Rivers.tiers(3.3f * Rivers.gorge(3.0f, 3.3f)), new float[] {1, 0, 0});
		check(ok, "the seed's rivers fall in their beds (p50 babbles, p75 rushes with the roar coming in, p85 and up roar)");

		// a_river_in_a_gorge_roars_more_than_a_lowland_one
		Voices gorge = at(7.9f, 2.23f, 6.0f), lowland = at(7.9f, 0.6f, 6.0f);
		double db = 20.0 * Math.log10(gorge.roar.level / lowland.roar.level);
		Voices fast = at(6.0f, 2.0f, 6.0f), slow = at(6.0f, 0.3f, 6.0f);
		check(db > 3.0 && gorge.flow > 0.99f && lowland.flow < 0.5f && fast.roar.level > 1.6f * fast.rush.level
						&& slow.rush.level > slow.roar.level && fast.roar.level > 2.0f * slow.roar.level,
				String.format(Locale.ROOT, "a river in a gorge roars more than a lowland one (%.1f dB louder), and brighter", db));

		// a_river_wider_than_a_brook_mutes_the_brook
		check(atSpeed(3.0f, 4.0f).wide < 0.01f && atSpeed(4.7f, 4.0f).wide > 0.95f && atSpeed(11.0f, 10.0f).wide > 0.9f
				&& atSpeed(11.0f, 150.0f).wide < 0.1f, "a river wider than a brook mutes the brook; one far off leaves it alone");

		// a_vanilla_river_rushes_and_the_wider_roars
		float[] b = beds(2.0f);
		ok = b[0] == 1.0f && b[1] == 0.0f && b[2] == 0.0f;
		b = beds(6.0f);
		ok &= b[0] == 0.0f && b[1] > 0.95f && b[2] >= 0.1f && b[2] < 0.4f;
		b = beds(9.0f);
		ok &= b[1] >= 0.55f && b[1] < 0.85f && b[2] >= 0.55f && b[2] < 0.85f;
		ok &= Arrays.equals(beds(12.0f), new float[] {0, body, 1});
		float last = 0.0f;
		for (int a = 0; a < 30; a++) {
			float h = Rivers.vanillaHeard(a);
			ok &= h >= last;
			last = h;
		}
		check(ok, "a vanilla river rushes and the wider roars (half and half at 9, the roar in full at 12), only growing");

		// falls_are_big_by_their_drop_or_their_width
		float[] east = {1.0f, 0.0f};
		ok = Rivers.fallSize(16.0f, 3.1f) == 1.0f && Rivers.fallSize(9.0f, 2.0f) == 1.0f && Rivers.fallSize(5.0f, 2.0f) == 0.0f;
		ok &= Rivers.fallSize(6.0f, 2.0f) < 0.15f && Rivers.fallSize(5.0f, 12.0f) > 0.7f && Rivers.fallSize(1.0f, 20.0f) == 0.0f;
		ok &= big(5.0f).level() > 0.8f && big(15.0f).level() > 0.75f && big(30.0f).level() > 0.6f;
		ok &= big(60.0f).level() >= 0.3f && big(60.0f).level() < 0.45f && big(120.0f).level() < 0.2f * big(5.0f).level();
		ok &= big(5.0f).close() > 0.8f && big(30.0f).close() < 0.2f;
		Fall small = Rivers.fallHeard(5.0f, 2.0f, 3.0f, east);
		ok &= small.level() > 0.4f && small.close() > 0.8f && small.size() == 0.0f;
		Fall small30 = Rivers.fallHeard(5.0f, 2.0f, 30.0f, east);
		ok &= small30.level() < 0.2f && small30.close() < 0.05f;
		check(ok, String.format(Locale.ROOT, "falls are big by their drop or their width; the tallest loud to 30 blocks (%.2f), a cascade a splash at hand", big(30.0f).level()));

		// the_blocks_show_falls_by_their_height
		Fall f = Rivers.blockFall(30, 15, 15.0f, east);
		Fall map = Rivers.fallHeard(16.0f, 2.0f, 15.0f, east);
		Fall step = Rivers.blockFall(9, 3, 3.0f, east);
		check(f != null && f.size() == 1.0f && f.level() > 0.65f && f.dir() == east && Math.abs(f.level() - map.level()) < 1e-6f
						&& step != null && step.level() > 0.35f && step.close() > 0.75f && step.size() == 0.0f
						&& Rivers.blockFall(16, 1, 3.0f, east) == null && Rivers.blockFall(0, 0, 3.0f, east) == null,
				"the blocks show falls by their height; a riffle is none");

		// the_blocks_show_rivers_by_their_width
		ok = true;
		StringBuilder heard = new StringBuilder();
		int[][] rivers = {{2, Rivers.RUNNING}, {6, Rivers.STILL}, {6, Rivers.RUNNING}, {12, Rivers.STILL}, {20, Rivers.STILL}};
		for (int[] r : rivers) {
			Columns c = river(r[0], 4, (byte) r[1]);
			float w = widest(c);
			float lo = Rivers.vanillaHeard(r[0] - 0.6f), hi = Rivers.vanillaHeard(r[0] + 0.6f);
			ok &= w >= lo && w <= hi;
			float near = Float.MAX_VALUE;
			for (Water s : Rivers.blockStreams(c, EYE)) {
				near = Math.min(near, s.distance());
			}
			ok &= near < 6.5f;
			heard.append(String.format(Locale.ROOT, " %d->%.2f", r[0], w));
		}
		check(ok, "the blocks show rivers by their width, their bank 4 blocks off read near:" + heard);
		float dw = widest(land(80, (x, z) -> Math.abs(x - z) <= 4 ? Rivers.STILL : Rivers.DRY));
		check(dw >= Rivers.vanillaHeard(6.0f) && dw <= Rivers.vanillaHeard(10.5f), "a river across the diagonal is no wider than it is (" + dw + ")");
		List<Water> pond = Rivers.blockStreams(land(80, (x, z) -> (x - 6) * (x - 6) + z * z <= 12 ? Rivers.STILL : Rivers.DRY), EYE);
		List<Water> lake = Rivers.blockStreams(land(80, (x, z) -> x >= 3 && x < 33 && z >= -20 && z < 20 ? Rivers.STILL : Rivers.DRY), EYE);
		List<Water> sea = Rivers.blockStreams(land(80, (x, z) -> x > 3 ? Rivers.STILL : Rivers.DRY), EYE);
		check(pond.isEmpty() && lake.isEmpty() && sea.isEmpty(), "a pond, a lake and the sea are no stream");
		Columns spill = land(80, (x, z) -> Math.abs(x - 6) + Math.abs(z) <= 5 ? Rivers.RUNNING : Rivers.DRY);
		check(!Rivers.blockStreams(spill, EYE).isEmpty() && widest(spill) <= Rivers.vanillaHeard(2.0f), "a spring's water spreading down a slope is a trickle");
		float edge = widest(land(80, (x, z) -> z > 30 ? Rivers.UNKNOWN : x >= 4 && x < 10 ? Rivers.STILL : Rivers.DRY));
		check(edge >= Rivers.vanillaHeard(5.4f) && edge <= Rivers.vanillaHeard(6.6f), "what isn't read yet stops the water: a river not taken for a lake at the edge (" + edge + ")");
	}

	static Voices at(float width, float speed, float distance) {
		return Rivers.streamVoices(List.of(new Water(width, speed, new float[] {1.0f, 0.0f}, distance, 8.0f)));
	}

	static Voices atSpeed(float width, float distance) {
		return at(width, 0.8f, distance);
	}

	static float[] beds(float across) {
		float h = Rivers.vanillaHeard(across);
		return Rivers.tiers(h * Rivers.gorge(0.8f, h));
	}

	static Fall big(float d) {
		return Rivers.fallHeard(16.0f, 3.1f, d, new float[] {1.0f, 0.0f});
	}
}
