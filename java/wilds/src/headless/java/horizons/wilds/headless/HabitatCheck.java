package horizons.wilds.headless;

import static horizons.wilds.headless.HeadlessCheck.check;

import horizons.wilds.env.Habitat;
import horizons.wilds.env.Habitat.Ground;
import horizons.wilds.env.Habitat.Kind;

/** habitat.rs's tests: biomes read as their places, and every cover names plants that exist. */
final class HabitatCheck {
	private HabitatCheck() {
	}

	static void run() {
		// vanilla_biomes_read_as_the_places_they_are
		Object[][] cases = {
				{"minecraft:plains", Kind.PLAINS},
				{"minecraft:sunflower_plains", Kind.PLAINS},
				{"minecraft:old_growth_pine_taiga", Kind.TAIGA},
				{"minecraft:snowy_taiga", Kind.SNOWY},
				{"minecraft:mangrove_swamp", Kind.SWAMP},
				{"minecraft:bamboo_jungle", Kind.JUNGLE},
				{"minecraft:wooded_badlands", Kind.BADLANDS},
				{"minecraft:deep_frozen_ocean", Kind.SNOWY},
				{"minecraft:warm_ocean", Kind.OCEAN},
				{"minecraft:frozen_peaks", Kind.PEAKS},
				{"minecraft:windswept_savanna", Kind.SAVANNA},
				{"minecraft:dark_forest", Kind.DARK_FOREST},
				{"minecraft:old_growth_birch_forest", Kind.BIRCH},
				{"minecraft:flower_forest", Kind.FOREST},
				{"minecraft:lush_caves", Kind.LUSH_CAVE},
				{"minecraft:nether_wastes", Kind.NETHER},
				{"minecraft:the_end", Kind.END},
				{"minecraft:end_highlands", Kind.END},
				{"minecraft:stony_shore", Kind.BEACH},
				{"minecraft:dripstone_caves", Kind.DRIP_CAVE},
				{"minecraft:deep_dark", Kind.DEEP_DARK},
				// (Ranges' deep caves: their biomes' ids, and other words their names might have)
				{"ranges:crystal_caves", Kind.CRYSTAL},
				{"ranges:mushroom_caves", Kind.MUSHROOM_CAVE},
				{"ranges:copper_caves", Kind.COPPER},
				{"ranges:ice_caves", Kind.ICE_CAVE},
				{"ranges:deep_lush_caves", Kind.DEEP_LUSH},
				{"ranges:amethyst_caverns", Kind.CRYSTAL},
				{"ranges:ice_caverns", Kind.ICE_CAVE},
				{"ranges:cave_river", Kind.CAVE_RIVER},
				// (RC3: no drips in the desert's caves and oases)
				{"ranges:desert_caves", Kind.DRY_CAVE},
				{"ranges:oasis_caves", Kind.DRY_CAVE},
				{"minecraft:desert", Kind.DESERT},
				{"minecraft:mushroom_fields", Kind.MUSHROOM},
				{"minecraft:frozen_river", Kind.SNOWY},
				{"minecraft:ice_spikes", Kind.SNOWY},
				{"minecraft:river", Kind.RIVER},
		};
		StringBuilder wrong = new StringBuilder();
		for (Object[] c : cases) {
			Kind got = Habitat.habitat((String) c[0]).kind;
			if (got != c[1]) {
				wrong.append(' ').append(c[0]).append(" read as ").append(got);
			}
		}
		check(wrong.isEmpty(), cases.length + " vanilla and Ranges biomes read as the places they are" + wrong);

		// every_cover_names_plants_that_exist
		boolean ok = true;
		int covers = 0;
		for (Kind kind : Kind.values()) {
			for (int g = 0; g < Ground.COUNT; g++) {
				for (boolean roofed : new boolean[] {false, true}) {
					Habitat.Cover c = Habitat.cover(kind, Ground.fromIndex(g), roofed);
					covers++;
					ok &= c.density() >= 0.0f && c.density() <= 1.0f;
					ok &= c.density() == 0.0f || c.green().length > 0;
					for (Habitat.Share s : c.green()) {
						ok &= s.species() >= 0 && s.species() < Habitat.SPECIES.length && s.share() > 0.0f;
					}
					for (int s : c.patch()) {
						ok &= s >= 0 && s < Habitat.SPECIES.length;
					}
				}
			}
		}
		check(ok, "every cover (" + covers + ") names plants that exist, its density 0 to 1");
	}
}
