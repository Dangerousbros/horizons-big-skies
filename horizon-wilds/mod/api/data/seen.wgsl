// What the water's passes saw, for `/wilds waves status` and the log (render.rs reads it back a few frames on):
//   0  pixels of still water drawn (the sea, not the land it runs up);
//   1  of those, where the game's own water was found in the world's depth at the map's height;
//   2  pixels of the sea hidden behind something nearer;
//   3  pixels of running water drawn.
// One pixel in 64 is counted (every eighth across and down), so the counting costs next to nothing.
@group(0) @binding(7) var<storage, read_write> seen: array<atomic<u32>, 4>;
fn tally(what: u32, pixel: vec2<f32>) {
    if (u32(pixel.x) & 7u) == 0u && (u32(pixel.y) & 7u) == 0u {
        atomicAdd(&seen[what], 1u);
    }
}
