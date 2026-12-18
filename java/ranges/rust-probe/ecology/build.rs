//! Copies ranges/native/continents into OUT_DIR with a few patches, so the probe can give the Java port goldens that
//! do not depend on another area's port (see README.md). The original tree is never touched.
//!
//! 1. mod.rs `column_inner`: the landforms switched by `crate::rec::forms()` (on for both
//!    the `goldens` and `columns` modes; off gives a column without the landforms, for bisecting).
//! 2. The ecology's calls into the landforms' code (landform::cover, landform::scatter, arch::near) go through
//!    `crate::rec`, which asks the real function when the forms are on and answers "nothing" when they are off.
//! 3. surface.rs `volcano_cover` made public, so the `columns` mode can check it on real volcano columns.
use std::{fs, path::Path};

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let p = e.path();
        if p.is_dir() {
            copy(&p, &to.join(e.file_name()));
        } else {
            fs::copy(&p, to.join(e.file_name())).unwrap();
        }
    }
}

fn patch(path: &Path, swaps: &[(&str, &str)]) {
    let mut s = fs::read_to_string(path).unwrap();
    for (a, b) in swaps {
        assert!(s.contains(a), "{}: no {a}", path.display());
        s = s.replace(a, b);
    }
    fs::write(path, s).unwrap();
}

fn main() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../ranges/native/continents");
    let out = Path::new(&std::env::var("OUT_DIR").unwrap()).join("continents");
    println!("cargo:rerun-if-changed={}", src.display());
    println!("cargo:rerun-if-changed=build.rs");
    let _ = fs::remove_dir_all(&out);
    copy(&src, &out);
    patch(&out.join("mod.rs"), &[("self.column_map(x, z, px, pz, true)", "self.column_map(x, z, px, pz, crate::rec::forms())")]);
    patch(
        &out.join("surface.rs"),
        &[
            ("super::landform::cover(", "crate::rec::form_cover("),
            ("super::arch::near(", "crate::rec::arch_near("),
            ("fn volcano_cover(", "pub fn volcano_cover("),
        ],
    );
    patch(&out.join("ecology.rs"), &[("super::landform::scatter(", "crate::rec::scatter(")]);
    fs::write(
        Path::new(&std::env::var("OUT_DIR").unwrap()).join("continents_mod.rs"),
        format!("#[path = {:?}]\n#[allow(dead_code)]\npub mod continents;\n", out.join("mod.rs").display().to_string()),
    )
    .unwrap();
}
