fn rivers_net_from_server(game: &mut crate::game::Game<'_>, channel: &str, data: &[u8]) {
    crate::game::rivers_glue::from_server(game, channel, data);
}
