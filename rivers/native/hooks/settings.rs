fn rivers_settings(game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    crate::game::rivers_glue::settings(game, mod_id, buttons);
}
