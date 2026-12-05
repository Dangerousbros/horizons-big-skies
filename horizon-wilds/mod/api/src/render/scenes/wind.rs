//! The wind in plants for the eye (wind.rs, flora.wgsl): the meadow in still air, a breeze and a storm, blowing two
//! ways; trees shedding their leaves in still air and in a wind; and what it all costs. The pictures go to
//! `target/scenes/wind-*` beside the manifest; the numbers that say it leans and drifts downwind are checked here.
//!
//! The game's own tufts in these meadows stand still, as they do in the game without a shader pack: only the mod's
//! plants move.
use super::*;
use crate::render::{Breeze, NO_BREEZE};
use crate::wind::{self, Air, Leaf, Leaves, Source};
use std::time::Instant;

/// The way the wind blows in the pictures: toward the picture's right (the camera looks north, +z; the picture's
/// right is west, -x), and toward its left.
const RIGHTWARD: [f32; 2] = [-1.0, 0.0];
const LEFTWARD: [f32; 2] = [1.0, 0.0];
/// The meadows lie east of x 0, where the stand-in world's tufts are sunlit (scenes.rs's meadow test shades the
/// west).
const EAST: i32 = 60;

/// Still air, a breeze (Big Skies' 6 to 7 m/s) and a storm (16 m/s), each with the gust of the moment.
const WINDS: [(&str, f32, f32); 3] = [("calm", 0.03, 0.3), ("breeze", 0.38, 0.6), ("storm", 0.9, 0.8)];

/// Lawn from x -`half` to `half`, z 1 to `deep`, the mod's plants on most blocks and the game's own (still) tufts on
/// the rest; the gusts as far along as `seconds` of this wind takes them.
fn field(seconds: f32, dir: [f32; 2], strength: f32, gust: f32, half: i32, deep: i32, on: bool, sway: bool) -> (Scene, Frame) {
    let mut s = Scene::new([EAST as f64, EYE, 0.0], [0.0, -0.22, 1.0]);
    s.floor([(EAST - half) as f32 - 20.0, (EAST + half) as f32 + 20.0], [0.2, deep as f32 + 60.0], 0.0, kind::LAWN);
    s.seconds = seconds;
    s.wind = dir;
    let mut plants = Vec::new();
    for z in 1..deep {
        for x in EAST - half..EAST + half {
            let h = crate::scan::hash3(x, 0, z, 7);
            let n = |shift: u32| ((h >> shift) & 255) as f32 / 255.0;
            let foot = [x as f32 + 0.5 + (n(0) - 0.5) * 0.5, 0.0, z as f32 + 0.5 + (n(8) - 0.5) * 0.5];
            if h % 100 >= 55 {
                s.tuft(foot, 0.75, n(24) * 3.14, false);
                continue;
            }
            plants.push(Plant {
                at: [foot[0], 0.0, foot[2], 0.6 + 0.5 * n(16)],
                tint: [115, 158, 64, if sway { 255 } else { 0 }],
                ground: [115, 158, 64, 255],
                more: [0.0, n(24) * 3.14, n(4), 0.0],
            });
        }
    }
    let mut f = frame(plants, Vec::new(), seconds, [dir[0], dir[1], strength, gust], [EAST as f64, 0.0, -30.0]);
    f.breeze = Breeze { on, travel: (wind::gust_speed(strength) * seconds) % wind::TRAVEL_WRAP, leaf_art: None };
    (s, f)
}

/// The mean x on the picture of the pixels `with` has and `without` hasn't, inside `area`, and how many.
fn centroid_x(with: &[u8], without: &[u8], area: [usize; 4]) -> (f32, usize) {
    let (mut sum, mut n) = (0.0f64, 0usize);
    for y in area[1]..area[3] {
        for x in area[0]..area[2] {
            let i = (y * SIZE[0] as usize + x) * 4;
            if with[i..i + 3] != without[i..i + 3] {
                sum += x as f64;
                n += 1;
            }
        }
    }
    ((sum / n.max(1) as f64) as f32, n)
}

/// The game's own leaf sprites, from a prepared root of the game (`HORIZON_TEST_RESOURCES`, else the launcher's for
/// fdc87ae), into the leaf cells; None where there is none, and the mod's own leaves are drawn.
fn games_leaves() -> Option<Arc<Vec<u8>>> {
    let root = std::env::var_os("HORIZON_TEST_RESOURCES").map(std::path::PathBuf::from).or_else(|| {
        std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("horizon-launcher/versions/native-fdc87ae-982247ce1c48/.local/horizon-client/26.3"))
    })?;
    let resources = horizon_client::mod_api::ClientResources::new(root);
    resources.texture("particle/leaf_0")?;
    Some(Arc::new(crate::sprites::leaf_art(&|name| resources.texture(name).map(|t| (t.width, t.height, t.rgba)))))
}

/// Three trees north of the camera: an oak (west), a cherry, an orange poplar (east), each a trunk under a canopy
/// six blocks across and three deep, its underside at y 4; and the open air under each canopy, where leaves let go.
fn grove() -> (Scene, Vec<Source>) {
    let mut s = Scene::new([0.0, 2.6, -2.0], [0.0, 0.1, 1.0]);
    s.floor([-80.0, 80.0], [-10.0, 120.0], 0.0, kind::LAWN);
    let mut sources = Vec::new();
    for (cx, leaf, tint) in [(-8, Leaf::Tinted, 0x77_AB_2F), (0, Leaf::Cherry, 0), (8, Leaf::OrangePoplar, 0)] {
        let (x0, z0) = (cx - 3, 13);
        s.cube([cx as f32 - 0.5, 0.0, z0 as f32 + 2.5], [cx as f32 + 0.5, 4.0, z0 as f32 + 3.5], kind::DIRT);
        s.cube([x0 as f32, 4.0, z0 as f32], [x0 as f32 + 6.0, 7.0, z0 as f32 + 6.0], kind::LEAVES);
        for x in x0..x0 + 6 {
            for z in z0..z0 + 6 {
                sources.push(Source { at: [x, 3, z], leaf: leaf as u8, tint });
            }
        }
    }
    (s, sources)
}

struct Lawn;
impl Terrain for Lawn {
    fn column(&self, _x: i32, _z: i32) -> Option<Column> {
        Some(Column { ground_top: -1, ground: class::GROUND, water: false, flowing: false })
    }
}

#[test]
fn the_wind_for_the_eye() {
    let Some(mut kit) = Kit::new() else {
        eprintln!("no GPU here: the wind's scenes were not drawn");
        return;
    };
    let (w, h) = (SIZE[0] as usize, SIZE[1] as usize);
    // the middle of the field, where the plants stand a few blocks off
    let area = [300, 330, 980, 640];

    // ---- the meadow: still air, a breeze, a storm, blowing two ways ----
    let mut leans = Vec::new();
    for (way, dir) in [("rightward", RIGHTWARD), ("leftward", LEFTWARD)] {
        for (name, strength, gust) in WINDS {
            let mut pictures = Vec::new();
            let mut shift = Vec::new();
            // (six frames 0.3 s apart for the strip; the lean measured over twenty, spread over a quarter of a minute so
            // it takes in gusts and lulls alike)
            for k in 0..20 {
                let t = if k < 6 { 12.0 + k as f32 * 0.3 } else { 14.0 + (k - 6) as f32 * 0.85 };
                let (scene, f) = field(t, dir, strength, gust, 20, 40, true, true);
                let full = kit.draw(&scene, &f);
                // (the same plants standing upright, and none at all)
                let (_, upright) = field(t, dir, strength, gust, 20, 40, true, false);
                let upright = kit.draw(&scene, &upright);
                let bare = kit.draw_bare(&scene, &frame(Vec::new(), Vec::new(), t, f.wind, f.player));
                let (cx, n) = centroid_x(&full, &bare, area);
                let (ux, _) = centroid_x(&upright, &bare, area);
                shift.push((cx - ux, n));
                if k < 6 {
                    pictures.push(full);
                }
            }
            let (sw, sh, picture) = strip(&pictures, area, 1);
            save(&format!("wind-grass-{name}-{way}.png"), sw, sh, &picture);
            save(&format!("wind-grass-{name}-{way}-full.png"), w, h, &pictures[0]);
            let mean = shift.iter().map(|s| s.0).sum::<f32>() / shift.len() as f32;
            let (lo, hi) = shift.iter().fold((f32::MAX, f32::MIN), |(a, b), s| (a.min(s.0), b.max(s.0)));
            eprintln!(
                "grass {name} {way}: the plants' pixels {:.1} px across the picture from upright (from {lo:.1} to {hi:.1} over 14 s), {} px of them",
                mean, shift[0].1
            );
            leans.push((way, name, mean, lo, hi));
        }
    }
    // downwind: to the picture's right (larger x) for the rightward wind, its left for the other; harder the harder
    // it blows; and in still air hardly at all
    for way in ["rightward", "leftward"] {
        let sign = if way == "rightward" { 1.0 } else { -1.0 };
        // (measured from still air's: the measure itself has a small bias of its own, the same whichever way it blows)
        let calm = leans.iter().find(|l| l.0 == way && l.1 == "calm").unwrap().2;
        let at = |n: &str| (leans.iter().find(|l| l.0 == way && l.1 == n).unwrap().2 - calm) * sign;
        assert!(calm.abs() < 3.0, "{way} calm leans {calm}");
        assert!(at("breeze") > 2.0, "{way} breeze leans {} from calm", at("breeze"));
        // (a storm's lean is held short of flat, and a bent plant is shorter: its pixels move less than its top)
        assert!(at("storm") > 1.3 * at("breeze"), "{way} storm {} breeze {}", at("storm"), at("breeze"));
    }

    // the gusts crossing a storm's meadow: a wide field, half a second apart
    let mut gusts = Vec::new();
    for k in 0..6 {
        let t = 30.0 + k as f32 * 0.4;
        let (mut scene, f) = field(t, RIGHTWARD, 0.9, 0.8, 40, 60, true, true);
        scene.look = [0.0, -0.32, 1.0];
        gusts.push(kit.draw(&scene, &f));
    }
    let (gw, gh, picture) = sheet(&gusts, 3);
    save("wind-grass-storm-gusts.png", gw, gh, &picture);

    // the setting off: the plants bend as they always have, whatever the gusts' travel and the place
    {
        let (scene, mut f) = field(12.0, RIGHTWARD, 0.9, 0.8, 20, 40, false, true);
        let a = kit.draw(&scene, &f);
        f.breeze.travel = 1234.5;
        f.anchor = [0, 0, 0];
        let b = kit.draw(&scene, &f);
        assert!(a == b, "with the wind in plants off, the gusts' travel moved something");
        let (_, on) = field(12.0, RIGHTWARD, 0.9, 0.8, 20, 40, true, true);
        let c = kit.draw(&scene, &on);
        let differ = (0..w * h).filter(|i| a[i * 4..i * 4 + 3] != c[i * 4..i * 4 + 3]).count();
        eprintln!("the setting off vs on in a storm: {differ} pixels differ");
        save("wind-grass-storm-setting-off-full.png", w, h, &a);
        assert!(differ > 1000);
    }

    // ---- the trees: leaves let go and drift, in still air and in a wind ----
    let art = games_leaves();
    eprintln!("leaf sprites: {}", if art.is_some() { "the game's own" } else { "the mod's own (no prepared root found)" });
    let (scene, sources) = grove();
    for (name, strength, gust) in [("calm", 0.03, 0.3), ("breeze", 0.38, 0.6), ("storm", 0.9, 0.8)] {
        let mut leaves = Leaves::new();
        let mut air = Air { dir: RIGHTWARD, strength, gust, travel: 0.0, seconds: 0.0 };
        let dt = 1.0 / 60.0;
        let mut exposure: Option<Vec<u8>> = None;
        let mut strip_pictures = Vec::new();
        let bare = kit.draw(&scene, &frame(Vec::new(), Vec::new(), 0.0, [air.dir[0], air.dir[1], strength, gust], [0.0, 0.0, -30.0]));
        // (sources standing for a whole canopy each, as the scan's sample of a chunk's does)
        let many: Vec<Source> = sources.iter().flat_map(|s| std::iter::repeat_n(*s, 4)).collect();
        let total = 26.0;
        let steps = (total / dt) as usize;
        let (mut speed_sum, mut fall_sum, mut count) = (0.0f32, 0.0f32, 0usize);
        for i in 0..steps {
            air.travel = (air.travel + wind::gust_speed(strength) * dt) % wind::TRAVEL_WRAP;
            air.seconds = i as f32 * dt;
            leaves.step(dt, scene.eye, &air, &many, 1.0, &Lawn);
            let t = i as f32 * dt;
            // the last 6 seconds: a long exposure (every 4th frame), and a strip of 6 frames 0.25 s apart
            if t < total - 6.0 {
                continue;
            }
            for (_, v) in leaves.airborne() {
                speed_sum += -v[0];
                fall_sum += v[1];
                count += 1;
            }
            let snap = i % 15 == 0 && strip_pictures.len() < 6;
            if i % 4 != 0 && !snap {
                continue;
            }
            let mut drawn = Vec::new();
            leaves.draw(scene.eye, &mut drawn);
            let mut f = frame(Vec::new(), drawn, t, [air.dir[0], air.dir[1], strength, gust], [0.0, 0.0, -30.0]);
            f.breeze = Breeze { on: true, travel: air.travel, leaf_art: art.clone().map(|a| (1, a)) };
            let full = kit.draw(&scene, &f);
            if snap {
                strip_pictures.push(full.clone());
            }
            // (each pixel kept from the frame it differs most from the bare picture in)
            let e = exposure.get_or_insert_with(|| bare.clone());
            for p in 0..w * h {
                let d = |q: &[u8]| (0..3).map(|c| i32::from(q[p * 4 + c]).abs_diff(i32::from(bare[p * 4 + c]))).sum::<u32>();
                if d(&full) > d(e) {
                    e[p * 4..p * 4 + 4].copy_from_slice(&full[p * 4..p * 4 + 4]);
                }
            }
        }
        let e = exposure.unwrap();
        save(&format!("wind-leaves-{name}-6s-exposure.png"), w, h, &e);
        let (sw, sh, picture) = strip(&strip_pictures, [80, 60, 1200, 660], 1);
        save(&format!("wind-leaves-{name}-strip.png"), sw, sh, &picture);
        let downwind = speed_sum / count.max(1) as f32;
        let fall = fall_sum / count.max(1) as f32;
        eprintln!(
            "leaves {name}: {} in the air at the end, mean {downwind:.2} blocks/s downwind (to the picture's right), {fall:.2} up",
            leaves.airborne().len()
        );
        match name {
            "calm" => assert!(downwind.abs() < 0.3 && fall < -0.5, "calm {downwind} {fall}"),
            "breeze" => assert!(downwind > 1.5, "breeze {downwind}"),
            _ => assert!(downwind > 6.0, "storm {downwind}"),
        }
    }

    // ---- the cost ----
    // the undergrowth of a whole reach (about 11 thousand plants), drawn 40 times each way, in turns
    let (scene, mut on) = field(12.0, RIGHTWARD, 0.9, 0.8, 70, 140, true, true);
    let (_, mut off) = field(12.0, RIGHTWARD, 0.9, 0.8, 70, 140, true, true);
    off.breeze = NO_BREEZE;
    on.plants_version = 77 << 40;
    off.plants_version = 77 << 40;
    let plants = on.plants.len();
    for f in [&on, &off] {
        let _ = kit.draw(&scene, f);
    }
    let (mut t_on, mut t_off) = (0.0f64, 0.0f64);
    for round in 0..4 {
        let order = if round % 2 == 0 { [(true, &on), (false, &off)] } else { [(false, &off), (true, &on)] };
        for (wind_on, f) in order {
            let started = Instant::now();
            for _ in 0..10 {
                let _ = kit.draw(&scene, f);
            }
            let ms = started.elapsed().as_secs_f64() * 1000.0 / 10.0;
            if wind_on { t_on += ms } else { t_off += ms }
        }
    }
    eprintln!(
        "cost: {plants} plants, a frame (world + passes + reading it back) {:.2} ms with the wind in plants, {:.2} ms without: {:+.2} ms",
        t_on / 4.0,
        t_off / 4.0,
        (t_on - t_off) / 4.0
    );
    // the leaves and the motes on the game's thread: a gale's worth of leaves, stepped and drawn
    let (_, sources) = grove();
    let many: Vec<Source> = sources.iter().flat_map(|s| std::iter::repeat_n(*s, 12)).collect();
    let mut leaves = Leaves::new();
    let mut air = Air { dir: RIGHTWARD, strength: 0.9, gust: 0.8, travel: 0.0, seconds: 0.0 };
    for i in 0..1200 {
        air.travel += 0.25;
        air.seconds = i as f32 / 60.0;
        leaves.step(1.0 / 60.0, [0.0, 2.6, -2.0], &air, &many, 1.5, &Lawn);
    }
    let n = leaves.len();
    let started = Instant::now();
    let mut drawn = Vec::new();
    for _ in 0..200 {
        air.travel += 0.25;
        leaves.step(1.0 / 60.0, [0.0, 2.6, -2.0], &air, &many, 1.5, &Lawn);
        drawn.clear();
        leaves.draw([0.0, 2.6, -2.0], &mut drawn);
    }
    eprintln!(
        "cost: {n} leaves stepped and drawn in {:.3} ms a frame (unoptimised test build)",
        started.elapsed().as_secs_f64() * 1000.0 / 200.0
    );
}
