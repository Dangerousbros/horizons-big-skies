//! Includes ranges/native/continents as the probe's `continents` module, untouched: the real columns (landforms on,
//! as the Java World has them) and the other areas' real functions, which the Java port now has too (see README.md).
use std::path::Path;

fn main() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../ranges/native/continents");
    println!("cargo:rerun-if-changed={}", src.display());
    println!("cargo:rerun-if-changed=build.rs");
    std::fs::write(
        Path::new(&std::env::var("OUT_DIR").unwrap()).join("continents_mod.rs"),
        format!("#[path = {:?}]\n#[allow(dead_code)]\npub mod continents;\n", src.join("mod.rs").display().to_string()),
    )
    .unwrap();
}
