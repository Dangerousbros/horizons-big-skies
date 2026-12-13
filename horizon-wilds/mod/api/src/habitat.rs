//! What lives where: a biome's name read as a habitat, and the plants that fill the gaps in its ground.
//!
//! Nothing here touches the game: the names are vanilla's biome ids (a data pack's or a mod's own biome falls back on
//! the words in its name), so the tables are tested and previewed without it.

/// The broad kind of place a biome is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Plains,
    Meadow,
    Forest,
    Birch,
    DarkForest,
    Taiga,
    Jungle,
    Swamp,
    Savanna,
    Desert,
    Badlands,
    Snowy,
    Peaks,
    Beach,
    Ocean,
    River,
    Mushroom,
    Cherry,
    PaleGarden,
    LushCave,
    DripCave,
    DeepDark,
    /// Ranges' deep caves (`ranges/docs/caves.md`), each with its own sound: a lake of moss and dripleaf under a
    /// skylight or two, a hall of crystals, a forest of giant mushrooms, copper round a trial chamber, ice, and a river
    /// running through its tunnel.
    DeepLush,
    Crystal,
    MushroomCave,
    Copper,
    IceCave,
    CaveRiver,
    Nether,
    End,
}

/// A habitat: how warm, wet and wooded it is, and how much of each kind of life it holds (each 0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Habitat {
    pub kind: Kind,
    /// 0 frozen, 0.5 temperate, 1 scorching.
    pub temp: f32,
    pub wet: f32,
    pub birds: f32,
    pub crickets: f32,
    pub cicadas: f32,
    pub frogs: f32,
    pub owls: f32,
    pub pollen: f32,
    pub fireflies: f32,
    pub butterflies: f32,
    /// Heat shimmer over the ground at midday.
    pub heat: f32,
}

impl Habitat {
    const fn new(kind: Kind, temp: f32, wet: f32) -> Self {
        Self {
            kind,
            temp,
            wet,
            birds: 0.0,
            crickets: 0.0,
            cicadas: 0.0,
            frogs: 0.0,
            owls: 0.0,
            pollen: 0.0,
            fireflies: 0.0,
            butterflies: 0.0,
            heat: 0.0,
        }
    }
    /// Birds, crickets, cicadas, frogs, owls.
    const fn voices(mut self, birds: f32, crickets: f32, cicadas: f32, frogs: f32, owls: f32) -> Self {
        self.birds = birds;
        self.crickets = crickets;
        self.cicadas = cicadas;
        self.frogs = frogs;
        self.owls = owls;
        self
    }
    /// Pollen, fireflies, butterflies, heat.
    const fn air(mut self, pollen: f32, fireflies: f32, butterflies: f32, heat: f32) -> Self {
        self.pollen = pollen;
        self.fireflies = fireflies;
        self.butterflies = butterflies;
        self.heat = heat;
        self
    }
    /// Whether it has weather and a sky worth listening to.
    pub fn overworld(&self) -> bool {
        !matches!(self.kind, Kind::Nether | Kind::End)
    }
}

/// The habitat of biome `name` (`minecraft:plains`, a data pack's `terralith:alpha_islands`).
pub fn habitat(name: &str) -> Habitat {
    let path = name.rsplit(':').next().unwrap_or(name);
    let has = |word: &str| path.contains(word);
    use Kind::*;
    // (the order matters: the more particular words first)
    if has("nether") || has("basalt") || has("crimson") || has("warped") || has("soul_sand") {
        return Habitat::new(Nether, 1.0, 0.0).air(0.0, 0.0, 0.0, 0.55);
    }
    if has("end_") || path == "the_end" || has("_end") || has("the_void") {
        return Habitat::new(End, 0.3, 0.0);
    }
    if has("deep_dark") {
        return Habitat::new(DeepDark, 0.4, 0.3);
    }
    // (Ranges' deep caves, by the words their biomes' names will have: before the vanilla caves', and before the
    // mushroom fields' and the frozen lands'. Birds in the deep lush cave only, near its skylights: the land's top's
    // creatures are faded out under it, `soundscape::scene`)
    let cave = has("cave") || has("cavern") || has("underground") || has("grotto");
    if has("deep_lush") || cave && has("lush") && !has("lush_caves") {
        return Habitat::new(DeepLush, 0.6, 1.0).voices(0.35, 0.0, 0.0, 0.25, 0.0).air(0.25, 0.5, 0.0, 0.0);
    }
    if has("crystal") || has("amethyst") || has("geode") {
        return Habitat::new(Crystal, 0.45, 0.4);
    }
    if cave && (has("mushroom") || has("fung") || has("mycel")) {
        return Habitat::new(MushroomCave, 0.55, 0.9);
    }
    if has("copper") {
        return Habitat::new(Copper, 0.45, 0.4);
    }
    if cave && (has("ice") || has("frozen") || has("glacier")) {
        return Habitat::new(IceCave, 0.0, 0.5);
    }
    if cave && (has("river") || has("stream")) {
        return Habitat::new(CaveRiver, 0.45, 1.0);
    }
    if has("lush_caves") {
        return Habitat::new(LushCave, 0.6, 0.9).voices(0.0, 0.0, 0.0, 0.25, 0.0).air(0.25, 0.5, 0.0, 0.0);
    }
    if has("dripstone") || has("cave") {
        return Habitat::new(DripCave, 0.45, 0.6);
    }
    if has("mushroom") {
        return Habitat::new(Mushroom, 0.6, 0.8).voices(0.05, 0.3, 0.0, 0.2, 0.0).air(0.5, 0.35, 0.0, 0.0);
    }
    if has("pale_garden") {
        // (a place that is quiet on purpose)
        return Habitat::new(PaleGarden, 0.5, 0.6).voices(0.0, 0.0, 0.0, 0.0, 0.1).air(0.15, 0.0, 0.0, 0.0);
    }
    if has("cherry") {
        return Habitat::new(Cherry, 0.5, 0.6).voices(0.9, 0.5, 0.0, 0.0, 0.2).air(0.7, 0.5, 0.9, 0.0);
    }
    if has("swamp") || has("mangrove") || has("marsh") || has("bog") {
        return Habitat::new(Swamp, 0.7, 1.0).voices(0.45, 0.8, 0.15, 1.0, 0.3).air(0.35, 1.0, 0.25, 0.0);
    }
    if has("jungle") || has("rainforest") || has("tropic") {
        return Habitat::new(Jungle, 0.9, 0.95).voices(1.0, 0.9, 0.7, 0.5, 0.1).air(0.5, 0.7, 0.7, 0.0);
    }
    if has("badlands") || has("mesa") {
        // (the dry country sounds empty: a bird far off now and then, a few insects; Badlands as the desert)
        return Habitat::new(Badlands, 1.0, 0.0).voices(0.35, 0.3, 0.15, 0.0, 0.05).air(0.2, 0.0, 0.0, 0.9);
    }
    if has("desert") || has("dune") {
        // (its birds are a hawk or crow far off, rarely; no cicadas; a cricket here and there at night)
        return Habitat::new(Desert, 1.0, 0.0).voices(0.35, 0.25, 0.0, 0.0, 0.05).air(0.15, 0.0, 0.0, 1.0);
    }
    if has("savanna") || has("shrub") || has("steppe") {
        // (birds through the day, cicadas in bursts in the heat, crickets and a katydid at night)
        return Habitat::new(Savanna, 0.9, 0.2).voices(0.7, 0.7, 0.6, 0.0, 0.15).air(0.5, 0.15, 0.3, 0.6);
    }
    if has("frozen_ocean") || has("frozen_river") {
        return Habitat::new(Snowy, 0.0, 0.5).voices(0.05, 0.0, 0.0, 0.0, 0.0);
    }
    if has("ocean") {
        let temp = if has("warm") { 0.8 } else if has("cold") { 0.3 } else { 0.5 };
        return Habitat::new(Ocean, temp, 1.0).voices(0.15, 0.0, 0.0, 0.0, 0.0);
    }
    if has("river") {
        return Habitat::new(River, 0.5, 1.0).voices(0.6, 0.5, 0.0, 0.45, 0.15).air(0.4, 0.6, 0.4, 0.0);
    }
    if has("snowy_beach") {
        return Habitat::new(Snowy, 0.05, 0.5).voices(0.1, 0.0, 0.0, 0.0, 0.0);
    }
    if has("beach") || has("shore") || has("coast") {
        return Habitat::new(Beach, 0.6, 0.7).voices(0.35, 0.2, 0.0, 0.0, 0.0).air(0.15, 0.1, 0.1, 0.25);
    }
    if has("peaks") || has("stony") || has("windswept") || has("mountain") || has("alpine") {
        let temp = if has("frozen") || has("jagged") { 0.0 } else { 0.25 };
        return Habitat::new(Peaks, temp, 0.3).voices(0.2, 0.05, 0.0, 0.0, 0.05).air(0.1, 0.0, 0.0, 0.0);
    }
    if has("snowy") || has("frozen") || has("ice") || has("grove") || has("tundra") {
        let wooded = has("taiga") || has("grove");
        let birds = if wooded { 0.3 } else { 0.1 };
        return Habitat::new(Snowy, 0.05, 0.4).voices(birds, 0.0, 0.0, 0.0, if wooded { 0.5 } else { 0.1 });
    }
    if has("taiga") || has("pine") || has("spruce") || has("boreal") {
        return Habitat::new(Taiga, 0.3, 0.6).voices(0.55, 0.3, 0.0, 0.05, 0.9).air(0.4, 0.2, 0.1, 0.0);
    }
    if has("dark_forest") {
        return Habitat::new(DarkForest, 0.5, 0.7).voices(0.45, 0.6, 0.0, 0.1, 1.0).air(0.3, 0.6, 0.1, 0.0);
    }
    if has("birch") {
        return Habitat::new(Birch, 0.5, 0.55).voices(1.0, 0.6, 0.0, 0.05, 0.5).air(0.7, 0.5, 0.6, 0.0);
    }
    if has("meadow") {
        return Habitat::new(Meadow, 0.4, 0.6).voices(0.7, 0.8, 0.0, 0.0, 0.1).air(1.0, 0.4, 1.0, 0.0);
    }
    if has("forest") || has("wood") || has("grove") {
        let flowers = if has("flower") { 1.0 } else { 0.5 };
        return Habitat::new(Forest, 0.5, 0.6).voices(1.0, 0.7, 0.05, 0.1, 0.7).air(0.6, 0.6, flowers, 0.0);
    }
    // plains, sunflower plains, and anything not known: open, temperate ground
    Habitat::new(Plains, 0.55, 0.4).voices(0.6, 1.0, 0.1, 0.0, 0.1).air(0.8, 0.4, 0.6, 0.1)
}

// ---- undergrowth --------------------------------------------------------------------------------------------------

/// The ground a plant stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Ground {
    Grass = 0,
    Dirt = 1,
    Podzol = 2,
    Sand = 3,
    RedSand = 4,
    Moss = 5,
    Mud = 6,
    Mycelium = 7,
    Snow = 8,
    Stone = 9,
    Gravel = 10,
}

impl Ground {
    pub const COUNT: usize = 11;
    /// The texture of its top, for its average colour (the light a plant on it is drawn in is read off the ground).
    pub fn texture(self) -> &'static str {
        match self {
            Ground::Grass => "block/grass_block_top",
            Ground::Dirt => "block/dirt",
            Ground::Podzol => "block/podzol_top",
            Ground::Sand => "block/sand",
            Ground::RedSand => "block/red_sand",
            Ground::Moss => "block/moss_block",
            Ground::Mud => "block/mud",
            Ground::Mycelium => "block/mycelium_top",
            Ground::Snow => "block/snow",
            Ground::Stone => "block/stone",
            Ground::Gravel => "block/gravel",
        }
    }
    pub fn from_index(i: u8) -> Self {
        const ALL: [Ground; Ground::COUNT] = [
            Ground::Grass,
            Ground::Dirt,
            Ground::Podzol,
            Ground::Sand,
            Ground::RedSand,
            Ground::Moss,
            Ground::Mud,
            Ground::Mycelium,
            Ground::Snow,
            Ground::Stone,
            Ground::Gravel,
        ];
        ALL[(i as usize).min(Ground::COUNT - 1)]
    }
}

/// How a plant's texture is coloured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    None,
    /// The biome's grass colour, as short grass and ferns take it.
    Grass,
}

/// A plant of the undergrowth: a vanilla texture drawn as two crossed planes, as its block is.
#[derive(Clone, Copy, Debug)]
pub struct Species {
    /// The texture, as the player's resource packs give it.
    pub texture: &'static str,
    pub tint: Tint,
    /// Its height in blocks at scale 1, and how much smaller or larger one may be.
    pub height: f32,
    pub vary: f32,
    /// How far its top bends in the wind (grass more than a bush).
    pub sway: f32,
}

const fn plant(texture: &'static str, tint: Tint, height: f32, vary: f32, sway: f32) -> Species {
    Species { texture, tint, height, vary, sway }
}

pub const GRASS: u8 = 0;
pub const FERN: u8 = 1;
pub const DANDELION: u8 = 2;
pub const POPPY: u8 = 3;
pub const AZURE_BLUET: u8 = 4;
pub const OXEYE_DAISY: u8 = 5;
pub const CORNFLOWER: u8 = 6;
pub const ALLIUM: u8 = 7;
pub const BLUE_ORCHID: u8 = 8;
pub const LILY_OF_THE_VALLEY: u8 = 9;
pub const DEAD_BUSH: u8 = 10;
pub const DRY_GRASS: u8 = 11;
pub const TALL_DRY_GRASS: u8 = 12;
pub const BUSH: u8 = 13;
pub const BROWN_MUSHROOM: u8 = 14;
pub const RED_MUSHROOM: u8 = 15;
pub const BERRY_BUSH: u8 = 16;
pub const RED_TULIP: u8 = 17;
pub const PINK_TULIP: u8 = 18;
pub const WHITE_TULIP: u8 = 19;
pub const ORANGE_TULIP: u8 = 20;

/// Every plant, by its index (the constants above).
pub const SPECIES: [Species; 21] = [
    plant("block/short_grass", Tint::Grass, 0.9, 0.35, 1.0),
    plant("block/fern", Tint::Grass, 0.95, 0.25, 0.8),
    plant("block/dandelion", Tint::None, 0.9, 0.15, 0.5),
    plant("block/poppy", Tint::None, 0.9, 0.15, 0.5),
    plant("block/azure_bluet", Tint::None, 0.9, 0.15, 0.5),
    plant("block/oxeye_daisy", Tint::None, 0.95, 0.15, 0.5),
    plant("block/cornflower", Tint::None, 0.95, 0.15, 0.5),
    plant("block/allium", Tint::None, 0.95, 0.15, 0.5),
    plant("block/blue_orchid", Tint::None, 0.9, 0.15, 0.5),
    plant("block/lily_of_the_valley", Tint::None, 0.9, 0.15, 0.5),
    plant("block/dead_bush", Tint::None, 0.85, 0.3, 0.25),
    plant("block/short_dry_grass", Tint::None, 0.9, 0.3, 0.9),
    plant("block/tall_dry_grass", Tint::None, 1.0, 0.2, 0.9),
    plant("block/bush", Tint::Grass, 0.9, 0.25, 0.35),
    plant("block/brown_mushroom", Tint::None, 0.8, 0.3, 0.0),
    plant("block/red_mushroom", Tint::None, 0.8, 0.3, 0.0),
    plant("block/sweet_berry_bush_stage0", Tint::None, 0.9, 0.2, 0.3),
    plant("block/red_tulip", Tint::None, 0.9, 0.15, 0.5),
    plant("block/pink_tulip", Tint::None, 0.9, 0.15, 0.5),
    plant("block/white_tulip", Tint::None, 0.9, 0.15, 0.5),
    plant("block/orange_tulip", Tint::None, 0.9, 0.15, 0.5),
];

/// What grows on a kind of ground in a kind of place: how much of the open ground gets a plant (0 to 1, before the
/// player's density setting), the plants of its green cover with their shares, and the flowers that come in patches.
#[derive(Clone, Copy, Debug)]
pub struct Cover {
    pub density: f32,
    pub green: &'static [(u8, f32)],
    /// How often a patch of ground is a flower patch, and the flowers a patch may be of (one kind a patch).
    pub flowers: f32,
    pub patch: &'static [u8],
}

const BARE: Cover = Cover { density: 0.0, green: &[], flowers: 0.0, patch: &[] };

/// The cover of `ground` in a `kind` of place; under a cave's roof only moss and grass keep theirs (lush caves).
pub fn cover(kind: Kind, ground: Ground, roofed: bool) -> Cover {
    use Ground as G;
    use Kind::*;
    if roofed {
        return match ground {
            G::Moss => Cover { density: 0.3, green: &[(GRASS, 1.0), (FERN, 0.3)], flowers: 0.0, patch: &[] },
            G::Grass => Cover { density: 0.15, green: &[(GRASS, 1.0)], flowers: 0.0, patch: &[] },
            _ => BARE,
        };
    }
    match (kind, ground) {
        (Nether | End | DeepDark | DripCave | Crystal | Copper | IceCave | CaveRiver | Ocean, _) => BARE,
        (_, G::Snow | G::Stone | G::Gravel) => BARE,
        (_, G::Moss) => Cover { density: 0.3, green: &[(GRASS, 1.0), (FERN, 0.4)], flowers: 0.0, patch: &[] },
        (_, G::Mycelium) => Cover {
            density: 0.05,
            green: &[(BROWN_MUSHROOM, 1.0), (RED_MUSHROOM, 0.6)],
            flowers: 0.0,
            patch: &[],
        },
        (Desert, G::Sand) => Cover {
            density: 0.035,
            green: &[(DRY_GRASS, 1.0), (TALL_DRY_GRASS, 0.35), (DEAD_BUSH, 0.25)],
            flowers: 0.0,
            patch: &[],
        },
        (Badlands, G::RedSand | G::Sand) => Cover {
            density: 0.045,
            green: &[(DRY_GRASS, 1.0), (DEAD_BUSH, 0.5), (TALL_DRY_GRASS, 0.3)],
            flowers: 0.0,
            patch: &[],
        },
        // dune grass above the tide line
        (Beach, G::Sand) => Cover { density: 0.03, green: &[(DRY_GRASS, 1.0)], flowers: 0.0, patch: &[] },
        (_, G::Sand | G::RedSand) => BARE,
        (Swamp, G::Mud) => Cover { density: 0.06, green: &[(GRASS, 1.0), (BROWN_MUSHROOM, 0.2)], flowers: 0.0, patch: &[] },
        (_, G::Mud) => BARE,
        (Taiga, G::Podzol) | (_, G::Podzol) => Cover {
            density: 0.14,
            green: &[(FERN, 1.0), (BROWN_MUSHROOM, 0.12), (RED_MUSHROOM, 0.05), (BERRY_BUSH, 0.08)],
            flowers: 0.0,
            patch: &[],
        },
        (Savanna | Badlands | Desert, G::Dirt) => Cover { density: 0.05, green: &[(DRY_GRASS, 1.0)], flowers: 0.0, patch: &[] },
        (_, G::Dirt) => Cover { density: 0.03, green: &[(GRASS, 1.0)], flowers: 0.0, patch: &[] },
        (Plains, G::Grass) => Cover {
            density: 0.3,
            green: &[(GRASS, 1.0)],
            flowers: 0.1,
            patch: &[DANDELION, POPPY, AZURE_BLUET, OXEYE_DAISY, CORNFLOWER],
        },
        (Meadow, G::Grass) => Cover {
            density: 0.4,
            green: &[(GRASS, 1.0)],
            flowers: 0.3,
            patch: &[DANDELION, POPPY, AZURE_BLUET, OXEYE_DAISY, CORNFLOWER, ALLIUM],
        },
        (Cherry, G::Grass) => Cover {
            density: 0.3,
            green: &[(GRASS, 1.0)],
            flowers: 0.15,
            patch: &[PINK_TULIP, WHITE_TULIP, AZURE_BLUET],
        },
        (Forest, G::Grass) => Cover {
            density: 0.24,
            green: &[(GRASS, 1.0), (FERN, 0.2), (BUSH, 0.12)],
            flowers: 0.1,
            patch: &[DANDELION, POPPY, LILY_OF_THE_VALLEY, RED_TULIP, ORANGE_TULIP, ALLIUM],
        },
        (Birch, G::Grass) => Cover {
            density: 0.26,
            green: &[(GRASS, 1.0), (BUSH, 0.1)],
            flowers: 0.12,
            patch: &[LILY_OF_THE_VALLEY, DANDELION, OXEYE_DAISY, WHITE_TULIP],
        },
        (DarkForest, G::Grass) => Cover {
            density: 0.16,
            green: &[(GRASS, 1.0), (FERN, 0.4), (BROWN_MUSHROOM, 0.12), (RED_MUSHROOM, 0.08)],
            flowers: 0.0,
            patch: &[],
        },
        (PaleGarden, G::Grass) => Cover { density: 0.1, green: &[(GRASS, 1.0)], flowers: 0.0, patch: &[] },
        (Taiga, G::Grass) => Cover {
            density: 0.24,
            green: &[(FERN, 1.0), (GRASS, 0.6), (BERRY_BUSH, 0.06)],
            flowers: 0.02,
            patch: &[DANDELION, POPPY],
        },
        (Jungle, G::Grass) => Cover {
            density: 0.4,
            green: &[(GRASS, 1.0), (FERN, 0.9), (BUSH, 0.25)],
            flowers: 0.03,
            patch: &[BLUE_ORCHID, ALLIUM],
        },
        (Swamp, G::Grass) => Cover {
            density: 0.26,
            green: &[(GRASS, 1.0), (FERN, 0.25), (BROWN_MUSHROOM, 0.05)],
            flowers: 0.08,
            patch: &[BLUE_ORCHID],
        },
        (Savanna, G::Grass) => Cover {
            density: 0.32,
            green: &[(GRASS, 1.0), (DRY_GRASS, 0.5), (TALL_DRY_GRASS, 0.15)],
            flowers: 0.0,
            patch: &[],
        },
        (Peaks, G::Grass) => Cover { density: 0.12, green: &[(GRASS, 1.0)], flowers: 0.03, patch: &[AZURE_BLUET] },
        (Snowy, G::Grass) => Cover { density: 0.05, green: &[(GRASS, 1.0)], flowers: 0.0, patch: &[] },
        (Beach | River, G::Grass) => Cover { density: 0.22, green: &[(GRASS, 1.0)], flowers: 0.04, patch: &[DANDELION] },
        (Mushroom | Badlands | Desert | LushCave | DeepLush | MushroomCave, G::Grass) => Cover { density: 0.2, green: &[(GRASS, 1.0)], flowers: 0.0, patch: &[] },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vanilla_biomes_read_as_the_places_they_are() {
        for (name, kind) in [
            ("minecraft:plains", Kind::Plains),
            ("minecraft:sunflower_plains", Kind::Plains),
            ("minecraft:old_growth_pine_taiga", Kind::Taiga),
            ("minecraft:snowy_taiga", Kind::Snowy),
            ("minecraft:mangrove_swamp", Kind::Swamp),
            ("minecraft:bamboo_jungle", Kind::Jungle),
            ("minecraft:wooded_badlands", Kind::Badlands),
            ("minecraft:deep_frozen_ocean", Kind::Snowy),
            ("minecraft:warm_ocean", Kind::Ocean),
            ("minecraft:frozen_peaks", Kind::Peaks),
            ("minecraft:windswept_savanna", Kind::Savanna),
            ("minecraft:dark_forest", Kind::DarkForest),
            ("minecraft:old_growth_birch_forest", Kind::Birch),
            ("minecraft:flower_forest", Kind::Forest),
            ("minecraft:lush_caves", Kind::LushCave),
            ("minecraft:nether_wastes", Kind::Nether),
            ("minecraft:the_end", Kind::End),
            ("minecraft:end_highlands", Kind::End),
            ("minecraft:stony_shore", Kind::Beach),
            ("minecraft:dripstone_caves", Kind::DripCave),
            ("minecraft:deep_dark", Kind::DeepDark),
            // (Ranges' deep caves: their biomes' ids (claude/ranges-caves 8c35193; the deep lush lake is vanilla's
            // lush_caves), and other words their names might have; the surface's own kept apart)
            ("ranges:crystal_caves", Kind::Crystal),
            ("ranges:mushroom_caves", Kind::MushroomCave),
            ("ranges:copper_caves", Kind::Copper),
            ("ranges:ice_caves", Kind::IceCave),
            ("ranges:deep_lush_caves", Kind::DeepLush),
            ("ranges:amethyst_caverns", Kind::Crystal),
            ("ranges:ice_caverns", Kind::IceCave),
            ("ranges:cave_river", Kind::CaveRiver),
            ("minecraft:mushroom_fields", Kind::Mushroom),
            ("minecraft:frozen_river", Kind::Snowy),
            ("minecraft:ice_spikes", Kind::Snowy),
            ("minecraft:river", Kind::River),
        ] {
            assert_eq!(habitat(name).kind, kind, "{name}");
        }
    }

    #[test]
    fn every_cover_names_plants_that_exist() {
        use Kind::*;
        let kinds = [
            Plains, Meadow, Forest, Birch, DarkForest, Taiga, Jungle, Swamp, Savanna, Desert, Badlands, Snowy, Peaks,
            Beach, Ocean, River, Mushroom, Cherry, PaleGarden, LushCave, DripCave, DeepDark, DeepLush, Crystal, MushroomCave, Copper,
            IceCave, CaveRiver, Nether, End,
        ];
        for kind in kinds {
            for g in 0..Ground::COUNT as u8 {
                for roofed in [false, true] {
                    let c = cover(kind, Ground::from_index(g), roofed);
                    assert!((0.0..=1.0).contains(&c.density));
                    assert!(c.density == 0.0 || !c.green.is_empty());
                    for &(s, share) in c.green {
                        assert!((s as usize) < SPECIES.len() && share > 0.0);
                    }
                    for &s in c.patch {
                        assert!((s as usize) < SPECIES.len());
                    }
                }
            }
        }
    }
}
