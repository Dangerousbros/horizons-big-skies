use std::{env, fs, io::Write, process::Command};

#[test]
fn empty_tour_fails_without_overwriting_output() {
    let path = env::temp_dir().join(format!("ranges-empty-tour-{}.json", std::process::id()));
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .unwrap()
        .write_all(b"previous tour")
        .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ranges-preview"))
        .args(["tour", "20261112", "64"])
        .arg(&path)
        .output();
    let contents = fs::read_to_string(&path);
    fs::remove_file(path).unwrap();

    let output = output.unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("no tour stops found"));
    assert_eq!(contents.unwrap(), "previous tour");
}
