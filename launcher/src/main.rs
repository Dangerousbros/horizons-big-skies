//! Horizons: Big Skies, started from the Horizon launcher.
//!
//! The Horizon launcher imports a game program (`import-build`) only if it carries the mod API mark below, and starts
//! it in the instance's folder with `--resources`, the signed-in account's `--session-file`, and `--world` or
//! `--server` when a world or server was picked on its pages. Other launchers use Horizon's Launch API
//! (`--launch-api`, `--game-dir`, `--session-stdin`, ...). The Big Skies game (the Horizon fork in `bin\`) is older
//! than both, so this small program is what the launcher imports instead: it gets the instance's folder ready the way
//! `play.cmd` does (the pack's mods on or off and Aurora's quality as `settings.txt` says, the world) and starts
//! `bin\horizon-client.exe` there with the options it knows. `add-to-launcher.cmd` imports it.
//!
//! The package folder is the one it was built in (BIG_SKIES_ROOT, set by tools\build.cmd); the environment variable
//! of the same name overrides it. So the game in `bin\` can be rebuilt without importing this again.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::{env, fs};

const API: &str = "0.1.0";
const MINECRAFT: &str = "26.3";

/// The Launch API's options, as `--launch-api` lists them: name and value placeholder.
const OPTIONS: &[(&str, Option<&str>)] = &[
    ("--resources", Some("DIR")),
    ("--game-dir", Some("DIR")),
    ("--home", Some("DIR")),
    ("--player-dir", Some("DIR")),
    ("--width", Some("N")),
    ("--height", Some("N")),
    ("--fullscreen", None),
    ("--session-file", Some("PATH")),
    ("--session-stdin", None),
    ("--quickPlaySingleplayer", Some("WORLD")),
    ("--quickPlayMultiplayer", Some("HOST[:PORT]")),
    ("--launch-api", None),
];

enum Fail {
    /// A refused command line: exit code 2.
    Refused(String),
    /// Anything else: exit code 1.
    Error(String),
}

fn error(msg: impl Into<String>) -> Fail {
    Fail::Error(msg.into())
}

/// The mark the launcher looks for in a game program before it imports it (`horizon-mod-api-level:NNNN;`, read
/// without running it). Level 0, "from before the mark": the Big Skies game has the fork's mod API, not upstream's
/// levels, so the launcher offers it nothing that needs a newer one. `main` reads it, so the linker keeps it.
static MOD_API_LEVEL: [u8; 27] = *b"horizon-mod-api-level:0000;";

fn main() -> ExitCode {
    std::hint::black_box(&MOD_API_LEVEL);
    match run() {
        Ok(code) => code,
        Err(Fail::Refused(msg)) => {
            eprintln!("Horizon: {msg}");
            ExitCode::from(2)
        }
        Err(Fail::Error(msg)) => {
            eprintln!("Big Skies: {msg}");
            ExitCode::from(1)
        }
    }
}

#[derive(Default)]
struct Args {
    resources: Option<PathBuf>,
    game_dir: Option<PathBuf>,
    home: Option<PathBuf>,
    width: Option<String>,
    height: Option<String>,
    session_file: Option<String>,
    session_stdin: bool,
    world: Option<String>,
    server: Option<String>,
    /// Options the Launch API doesn't name (the launcher's game arguments): passed on to the game as they are.
    extra: Vec<String>,
}

fn parse(raw: Vec<String>) -> Result<Args, Fail> {
    let mut a = Args::default();
    let mut it = raw.into_iter();
    while let Some(arg) = it.next() {
        let (name, inline) = match arg.split_once('=') {
            Some((n, v)) if n.starts_with("--") => (n.to_owned(), Some(v.to_owned())),
            _ => (arg.clone(), None),
        };
        let name = if name == "--gameDir" { "--game-dir".to_owned() } else { name };
        let takes = OPTIONS.iter().find(|(n, _)| *n == name).map(|(_, v)| v.is_some());
        let value = match takes {
            Some(true) => match inline.or_else(|| it.next()) {
                Some(v) => v,
                None => return Err(Fail::Refused(format!("{name}: missing value"))),
            },
            Some(false) => String::new(),
            None => {
                a.extra.push(arg);
                continue;
            }
        };
        match name.as_str() {
            "--resources" => a.resources = Some(value.into()),
            "--game-dir" => a.game_dir = Some(value.into()),
            "--home" => a.home = Some(value.into()),
            // The fork keeps one player's files in the game folder.
            "--player-dir" => {}
            "--width" | "--height" => {
                if value.parse::<u32>().is_err() {
                    return Err(Fail::Refused(format!("{name}: {value:?} is not a whole number")));
                }
                if name == "--width" { a.width = Some(value) } else { a.height = Some(value) }
            }
            // The fork opens the window as options.txt says.
            "--fullscreen" => {}
            "--session-file" => a.session_file = Some(value),
            "--session-stdin" => a.session_stdin = true,
            "--quickPlaySingleplayer" => {
                if value.is_empty() || value.contains(['/', '\\']) || value == "." || value == ".." {
                    return Err(Fail::Refused(format!("{name}: {value:?} is not one folder name")));
                }
                a.world = Some(value)
            }
            "--quickPlayMultiplayer" => a.server = Some(value),
            _ => {}
        }
    }
    Ok(a)
}

fn launch_api() -> String {
    let options: Vec<String> = OPTIONS
        .iter()
        .map(|(n, v)| match v {
            Some(v) => format!("{{\"name\": \"{n}\", \"value\": \"{v}\"}}"),
            None => format!("{{\"name\": \"{n}\", \"value\": null}}"),
        })
        .collect();
    format!(
        "{{\"crash_report_line\": \"Horizon: crash report saved to \", \"exit_codes\": [0, 1, 2, 101], \
         \"horizon\": \"Horizons: Big Skies {}\", \"launch_api\": \"{API}\", \"minecraft\": \"{MINECRAFT}\", \
         \"options\": [{}]}}",
        env!("CARGO_PKG_VERSION"),
        options.join(", ")
    )
}

/// The package folder: the one it was built in, unless BIG_SKIES_ROOT says otherwise.
fn root() -> Result<PathBuf, Fail> {
    let root = env::var_os("BIG_SKIES_ROOT")
        .filter(|r| !r.is_empty())
        .map(PathBuf::from)
        .or_else(|| option_env!("BIG_SKIES_ROOT").map(PathBuf::from))
        .ok_or_else(|| error("built without BIG_SKIES_ROOT: build it with tools\\build.cmd"))?;
    if !root.join("play.cmd").is_file() {
        return Err(error(format!(
            "no Horizons: Big Skies package at {} (moved? run tools\\build.cmd, then add-to-launcher.cmd, in its new place)",
            root.display()
        )));
    }
    Ok(root)
}

/// settings.txt, read as play.cmd reads it: key=value lines, # comments.
struct Settings {
    world: String,
    terrain: String,
    skies: String,
    rivers: String,
    aurora: String,
    aurora_quality: String,
    seed: String,
}

fn settings(root: &Path) -> Result<Settings, Fail> {
    let mut s = Settings {
        world: "Ranges".into(),
        terrain: "ranges".into(),
        skies: "on".into(),
        rivers: "on".into(),
        aurora: "on".into(),
        aurora_quality: "medium".into(),
        seed: String::new(),
    };
    let text = fs::read_to_string(root.join("settings.txt")).unwrap_or_default();
    for line in text.lines() {
        let line = line.trim_start_matches([' ', '=', '\t']);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once(['=', ' ']) else { continue };
        let value = value.trim_matches([' ', '=', '\t']).to_owned();
        match key {
            "world" => s.world = value,
            "terrain" => s.terrain = value.to_lowercase(),
            "skies" => s.skies = value.to_lowercase(),
            "rivers" => s.rivers = value.to_lowercase(),
            "aurora" => s.aurora = value.to_lowercase(),
            "aurora_quality" => s.aurora_quality = value.to_lowercase(),
            "seed" => s.seed = value,
            _ => {}
        }
    }
    if !["ranges", "continents", "vanilla"].contains(&s.terrain.as_str()) {
        return Err(error(format!("settings.txt: terrain must be ranges, continents or vanilla, not {:?}", s.terrain)));
    }
    for (key, value) in [("skies", &s.skies), ("rivers", &s.rivers), ("aurora", &s.aurora)] {
        if value != "on" && value != "off" {
            return Err(error(format!("settings.txt: {key} must be on or off, not {value:?}")));
        }
    }
    if !["low", "medium", "high"].contains(&s.aurora_quality.as_str()) {
        return Err(error(format!(
            "settings.txt: aurora_quality must be low, medium or high, not {:?}",
            s.aurora_quality
        )));
    }
    if s.world.is_empty() || s.world.contains(['/', '\\']) {
        return Err(error(format!("settings.txt: world must be a folder name, not {:?}", s.world)));
    }
    Ok(s)
}

/// Runs a Python script of the package; its output goes to the game's log window.
fn python(args: &[&std::ffi::OsStr], what: &str) -> Result<String, Fail> {
    let out = Command::new("python")
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| error(format!("Python 3 is needed to {what} ({e}): https://www.python.org/downloads/")))?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    print!("{text}");
    if !out.status.success() {
        return Err(error(format!("could not {what}")));
    }
    Ok(text)
}

fn random_seed() -> i64 {
    let mut h = RandomState::new().build_hasher();
    h.write_u32(std::process::id());
    h.finish() as i64
}

fn run() -> Result<ExitCode, Fail> {
    let raw: Vec<String> = env::args().skip(1).collect();
    if raw.iter().any(|a| a == "--launch-api") {
        println!("{}", launch_api());
        return Ok(ExitCode::SUCCESS);
    }
    if raw.iter().any(|a| a == "--help" || a == "-h") {
        println!("Horizons: Big Skies for the Horizon launcher: the Launch API's options ({}).", API);
        println!("Started by the launcher; play.cmd starts the same game from the package folder.");
        return Ok(ExitCode::SUCCESS);
    }
    let mut a = parse(raw)?;
    // The account, read before anything else runs: the scripts below get no standard input.
    let mut session = None;
    if a.session_stdin {
        let mut text = String::new();
        std::io::stdin().read_to_string(&mut text).map_err(|e| error(format!("reading the session: {e}")))?;
        if !text.trim().is_empty() {
            session = Some(text);
        }
    }

    let root = root()?;
    let s = settings(&root)?;
    let game = root.join("bin").join("horizon-client.exe");
    if !game.is_file() {
        return Err(error(format!("the game is not built yet: run tools\\build.cmd in {}", root.display())));
    }
    let cwd = env::current_dir().map_err(|e| error(e.to_string()))?;
    let game_dir = a.game_dir.take().map(|d| cwd.join(d)).unwrap_or(cwd);
    fs::create_dir_all(&game_dir).map_err(|e| error(format!("{}: {e}", game_dir.display())))?;
    let home = a.home.take().map(|h| game_dir.join(h)).unwrap_or_else(|| game_dir.clone());

    let tools = root.join("tools").join("setup_home.py");
    let maker = root.join("ranges").join("make_world.py");
    let resources = match a.resources.take() {
        Some(r) => game_dir.join(r),
        None => {
            let out = python(&[maker.as_os_str(), "--print-resources".as_ref()], "find the prepared resources")?;
            PathBuf::from(out.lines().last().unwrap_or_default().trim())
        }
    };
    let mods = format!("skies={},rivers={}", s.skies, s.rivers);
    let aurora = if s.aurora == "on" { s.aurora_quality.as_str() } else { "off" };
    python(
        &[tools.as_os_str(), game_dir.as_os_str(), "--mods".as_ref(), mods.as_ref(), "--aurora".as_ref(), aurora.as_ref()],
        "set up the game folder",
    )?;

    let mut cmd = Command::new(&game);
    cmd.current_dir(&game_dir).env("HORIZON_HOME", &home).stdin(Stdio::null());
    cmd.arg("--resources").arg(&resources);
    if let Some(w) = &a.width {
        cmd.args(["--width", w]);
    }
    if let Some(h) = &a.height {
        cmd.args(["--height", h]);
    }
    let saves = game_dir.join("saves");
    let made = |w: &str| {
        saves.join(w).join("level.dat").is_file()
            || saves.join(w).join("data").join("minecraft").join("world_gen_settings.dat").is_file()
    };
    let mut opened = String::from("the title screen");
    if let Some(server) = &a.server {
        cmd.args(["--server", server]);
        opened = format!("server {server}");
    } else if a.extra.iter().any(|x| x == "--world" || x == "--server") {
        // A world or server picked in the launcher (its Worlds and Multiplayer pages pass the game's own options).
        opened = "the launcher's pick".into();
    } else if let Some(world) = &a.world {
        // The launcher's world: opened only if it exists, as the Launch API says.
        if made(world) {
            cmd.args(["--world", world]);
            opened = format!("world {world:?}");
        }
    } else {
        // Play, like play.cmd: settings.txt's world, made the first time with its terrain.
        let world = &s.world;
        if !made(world) {
            let seed = if s.seed.is_empty() { random_seed() } else {
                s.seed.parse::<i64>().map_err(|_| error(format!("settings.txt: seed must be a whole number, not {:?}", s.seed)))?
            };
            println!("Making a new {} world {world:?} (seed {seed}).", s.terrain);
            if s.terrain == "vanilla" {
                cmd.args(["--seed", &seed.to_string()]);
            } else {
                let seed = seed.to_string();
                python(
                    &[
                        maker.as_os_str(),
                        "--preset".as_ref(),
                        s.terrain.as_ref(),
                        "--world".as_ref(),
                        world.as_ref(),
                        "--home".as_ref(),
                        game_dir.as_os_str(),
                        "--resources".as_ref(),
                        resources.as_os_str(),
                        "--seed".as_ref(),
                        seed.as_ref(),
                    ],
                    "make the world",
                )?;
            }
        }
        cmd.args(["--world", world, "--creative"]);
        opened = format!("world {world:?}");
    }

    let session_path = match (&session, &a.session_file) {
        (Some(text), _) => {
            let path = env::temp_dir().join(format!("big-skies-session-{}-{:x}.json", std::process::id(), random_seed()));
            fs::write(&path, text).map_err(|e| error(format!("writing the session: {e}")))?;
            Some(path)
        }
        (None, Some(file)) => Some(PathBuf::from(file)),
        (None, None) => None,
    };
    if let Some(p) = &session_path {
        cmd.arg("--session-file").arg(p);
    }
    cmd.args(&a.extra);
    println!("Big Skies: Skies {}, Rivers {}, Aurora {aurora}; opening {opened}.", s.skies, s.rivers);
    let status = cmd.status().map_err(|e| error(format!("{}: {e}", game.display())));
    // The game deletes the account's file once read; this one is ours if it never got that far.
    if session.is_some() {
        if let Some(p) = &session_path {
            let _ = fs::remove_file(p);
        }
    }
    let code = status?.code().unwrap_or(1);
    Ok(ExitCode::from(u8::try_from(code).unwrap_or(1)))
}
