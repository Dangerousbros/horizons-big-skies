//! The motes' sprite sheet, drawn here rather than shipped: eight 16 by 16 cells in a row, white and grey so each
//! mote tints its own. The hard-edged cells are pixel art at the game's own grain (16 texels to a block); the soft
//! ones (a firefly's halo, mist) are smooth and sampled smooth.
//!
//! Nothing here touches the game.

pub const CELL: usize = 16;
pub const CELLS: usize = 8;
pub const WIDTH: usize = CELL * CELLS;
pub const HEIGHT: usize = CELL;

/// `.` clear, `W` white, `w` light grey, `g` grey, `k` near black (a body: it stays dark under any tint).
const FLUFF: [&str; 16] = [
    "................",
    "................",
    "......w...w.....",
    "...w...w.w...w..",
    "....w..w.w..w...",
    ".....w.wWw.w....",
    "..www.wWWWw.www.",
    ".....wWWWWWw....",
    "..www.wWWWw.www.",
    ".....w.wgw.w....",
    "....w...g...w...",
    "........g.......",
    "........g.......",
    "........k.......",
    "........k.......",
    "................",
];
const WINGS_OPEN: [&str; 16] = [
    "................",
    "................",
    ".WWW........WWW.",
    "WWWWW......WWWWW",
    "WWgWWW....WWWgWW",
    "WWWWWWW.k.WWWWWW",
    ".WWWWWWWkWWWWWW.",
    "..WWWWWWkWWWWW..",
    "...wWWWWkWWWw...",
    "..wWWWWWkWWWWw..",
    ".wWWgWWWkWWgWWw.",
    ".wWWWWW.k.WWWWw.",
    "..wwWW......WWw.",
    "................",
    "................",
    "................",
];
const WINGS_HALF: [&str; 16] = [
    "................",
    "................",
    "...WW......WW...",
    "..WWWW....WWWW..",
    "..WgWWW..WWWgW..",
    "..WWWWW.k.WWWW..",
    "...WWWWWkWWWW...",
    "....WWWWkWWW....",
    "....wWWWkWWw....",
    "...wWWWWkWWWw...",
    "...wWgWWkWgWw...",
    "...wWWW.k.WWw...",
    "....wW......w...",
    "................",
    "................",
    "................",
];
const WINGS_SHUT: [&str; 16] = [
    "................",
    "................",
    ".....WW..WW.....",
    ".....WWW.WW.....",
    ".....WgWWgW.....",
    "......WWkWW.....",
    "......WWkW......",
    ".......WkW......",
    ".......wkw......",
    "......wWkWw.....",
    "......wgkgw.....",
    "......wWkWw.....",
    ".......w.w......",
    "................",
    "................",
    "................",
];
const SPARKLE: [&str; 16] = [
    "................",
    "................",
    "................",
    "........W.......",
    "........W.......",
    "........W.......",
    ".......wWw......",
    "...WWWWWWWWWW...",
    ".......wWw......",
    "........W.......",
    "........W.......",
    "........W.......",
    "................",
    "................",
    "................",
    "................",
];

fn stamp(pixels: &mut [u8], cell: usize, art: &[&str; 16]) {
    for (y, row) in art.iter().enumerate() {
        for (x, ch) in row.bytes().enumerate() {
            let value = match ch {
                b'W' => 255,
                b'w' => 205,
                b'g' => 140,
                b'k' => 28,
                _ => continue,
            };
            let i = (y * WIDTH + cell * CELL + x) * 4;
            pixels[i..i + 4].copy_from_slice(&[value, value, value, 255]);
        }
    }
}

fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x85EB_CA6B) ^ (y as u32).wrapping_mul(0xC2B2_AE35) ^ 0x5bd1_e995;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xFFFF) as f32 / 65_535.0
}

/// The sheet: `WIDTH` by `HEIGHT` RGBA pixels, rows top first, straight (not premultiplied) alpha.
pub fn sheet() -> Vec<u8> {
    let mut pixels = vec![0u8; WIDTH * HEIGHT * 4];
    // 0: a plain square, the pixel mote
    for y in 0..CELL {
        for x in 0..CELL {
            let i = (y * WIDTH + x) * 4;
            pixels[i..i + 4].copy_from_slice(&[255; 4]);
        }
    }
    // 1: a soft round glow; 7: a ragged puff of mist
    for y in 0..CELL {
        for x in 0..CELL {
            let (dx, dy) = ((x as f32 + 0.5) / CELL as f32 * 2.0 - 1.0, (y as f32 + 0.5) / CELL as f32 * 2.0 - 1.0);
            let r = (dx * dx + dy * dy).sqrt();
            let glow = (1.0 - r).clamp(0.0, 1.0).powf(2.2);
            let i = (y * WIDTH + CELL + x) * 4;
            pixels[i..i + 4].copy_from_slice(&[255, 255, 255, (glow * 255.0) as u8]);
            // (lumps a few pixels across, fading to nothing well inside the cell's edge)
            let lump = 0.5 * hash(x as i32 / 4, y as i32 / 4) + 0.3 * hash(x as i32 / 2 + 9, y as i32 / 2) + 0.2 * hash(x as i32, y as i32 + 5);
            let puff = ((1.0 - r * 1.08).clamp(0.0, 1.0)).powf(1.3) * (0.45 + 0.75 * lump);
            let i = (y * WIDTH + 7 * CELL + x) * 4;
            pixels[i..i + 4].copy_from_slice(&[255, 255, 255, (puff.clamp(0.0, 1.0) * 255.0) as u8]);
        }
    }
    stamp(&mut pixels, 2, &FLUFF);
    stamp(&mut pixels, 3, &WINGS_OPEN);
    stamp(&mut pixels, 4, &WINGS_HALF);
    stamp(&mut pixels, 5, &WINGS_SHUT);
    stamp(&mut pixels, 6, &SPARKLE);
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cell_has_something_and_soft_cells_fade_at_their_edges() {
        let pixels = sheet();
        assert_eq!(pixels.len(), WIDTH * HEIGHT * 4);
        for cell in 0..CELLS {
            let lit = (0..CELL * CELL).filter(|i| pixels[((i / CELL) * WIDTH + cell * CELL + i % CELL) * 4 + 3] > 0).count();
            assert!(lit > 8, "cell {cell}");
        }
        for cell in [1, 7] {
            for k in 0..CELL {
                for (x, y) in [(k, 0), (k, CELL - 1), (0, k), (CELL - 1, k)] {
                    assert!(pixels[(y * WIDTH + cell * CELL + x) * 4 + 3] < 24, "cell {cell} at {x}, {y}");
                }
            }
        }
    }

    #[test]
    fn the_art_is_sixteen_square() {
        for art in [&FLUFF, &WINGS_OPEN, &WINGS_HALF, &WINGS_SHUT, &SPARKLE] {
            assert!(art.iter().all(|row| row.len() == CELL));
        }
    }
}
