package horizons.wilds.motes;

import java.util.List;

/**
 * The beach's finds as the motes' pass draws them (beach.rs {@code draw}): shells, starfish, pebbles, driftwood and
 * wrack lying flat on the sand, fading in from {@link #SHOWN} to {@link #FADE_FROM} blocks off (never popping in), lit
 * by the ground they lie on.
 *
 * <p>A stand-in until beach.rs is ported ({@code horizons.wilds.beach.Beach}, which will make the finds into
 * {@code Water.WaterMap.finds}): the motes read the find list through the small {@link Find} interface, which
 * beach.rs's {@code Find} is to implement; anything else in the list is passed over. When {@code Beach} lands, its
 * {@code draw} may take this one's place.
 */
public final class BeachFinds {
	private BeachFinds() {
	}

	/** How far off finds are drawn, and from how far they start to fade in (beach.rs {@code SHOWN}, {@code FADE_FROM}). */
	public static final double SHOWN = 44.0;
	public static final double FADE_FROM = 32.0;

	/**
	 * A find on the beach (beach.rs {@code Find}'s fields): where it lies (the middle of it, on its block's top), its
	 * cell of the sheet ({@link Sprites#BEACH_FROM} on), its colour, its width in blocks, the way it points, and how
	 * many times longer than wide it lies (beach.rs {@code long}: 1 for most, driftwood long).
	 */
	public interface Find {
		double[] pos();

		float sprite();

		float[] color();

		float size();

		float spin();

		float lying();
	}

	/** A find as a plain record (for the checks, and for whoever has one to hand before beach.rs is ported). */
	public record Plain(double[] pos, float sprite, float[] color, float size, float spin, float lying) implements Find {
	}

	/** The finds near {@code eye}, added to {@code out}. */
	public static void draw(List<?> finds, double[] eye, List<Motes.Drawn> out) {
		for (Object o : finds) {
			if (!(o instanceof Find f)) {
				continue;
			}
			double[] p = f.pos();
			double d = Math.sqrt((p[0] - eye[0]) * (p[0] - eye[0]) + (p[1] - eye[1]) * (p[1] - eye[1]) + (p[2] - eye[2]) * (p[2] - eye[2]));
			if (d >= SHOWN) {
				continue;
			}
			float shown = (float) (1.0 - Math.clamp((d - FADE_FROM) / (SHOWN - FADE_FROM), 0.0, 1.0));
			float[] c = f.color();
			out.add(new Motes.Drawn(p.clone(), f.size(), f.sprite(), new float[] {c[0], c[1], c[2], shown}, Motes.Light.SCENE,
					f.spin(), f.lying()));
		}
	}
}
