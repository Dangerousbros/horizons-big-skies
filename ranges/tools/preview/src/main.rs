//! Render the Continents map and find places to visit without starting the game.
mod audit;
mod bench;
mod caves;
mod biomes;
mod coasts;
mod deep;
mod landforms;
#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;
mod measure;
mod view;
mod places;
mod recheck;
mod relief;
mod render;
mod riversound;
mod scan;
mod section;
mod streams;
mod terrain;

use std::{error::Error, path::Path, str::FromStr};

const USAGE: &str = "ranges-preview view SEED X Z SIZE STEP OUT.png [--mode shade|climate|slope|relief|streams]
ranges-preview measure SEED [SEED ...]
ranges-preview river-sound SEED [X,Z | X,Y,Z ...]
ranges-preview relief SEED [SEED ...]
ranges-preview glacial|deserts|coast|arcs|boulders|glaciers SEED [SEED ...]
ranges-preview landforms SEED [SEED ...]
ranges-preview coast-mix SEED [R [X Z]]
ranges-preview isles SEED X Z R
ranges-preview palms SEED X0 Z0 X1 Z1
ranges-preview landforms SEED --views DIR
ranges-preview audit SEED X Z SIZE STEP OUT.bin
ranges-preview check SEED [SEED ...]
ranges-preview places SEED
ranges-preview col SEED X Z [X Z ...]
ranges-preview bands SEED X Z RADIUS STEP
ranges-preview arches SEED X Z RADIUS
ranges-preview section SEED X0 Z0 X1 Z1 OUT.png [--arch]
ranges-preview section SEED --arch-near X Z OUT.png
ranges-preview section SEED X0 Z0 X1 Z1 OUT.png --caves [Y0 Y1 [SCALE]]
ranges-preview slice SEED Y X0 Z0 X1 Z1 OUT.png [SCALE]
ranges-preview caves SEED X0 Z0 X1 Z1 [--places]
ranges-preview bench SEED [WARM_COLUMNS [COLD_TILES]]
ranges-preview patches SEED X Z RADIUS STEP SPACING [--params overworld.json]
ranges-preview biomemap SEED X Z SIZE STEP OUT.png [--params overworld.json]
ranges-preview biome SEED X Z [X Z ...] [--params overworld.json]
ranges-preview tile SEED X Z SIZE [--params overworld.json]
ranges-preview deep ... (the deep caves: ranges-preview deep for its own usage)
ranges-preview inside ... (inside the upper tier's caves: ranges-preview inside for its own usage)";

fn number<T: FromStr>(value: &str, name: &str) -> Result<T, Box<dyn Error>> {
    value.parse().map_err(|_| format!("invalid {name}: {value}").into())
}

fn run(args: &[String]) -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["view", options @ ..] => {
            let mut mode = render::Mode::Shade;
            let mut positional = options.to_vec();
            if let Some(i) = positional.iter().position(|&arg| arg == "--mode") {
                mode = number(positional.get(i + 1).ok_or("missing view mode")?, "view mode")?;
                positional.drain(i..i + 2);
            }
            let [seed, x, z, size, step, out] = positional.as_slice() else {
                return Err(USAGE.into());
            };
            render::view(
                number(seed, "seed")?,
                number(x, "x")?,
                number(z, "z")?,
                number(size, "size")?,
                number(step, "step")?,
                Path::new(out),
                mode,
            )?;
        }
        ["audit", seed, x, z, size, step, out] => audit::dump(
            number(seed, "seed")?,
            number(x, "x")?,
            number(z, "z")?,
            number(size, "size")?,
            number(step, "step")?,
            Path::new(out),
        )?,
        ["patches" | "biomemap" | "biome" | "tile", ..] => {
            let mut rest = args[1..].to_vec();
            let params = match rest.iter().position(|&a| a == "--params") {
                Some(i) => {
                    let p = rest.get(i + 1).ok_or("missing --params file")?.to_string();
                    rest.drain(i..i + 2);
                    Some(std::path::PathBuf::from(p))
                }
                None => None,
            };
            let params = biomes::Params::load(params.as_deref())?;
            println!("vanilla biome parameters: {} ({} biomes)", params.path.display(), params.names.len());
            match (args[0], rest.as_slice()) {
                ("patches", [seed, x, z, radius, step, spacing]) => {
                    let r = biomes::measure(
                        number(seed, "seed")?,
                        &params,
                        number(x, "x")?,
                        number(z, "z")?,
                        number(radius, "radius")?,
                        number(step, "step")?,
                        number(spacing, "spacing")?,
                    );
                    biomes::print(&r);
                }
                ("tile", [seed, x, z, size]) => biomes::print_tile(&biomes::tile(
                    number(seed, "seed")?,
                    &params,
                    number(x, "x")?,
                    number(z, "z")?,
                    number(size, "size")?,
                )),
                ("biomemap", [seed, x, z, size, step, out]) => biomes::map(
                    number(seed, "seed")?,
                    &params,
                    number(x, "x")?,
                    number(z, "z")?,
                    number(size, "size")?,
                    number(step, "step")?,
                    Path::new(out),
                )?,
                ("biome", [seed, points @ ..]) if !points.is_empty() && points.len() % 2 == 0 => {
                    let world = continents::world(number(seed, "seed")?);
                    for point in points.chunks_exact(2) {
                        let (x, z) = (number(point[0], "x")?, number(point[1], "z")?);
                        let c = world.column(x, z);
                        println!(
                            "{x} {z} {} t {:.3} h {:.3} c {:.3} e {:.3} w {:.3} ground {:.1} water {:.1} to_water {:.1} slope {:.2}",
                            params.name(params.choose(&world, x, z, &c)),
                            c.temperature,
                            c.humidity,
                            c.continentalness,
                            c.erosion,
                            c.weirdness,
                            c.ground,
                            c.water,
                            c.to_water,
                            c.slope
                        );
                    }
                }
                _ => return Err(USAGE.into()),
            }
        }
        ["column", seed, x, z] => {
            let world = continents::world(number(seed, "seed")?);
            world.home();
            let (x, z): (i32, i32) = (number(x, "x")?, number(z, "z")?);
            for (dx, dz) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
                let c = world.column(x + dx, z + dz);
                println!("{} {}: ground {:.2} water {} bottom {} cut {} channel {} raised {}", x + dx, z + dz, c.ground, c.water, c.bottom, c.cut, c.channel, c.raised);
            }
            let (px, pz) = world.map_point(x, z);
            let cell = world.tile(0, 0);
            let t = cell.get().unwrap();
            for (k, ps) in t.near(continents::tile::Tile::cell_at(px, pz), px, pz) {
                for p in ps {
                    let (v, d, al) = continents::tile::cone(p, px, pz);
                    if d < 10.0 {
                        println!("  link {k}: level {} half {} step {} notch {} back {} | cone {v:.2} d {d:.2} along {al:.2}", p.level, p.half, p.step, p.notch, p.back);
                    }
                }
            }
        }
        ["landforms", seed, "--views", dir] => {
            let seed: i64 = number(seed, "seed")?;
            let r = landforms::report(&continents::world(seed), 0.8);
            landforms::print(seed, &r);
            for ((_, name, landmark), (_, at)) in &r.kinds {
                if let Some(p) = at.first() {
                    let file = format!("{}{}.png", name.replace(' ', "_"), if *landmark { "_landmark" } else { "" });
                    let size = if *landmark { 256.0 } else { 128.0 };
                    render::view(seed, f64::from(p[0]), f64::from(p[2]), size, size / 256.0, &Path::new(dir).join(file), render::Mode::Shade)?;
                }
            }
        }
        ["landforms", seeds @ ..] if !seeds.is_empty() => {
            for seed in seeds {
                let seed = number(seed, "seed")?;
                landforms::print(seed, &landforms::report(&continents::world(seed), 0.8));
            }
        }
        ["streams-places", seed] => streams::places(&continents::world(number(seed, "seed")?)),
        ["streams-map", seed, x, z, r, rest @ ..] => {
            let world = continents::world(number(seed, "seed")?);
            let step = rest.first().map_or(Ok(1), |s| number(s, "step"))?;
            streams::map(&world, number(x, "x")?, number(z, "z")?, number(r, "r")?, step);
        }
        ["measure", seeds @ ..] if !seeds.is_empty() => {
            for seed in seeds {
                places::measure(number(seed, "seed")?);
            }
            measure::print("Eulyxian (the brief's measurements)", &measure::eulyxian());
        }
        ["relief", seeds @ ..] if !seeds.is_empty() => {
            for seed in seeds {
                relief::run(number(seed, "seed")?);
            }
        }
        ["cones", seed, x0, z0, x1, z1] => {
            let world = continents::world(number(seed, "seed")?);
            world.home();
            let (x0, z0, x1, z1): (i32, i32, i32, i32) = (number(x0, "x0")?, number(z0, "z0")?, number(x1, "x1")?, number(z1, "z1")?);
            for (x, z, h, r, dx, dz) in continents::scree::cones_in(&world, x0, z0, x1, z1) {
                let c = world.cached_column(x as i32, z as i32);
                println!("cone {x:.0} {z:.0}: h {h:.1} r {r:.1} dir {dx:.2} {dz:.2}; ground at apex {:.1} slope {:.2}", c.ground, c.slope);
            }
        }
        [kind, seed, x0, z0, x1, z1] if *kind == "jam-km" => {
            let world = continents::world(number(seed, "seed")?);
            world.home();
            let (x0, z0, x1, z1): (i32, i32, i32, i32) = (number(x0, "x0")?, number(z0, "z0")?, number(x1, "x1")?, number(z1, "z1")?);
            let (km, n) = continents::rivers::jam_survey(&world, x0, z0, x1, z1);
            for (x, z) in continents::rivers::jams_in(&world, x0.div_euclid(96), z0.div_euclid(96), x1.div_euclid(96), z1.div_euclid(96)) {
                println!("jam {x} {z}");
            }
            println!(
                "streams {:.1} km, small {:.1} km, small through a wood {:.1} km; {n} jams: {:.2} a km of stream, {:.2} a km of small stream, {:.2} a km of wooded small stream",
                km[0], km[1], km[2], n as f64 / km[0], n as f64 / km[1].max(1e-9), n as f64 / km[2].max(1e-9)
            );
        }
        [kind, seed, x0, z0, x1, z1] if *kind == "maybe-check" => {
            let world = continents::world(number(seed, "seed")?);
            world.home();
            let (x0, z0, x1, z1): (i32, i32, i32, i32) = (number(x0, "x0")?, number(z0, "z0")?, number(x1, "x1")?, number(z1, "z1")?);
            let (mut refused, mut wrong) = (0, 0);
            for cz in (z0 >> 4)..(z1 >> 4) {
                for cx in (x0 >> 4)..(x1 >> 4) {
                    let (bx, bz) = (cx * 16, cz * 16);
                    let pts = [(8, 8), (-24, -24), (40, -24), (-24, 40), (40, 40)];
                    let pass = |cold: bool| pts.iter().any(|&(dx, dz)| {
                        let c = world.cached_column(bx + dx, bz + dz);
                        c.ground > 100.0 && (!cold || continents::ecology::class(&c) <= 2)
                            && f64::from(c.ground) > continents::glaciers::ela(&world, bx + dx, bz + dz, &c) - 40.0
                    });
                    if pass(false) && !pass(true) {
                        refused += 1;
                        let ice = (-7..23).any(|dz| (-7..23).any(|dx| continents::glaciers::ice(&world, bx + dx, bz + dz).0 > 0.0));
                        if ice || !continents::glaciers::lakes_near(&world, bx, bz, bx + 15, bz + 15).is_empty() {
                            wrong += 1;
                            println!("chunk {bx} {bz} refused but has ice or a lake near");
                        }
                    }
                }
            }
            println!("chunks refused by the class test: {refused}, with ice or a lake near: {wrong}");
        }
        [kind] if *kind == "sizeof" => {
            println!("Column {} bytes; a cache slot {}", std::mem::size_of::<continents::Column>(), std::mem::size_of::<(usize, i32, i32, continents::Column)>());
        }
        [kind, seed] if *kind == "jam-stats" => {
            let world = continents::world(number(seed, "seed")?);
            let mut n = [0usize; 5];
            for k in 0..1024 {
                let (x, z) = (-6000 + (k % 32) * 380 + 37, -6000 + (k / 32) * 380 + 53);
                if world.cached_column(x, z).to_water > 40.0 {
                    continue;
                }
                for dz in (-32..32).step_by(2) {
                    for dx in (-32..32).step_by(2) {
                        continents::rivers::jam_stats(&world, x + dx, z + dz, &mut n);
                    }
                }
            }
            println!("streams {} too wide {} bank wet or high {} no wood {} pass {}", n[0], n[1], n[2], n[3], n[4]);
            let v = continents::rivers::jams_in(&world, -40, -120, 40, -40);
            println!("jams in -1920..1920 x -5760..-1920: {} {:?}", v.len(), &v[..v.len().min(8)]);
        }
        [kind, seed, x0, z0, x1, z1, n] if *kind == "glacier-line" => {
            let world = continents::world(number(seed, "seed")?);
            let (x0, z0, x1, z1, n): (f64, f64, f64, f64, i32) =
                (number(x0, "x0")?, number(z0, "z0")?, number(x1, "x1")?, number(z1, "z1")?, number(n, "n")?);
            for k in 0..=n {
                let f = f64::from(k) / f64::from(n);
                let (x, z) = ((x0 + f * (x1 - x0)) as i32, (z0 + f * (z1 - z0)) as i32);
                let c = world.cached_column(x, z);
                let (t, v) = continents::glaciers::ice(&world, x, z);
                println!(
                    "{x} {z}: ground {:.1} ela {:.1} trough {:.2} slope {:.2} to_water {:.1} water {} ice {t:.1}{}",
                    c.ground,
                    continents::glaciers::ela(&world, x, z, &c),
                    c.trough,
                    c.slope,
                    c.to_water,
                    if c.water > -1000.0 { format!("{:.1}", c.water) } else { "-".into() },
                    if v { " valley" } else { "" }
                );
            }
        }
        [kind, seed, x, z, size, out] if *kind == "glacier-map" => {
            scan::glacier_map(seed.parse().unwrap(), x.parse().unwrap(), z.parse().unwrap(), size.parse().unwrap(), out);
        }
        ["isles", seed, x, z, r] => coasts::isles(number(seed, "seed")?, number(x, "x")?, number(z, "z")?, number(r, "r")?),
        ["geysers", seed, r] => coasts::geysers(number(seed, "seed")?, number(r, "r")?),
        ["pools", seed, r] => coasts::pools(number(seed, "seed")?, number(r, "r")?),
        ["gorges", seed, r] => coasts::gorges(number(seed, "seed")?, number(r, "r")?),
        ["isle-count", seed, r] => coasts::isle_count(number(seed, "seed")?, number(r, "r")?),
        ["perched", seed, x0, z0, x1, z1] => coasts::perched(number(seed, "seed")?, number(x0, "x0")?, number(z0, "z0")?, number(x1, "x1")?, number(z1, "z1")?),
        ["peaks", seed, r] => coasts::peaks(number(seed, "seed")?, number(r, "r")?),
        ["mushrooms", seed, r] => coasts::mushrooms(number(seed, "seed")?, number(r, "r")?),
        ["rocks", seed, r] => coasts::rocks(number(seed, "seed")?, number(r, "r")?),
        ["palms", seed, x0, z0, x1, z1] => {
            coasts::palms(number(seed, "seed")?, number(x0, "x0")?, number(z0, "z0")?, number(x1, "x1")?, number(z1, "z1")?)
        }
        ["coast-mix", seed, rest @ ..] if rest.len() <= 1 || rest.len() == 3 => {
            let at = if rest.len() == 3 { Some((number(rest[1], "x")?, number(rest[2], "z")?)) } else { None };
            coasts::mix(number(seed, "seed")?, rest.first().map_or(Ok(7000), |r| number(r, "r"))?, at);
        }
        [kind @ ("glacial" | "deserts" | "coast" | "arcs" | "boulders" | "glaciers" | "sites"), seeds @ ..] if !seeds.is_empty() => {
            for seed in seeds {
                let seed = number(seed, "seed")?;
                match *kind {
                    "glacial" => scan::glacial(seed),
                    "deserts" => scan::deserts(seed),
                    "arcs" => scan::arcs(seed),
                    "boulders" => scan::boulders(seed),
                    "glaciers" => scan::glaciers(seed),
                    "sites" => scan::detail_sites(seed),
                    _ => scan::coast(seed),
                }
            }
        }
        ["recheck", seed, file] => {
            recheck::run(number(seed, "seed")?, file)?;
        }
        ["terrain", seeds @ ..] if !seeds.is_empty() => {
            for seed in seeds {
                let seed = number(seed, "seed")?;
                terrain::print(seed, &terrain::report(&continents::world(seed)));
            }
        }
        ["river-sound", seed, places @ ..] => {
            // (places as X,Z or X,Y,Z, a camera: the streams and falls the senses report round each)
            let mut at = Vec::new();
            for p in places {
                let parts: Vec<&str> = p.split(',').collect();
                let num = |s: &str| s.trim().parse::<f64>().map_err(|_| format!("not a number: {s}"));
                match parts.as_slice() {
                    [x, z] => at.push((num(x)?, None, num(z)?)),
                    [x, y, z] => at.push((num(x)?, Some(num(y)?), num(z)?)),
                    _ => return Err("a place is X,Z or X,Y,Z".into()),
                }
            }
            riversound::run(&continents::world(number(seed, "seed")?), &at);
        }
        ["streams", seeds @ ..] if !seeds.is_empty() => {
            for seed in seeds {
                let seed = number(seed, "seed")?;
                streams::print(seed, &streams::report(&continents::world(seed), 1));
            }
        }
        ["check", seeds @ ..] if !seeds.is_empty() => {
            for seed in seeds {
                places::check(number(seed, "seed")?);
            }
        }
        ["places", seed] => places::places(number(seed, "seed")?),
        ["bench", seed, counts @ ..] if counts.len() <= 2 => {
            let warm = counts.first().map_or(Ok(1_000_000), |n| number(n, "warm columns"))?;
            let cold = counts.get(1).map_or(Ok(3), |n| number(n, "cold tiles"))?;
            bench::run(number(seed, "seed")?, warm, cold)?;
        }
        ["grid", seed, x, z, r, step] => {
            let world = continents::world(number(seed, "seed")?);
            let (x, z, r, step): (i32, i32, i32, i32) = (number(x, "x")?, number(z, "z")?, number(r, "r")?, number(step, "step")?);
            let mut dz = -r;
            while dz <= r {
                let mut line = format!("{:6} ", z + dz);
                let mut dx = -r;
                while dx <= r {
                    let c = world.column(x + dx, z + dz);
                    let ch = if c.water != continents::DRY { format!("{:>4}", format!("~{:.0}", c.water)) } else if c.hollow[0] < c.hollow[1] { format!("{:>4}", format!("h{:.0}", c.ground)) } else { format!("{:4.0}", c.ground) };
                    line += &ch;
                    dx += step;
                }
                println!("{line}");
                dz += step;
            }
        }
        ["col", seed, points @ ..] => {
            if points.is_empty() || points.len() % 2 != 0 {
                return Err(USAGE.into());
            }
            let world = continents::world(number(seed, "seed")?);
            for point in points.chunks_exact(2) {
                let (x, z) = (number(point[0], "x")?, number(point[1], "z")?);
                let c = world.column(x, z);
                println!(
                    "{x} {z} ground {:.2} water {:.1} bottom {:.1} cut {} channel {} t {:.2} h {:.2} c {:.2} e {:.2} w {:.2} to_water {:.0} slope {:.2} bed {}",
                    c.ground, c.water, c.bottom, c.cut, c.channel as i64, c.temperature, c.humidity, c.continentalness,
                    c.erosion, c.weirdness, c.to_water, c.slope, c.bed
                );
            }
        }
        ["section", seed, "--arch-near", x, z, out] => {
            let world = continents::world(number(seed, "seed")?);
            let arch = section::nearest(&world, number(x, "x")?, number(z, "z")?)
                .ok_or("no nearest arch found within the search radius")?;
            let [from, to] = section::arch_line(arch);
            println!("{:?} arch at {:.2} {:.2}", arch.kind, arch.centre[0], arch.centre[1]);
            section::render(&world, from, to, Path::new(out), true)?;
        }
        ["section", seed, x0, z0, x1, z1, out, "--caves", rest @ ..] => {
            let world = continents::world(number(seed, "seed")?);
            let from = [number(x0, "x0")?, number(z0, "z0")?];
            let to = [number(x1, "x1")?, number(z1, "z1")?];
            let (y0, y1) = match rest {
                [a, b, ..] => (number(a, "y0")?, number(b, "y1")?),
                _ => (-8, 200),
            };
            let scale = match rest {
                [_, _, s] => number(s, "scale")?,
                _ => 2,
            };
            caves::section(&world, from, to, (y0, y1), scale, Path::new(out))?;
        }
        ["slice", seed, y, x0, z0, x1, z1, out, rest @ ..] => {
            let world = continents::world(number(seed, "seed")?);
            let scale = match rest {
                [s] => number(s, "scale")?,
                _ => 2,
            };
            let area = [number(x0, "x0")?, number(z0, "z0")?, number(x1, "x1")?, number(z1, "z1")?];
            caves::slice(&world, number(y, "y")?, area, scale, Path::new(out))?;
        }
        ["caves", seed, x0, z0, x1, z1, rest @ ..] => {
            let world = continents::world(number(seed, "seed")?);
            let area = [number(x0, "x0")?, number(z0, "z0")?, number(x1, "x1")?, number(z1, "z1")?];
            let c = caves::census(&world, area);
            println!(
                "{:.1} km2: karst {:.1}% of the land, table {:.1}%; {} sinkholes, {} karst chambers, {} tubes ({} skylights), {} halls, {} sea passages",
                c.area_km2, 100.0 * c.karst_share, 100.0 * c.table_share, c.sinkholes, c.karst_chambers, c.tubes, c.skylights, c.halls, c.sea_passages
            );
            if rest == ["--places"] {
                for (what, x, y, z) in &c.places {
                    println!("{what} {x} {y} {z}");
                }
            }
        }
        ["section", seed, x0, z0, x1, z1, out, flag @ ..] if flag.is_empty() || *flag == ["--arch"] => {
            let world = continents::world(number(seed, "seed")?);
            let from = [number(x0, "x0")?, number(z0, "z0")?];
            let to = [number(x1, "x1")?, number(z1, "z1")?];
            section::render(&world, from, to, Path::new(out), !flag.is_empty())?;
        }
        ["arches", seed, x, z, radius] => {
            let world = continents::world(number(seed, "seed")?);
            let (x, z, r): (i32, i32, i32) = (number(x, "x")?, number(z, "z")?, number(radius, "radius")?);
            let arches = continents::arch::sites(&world, x - r, z - r, x + r, z + r);
            for a in &arches {
                println!(
                    "{:?} arch at {:.0} {:.0}: base y {:.0}, span {:.0}, rock {:.0}, breadth {:.0}, rise {:.2}, top y {:.0}, dir {:.2} {:.2}",
                    a.kind,
                    a.centre[0],
                    a.centre[1],
                    a.base,
                    2.0 * a.radius,
                    a.thick,
                    a.breadth,
                    a.rise,
                    a.base + (a.radius + a.thick / 2.0) * a.rise,
                    a.dir[0],
                    a.dir[1]
                );
            }
            let cells = (2 * r / continents::arch::SITE + 1).pow(2);
            println!("{} arches in about {cells} cells", arches.len());
        }
        ["bands", seed, x, z, radius, step] => {
            bands(
                number(seed, "seed")?,
                number(x, "x")?,
                number(z, "z")?,
                number(radius, "radius")?,
                number(step, "step")?,
            );
        }
        ["deep", rest @ ..] => deep::run(rest)?,
        ["inside", rest @ ..] => view::run(rest)?,
        [] | ["-h" | "--help"] => println!("{USAGE}"),
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

/// Vanilla's biome bands: the thresholds between them, for temperature, humidity and erosion.
const TEMPERATURE_BANDS: [f32; 4] = [-0.45, -0.15, 0.2, 0.55];
const HUMIDITY_BANDS: [f32; 4] = [-0.35, -0.1, 0.1, 0.3];
const EROSION_BANDS: [f32; 6] = [-0.78, -0.375, -0.2225, 0.05, 0.45, 0.55];

fn band(value: f32, edges: &[f32]) -> usize {
    edges.iter().take_while(|&&e| value >= e).count()
}

/// How the land's columns around a point fall in vanilla's temperature x humidity bands (the grid that picks
/// most land biomes), and in its erosion bands: per cent of the land sampled.
fn bands(seed: i64, cx: i32, cz: i32, radius: i32, step: usize) {
    let world = continents::world(seed);
    let mut grid = [[0usize; 5]; 5];
    let mut erosion = [0usize; 7];
    let mut land = 0usize;
    // zone size: along rows, how often neighbouring land samples are in different temperature x humidity cells
    let (mut pairs, mut changes) = (0usize, 0usize);
    for z in (cz - radius..=cz + radius).step_by(step) {
        let mut last = None;
        for x in (cx - radius..=cx + radius).step_by(step) {
            let c = world.column(x, z);
            if c.continentalness < -0.11 {
                last = None;
                continue;
            }
            land += 1;
            let cell = (band(c.temperature, &TEMPERATURE_BANDS), band(c.humidity, &HUMIDITY_BANDS));
            if let Some(prev) = last {
                pairs += 1;
                changes += usize::from(prev != cell);
            }
            last = Some(cell);
            grid[cell.0][cell.1] += 1;
            erosion[band(c.erosion, &EROSION_BANDS)] += 1;
        }
    }
    let pct = |n: usize| 100.0 * n as f64 / land.max(1) as f64;
    println!("{land} land columns; per cent by temperature band (rows, cold first) and humidity band (dry first):");
    for (t, row) in grid.iter().enumerate() {
        let cells: Vec<String> = row.iter().map(|&n| format!("{:5.1}", pct(n))).collect();
        println!("  t{t} {}", cells.join(" "));
    }
    let cells: Vec<String> = erosion.iter().map(|&n| format!("{:5.1}", pct(n))).collect();
    println!("  erosion e0..e6 {}", cells.join(" "));
    println!("  climate zone across: about {:.0} blocks", (pairs * step) as f64 / changes.max(1) as f64);
}

fn main() {
    if let Err(err) = run(&std::env::args().skip(1).collect::<Vec<_>>()) {
        eprintln!("{err}");
        std::process::exit(2);
    }
}
