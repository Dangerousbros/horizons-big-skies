fn ranges_new_world(value: Tag, options: &WorldGen, dir: &Path) -> Tag {
    if !matches!(options.preset, WorldPreset::Normal) {
        return value;
    }
    // the game home: <home>/saves/<world>
    let home = dir.parent().and_then(Path::parent);
    if !horizon_world::worldgen::ranges_terrain::new_worlds_continents(home) {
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
