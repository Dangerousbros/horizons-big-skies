fn rivers_mesh_section(region: &[[Option<&crate::chunk::Chunk>; 3]; 3], sy: i32) {
    crate::rivers_flow::section(region, sy);
}
