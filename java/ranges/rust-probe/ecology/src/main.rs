//! Goldens and frozen tables for the Java port of Ranges' ecology (surface.rs, ecology.rs, plants.rs, trees.rs,
//! species.rs). See README.md.
//!
//! - `tables DIR`: the generated tables (trees.rs, plants.rs) as TSV, for java/ranges/src/main/resources/ranges/tables.
//! - `goldens DIR`: the parity goldens (forms off: the columns the Java World ports today), one text file per check.
//! - `columns DIR`: the column-only golden (forms on: the full Rust columns, volcanoes included), fed to Java as data.
include!(concat!(env!("OUT_DIR"), "/continents_mod.rs"));
mod rec;

use continents::{
    Column, DRY, World, ecology, ops, plants, species,
    species::Cell,
    surface, trees,
};
use std::{fmt::Write as _, fs, path::Path, sync::Arc, time::Instant};

const SEED: i64 = 20261112;

fn f32s(v: f32) -> String {
    format!("{:08x}", v.to_bits())
}

fn f64s(v: f64) -> String {
    format!("{:016x}", v.to_bits())
}

fn opt(b: Option<usize>) -> i64 {
    b.map_or(-1, |b| b as i64)
}

fn bit(b: bool) -> u8 {
    u8::from(b)
}

const P: u64 = 0x0100_0000_01b3;
const FNV0: u64 = 0xcbf2_9ce4_8422_2325;

fn fnv_bytes(mut h: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(P);
    }
    h
}

fn write(dir: &Path, name: &str, body: &str) {
    fs::write(dir.join(name), body).unwrap();
    println!("{name}: {} lines", body.lines().count());
}

// ---- tables ------------------------------------------------------------------------------------------------------

fn tables(dir: &Path) {
    fs::create_dir_all(dir.join("trees")).unwrap();
    fs::create_dir_all(dir.join("plants")).unwrap();
    let head = "# Generated from ranges/native/continents/{} (tools/{}.py) by java/ranges/rust-probe/ecology: do not edit.\n";
    let t = |f: &str| head.replacen("{}", &format!("{f}.rs"), 1).replacen("{}", f, 1);
    let mut s = t("trees");
    for w in trees::WOODS {
        writeln!(s, "{w}").unwrap();
    }
    write(&dir.join("trees"), "woods.tsv", &s);
    let mut s = t("trees");
    for (name, kind, wood, count) in trees::FORMS {
        writeln!(s, "{name}\t{kind:?}\t{wood}\t{count}").unwrap();
    }
    write(&dir.join("trees"), "forms.tsv", &s);
    let mut s = t("trees");
    for (name, bias, forms) in trees::BIOMES {
        let f: Vec<String> = forms.iter().map(|(i, w)| format!("{i}:{w:?}")).collect();
        writeln!(s, "{name}\t{bias:?}\t{}", f.join(",")).unwrap();
    }
    write(&dir.join("trees"), "biomes.tsv", &s);
    let mut s = t("trees");
    for (log, leaves, h, hv, r) in trees::FAR {
        writeln!(s, "{log}\t{leaves}\t{h}\t{hv}\t{r}").unwrap();
    }
    write(&dir.join("trees"), "far.tsv", &s);
    let mut s = t("trees");
    for (form, habitat, cell, radius, fill, per, spacing) in trees::LANDMARKS {
        writeln!(s, "{form}\t{habitat}\t{cell}\t{radius}\t{fill:?}\t{per}\t{spacing}").unwrap();
    }
    write(&dir.join("trees"), "landmarks.tsv", &s);
    let mut s = t("trees");
    for n in trees::STOCK {
        writeln!(s, "{n}").unwrap();
    }
    write(&dir.join("trees"), "stock.tsv", &s);
    let mut s = t("plants");
    for (name, community) in plants::PLANTS {
        writeln!(s, "{name}\t{community:?}").unwrap();
    }
    write(&dir.join("plants"), "plants.tsv", &s);
    let mut s = t("plants");
    for (name, palette) in plants::BIOMES {
        let f: Vec<String> = palette.iter().map(|(i, w)| format!("{i}:{w:?}")).collect();
        writeln!(s, "{name}\t{}", f.join(",")).unwrap();
    }
    write(&dir.join("plants"), "biomes.tsv", &s);
}

/// One hash over every table, as the Java check computes it from the loaded tables.
fn tables_hash() -> u64 {
    let mut h = FNV0;
    let mut put = |s: String| {
        h = fnv_bytes(h, s.as_bytes());
        h = fnv_bytes(h, b"\n");
    };
    for w in trees::WOODS {
        put(w.to_string());
    }
    for (name, kind, wood, count) in trees::FORMS {
        put(format!("{name} {kind:?} {wood} {count}"));
    }
    for (name, bias, forms) in trees::BIOMES {
        let f: Vec<String> = forms.iter().map(|(i, w)| format!("{i}:{}", f32s(*w))).collect();
        put(format!("{name} {} {}", f32s(*bias), f.join(",")));
    }
    for (log, leaves, a, b, c) in trees::FAR {
        put(format!("{log} {leaves} {a} {b} {c}"));
    }
    for (form, habitat, cell, radius, fill, per, spacing) in trees::LANDMARKS {
        put(format!("{form} {habitat} {cell} {radius} {} {per} {spacing}", f32s(*fill)));
    }
    for n in trees::STOCK {
        put(n.to_string());
    }
    for (name, community) in plants::PLANTS {
        put(format!("{name} {community:?}"));
    }
    for (name, palette) in plants::BIOMES {
        let f: Vec<String> = palette.iter().map(|(i, w)| format!("{i}:{}", f32s(*w))).collect();
        put(format!("{name} {}", f.join(",")));
    }
    h
}

// ---- the fake world the species are built in ----------------------------------------------------------------------

/// A made-up world for the species' `look`, the same in the Java check (EcologySpeciesCheck): ground about y 64 in
/// 8-block patches a block up or down, its top soil mostly (sand, stone or other by a hash), now and then a patch of
/// water over a lower floor, plants and leaves on the ground here and there, air over it.
pub fn fake([x, y, z]: [i32; 3]) -> Cell {
    let h = ops::mix(&[0xEC0F, x as u64, z as u64]);
    let region = ops::mix(&[0xEC10, (x >> 3) as u64, (z >> 3) as u64]);
    let wet = (region >> 8) % 6 == 0;
    let g = if wet { 62 } else { 63 + (region % 3) as i32 + i32::from(h % 7 == 0) };
    if y < g {
        return if y >= g - 2 { Cell::Soil } else { Cell::Stone };
    }
    if y == g {
        return match (h >> 8) % 10 {
            0..=6 => Cell::Soil,
            7 => Cell::Sand,
            8 => if wet { Cell::Soil } else { Cell::Stone },
            _ => if wet { Cell::Sand } else { Cell::Other },
        };
    }
    if wet && y <= 64 {
        return Cell::Water;
    }
    if y == g + 1 {
        return match (h >> 16) % 8 {
            0 | 1 => Cell::Plant,
            2 => Cell::Leaves,
            _ => Cell::Air,
        };
    }
    Cell::Air
}

/// The block names the cell golden reads (EcologySpeciesCheck has the same list).
const CELL_NAMES: &[&str] = &[
    "minecraft:air", "cave_air", "void_air", "", "minecraft:water", "minecraft:bubble_column", "minecraft:grass_block",
    "minecraft:dirt", "minecraft:coarse_dirt", "minecraft:podzol", "minecraft:rooted_dirt", "minecraft:mud",
    "minecraft:moss_block", "minecraft:mycelium", "minecraft:farmland", "minecraft:muddy_mangrove_roots",
    "minecraft:pale_moss_block", "minecraft:dirt_path", "minecraft:clay", "minecraft:sand", "minecraft:red_sand",
    "minecraft:suspicious_sand", "minecraft:snow", "minecraft:vine", "minecraft:short_grass", "minecraft:tall_grass",
    "minecraft:fern", "minecraft:large_fern", "minecraft:dead_bush", "minecraft:bush", "minecraft:short_dry_grass",
    "minecraft:tall_dry_grass", "minecraft:leaf_litter", "minecraft:moss_carpet", "minecraft:pale_moss_carpet",
    "minecraft:pink_petals", "minecraft:wildflowers", "minecraft:sweet_berry_bush", "minecraft:firefly_bush",
    "minecraft:seagrass", "minecraft:tall_seagrass", "minecraft:lily_pad", "minecraft:glow_lichen",
    "minecraft:oak_leaves", "minecraft:oak_leaves[persistent=true]", "minecraft:jungle_leaves", "minecraft:oak_log",
    "minecraft:oak_log[axis=x]", "minecraft:acacia_wood", "minecraft:crimson_stem", "minecraft:mangrove_roots",
    "minecraft:poppy", "minecraft:dandelion", "minecraft:cornflower", "minecraft:red_tulip", "minecraft:oak_sapling",
    "minecraft:brown_mushroom", "minecraft:blue_orchid", "minecraft:allium", "minecraft:azure_bluet",
    "minecraft:oxeye_daisy", "minecraft:lily_of_the_valley", "minecraft:rose_bush", "minecraft:peony",
    "minecraft:lilac", "minecraft:sunflower", "minecraft:open_eyeblossom", "minecraft:cactus_flower",
    "minecraft:stone", "minecraft:cobblestone", "minecraft:mossy_cobblestone", "minecraft:gravel",
    "minecraft:terracotta", "minecraft:red_terracotta", "minecraft:snow_block", "minecraft:andesite",
    "minecraft:diorite", "minecraft:granite", "minecraft:tuff", "minecraft:calcite", "minecraft:sandstone",
    "minecraft:smooth_sandstone", "minecraft:deepslate", "minecraft:packed_ice", "minecraft:ice", "minecraft:blue_ice",
    "minecraft:lava", "minecraft:magma_block", "minecraft:bedrock", "minecraft:hanging_roots", "minecraft:mushroom_stem",
    "minecraft:red_mushroom_block", "minecraft:pale_hanging_moss", "minecraft:blackstone", "minecraft:basalt",
];

fn cell_code(c: Cell) -> u8 {
    match c {
        Cell::Air => 0,
        Cell::Plant => 1,
        Cell::Water => 2,
        Cell::Leaves => 3,
        Cell::Log => 4,
        Cell::Soil => 5,
        Cell::Sand => 6,
        Cell::Stone => 7,
        Cell::Other => 8,
    }
}

// ---- goldens (forms off) ------------------------------------------------------------------------------------------

/// The palette (tests/ecology.rs `palette_is_chosen_from_the_map`): every choice the palette makes at a grid of
/// columns, and the temperature field about each.
fn surface_golden(world: &Arc<World>) -> String {
    let mut s = String::new();
    for (k, (name, code)) in ecology::biomes().enumerate() {
        writeln!(s, "code {k} {name} {}", f32s(code)).unwrap();
    }
    for z in (-7000..=7000).step_by(211) {
        for x in (-7000..=7000).step_by(211) {
            let c = world.column(x, z);
            let b = ecology::surface(world, x, z, &c);
            let g = c.ground as i32;
            writeln!(
                s,
                "{x} {z} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
                opt(b),
                ecology::class(&c),
                f32s(ecology::aridity(&c)),
                bit(ecology::arid(&c)),
                f32s(ecology::fringe_reach(world.seed(), x, z)),
                bit(ecology::in_fringe(world, x, z, &c)),
                bit(ecology::spruce_shore(world, x, z, &c)),
                bit(ecology::riverwood(world, x, z, &c)),
                opt(ecology::biome(world, x, z, &c, g + 40)),
                opt(ecology::biome(world, x, z, &c, g - ecology::SURFACE_DEPTH as i32 + 1)),
                opt(ecology::biome(world, x, z, &c, g - ecology::SURFACE_DEPTH as i32 - 4)),
                f32s(ecology::temperature_field(world, x, z, &c, g)),
                f32s(ecology::temperature_field(world, x, z, &c, g - 40)),
                f32s(ecology::field_value(&c, b, g - 15)),
            )
            .unwrap();
        }
    }
    s
}

fn stand_line(s: &ecology::Stand) -> String {
    format!(
        "{} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
        opt(s.biome),
        f32s(s.grove),
        f32s(s.edge),
        f32s(s.old),
        f32s(s.wet),
        f32s(s.exposed),
        f32s(s.ridge),
        f32s(s.alpine),
        bit(s.warm),
        bit(s.cold),
        bit(s.stony),
        bit(s.burnt),
        f32s(s.patch),
        f32s(s.sea),
        bit(s.snowy),
    )
}

/// The stands (tests/trees.rs `stands_follow_the_land`): each stand's fields, vanilla's share and every form's.
fn stands_golden(world: &Arc<World>) -> String {
    let mut s = String::new();
    for z in (-4500..=4500).step_by(173) {
        for x in (-4500..=4500).step_by(173) {
            let st = ecology::stand(world, x, z);
            let forms: Vec<String> = (0..trees::FORMS.len())
                .filter_map(|i| {
                    let p = ecology::tree_chance(i, &st);
                    (p != 0.0).then(|| format!("{i}:{}", f32s(p)))
                })
                .collect();
            writeln!(s, "{x} {z} {} {} {}", stand_line(&st), f32s(ecology::stock_chance(&st)), forms.join(",")).unwrap();
        }
    }
    s
}

/// The ground (tests/ground.rs `land_cover_follows_the_land`): the dry land's cover and the map's slope.
fn cover_golden(world: &Arc<World>) -> String {
    let mut s = String::new();
    for z in (-6000..=6000).step_by(97) {
        for x in (-6000..=6000).step_by(97) {
            writeln!(
                s,
                "{x} {z} {} {} {}",
                f64s(surface::land_cover(world, x, z)),
                f64s(surface::slope(world, x, z)),
                f32s(ecology::ground_slope(world, x, z)),
            )
            .unwrap();
        }
    }
    s
}

/// The surface rule's fields (tests/ground.rs `seams_are_few_and_in_faces`): at a grid of columns, and at the first
/// steep columns found on a finer grid (where the seams are), each field down the column.
fn fields_golden(world: &Arc<World>) -> String {
    surface::set_current(SEED);
    let mut s = String::new();
    let column = |s: &mut String, x: i32, z: i32, tag: &str| {
        let g = world.column(x, z).ground as i32;
        let mut line = format!("{tag} {x} {z}");
        for id in [0, 3] {
            write!(line, " {}", f32s(surface::field(id, f64::from(x) + 0.5, 70.0, f64::from(z) + 0.5))).unwrap();
        }
        for y in (g - 24..=g + 3).chain([g + 30, 200, 320]) {
            let (fx, fy, fz) = (f64::from(x) + 0.25, f64::from(y) + 0.5, f64::from(z) + 0.75);
            write!(line, " {}:{}:{}", y, f32s(surface::field(1, fx, fy, fz)), f32s(surface::field(2, fx, fy, fz))).unwrap();
        }
        writeln!(s, "{line}").unwrap();
    };
    for z in (-6000..=6000).step_by(389) {
        for x in (-6000..=6000).step_by(389) {
            column(&mut s, x, z, "grid");
        }
    }
    let mut steep = 0;
    'scan: for z in (-3000..3000).step_by(5) {
        for x in (-3000..3000).step_by(5) {
            if surface::slope(world, x, z) < surface::STEEP {
                continue;
            }
            column(&mut s, x, z, "steep");
            steep += 1;
            if steep >= 400 {
                break 'scan;
            }
        }
    }
    s
}

/// The placed features' rules (tests/ecology.rs `streamside_is_beside_a_stream`, `steep_sees_the_final_ground`, and
/// every rule's answer): at a grid of columns, each rule, the shore's bare ground, the plants' chances.
fn allows_golden(world: &Arc<World>) -> String {
    use ecology::Rule;
    let mut s = String::new();
    // the rules by name
    let mut names: Vec<String> = trees::FORMS.iter().map(|f| f.0.to_string()).collect();
    names.extend(plants::PLANTS.iter().map(|p| p.0.to_string()));
    names.extend(ecology::ROCKS.iter().map(|r| r.to_string()));
    names.extend(trees::STOCK.iter().map(|n| n.replace("minecraft:", "ranges:stock/")));
    names.extend(["ranges:tree/oak/none", "ranges:plant/none", "ranges:rock/none", "minecraft:oak", "ranges:mossy_clearing"].map(String::from));
    for n in &names {
        let r = match ecology::placement(n) {
            None => "none".to_string(),
            Some(Rule::Tree(i)) => format!("tree {i}"),
            Some(Rule::Stock) => "stock".to_string(),
            Some(Rule::Plant(i)) => format!("plant {i}"),
            Some(Rule::Rock(i)) => format!("rock {i}"),
            Some(Rule::Streamside) => "streamside".to_string(),
            Some(Rule::Steep) => "steep".to_string(),
        };
        writeln!(s, "placement {n} {r}").unwrap();
    }
    for z in (-6000..=6000).step_by(379) {
        for x in (-6000..=6000).step_by(379) {
            let bits = |n: usize, f: &dyn Fn(usize) -> bool| -> String {
                (0..n).map(|i| if f(i) { '1' } else { '0' }).collect()
            };
            let tree = bits(trees::FORMS.len(), &|i| ecology::allows(Rule::Tree(i as u16), world, x, z));
            let plant = bits(plants::PLANTS.len(), &|i| ecology::allows(Rule::Plant(i as u16), world, x, z));
            let rock = bits(ecology::ROCKS.len(), &|i| ecology::allows(Rule::Rock(i as u16), world, x, z));
            let chances: Vec<String> = (0..plants::PLANTS.len())
                .filter_map(|i| {
                    let p = ecology::plant_chance(world, i, x, z);
                    (p != 0.0).then(|| format!("{i}:{}", f32s(p)))
                })
                .collect();
            let site = ecology::plant_site(world, x, z);
            writeln!(
                s,
                "{x} {z} {} {} {} {} {} {} {tree} {plant} {rock} {} {} {} {} {} {} {} {} {} {} {}",
                bit(ecology::allows(Rule::Stock, world, x, z)),
                bit(ecology::allows(Rule::Streamside, world, x, z)),
                bit(ecology::allows(Rule::Steep, world, x, z)),
                bit(ecology::shore_ground(world, x, z)),
                bit(ecology::on_cone(world, x, z)),
                f32s(ecology::ground_slope(world, x, z)),
                opt(site.biome),
                f32s(site.grove),
                f32s(site.edge),
                f32s(site.wet),
                f32s(site.sun),
                bit(site.steep),
                bit(site.stony),
                bit(site.arid),
                bit(site.river),
                f32s(site.lush),
                chances.join(","),
            )
            .unwrap();
        }
    }
    // streamside: dense near the middle, where streams are (the Rust test's grid is 7 blocks over 6 km)
    let mut held = 0;
    for z in (-1500..1500).step_by(7) {
        for x in (-1500..1500).step_by(7) {
            if ecology::allows(Rule::Streamside, world, x, z) {
                writeln!(s, "streamside {x} {z}").unwrap();
                held += 1;
            }
        }
    }
    println!("streamside points: {held}");
    s
}

/// The species' patches: for each species, its chunk in a few cells, its spots in some chunks, and whether it stands
/// there.
fn landmarks_golden(world: &Arc<World>) -> String {
    use ecology::Rule;
    let mut s = String::new();
    for (i, form) in trees::FORMS.iter().enumerate() {
        if form.1 != trees::Kind::Landmark {
            continue;
        }
        let (habitat, cell) = ecology::landmark(i).unwrap();
        let (radius, fill, per, spacing) = ecology::landmark_patch(i).unwrap();
        writeln!(s, "landmark {i} {habitat} {cell} {radius} {} {per} {spacing}", f32s(fill)).unwrap();
        for j in 0..5 {
            let (x, z) = (-3000 + 1237 * j, 2500 - 1111 * j);
            let (mx, mz) = ecology::landmark_chunk(world.seed(), i, cell, x, z);
            writeln!(s, "chunk {i} {x} {z} {mx} {mz}").unwrap();
            // the cell's own chunk and two of its neighbours, and one chunk off in the open
            for (kx, kz) in [(mx, mz), (mx + 1, mz), (mx, mz - 1), (mx + 5 + j, mz - 3)] {
                let spots: Vec<String> = ecology::landmark_spots(world, i, kx, kz)
                    .iter()
                    .map(|(x, z, p)| format!("{x}:{z}:{}", f32s(*p)))
                    .collect();
                let allowed = ecology::allows(Rule::Tree(i as u16), world, kx * 16 + 5, kz * 16 + 9);
                writeln!(s, "spots {i} {kx} {kz} {} {}", bit(allowed), spots.join(",")).unwrap();
            }
        }
    }
    s
}

/// The species' plans in the fake world, and what each block name is to them.
fn species_golden() -> String {
    let mut s = String::new();
    for n in CELL_NAMES {
        writeln!(s, "cell {n:?} {}", cell_code(species::cell(n))).unwrap();
    }
    for (k, name) in species::NAMES.iter().enumerate() {
        writeln!(s, "species {k} {name} {}", bit(species::is_species(name))).unwrap();
        for j in 0..40 {
            let origin = [-200 + 37 * j + 3 * k as i32, 70, 150 - 29 * j + 11 * k as i32];
            let plan = species::plan(name, SEED as u64 + j as u64, origin, &mut fake);
            match plan {
                None => writeln!(s, "plan {k} {j} none").unwrap(),
                Some(p) => {
                    let mut h = FNV0;
                    for (q, b) in &p {
                        for v in q {
                            h = fnv_bytes(h, &v.to_le_bytes());
                        }
                        h = fnv_bytes(h, b.as_bytes());
                    }
                    let first = p.first().map(|(q, b)| format!("{} {} {} {b}", q[0], q[1], q[2])).unwrap_or_default();
                    writeln!(s, "plan {k} {j} {} {h:016x} {first}", p.len()).unwrap();
                }
            }
        }
    }
    s
}

/// The libraries: one hash over every table, and the brief's counts (tests/trees.rs `library_matches_its_data`).
fn tables_golden() -> String {
    let mut s = String::new();
    writeln!(s, "hash {:016x}", tables_hash()).unwrap();
    writeln!(s, "forms {} plants {} biomes {} {}", trees::FORMS.len(), plants::PLANTS.len(), trees::BIOMES.len(), plants::BIOMES.len()).unwrap();
    s
}

// ---- columns (forms on) -------------------------------------------------------------------------------------------

fn column_fields(c: &Column) -> String {
    format!(
        "{} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
        f32s(c.ground),
        bit(c.isle),
        bit(c.mushroom),
        f32s(c.temperature),
        f32s(c.humidity),
        f32s(c.water),
        c.bed,
        c.channel as i32,
        f32s(c.to_water),
        f32s(c.slope),
        f32s(c.aspect),
        f32s(c.to_sea),
        f32s(c.tier),
        f32s(c.dry[0]),
        f32s(c.dry[1]),
        c.peak,
        f32s(c.volcano.t),
        bit(c.volcano.crater),
        c.volcano.lava.map_or("none".to_string(), f32s),
        f32s(c.bottom),
        bit(c.cut),
    )
}

/// The functions of a column alone, on the full Rust columns (landforms on): the Java check rebuilds each column from
/// its fields and asks the same.
fn columns_golden(world: &Arc<World>) -> String {
    let mut s = String::new();
    let mut points: Vec<(i32, i32)> = Vec::new();
    for z in (-7000..=7000).step_by(311) {
        for x in (-7000..=7000).step_by(311) {
            points.push((x, z));
        }
    }
    // volcanoes and raised peaks: found on a coarse scan, then a few columns about each
    let mut found = 0;
    'scan: for z in (-7500..=7500).step_by(48) {
        for x in (-7500..=7500).step_by(48) {
            if world.column(x, z).peak == 0 {
                continue;
            }
            for (dx, dz) in [(0, 0), (7, 3), (-5, 11), (13, -9), (-17, -4), (3, 21), (25, 2), (-9, -26)] {
                points.push((x + dx, z + dz));
            }
            found += 1;
            if found >= 60 {
                break 'scan;
            }
        }
    }
    println!("peaks found: {found}");
    for (x, z) in points {
        let c = world.column(x, z);
        let g = c.ground as i32;
        let chosen = if c.peak == 1 { None } else { Some((x.rem_euclid(44)) as usize) };
        writeln!(
            s,
            "{x} {z} {} | {} {} {} {} {} {} {} {} {}",
            column_fields(&c),
            ecology::class(&c),
            f32s(ecology::aridity(&c)),
            bit(ecology::arid(&c)),
            f32s(ecology::field_value(&c, chosen, g - 10)),
            f32s(ecology::field_value(&c, chosen, g - 20)),
            f64s(surface::volcano_cover(world.seed(), x, z, &c)),
            f64s(surface::snow_line(f64::from(c.temperature))),
            f64s(surface::alpine_cooling(f64::from(c.ground))),
            bit(surface::stony(f64::from(x.rem_euclid(28)))),
        )
        .unwrap();
    }
    s
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (mode, dir) = (args.get(1).map(String::as_str).unwrap_or(""), args.get(2).map(Path::new));
    let Some(dir) = dir else {
        eprintln!("usage: ranges-ecology-probe tables|goldens|columns DIR");
        std::process::exit(2);
    };
    fs::create_dir_all(dir).unwrap();
    let t0 = Instant::now();
    match mode {
        "tables" => tables(dir),
        "goldens" => {
            rec::set_forms(true);
            let world = continents::world(SEED);
            let _ = DRY;
            write(dir, "ecology-tables.txt", &tables_golden());
            write(dir, "ecology-species.txt", &species_golden());
            write(dir, "ecology-surface.txt", &surface_golden(&world));
            println!("  {:.1} s", t0.elapsed().as_secs_f64());
            write(dir, "ecology-stands.txt", &stands_golden(&world));
            println!("  {:.1} s", t0.elapsed().as_secs_f64());
            write(dir, "ecology-cover.txt", &cover_golden(&world));
            println!("  {:.1} s", t0.elapsed().as_secs_f64());
            write(dir, "ecology-fields.txt", &fields_golden(&world));
            println!("  {:.1} s", t0.elapsed().as_secs_f64());
            write(dir, "ecology-allows.txt", &allows_golden(&world));
            println!("  {:.1} s", t0.elapsed().as_secs_f64());
            write(dir, "ecology-landmarks.txt", &landmarks_golden(&world));
        }
        "columns" => {
            rec::set_forms(true);
            let world = continents::world(SEED);
            write(dir, "ecology-columns.txt", &columns_golden(&world));
        }
        _ => {
            eprintln!("unknown mode {mode}");
            std::process::exit(2);
        }
    }
    println!("done in {:.1} s", t0.elapsed().as_secs_f64());
}
