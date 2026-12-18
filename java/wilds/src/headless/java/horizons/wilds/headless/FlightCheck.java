package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;

import horizons.wilds.env.Flight;
import horizons.wilds.env.Flight.Cues;
import horizons.wilds.env.Habitat;
import java.util.ArrayList;
import java.util.List;
import java.util.function.DoubleToIntFunction;

/** flight.rs's tests: walking, jumping, falling and riding are no flight; creative flight and an elytra are; the biome vote. */
final class FlightCheck {
	private FlightCheck() {
	}

	static double[] fly(Flight f, int ticks, double[] from, double[] step, int ground) {
		return flyAs(f, ticks, from, step, ground, Cues.NONE);
	}

	static double[] flyAs(Flight f, int ticks, double[] from, double[] step, int ground, Cues cues) {
		double[] at = from.clone();
		for (int i = 0; i < ticks; i++) {
			at = new double[] {at[0] + step[0], at[1] + step[1], at[2] + step[2]};
			f.tick(at, ground, cues);
		}
		return at;
	}

	/** Where a body under gravity lands, and the most flight reached on the way: {x, y, z, most}. */
	static double[] ballistic(Flight f, double[] from, double[] v0, DoubleToIntFunction groundAt, int ticks) {
		double[] at = from.clone(), v = v0.clone();
		float most = 0.0f;
		for (int i = 0; i < ticks; i++) {
			at = new double[] {at[0] + v[0], at[1] + v[1], at[2] + v[2]};
			v[1] = (v[1] - 0.08) * 0.98;
			int g = groundAt.applyAsInt(at[0]);
			if (at[1] <= g + 1) {
				at[1] = g + 1;
				f.tick(at, g, Cues.NONE);
				most = Math.max(most, f.flight);
				break;
			}
			f.tick(at, g, Cues.NONE);
			most = Math.max(most, f.flight);
		}
		return new double[] {at[0], at[1], at[2], most};
	}

	static double[] v(double x, double y, double z) {
		return new double[] {x, y, z};
	}

	static void run() {
		// walking_and_sprinting_are_not_flying
		Flight f = new Flight();
		fly(f, 1200, v(0, 65, 0), v(0.28, 0, 0), 64);
		check(f.flight == 0.0f, "walking and sprinting are not flying");

		// sprint_jumping_down_a_slope_is_not_flying
		f = new Flight();
		DoubleToIntFunction slope = x -> 200 - (int) Math.floor(x);
		double[] at = v(0, 201, 0);
		float most = 0.0f;
		for (int i = 0; i < 120; i++) {
			double[] r = ballistic(f, at, v(0.4, 0.42, 0), slope, 200);
			most = Math.max(most, (float) r[3]);
			at = v(r[0], r[1], r[2]);
			f.tick(at, slope.applyAsInt(at[0]), Cues.NONE);
		}
		check(at[0] > 300.0 && most == 0.0f, "sprint-jumping down a slope for a minute is not flying (got to x " + (int) at[0] + ")");

		// a_long_fall_is_not_flying
		f = new Flight();
		fly(f, 40, v(0, 265, 0), v(0.28, 0, 0), 264);
		double[] r = ballistic(f, v(11.2, 265, 0), v(0.28, 0, 0), x -> 64, 2000);
		check(r[1] == 65.0 && (f.speed > 20.0f || r[3] == 0.0) && r[3] == 0.0, "a long fall off a 200-block cliff is not flying");

		// creative_flight_is_flying_eased_in_and_out
		f = new Flight();
		at = fly(f, 30, v(0, 105, 0), v(0.1, 0, 0), 64);
		boolean ok = f.inFlight();
		at = fly(f, 20, at, v(0.1, 0, 0), 64);
		ok &= f.flight > 0.2f && f.flight < 0.5f;
		at = fly(f, 60, at, v(0.1, 0, 0), 64);
		ok &= f.flight == 1.0f;
		at = fly(f, 60, at, v(0, 0.375, 0), 64);
		at = fly(f, 60, at, v(1.1, -0.375, 0), 64);
		ok &= f.flight == 1.0f;
		at = fly(f, 40, at, v(1.1, 0, 0), (int) (at[1] - 9.0));
		ok &= f.flight == 1.0f;
		at = fly(f, 1, at, v(0, 0, 0), (int) (at[1] - 1.0));
		fly(f, 20, at, v(0, 0, 0), (int) (at[1] - 1.0));
		ok &= f.flight > 0.5f && f.flight < 1.0f;
		Flight low = new Flight();
		fly(low, 400, v(0, 66.5, 0), v(0.05, 0, 0), 64);
		ok &= low.flight == 0.0f;
		check(ok, "creative flight is flying, eased in and out; hovering a block or two up is not");

		// an_elytra_glide_is_flying
		Cues glider = new Cues(true, false);
		f = new Flight();
		flyAs(f, 10, v(0, 200, 0), v(1.5, -0.4, 0), 64, glider);
		ok = f.inFlight();
		flyAs(f, 70, v(15, 196, 0), v(1.5, -0.4, 0), 64, glider);
		ok &= f.flight == 1.0f && f.airspeed() > 0.7f;
		Flight d = new Flight();
		at = v(0, 250, 0);
		for (int t = 0; t < 100; t++) {
			at = v(at[0] + 1.0, at[1] - 0.2 - 0.02 * t, at[2]);
			d.tick(at, 64, glider);
		}
		ok &= d.flight > 0.9f;
		Flight s = new Flight();
		flyAs(s, 200, v(0, 63.2, 0), v(0.2, 0, 0), 63, glider);
		ok &= s.flight == 0.0f;
		check(ok, "an elytra's glide and dive are flying; the same pose swimming is not");

		// riding_is_never_flying
		Flight b = new Flight(), c = new Flight(), h = new Flight();
		fly(b, 200, v(0, 64, 0), v(2, 0, 0), 63);
		fly(c, 200, v(0, 64.1, 0), v(0.4, 0, 0), 63);
		flyAs(h, 200, v(0, 100, 0), v(0.7, 0, 0), 64, new Cues(false, true));
		check(b.flight == 0.0f && c.flight == 0.0f && h.flight == 0.0f, "riding a boat, a minecart or a horse is never flying");

		// hovering_at_the_edge_never_flickers
		ok = true;
		for (double[] sw : new double[][] {{40.0, 1.0}, {2.5, 0.0}}) {
			double start = sw[0];
			float was = (float) sw[1];
			Flight e = new Flight();
			double[] a = fly(e, 100, v(0, 64 + start, 0), v(0, 0, 0), 63);
			double step = (24.0 - start) / 200.0;
			fly(e, 200, a, v(0, step, 0), 63);
			ok &= e.flight == was;
			for (int t = 0; t < 400; t++) {
				double y = 64.0 + 24.0 + 2.0 * Math.sin(t * 0.05);
				e.tick(v(0, y, 0), 63, Cues.NONE);
				ok &= e.flight == was;
			}
		}
		check(ok, "hovering at the edge of flight never flickers, coming from above or below");

		// a_teleport_is_no_speed
		f = new Flight();
		f.tick(v(0, 64, 0), 63, Cues.NONE);
		boolean tp = f.tick(v(5000, 64, 0), 63, Cues.NONE);
		f.tick(v(5000, 64, 0), 63, Cues.NONE);
		check(tp && f.speed < 1.0f && f.flight == 0.0f, "a teleport is no speed");

		// a_small_patch_crossed_is_not_heard
		Flight.Biomes bs = new Flight.Biomes();
		ok = "forest".equals(bs.vote(votes("forest", 2, "forest", 8), 0.5f, false));
		for (int i = 0; i < 6; i++) {
			ok &= bs.vote(votes("plains", 2, "plains", 2, "forest", 6), 0.5f, false) == null;
		}
		int heardAt = -1;
		String heard = null;
		for (int i = 0; i < 12; i++) {
			String n = bs.vote(votes("plains", 2, "plains", 7, "forest", 1), 0.5f, false);
			if (n != null) {
				heardAt = i;
				heard = n;
				break;
			}
		}
		check(ok && heardAt == 7 && "plains".equals(heard), "a small patch crossed is not heard; the plains for good are, after 4 s (vote " + heardAt + ")");

		// the_place_glides_to_a_new_biome
		Habitat hab = Habitat.habitat("minecraft:forest");
		Habitat to = Habitat.habitat("minecraft:desert");
		Flight.glide(hab, to);
		ok = hab.kind == to.kind;
		float first = hab.birds;
		for (int i = 0; i < (int) (Flight.GLIDE * 20.0f); i++) {
			Flight.glide(hab, to);
		}
		ok &= Math.abs(first - to.birds) > 0.0f || hab.birds == to.birds;
		ok &= Math.abs(hab.birds - to.birds) < 0.4f * Math.abs(Habitat.habitat("minecraft:forest").birds - to.birds) + 1e-6f;
		check(ok, "the place glides to a new biome: its kind at once, its amounts over " + Flight.GLIDE + " s");
	}

	static List<Flight.Vote> votes(Object... nw) {
		List<Flight.Vote> out = new ArrayList<>();
		for (int i = 0; i < nw.length; i += 2) {
			out.add(new Flight.Vote((String) nw[i], ((Number) nw[i + 1]).floatValue()));
		}
		return out;
	}
}
