fn ranges_chunk_load(game: &mut crate::game::Game<'_>, dimension: &str, chunk: [i32; 2], new: bool) {
    crate::game::ranges_glue::chunk_load(game, dimension, chunk, new);
}
