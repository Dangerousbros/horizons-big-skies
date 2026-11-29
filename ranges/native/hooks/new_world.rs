fn ranges_new_world(value: Tag, options: &WorldGen, dir: &Path) -> Tag {
    if !matches!(options.preset, WorldPreset::Normal) {
        return value;
    }
    // (only the Default type: Superflat, Large Biomes, Amplified and Single Biome above stay vanilla's)
    let _ = dir;
    // Ranges' switch on Options > Mods, read as the world is made: a click there saves `mod.ranges:false` to
    // horizon-mods.txt at once (the options screen's `Changed` event), and the file is what the Mods page loads at start.
    let off = horizon_client::mod_list::ModList::load(&horizon_client::logging::shared_dir(&horizon_client::logging::player_dir()))
        .disabled
        .contains("ranges");
    if !horizon_world::worldgen::ranges_terrain::new_worlds_continents(!off) {
        return value;
    }
    Tag::compound([
        ("type", string("minecraft:overworld")),
        (
            "generator",
            Tag::compound([
                ("type", string("minecraft:noise")),
                ("settings", string(horizon_world::worldgen::ranges_terrain::SETTINGS)),
                (
                    "biome_source",
                    Tag::compound([
                        ("type", string("minecraft:multi_noise")),
                        ("preset", string("minecraft:overworld")),
                    ]),
                ),
            ]),
        ),
    ])
}
