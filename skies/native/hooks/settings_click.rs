fn skies_settings_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    crate::game::skies_glue::settings_click(game, mod_id, button);
}
