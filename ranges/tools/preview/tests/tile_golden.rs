#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::tile::{Tile, generate};

fn hash(values: impl IntoIterator<Item = u32>) -> u64 {
    values
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        })
}

fn fingerprint(tile: Tile) -> [u64; 4] {
    [
        hash(tile.height.into_iter().map(f32::to_bits)),
        hash(tile.receivers),
        hash(tile.lake.into_iter().map(|value| u32::from(value as u16))),
        hash(
            [
                tile.temperature,
                tile.humidity,
                tile.continentalness,
                tile.erosion,
                tile.weirdness,
                tile.rough,
            ]
            .into_iter()
            .flatten()
            .map(f32::to_bits),
        ),
    ]
}

#[test]
#[ignore = "generates nine full-size tiles"]
fn tile_arrays_match_baseline() {
    let cases = include_str!("tile_hashes.txt");
    let expected: Vec<_> = cases.lines().filter(|line| !line.starts_with('#')).collect();
    let mut actual = Vec::new();
    for seed in [20261112_i64, 42, -7] {
        for (x, z) in [(0, 0), (1, -1), (-2, 3)] {
            let [height, receivers, lakes, climate] = fingerprint(generate(seed as u64, x, z));
            let line = format!("{seed} {x} {z} {height:016x} {receivers:016x} {lakes:016x} {climate:016x}");
            println!("{line}");
            actual.push(line);
        }
    }
    assert_eq!(actual, expected);
}
