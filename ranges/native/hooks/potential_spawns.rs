fn ranges_potential_spawns(
    game: &crate::game::Game<'_>,
    dimension: &str,
    category: &str,
    pos: [i32; 3],
    entries: &mut Vec<horizon_client::biome::SpawnEntry>,
) {
    crate::game::ranges_glue::potential_spawns(game, dimension, category, pos, entries);
}
