fn ranges_net_from_client(game: &mut crate::game::Game<'_>, player: u128, channel: &str, data: &[u8]) {
    crate::game::ranges_glue::from_client(game, player, channel, data);
}
