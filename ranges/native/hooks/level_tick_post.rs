fn ranges_level_tick_post(game: &mut crate::game::Game<'_>, dimension: &str) {
    crate::game::ranges_glue::level_tick(game, dimension);
}
