#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::Column;

// Compare all column fields, including the river channel data that the display form of `col` rounds or omits.
fn fields(c: Column) -> [f32; 12] {
    [
        c.ground,
        c.water,
        c.temperature,
        c.humidity,
        c.continentalness,
        c.erosion,
        c.weirdness,
        c.floor,
        c.bank,
        c.bottom,
        c.current[0],
        c.current[1],
    ]
}

#[test]
fn fixed_grid_column_hash() {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let world = continents::world(20261112);
    for (cx, cz) in [
        (0, 0),
        (-15_504, -1_296),
        (14_050, 1_100),
        (10_592, -19_744),
        (-22_446, 23_436),
    ] {
        for z in (-512..=512).step_by(17) {
            for x in (-512..=512).step_by(17) {
                for value in fields(world.column(cx + x, cz + z)) {
                    // Quantise to the nearest 1/1024 to tolerate minor differences in floating-point libm.
                    // f32::MAX is the open-floor sentinel and gets its own code.
                    let code = if value == f32::MAX {
                        i32::MAX
                    } else {
                        (f64::from(value) * 1024.0).round() as i32
                    };
                    for byte in code.to_le_bytes() {
                        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
                    }
                }
            }
        }
    }
    assert_eq!(hash, 0x0c04_7684_90db_73bb, "column grid hash changed: {hash:#018x}");
}
