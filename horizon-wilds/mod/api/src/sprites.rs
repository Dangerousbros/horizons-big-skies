//! The motes' sprite sheet, drawn here rather than shipped: twenty-eight 16 by 16 cells in a row, white and grey so each
//! mote tints its own. The hard-edged cells are pixel art at the game's own grain (16 texels to a block); the soft
//! ones (a firefly's halo, mist, foam, steam, a swirl) are smooth and sampled smooth. The last eight are falling
//! leaves (wind.rs): this mod's own little leaves until the game's resources are read, then the game's own leaf
//! sprites in their place (`leaf_art`), so a resource pack's leaves fall too. After them, what the sea leaves on a
//! beach (beach.rs): shells, a starfish, a pebble, a mussel, driftwood, wrack, seen from above, pixel art too.
//!
//! Nothing here touches the game.

pub const CELL: usize = 16;
pub const CELLS: usize = 28;
/// The first of the soft cells past the glow (mist, foam, a streak, a plume, a swirl): motes.wgsl samples these smooth.
/// (Written into motes.wgsl by hand; a test holds the two together.)
#[cfg_attr(not(test), allow(dead_code))]
pub const SOFT_FROM: usize = 7;
pub const WIDTH: usize = CELL * CELLS;

/// The leaves' cells (wind.rs), sharp pixel art like the game's: the first of them, and each kind's first and how many.
pub mod leaf {
    /// (Written into motes.wgsl by hand as `LEAF_FROM`; a test holds the two together.)
    pub const FROM: usize = 12;
    pub const COUNT: usize = 8;
    pub const TINTED: f32 = 12.0;
    pub const TINTED_N: u32 = 2;
    pub const CHERRY: f32 = 14.0;
    pub const CHERRY_N: u32 = 2;
    pub const PALE_OAK: f32 = 16.0;
    pub const RED_POPLAR: f32 = 17.0;
    pub const ORANGE_POPLAR: f32 = 18.0;
    pub const YELLOW_POPLAR: f32 = 19.0;
    /// The game's own textures for each leaf cell in turn (`particle/leaf_0`, ...): one of each kind's dozen turns
    /// (the game draws a falling leaf as one of them, turning; here the quad turns).
    pub const TEXTURES: [&str; COUNT] = [
        "particle/leaf_0",
        "particle/leaf_6",
        "particle/cherry_0",
        "particle/cherry_5",
        "particle/pale_oak_0",
        "particle/red_poplar_1",
        "particle/orange_poplar_1",
        "particle/yellow_poplar_1",
    ];
}
pub const HEIGHT: usize = CELL;

/// The beach's finds' cells (beach.rs), after the leaves.
pub const BEACH_FROM: usize = 20;

/// What the sea leaves on a beach (beach.rs), lying flat, seen from above: tinted each its own colour.
const SCALLOP: [&str; 16] = [
    "................",
    "................",
    "....wWwWwWwW....",
    "...wWgWgWgWgW...",
    "..wWgWgWgWgWgW..",
    "..WgWgWgWgWgWg..",
    "..wWgWgWgWgWgw..",
    "...WgWgWgWgWg...",
    "...wWgWgWgWgw...",
    "....WgWgWgWg....",
    ".....WgWgWg.....",
    "......WgWg......",
    ".....gWWWWg.....",
    ".....gwggwg.....",
    "................",
    "................",
];
const CONCH: [&str; 16] = [
    "................",
    "................",
    "..........gg....",
    ".........gWwg...",
    "........gWWWw...",
    ".......wWWgWw...",
    "......wWWgWWg...",
    ".....wWWgWWw....",
    "....wWWgWWWg....",
    "...wWWWWWWw.....",
    "..wWWWgWWwg.....",
    "..wWWgWWwg......",
    "...gwWWwg.......",
    "....ggg.........",
    "................",
    "................",
];
const COCKLE: [&str; 16] = [
    "................",
    "................",
    "................",
    ".....wWwWwW.....",
    "....wWgWgWgW....",
    "...wWgWgWgWgw...",
    "...WgWgWgWgWg...",
    "...wWgWgWgWgw...",
    "...WgWgWgWgWg...",
    "....WgWgWgWg....",
    ".....gWgWgg.....",
    "......gWWg......",
    "................",
    "................",
    "................",
    "................",
];
const STARFISH: [&str; 16] = [
    "................",
    ".......ww.......",
    ".......Ww.......",
    "......wWWw......",
    "......WgWW......",
    "ww...wWWWWw...ww",
    ".wWWWWWgWWWWWWw.",
    "..wWWgWWWWgWWw..",
    "....wWWWWWWw....",
    "....wWWgWWWw....",
    "...wWWw..wWWw...",
    "...WWw....wWW...",
    "..wWw......wWw..",
    "..Ww........wW..",
    ".ww..........ww.",
    "................",
];
const PEBBLE: [&str; 16] = [
    "................",
    "................",
    "................",
    "................",
    "......wwww......",
    "....wWWWWWWw....",
    "...wWWWWWWWWw...",
    "...WWWWWWWWWg...",
    "...wWWWWWWWgg...",
    "....gWWWWWgg....",
    ".....gggggg.....",
    "................",
    "................",
    "................",
    "................",
    "................",
];
const MUSSEL: [&str; 16] = [
    "................",
    "................",
    "...........gg...",
    "..........gWWg..",
    ".........gWWWw..",
    "........gWWWWg..",
    ".......gWWWWWg..",
    "......gWWWWWg...",
    ".....gWWWWWWg...",
    "....gWWWWWWg....",
    "...gWWWWWwg.....",
    "...gWWWwgg......",
    "....gggg........",
    "................",
    "................",
    "................",
];
const DRIFTWOOD: [&str; 16] = [
    "................",
    "................",
    "................",
    "................",
    "................",
    "..gggwwwwggwww..",
    ".gWWWWwWWWWWWWg.",
    "gWWgWWWWWwWWgWWg",
    "gWwWWWWgWWWWWWWg",
    ".gWWWWWWWWgWWWg.",
    "..ggwwwggwwwggg.",
    "................",
    "................",
    "................",
    "................",
    "................",
];
const KELP: [&str; 16] = [
    "................",
    "...g............",
    "...wg......g....",
    "....wg....gw....",
    ".....wg..gw.....",
    "..g...wggw...g..",
    "..wg..gWWg..gw..",
    "...wgwWWWWwgw...",
    "....gWWgWWWg....",
    "...gwWWWWgWwg...",
    "..gw.gWWWWg.wg..",
    ".gw..wg..gw..wg.",
    ".w..wg....gw..w.",
    "....g......g....",
    "................",
    "................",
];

const BEACH_ART: [&[&str; 16]; 8] = [&SCALLOP, &CONCH, &COCKLE, &STARFISH, &PEBBLE, &MUSSEL, &DRIFTWOOD, &KELP];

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

/// The leaves until the game's are read: `#` a dark texel, `+` a mid one, `o` a light one; and each cell's colour
/// (white for the grey leaf the game tints).
const LEAF_ART: [([&str; 5], [u8; 3]); leaf::COUNT] = [
    (["....+", ".oo+.", "oo+#.", "o+##.", "##..."], [255, 255, 255]),
    (["++...", "#o++.", "##o+.", ".##o.", "....o"], [255, 255, 255]),
    ([".o+..", "oo+..", "o++..", ".....", "....."], [247, 180, 214]),
    (["+o...", "o++..", ".+o..", ".....", "....."], [226, 120, 176]),
    (["....+", ".oo+.", "oo+#.", "o+##.", "##..."], [128, 133, 125]),
    (["....+", ".oo+.", "oo+#.", "o+##.", "##..."], [205, 58, 44]),
    (["....+", ".oo+.", "oo+#.", "o+##.", "##..."], [232, 128, 42]),
    (["....+", ".oo+.", "oo+#.", "o+##.", "##..."], [250, 196, 40]),
];

/// Writes a small texture (`w` by `h`, RGBA) into leaf cell `k` of `pixels` (`stride` pixels a row), scaled up by
/// whole texels to fill the cell as near as it can, and centred.
fn blit_leaf(pixels: &mut [u8], stride: usize, k: usize, w: usize, h: usize, rgba: &[u8]) {
    let scale = (CELL / w.max(h).max(1)).max(1);
    let (ox, oy) = ((CELL - (w * scale).min(CELL)) / 2, (CELL - (h * scale).min(CELL)) / 2);
    let x0 = k * CELL;
    for y in 0..CELL {
        for x in 0..CELL {
            let i = (y * stride + x0 + x) * 4;
            pixels[i..i + 4].copy_from_slice(&[0; 4]);
        }
    }
    for ty in 0..h {
        for tx in 0..w {
            let t = &rgba[(ty * w + tx) * 4..(ty * w + tx) * 4 + 4];
            for sy in 0..scale {
                for sx in 0..scale {
                    let (x, y) = (ox + tx * scale + sx, oy + ty * scale + sy);
                    if x < CELL && y < CELL {
                        let i = (y * stride + x0 + x) * 4;
                        pixels[i..i + 4].copy_from_slice(t);
                    }
                }
            }
        }
    }
}

/// The leaf cells, `leaf::COUNT * CELL` by `CELL` RGBA, made from the game's own textures where `texture` gives them
/// (name to width, height and RGBA pixels), this mod's own art where it doesn't. Written over the sheet from
/// `leaf::FROM`.
pub fn leaf_art(texture: &dyn Fn(&str) -> Option<(u32, u32, Vec<u8>)>) -> Vec<u8> {
    let stride = leaf::COUNT * CELL;
    let mut pixels = vec![0u8; stride * CELL * 4];
    for k in 0..leaf::COUNT {
        match texture(leaf::TEXTURES[k]).filter(|(w, h, rgba)| *w > 0 && *h > 0 && *w <= 16 && *h <= 64 && rgba.len() >= (*w * *w * 4) as usize) {
            // (an animated texture is its frames one under another: the first will do)
            Some((w, _, rgba)) => blit_leaf(&mut pixels, stride, k, w as usize, w as usize, &rgba),
            None => {
                let (art, color) = LEAF_ART[k];
                let mut rgba = vec![0u8; 5 * 5 * 4];
                for (y, row) in art.iter().enumerate() {
                    for (x, ch) in row.bytes().enumerate() {
                        let shade = match ch {
                            b'#' => 0.55,
                            b'+' => 0.75,
                            b'o' => 0.95,
                            _ => continue,
                        };
                        let i = (y * 5 + x) * 4;
                        let c = color.map(|c| (f32::from(c) * shade) as u8);
                        rgba[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
                    }
                }
                blit_leaf(&mut pixels, stride, k, 5, 5, &rgba);
            }
        }
    }
    pixels
}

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
    // 8: a patch of foam, lacy (holes through it), soft at its edge; 9: a streak of foam, long along x, lumpy;
    // 10: a plume of steam, soft all through, faintly lumpy (not banded: wisps in bands, spun and drawn large and
    // bright, read as hard crescents hanging in the air); 11: a swirl, an arc winding in toward its middle
    for y in 0..CELL {
        for x in 0..CELL {
            let (dx, dy) = ((x as f32 + 0.5) / CELL as f32 * 2.0 - 1.0, (y as f32 + 0.5) / CELL as f32 * 2.0 - 1.0);
            let r = (dx * dx + dy * dy).sqrt();
            let noise = |scale: i32, salt: i32| {
                0.55 * hash(x as i32 / scale + salt, y as i32 / scale) + 0.3 * hash(x as i32 / (scale / 2).max(1) + salt * 3, y as i32 / (scale / 2).max(1) + 7) + 0.15 * hash(x as i32 + salt, y as i32 - salt)
            };
            let edge = |r: f32| ((1.0 - r) / 0.35).clamp(0.0, 1.0);
            let lace = ((noise(3, 11) - 0.3) * 2.6).clamp(0.0, 1.0);
            let foam = edge(r * 1.06) * (0.35 + 0.65 * lace);
            let long = (dx * dx + (dy / 0.42) * (dy / 0.42)).sqrt();
            let streak = edge(long * 1.04) * (0.45 + 0.55 * ((noise(2, 23) - 0.25) * 2.2).clamp(0.0, 1.0));
            let lumps = 0.5 * noise(6, 31) + 0.3 * noise(10, 37) + 0.2 * noise(3, 43);
            let plume = (-3.4 * r * r).exp() * edge(r * 1.02) * (0.62 + 0.38 * lumps);
            let angle = dy.atan2(dx).rem_euclid(std::f32::consts::TAU);
            let mut swirl = 0.0f32;
            for turn in 0..2 {
                let a = angle + turn as f32 * std::f32::consts::TAU;
                // (the arc's radius falls from the rim in toward the middle over a turn and a half)
                let along = a / (1.5 * std::f32::consts::TAU);
                if along <= 1.0 {
                    let arc = 0.82 - 0.62 * along;
                    let band = (-((r - arc) / 0.11).powi(2)).exp();
                    swirl = swirl.max(band * (1.0 - along * 0.7));
                }
            }
            swirl *= edge(r * 1.05) * (0.6 + 0.4 * noise(2, 41));
            for (cell, a) in [(8, foam), (9, streak), (10, plume), (11, swirl)] {
                let i = (y * WIDTH + cell * CELL + x) * 4;
                pixels[i..i + 4].copy_from_slice(&[255, 255, 255, (a.clamp(0.0, 1.0) * 255.0) as u8]);
            }
        }
    }
    stamp(&mut pixels, 2, &FLUFF);
    stamp(&mut pixels, 3, &WINGS_OPEN);
    stamp(&mut pixels, 4, &WINGS_HALF);
    stamp(&mut pixels, 5, &WINGS_SHUT);
    stamp(&mut pixels, 6, &SPARKLE);
    // 12 to 19: the leaves
    let leaves = leaf_art(&|_| None);
    let stride = leaf::COUNT * CELL;
    for y in 0..CELL {
        let from = (y * WIDTH + leaf::FROM * CELL) * 4;
        pixels[from..from + stride * 4].copy_from_slice(&leaves[y * stride * 4..(y + 1) * stride * 4]);
    }
    // 20 to 27: the beach's finds
    for (k, art) in BEACH_ART.iter().enumerate() {
        stamp(&mut pixels, BEACH_FROM + k, art);
    }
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
        for cell in [1, 7, 8, 9, 10, 11] {
            for k in 0..CELL {
                for (x, y) in [(k, 0), (k, CELL - 1), (0, k), (CELL - 1, k)] {
                    assert!(pixels[(y * WIDTH + cell * CELL + x) * 4 + 3] < 24, "cell {cell} at {x}, {y}");
                }
            }
        }
    }

    #[test]
    fn the_games_leaves_take_the_leaf_cells() {
        // a 5 by 5 grey leaf and a 3 by 3 pink petal, as the game's files are
        let grey = |name: &str| match name {
            "particle/leaf_0" => Some((5, 5, [120u8, 120, 120, 255].repeat(25))),
            "particle/cherry_0" => Some((3, 3, [247u8, 185, 220, 255].repeat(9))),
            _ => None,
        };
        let art = leaf_art(&grey);
        let stride = leaf::COUNT * CELL;
        let px = |k: usize, x: usize, y: usize| &art[(y * stride + k * CELL + x) * 4..(y * stride + k * CELL + x) * 4 + 4];
        // scaled by 3 (15 texels) and by 5 (15), from the cell's corner plus the half texel left over
        assert_eq!(px(0, 0, 0), &[120, 120, 120, 255]);
        assert_eq!(px(0, 15, 15), &[0, 0, 0, 0]);
        assert_eq!(px(2, 7, 7), &[247, 185, 220, 255]);
        // the rest are this mod's own
        assert!(px(1, 8, 8)[3] == 255 || px(1, 4, 4)[3] == 255);
        assert_eq!(leaf::TINTED as usize, leaf::FROM);
        assert_eq!(leaf::YELLOW_POPLAR as usize, leaf::FROM + leaf::COUNT - 1);
        assert_eq!(leaf::FROM + leaf::COUNT, BEACH_FROM);
        assert_eq!(BEACH_FROM + BEACH_ART.len(), CELLS);
        assert_eq!(crate::beach::cell::SCALLOP as usize, BEACH_FROM);
        assert_eq!(crate::beach::cell::KELP as usize, CELLS - 1);
    }

    #[test]
    fn the_art_is_sixteen_square() {
        for art in [&FLUFF, &WINGS_OPEN, &WINGS_HALF, &WINGS_SHUT, &SPARKLE].into_iter().chain(BEACH_ART.iter().copied()) {
            assert!(art.iter().all(|row| row.len() == CELL));
        }
    }
}
