//! Vanilla's own biome choice on the Continents map, and how big its biomes come out.
//!
//! The biome at a column is vanilla's: the entry of the overworld's biome parameter list nearest the column's five
//! climate values at depth 0 (the surface), by vanilla's own fitness (`Climate.ParameterList.findValue`: values
//! quantized to 1/10000, the squared distance outside each entry's interval summed, plus its offset squared). The
//! list is the one the Horizon launcher prepared from the player's own Minecraft
//! (`worldgen/biome_parameters/overworld.json`), found as `biomes.py` finds it, or given with `--params`.

use crate::continents::{self, Column, World};
use std::{
    error::Error,
    fs::File,
    io::BufWriter,
    path::{Path, PathBuf},
    thread,
};

/// Vanilla's biome parameter list, ready to search.
pub struct Params {
    /// Per entry: min and max of temperature, humidity, continentalness, erosion, weirdness, depth (quantized).
    lo: Vec<[i64; 6]>,
    hi: Vec<[i64; 6]>,
    offset: Vec<i64>,
    biome: Vec<u16>,
    pub names: Vec<String>,
    /// Where Ranges' own biomes start in `names`.
    ranges: usize,
    pub path: PathBuf,
}

fn quantize(v: f64) -> i64 {
    (v as f32 * 10000.0f32) as i64
}

/// The newest overworld biome parameter list the Horizon launcher prepared.
fn default_path() -> Option<PathBuf> {
    let versions = PathBuf::from(std::env::var_os("APPDATA")?).join("horizon-launcher").join("versions");
    let mut found: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(versions)
        .ok()?
        .flatten()
        .map(|e| e.path().join(".local/horizon-client/26.3/worldgen/biome_parameters/overworld.json"))
        .filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p)))
        .collect();
    found.sort();
    found.pop().map(|(_, p)| p)
}

impl Params {
    pub fn load(path: Option<&Path>) -> Result<Self, Box<dyn Error>> {
        let path = match path {
            Some(p) => p.to_path_buf(),
            None => default_path().ok_or("no prepared overworld biome parameters found: pass --params FILE")?,
        };
        let json: serde_json::Value = serde_json::from_reader(std::io::BufReader::new(File::open(&path)?))?;
        let entries = json["biomes"].as_array().ok_or("no biomes in the parameter list")?;
        let keys = ["temperature", "humidity", "continentalness", "erosion", "weirdness", "depth"];
        let mut p = Params { lo: vec![], hi: vec![], offset: vec![], biome: vec![], names: vec![], ranges: 0, path };
        // surface entries (depth 0) first, so the search finds a close one early and cuts the rest short
        let mut order: Vec<&serde_json::Value> = entries.iter().collect();
        order.sort_by_key(|e| e["parameters"]["depth"].as_f64().map_or(1, |d| i32::from(d != 0.0)));
        for e in order {
            let par = &e["parameters"];
            let (mut lo, mut hi) = ([0i64; 6], [0i64; 6]);
            for (k, key) in keys.iter().enumerate() {
                let v = &par[*key];
                let (a, b) = match v.as_array() {
                    Some(a) => (a[0].as_f64().unwrap_or(0.0), a[1].as_f64().unwrap_or(0.0)),
                    None => {
                        let x = v.as_f64().unwrap_or(0.0);
                        (x, x)
                    }
                };
                (lo[k], hi[k]) = (quantize(a), quantize(b));
            }
            let name = e["biome"].as_str().unwrap_or("?").trim_start_matches("minecraft:").to_string();
            let id = match p.names.iter().position(|n| *n == name) {
                Some(i) => i,
                None => {
                    p.names.push(name);
                    p.names.len() - 1
                }
            };
            p.lo.push(lo);
            p.hi.push(hi);
            p.offset.push(quantize(par["offset"].as_f64().unwrap_or(0.0)));
            p.biome.push(id as u16);
        }
        // Ranges' own biomes (continents::ecology), by name, after vanilla's: `choose` picks them
        p.ranges = p.names.len();
        p.names.extend(continents::ecology::BIOMES.iter().map(|(n, _)| n.to_string()));
        Ok(p)
    }

    /// The biome vanilla picks for these climate values at the surface (depth 0).
    pub fn find(&self, c: &Column) -> u16 {
        let q = [
            quantize(f64::from(c.temperature)),
            quantize(f64::from(c.humidity)),
            quantize(f64::from(c.continentalness)),
            quantize(f64::from(c.erosion)),
            quantize(f64::from(c.weirdness)),
            0,
        ];
        let (mut best, mut at) = (i64::MAX, 0);
        'entries: for e in 0..self.lo.len() {
            let mut d = self.offset[e] * self.offset[e];
            for k in 0..6 {
                let (lo, hi) = (self.lo[e][k], self.hi[e][k]);
                let o = if q[k] > hi { q[k] - hi } else { (lo - q[k]).max(0) };
                d += o * o;
                if d >= best {
                    continue 'entries;
                }
            }
            (best, at) = (d, e);
        }
        self.biome[at]
    }

    /// The biome a Continents world has at this column's surface: Ranges' own where continents::ecology chooses it,
    /// else vanilla's (`find`).
    pub fn choose(&self, c: &Column) -> u16 {
        match continents::ecology::biome(c, c.ground as i32) {
            Some(i) => (self.ranges + i) as u16,
            None => self.find(c),
        }
    }

    pub fn name(&self, id: u16) -> &str {
        &self.names[id as usize]
    }

    fn is_ocean(&self, id: u16) -> bool {
        self.name(id).contains("ocean")
    }

    /// Strips along the water that are not biomes of their own country: rivers and shores.
    fn is_strip(&self, id: u16) -> bool {
        let n = self.name(id);
        n.contains("river") || n.contains("beach") || n == "stony_shore"
    }
}

/// Columns at many points, on all the CPU's threads, in order.
fn sample(world: &World, points: &[(i32, i32)]) -> Vec<Column> {
    let threads = thread::available_parallelism().map_or(4, |n| n.get());
    let chunk = points.len().div_ceil(threads).max(1);
    thread::scope(|s| {
        let parts: Vec<_> =
            points.chunks(chunk).map(|part| s.spawn(move || part.iter().map(|&(x, z)| world.column(x, z)).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|h| h.join().unwrap()).collect()
    })
}

fn biomes(params: &Params, cols: &[Column]) -> Vec<u16> {
    let threads = thread::available_parallelism().map_or(4, |n| n.get());
    let chunk = cols.len().div_ceil(threads).max(1);
    thread::scope(|s| {
        let parts: Vec<_> =
            cols.chunks(chunk).map(|part| s.spawn(move || part.iter().map(|c| params.find(c)).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|h| h.join().unwrap()).collect()
    })
}

/// Vanilla's temperature and humidity band edges: a climate zone is one cell of the grid they make.
const TEMPERATURE_BANDS: [f32; 4] = [-0.45, -0.15, 0.2, 0.55];
const HUMIDITY_BANDS: [f32; 4] = [-0.35, -0.1, 0.1, 0.3];

fn band(value: f32, edges: &[f32]) -> u16 {
    edges.iter().take_while(|&&e| value >= e).count() as u16
}

/// Run lengths (blocks) along one transect: each a run of one value, with whether it was cut short by the
/// transect's end. `None` breaks a run without starting one (the sea).
fn runs(values: &[Option<u16>], step: f64, out: &mut Vec<(u16, f64, bool)>) {
    let mut k = 0;
    while k < values.len() {
        let Some(v) = values[k] else {
            k += 1;
            continue;
        };
        let start = k;
        while k < values.len() && values[k] == Some(v) {
            k += 1;
        }
        let cut = start == 0 || k == values.len();
        out.push((v, (k - start) as f64 * step, cut));
    }
}

fn quantile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    sorted[((sorted.len() - 1) as f64 * q).round() as usize]
}

/// The length-weighted median: the run a random point on land lies in is this long or longer half the time.
fn typical(runs: &[f64]) -> f64 {
    let mut r = runs.to_vec();
    r.sort_by(f64::total_cmp);
    let total: f64 = r.iter().sum();
    let mut acc = 0.0;
    for v in &r {
        acc += v;
        if acc >= total / 2.0 {
            return *v;
        }
    }
    f64::NAN
}

pub struct Stats {
    pub median: f64,
    pub p90: f64,
    pub typical: f64,
    pub count: usize,
}

fn stats(all: &[(u16, f64, bool)], keep: impl Fn(u16) -> bool) -> Stats {
    // whole runs only for the median and 90th percentile (a run cut by the transect's end is shorter than it is);
    // every run, cut or not, for the length-weighted median, which is then a lower bound
    let mut whole: Vec<f64> = all.iter().filter(|r| !r.2 && keep(r.0)).map(|r| r.1).collect();
    whole.sort_by(f64::total_cmp);
    let every: Vec<f64> = all.iter().filter(|r| keep(r.0)).map(|r| r.1).collect();
    Stats { median: quantile(&whole, 0.5), p90: quantile(&whole, 0.9), typical: typical(&every), count: whole.len() }
}

pub struct Report {
    pub biomes: Stats,
    pub zones: Stats,
    pub per_biome: Vec<(String, Stats, f64)>,
}

/// Biome patch sizes along transects: rows and columns `spacing` apart across the square of `radius` about
/// (cx, cz), sampled every `step` blocks. Land biomes (not oceans, rivers or shores) overall and each biome, and
/// climate zones: vanilla's temperature x humidity band cell of the values averaged over `zone_km` along the line.
pub fn measure(seed: i64, params: &Params, cx: i32, cz: i32, radius: i32, step: i32, spacing: i32) -> Report {
    let world = continents::world(seed);
    let line = (2 * radius / step + 1) as usize;
    let lines: Vec<i32> = (-radius..=radius).step_by(spacing as usize).collect();
    let mut points = Vec::with_capacity(lines.len() * line * 2);
    for &o in &lines {
        points.extend((0..line).map(|k| (cx - radius + k as i32 * step, cz + o)));
    }
    for &o in &lines {
        points.extend((0..line).map(|k| (cx + o, cz - radius + k as i32 * step)));
    }
    let cols = sample(&world, &points);
    let ids = biomes(params, &cols);
    let (mut brun, mut zrun) = (Vec::new(), Vec::new());
    let window = 1500 / step as usize / 2;
    for (cs, bs) in cols.chunks(line).zip(ids.chunks(line)) {
        let seq: Vec<Option<u16>> = bs.iter().map(|&b| (!params.is_ocean(b)).then_some(b)).collect();
        runs(&seq, f64::from(step), &mut brun);
        // zones: the climate averaged over 1.5 km of land along the line
        let land: Vec<bool> = seq.iter().map(Option::is_some).collect();
        let zone: Vec<Option<u16>> = (0..line)
            .map(|k| {
                if !land[k] {
                    return None;
                }
                let (mut t, mut h, mut n) = (0.0f32, 0.0f32, 0.0f32);
                for j in k.saturating_sub(window)..(k + window + 1).min(line) {
                    if land[j] {
                        (t, h, n) = (t + cs[j].temperature, h + cs[j].humidity, n + 1.0);
                    }
                }
                Some(band(t / n, &TEMPERATURE_BANDS) * 8 + band(h / n, &HUMIDITY_BANDS))
            })
            .collect();
        runs(&zone, f64::from(step), &mut zrun);
    }
    let biomes = stats(&brun, |b| !params.is_strip(b));
    let zones = stats(&zrun, |_| true);
    let land_total: f64 = brun.iter().map(|r| r.1).sum();
    let mut seen: Vec<u16> = brun.iter().map(|r| r.0).collect();
    seen.sort();
    seen.dedup();
    let mut per_biome: Vec<(String, Stats, f64)> = seen
        .into_iter()
        .map(|b| {
            let share = brun.iter().filter(|r| r.0 == b).map(|r| r.1).sum::<f64>() / land_total;
            (params.name(b).to_string(), stats(&brun, |x| x == b), share)
        })
        .collect();
    per_biome.sort_by(|a, b| b.2.total_cmp(&a.2));
    Report { biomes, zones, per_biome }
}

pub fn print(r: &Report) {
    let row = |name: &str, s: &Stats| {
        println!(
            "  {name:<28} runs {:>6}  median {:>6.0}  p90 {:>6.0}  length-weighted median {:>6.0}",
            s.count, s.median, s.p90, s.typical
        )
    };
    println!("patch run lengths along transects, blocks:");
    row("land biomes (no strips)", &r.biomes);
    row("climate zones (1.5 km mean)", &r.zones);
    println!("per biome (share of land sampled):");
    for (name, s, share) in &r.per_biome {
        if *share >= 0.005 {
            row(&format!("{name} {:.1}%", 100.0 * share), s);
        }
    }
}

/// A colour for each biome: the familiar ones by hand, the rest from their name.
fn colour(name: &str) -> [u8; 3] {
    match name {
        "plains" => [141, 179, 96],
        "sunflower_plains" => [181, 219, 136],
        "forest" => [5, 102, 33],
        "flower_forest" => [45, 142, 73],
        "birch_forest" => [48, 116, 68],
        "old_growth_birch_forest" => [88, 156, 108],
        "dark_forest" => [64, 81, 26],
        "taiga" => [11, 102, 89],
        "old_growth_pine_taiga" => [89, 102, 81],
        "old_growth_spruce_taiga" => [129, 142, 121],
        "snowy_taiga" => [49, 85, 74],
        "snowy_plains" => [235, 245, 250],
        "ice_spikes" => [180, 220, 220],
        "desert" => [250, 148, 24],
        "badlands" => [217, 69, 21],
        "eroded_badlands" => [255, 109, 61],
        "wooded_badlands" => [176, 151, 101],
        "savanna" => [189, 178, 95],
        "savanna_plateau" => [167, 157, 100],
        "windswept_savanna" => [229, 218, 135],
        "jungle" => [83, 123, 9],
        "sparse_jungle" => [98, 139, 23],
        "bamboo_jungle" => [118, 142, 20],
        "swamp" => [7, 249, 178],
        "mangrove_swamp" => [44, 204, 142],
        "meadow" => [131, 187, 109],
        "cherry_grove" => [255, 155, 200],
        "grove" => [71, 114, 108],
        "snowy_slopes" => [196, 196, 196],
        "frozen_peaks" => [160, 160, 255],
        "jagged_peaks" => [220, 220, 200],
        "stony_peaks" => [123, 143, 116],
        "windswept_hills" => [96, 96, 96],
        "windswept_gravelly_hills" => [136, 136, 136],
        "windswept_forest" => [80, 112, 80],
        "river" => [40, 80, 255],
        "frozen_river" => [160, 160, 255],
        "beach" => [250, 222, 85],
        "snowy_beach" => [250, 240, 192],
        "stony_shore" => [162, 162, 132],
        "mushroom_fields" => [255, 0, 255],
        "pale_garden" => [200, 200, 190],
        "ranges:riverwood" => [255, 40, 200],
        n if n.contains("deep") => [20, 20, 90],
        n if n.contains("ocean") => [40, 40, 140],
        n => {
            let h = n.bytes().fold(0x811C_9DC5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
            [(h >> 16) as u8, (h >> 8) as u8, h as u8]
        }
    }
}

/// A map of vanilla's biomes over a square `size` blocks across about (cx, cz), a pixel every `step` blocks.
pub fn map(seed: i64, params: &Params, cx: i32, cz: i32, size: i32, step: i32, out: &Path) -> Result<(), Box<dyn Error>> {
    let n = (size / step).max(1) as usize;
    let world = continents::world(seed);
    let (x0, z0) = (cx - size / 2, cz - size / 2);
    let points: Vec<(i32, i32)> =
        (0..n * n).map(|k| (x0 + (k % n) as i32 * step, z0 + (k / n) as i32 * step)).collect();
    let cols = sample(&world, &points);
    let ids: Vec<u16> = cols.iter().map(|c| params.choose(c)).collect();
    let mut img = Vec::with_capacity(n * n * 3);
    for &b in &ids {
        img.extend_from_slice(&colour(params.name(b)));
    }
    let mut png = png::Encoder::new(BufWriter::new(File::create(out)?), n as u32, n as u32);
    png.set_color(png::ColorType::Rgb);
    png.set_depth(png::BitDepth::Eight);
    png.write_header()?.write_image_data(&img)?;
    let mut count = vec![0usize; params.names.len()];
    for &b in &ids {
        count[b as usize] += 1;
    }
    let mut order: Vec<usize> = (0..count.len()).filter(|&b| count[b] > 0).collect();
    order.sort_by_key(|&b| std::cmp::Reverse(count[b]));
    println!("wrote {}: {n}x{n}, a pixel every {step} blocks", out.display());
    for b in order.into_iter().take(16) {
        println!("  {:<26} {:5.1}%", params.names[b], 100.0 * count[b] as f64 / ids.len() as f64);
    }
    Ok(())
}
