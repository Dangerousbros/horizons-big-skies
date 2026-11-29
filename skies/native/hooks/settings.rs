fn skies_settings(game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    crate::game::skies_glue::settings(game, mod_id, buttons);
}
