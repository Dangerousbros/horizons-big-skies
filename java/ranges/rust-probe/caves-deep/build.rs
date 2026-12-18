//! Writes the continents module the probe compiles: the real Rust (ranges/native/continents, read-only) with, unless
//! the `full` feature is on, the two parts the Java port does not have yet switched off, so the goldens are what the
//! Java port must give today:
//! - `World::column` is the column without the landforms (`column_map(.., false)`, what Java's `World.column` is);
//! - `geothermal::sites_near` finds no site (Java's `Geothermal` is a stub).
//! Every other file is the real one, included by its own path.
use std::{env, fs, path::PathBuf};

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let real = manifest.join("../../../../ranges/native/continents").canonicalize().expect("ranges/native/continents");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let full = env::var("CARGO_FEATURE_FULL").is_ok();
    println!("cargo::rerun-if-changed={}", real.display());
    let fwd = |p: &PathBuf| p.display().to_string().replace('\\', "/").trim_start_matches("//?/").to_string();

    let mut src = fs::read_to_string(real.join("mod.rs")).unwrap();
    if !full {
        let from = "self.column_map(x, z, px, pz, true)";
        assert_eq!(src.matches(from).count(), 1, "mod.rs column_inner changed: update build.rs");
        src = src.replace(from, "self.column_map(x, z, px, pz, false)");
    }
    let mut lines = Vec::new();
    for line in src.lines() {
        if line.starts_with("//!") || line.starts_with("#!") {
            continue;
        }
        if let Some(name) = line.strip_prefix("pub mod ").and_then(|r| r.strip_suffix(';')) {
            let path = if name == "geothermal" && !full {
                let geo = fs::read_to_string(real.join("geothermal.rs")).unwrap();
                let from = "pub fn sites_near(world: &Arc<World>, x: i32, z: i32) -> Vec<Site> {\n";
                assert_eq!(geo.replace("\r\n", "\n").matches(from).count(), 1, "geothermal.rs sites_near changed: update build.rs");
                let geo = geo.replace("\r\n", "\n").replace(from, &format!("{from}    if true {{ let _ = (world, x, z); return Vec::new(); }}\n"));
                let geo: String = geo.lines().filter(|l| !l.starts_with("//!")).map(|l| format!("{l}\n")).collect();
                let p = out.join("geothermal.rs");
                fs::write(&p, geo).unwrap();
                fwd(&p)
            } else if real.join(name).is_dir() {
                fwd(&real.join(name).join("mod.rs"))
            } else {
                fwd(&real.join(format!("{name}.rs")))
            };
            lines.push(format!("#[path = \"{path}\"]\npub mod {name};"));
        } else {
            lines.push(line.to_string());
        }
    }
    fs::write(out.join("continents.rs"), lines.join("\n")).unwrap();
}
