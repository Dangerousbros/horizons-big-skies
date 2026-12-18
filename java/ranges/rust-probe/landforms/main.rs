//! The landforms area's Rust probe: writes the goldens the Java checks (headless/checks/Landforms*Check) compare
//! against, from the Rust tree itself. Run (from the repository root, MSVC environment loaded):
//!
//!     cargo run --offline --release --manifest-path java/ranges/rust-probe/landforms/Cargo.toml -- \
//!         java/ranges/src/headless/resources/goldens
//!
//! Floats are written quantised to 1/1024 (rounded half away from zero), as column_golden.rs does, since the libm
//! functions (sin, cos, pow, exp, atan2, tanh) may differ in their last bit between Rust and Java.
#[path = "../../../../ranges/native/continents/mod.rs"]
#[allow(dead_code, unused_imports)]
mod continents;

use continents::{Column, DRY, arch, geothermal, landform, peaks};
use std::{fmt::Write as _, fs, path::Path, time::Instant};

const SEED: i64 = 20261112;

fn q(v: f64) -> i64 {
    (v * 1024.0).round() as i64
}

fn qf(v: f32) -> i64 {
    q(f64::from(v))
}

/// One column's every field, as a line (the Java check writes the same).
fn col_line(x: i32, z: i32, c: &Column) -> String {
    let lava = match c.volcano.lava {
        Some(l) => qf(l).to_string(),
        None => "-".into(),
    };
    format!(
        "col {x} {z} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} | {} {} {} {} {} {} | {} {} {}",
        qf(c.ground),
        qf(c.water),
        qf(c.bottom),
        qf(c.temperature),
        qf(c.humidity),
        qf(c.continentalness),
        qf(c.erosion),
        qf(c.weirdness),
        qf(c.to_water),
        qf(c.slope),
        qf(c.aspect),
        qf(c.to_sea),
        qf(c.tier),
        qf(c.raised),
        qf(c.dry[0]),
        qf(c.dry[1]),
        qf(c.hollow[0]),
        qf(c.hollow[1]),
        qf(c.trough),
        qf(c.current[0]),
        qf(c.current[1]),
        u8::from(c.cut),
        c.bed,
        c.channel as i32,
        u8::from(c.isle),
        u8::from(c.mushroom),
        c.peak,
        qf(c.volcano.t),
        u8::from(c.volcano.crater),
        lava
    )
}

fn site_line(s: &landform::Site) -> String {
    format!(
        "site {} {} {} {} {} {} {} {} {} {} {} {}",
        s.kind.name().replace(' ', "_"),
        u8::from(s.landmark),
        q(s.x),
        q(s.z),
        q(s.r),
        q(s.h),
        q(s.base),
        q(s.level),
        q(s.dir[0]),
        q(s.dir[1]),
        q(s.reach),
        s.seed
    )
}

fn peak_line(p: &peaks::Peak) -> String {
    format!(
        "peak {} {} {} {} {} {} {} {} {} {} {} {}",
        format!("{:?}", p.kind).to_uppercase(),
        q(p.x),
        q(p.z),
        q(p.rise),
        q(p.reach),
        p.faces,
        q(p.turn),
        q(p.ridge),
        q(p.foot),
        q(p.crater),
        q(p.depth),
        p.lava.map_or("-".into(), |l| q(l).to_string())
    )
}

/// The world column nearest a map point.
fn world_col(world: &continents::World, mx: f64, mz: f64) -> (i32, i32) {
    let (x, z) = world.unwarp(mx, mz);
    (x.round() as i32, z.round() as i32)
}

fn sites(out: &Path) {
    let t = Instant::now();
    let world = continents::world(SEED);
    world.home();
    let sites = landform::sites(&world, -2000.0, -2000.0, 2000.0, 2000.0);
    let mut text = String::new();
    writeln!(text, "# landform::sites(world(20261112), -2000, -2000, 2000, 2000): kind landmark x z r h base level dirx dirz reach seed").unwrap();
    for s in &sites {
        writeln!(text, "{}", site_line(s)).unwrap();
    }
    fs::write(out.join("landforms-sites.txt"), text).unwrap();
    println!("sites: {} in {:.1} s", sites.len(), t.elapsed().as_secs_f64());

    // the columns at and about each site, and cover / scatter there
    let t = Instant::now();
    let mut text = String::new();
    writeln!(text, "# world(20261112): the full column at each site of landforms-sites.txt and four points 0.7 of its radius out; then cover and scatter there").unwrap();
    let mut n = 0;
    for s in &sites {
        let r = 0.7 * s.r;
        for (dx, dz) in [(0.0, 0.0), (r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r)] {
            let (mx, mz) = (s.x + dx, s.z + dz);
            let (x, z) = world_col(&world, mx, mz);
            let c = world.column(x, z);
            let cover = landform::cover(&world, mx, mz, f64::from(c.ground)).map_or("-".into(), |v| q(v).to_string());
            let scatter = qf(landform::scatter(&world, mx, mz));
            writeln!(text, "{} | {} {} {cover} {scatter}", col_line(x, z, &c), q(mx), q(mz)).unwrap();
            n += 1;
        }
    }
    fs::write(out.join("landforms-columns.txt"), text).unwrap();
    println!("site columns: {n} in {:.1} s", t.elapsed().as_secs_f64());

    // undercuts over a square, every 16 blocks
    let t = Instant::now();
    let mut text = String::new();
    writeln!(text, "# world(20261112).column(x, z) over -3000..3000 every 16 blocks: the columns with a hollow").unwrap();
    let (mut all, mut hollows) = (0, 0);
    for z in (-3000..3000).step_by(16) {
        for x in (-3000..3000).step_by(16) {
            let c = world.column(x, z);
            all += 1;
            if c.hollow[0] < c.hollow[1] {
                hollows += 1;
                writeln!(text, "{}", col_line(x, z, &c)).unwrap();
            }
        }
    }
    writeln!(text, "hollows {hollows} of {all}").unwrap();
    fs::write(out.join("landforms-hollows.txt"), text).unwrap();
    println!("hollows: {hollows} of {all} in {:.1} s", t.elapsed().as_secs_f64());
}

fn peaks_golden(out: &Path) {
    let t = Instant::now();
    let world = continents::world(SEED);
    world.home();
    let mut text = String::new();
    // (the peaks near the origin, found by the costly all_near here; the Java check reads only their own cells, through
    // `near` at the points listed)
    let reach = 7000.0;
    let mut all = peaks::all_near(&world, 0.0, 0.0, reach);
    all.sort_by(|a, b| (format!("{:?}", a.kind), a.x, a.z).partial_cmp(&(format!("{:?}", b.kind), b.x, b.z)).unwrap());
    let mut points: Vec<(f64, f64)> = all.iter().map(|p| (p.x, p.z)).collect();
    let mut r = continents::ops::Rng::new(5);
    for _ in 0..12 {
        points.push((r.uniform(-reach, reach), r.uniform(-reach, reach)));
    }
    writeln!(text, "# world(20261112): peaks::near and volcanoes_in_cell at each point (the peaks of all_near(0, 0, {reach}) and random points); columns over each peak, with crater_column; geothermal sites of cells -3..3").unwrap();
    writeln!(text, "all {}", all.len()).unwrap();
    for (px, pz) in &points {
        let near: Vec<String> = peaks::near(&world, *px, *pz).map(|p| peak_line(&p)).collect();
        let cell: Vec<String> = peaks::volcanoes_in_cell(&world, *px, *pz).iter().map(peak_line).collect();
        writeln!(text, "near {:x} {:x} {} {} {} | {}", px.to_bits(), pz.to_bits(), q(*px), q(*pz), near.join(" ; "), cell.join(" ; ")).unwrap();
    }
    println!("peaks: {} in {:.1} s", all.len(), t.elapsed().as_secs_f64());
    let t = Instant::now();
    for p in &all {
        let mut pts = vec![(p.x, p.z)];
        for f in [0.05, 0.1, 0.2, 0.4, 0.6, 0.85, 1.05] {
            for k in 0..8 {
                let a = std::f64::consts::TAU * f64::from(k) / 8.0 + 0.3;
                let rr = f * p.reach.max(p.ridge);
                pts.push((p.x + rr * a.cos(), p.z + rr * a.sin()));
            }
        }
        for (mx, mz) in pts {
            let (x, z) = world_col(&world, mx, mz);
            let c = world.column(x, z);
            let crater = match peaks::crater_column(&world, x, z) {
                Some(cc) => format!("{} {} {} {} {}", cc.floor, cc.lava_top.map_or("-".into(), |v| v.to_string()), cc.top, cc.under, cc.clear_to),
                None => "-".into(),
            };
            writeln!(text, "{} | {crater}", col_line(x, z, &c)).unwrap();
        }
    }
    let mut count = 0;
    for j in -3..=3 {
        for i in -3..=3 {
            if let Some(s) = geothermal::site(&world, i, j) {
                writeln!(text, "geothermal {i} {j} {} {} {} {}", q(s.x), q(s.z), q(s.r), s.kind.name().replace(' ', "_")).unwrap();
                count += 1;
            } else {
                writeln!(text, "geothermal {i} {j} -").unwrap();
            }
        }
    }
    fs::write(out.join("landforms-peaks.txt"), text).unwrap();
    println!("peak columns and {count} geothermal sites in {:.1} s", t.elapsed().as_secs_f64());
}

fn arches(out: &Path) {
    let t = Instant::now();
    let mut text = String::new();
    writeln!(text, "# arch::site(world(seed), cx, cz) for the cells of arch::sites(-8000..8000) holding one, and the cell east of each; then solid / opening / covers about each arch").unwrap();
    let mut n = 0;
    for seed in [20261112_i64, 42, -7] {
        let world = continents::world(seed);
        world.home();
        for a in arch::sites(&world, -8000, -8000, 8000, 8000) {
            // (its cell: the site's search keeps it inside, REACH from each edge)
            let (cx, cz) = ((a.centre[0] / f64::from(arch::SITE)).floor() as i32, (a.centre[1] / f64::from(arch::SITE)).floor() as i32);
            for (i, j) in [(cx, cz), (cx + 1, cz)] {
                match arch::site(&world, i, j) {
                    None => writeln!(text, "cell {seed} {i} {j} -").unwrap(),
                    Some(a) => {
                        n += 1;
                        writeln!(
                            text,
                            "cell {seed} {i} {j} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
                            format!("{:?}", a.kind).to_uppercase(),
                            q(a.centre[0]),
                            q(a.centre[1]),
                            q(a.dir[0]),
                            q(a.dir[1]),
                            q(a.base),
                            q(a.radius),
                            q(a.thick),
                            q(a.breadth),
                            q(a.rise),
                            q(a.square),
                            q(a.feet[0]),
                            q(a.feet[1]),
                            q(a.floor)
                        )
                        .unwrap();
                        let [cx, cz] = a.centre;
                        let mut vals = Vec::new();
                        for along in [-1.2, -1.0, -0.5, 0.0, 0.5, 1.0, 1.2] {
                            for up in [-0.2, 0.0, 0.3, 0.7, 1.0, 1.3] {
                                for across in [-0.6, 0.0, 0.6] {
                                    let (x, z) = (
                                        cx + a.dir[0] * along * a.radius - a.dir[1] * across * a.breadth,
                                        cz + a.dir[1] * along * a.radius + a.dir[0] * across * a.breadth,
                                    );
                                    let y = a.base + up * a.radius * a.rise;
                                    vals.push(format!("{}/{}/{}", q(a.solid(x, y, z)), q(a.opening(x, y, z)), u8::from(a.covers(x, z))));
                                }
                            }
                        }
                        writeln!(text, "probe {}", vals.join(" ")).unwrap();
                    }
                }
            }
        }
    }
    fs::write(out.join("landforms-arches.txt"), text).unwrap();
    println!("arches: {n} in {:.1} s", t.elapsed().as_secs_f64());
}

fn misc(out: &Path) {
    let t = Instant::now();
    let world = continents::world(SEED);
    world.home();
    let mut text = String::new();
    writeln!(text, "# world(20261112): watershed, plain_at, mushroom_isles, crag, river / mouth / spring near").unwrap();
    for (x, z) in [(0, 0), (500, -300), (-1200, 800), (2200, 2200), (-3000, -150), (4100, -2600), (-15_504, -1_296), (14_050, 1_100)] {
        writeln!(text, "watershed {x} {z} {}", world.watershed(x, z)).unwrap();
    }
    let mut r = continents::ops::Rng::new(11);
    for _ in 0..400 {
        let (x, z) = (r.uniform(-6000.0, 6000.0), r.uniform(-6000.0, 6000.0));
        let crag = landform::crag(world.seed(), x, z, r.uniform(0.0, 1.0), r.uniform(0.0, 20.0), r.uniform(0.1, 1.0));
        let river = world.river_near(x, z, 48.0).map_or("-".into(), |(d, h)| format!("{}:{}", q(d), q(h)));
        let mouth = world.mouth_near(x, z, 300.0).map_or("-".into(), |(mx, mz, d, h)| format!("{}:{}:{}:{}:{}", q(mx), q(mz), q(d[0]), q(d[1]), q(h)));
        let spring = world.spring_near(x, z, 200.0).map_or("-".into(), |(sx, sz, l)| format!("{}:{}:{}", q(sx), q(sz), q(l)));
        writeln!(
            text,
            "point {} {} {} {} {} {} {} {}",
            q(x),
            q(z),
            q(world.plain_at(x, z)),
            q(crag),
            u8::from(landform::volcanic(world.seed(), x, z, r.uniform(-0.6, 0.2))),
            river,
            mouth,
            spring
        )
        .unwrap();
    }
    let mut m = world.mushroom_isles(0.0, 0.0, 7000.0);
    m.sort_by(|a, b| a.partial_cmp(b).unwrap());
    writeln!(text, "mushroom_isles {}", m.iter().map(|(x, z)| format!("{}:{}", q(*x), q(*z))).collect::<Vec<_>>().join(" ")).unwrap();
    fs::write(out.join("landforms-misc.txt"), text).unwrap();
    println!("misc in {:.1} s", t.elapsed().as_secs_f64());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = Path::new(args.get(1).map_or("goldens", |s| s.as_str()));
    fs::create_dir_all(out).unwrap();
    let only = args.get(2).cloned().unwrap_or_default();
    let all = only.is_empty();
    if all || only == "sites" {
        sites(out);
    }
    if all || only == "peaks" {
        peaks_golden(out);
    }
    if all || only == "arches" {
        arches(out);
    }
    if all || only == "misc" {
        misc(out);
    }
}
