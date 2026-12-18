package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;

import horizons.wilds.beach.Beach;
import horizons.wilds.beach.Beach.Find;
import horizons.wilds.env.Habitat.Ground;
import horizons.wilds.motes.Motes.Column;
import horizons.wilds.motes.Motes.Terrain;
import horizons.wilds.motes.Sprites;
import horizons.wilds.scan.Scan.Class;
import horizons.wilds.water.Water;
import horizons.wilds.water.Water.WaterMap;
import java.util.List;

/**
 * beach.rs's tests: finds sparse on the sand by the sea and not on the grass, where they lie the world's, the sheet's
 * last cells, none by a lake. Not ported: {@code finds_fade_in_rather_than_pop_in}, of beach.rs's {@code draw}, which
 * goes with the motes' pass ({@code Motes.Drawn}).
 */
final class BeachCheck {
	private BeachCheck() {
	}

	/** The sea at z 10 on (its top at 62, as the game's), a sand beach from z -6 to it, grass inland; or, {@code lake}, the same lying higher, at 70. */
	record Shore(boolean lake) implements Terrain {
		@Override
		public Column column(int x, int z) {
			int up = lake ? 8 : 0;
			if (z >= 10) {
				return new Column(62 + up, Class.WATER, true, false);
			} else if (z >= -6) {
				return new Column(62 + up, Class.GROUND + Ground.SAND.ordinal(), false, false);
			}
			return new Column(63 + up, Class.GROUND + Ground.GRASS.ordinal(), false, false);
		}

		@Override
		public Integer bed(int x, int z) {
			int bed = z >= 10 ? 61 - (z - 10) / 3 : 60;
			return bed + (lake ? 8 : 0);
		}
	}

	static void run() {
		// finds_lie_sparse_on_the_sand_by_the_sea_and_not_on_the_grass
		{
			WaterMap map = WaterMap.build(new Shore(false), new int[] {0, 0}, new float[] {0.0f, 0.0f});
			List<Find> finds = map.finds;
			boolean ok = !finds.isEmpty();
			for (Find f : finds) {
				int z = (int) Math.floor(f.pos()[2]);
				ok &= z >= -6 && z < 10 && Math.abs(f.pos()[1] - 63.004) < 1e-6;
			}
			// (about one in fifteen to thirty of the beach's columns within a few blocks of the water)
			float per = (Water.SIDE * 7) / (float) Math.max(finds.size(), 1);
			ok &= per >= 12.0f && per < 32.0f;
			check(ok, "finds lie sparse on the sand by the sea and not on the grass: one in " + per + " columns (" + finds.size() + " finds)");
		}

		// finds_stay_where_they_lie_as_the_map_moves_round_the_player
		{
			WaterMap here = WaterMap.build(new Shore(false), new int[] {0, 0}, new float[] {0.0f, 0.0f});
			WaterMap there = WaterMap.build(new Shore(false), new int[] {37, 3}, new float[] {0.0f, 0.0f});
			// (the columns both maps hold, away from either's edge)
			List<Find> a = here.finds.stream().filter(f -> f.pos()[0] >= -20.0 && f.pos()[0] < 50.0).toList();
			List<Find> b = there.finds.stream().filter(f -> f.pos()[0] >= -20.0 && f.pos()[0] < 50.0).toList();
			check(!a.isEmpty() && a.equals(b), "finds stay where they lie as the map moves round the player (" + a.size() + " in both)");
		}

		// the_finds_take_the_sheets_last_cells
		check((int) Beach.Cell.SCALLOP == Sprites.BEACH_FROM && (int) Beach.Cell.KELP == Sprites.CELLS - 1, "the finds take the sheet's last cells");

		// no_finds_by_a_lake
		{
			WaterMap map = WaterMap.build(new Shore(true), new int[] {0, 0}, new float[] {0.0f, 0.0f});
			check(map.sea != null && map.finds.isEmpty(), "no finds by a lake");
		}
	}
}
