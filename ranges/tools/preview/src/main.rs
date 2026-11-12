//! Render the Continents map and find places to visit without starting the game.
#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;
mod render;
mod tour;

use std::{error::Error, path::Path, str::FromStr};

const USAGE: &str = "ranges-preview view SEED X Z SIZE STEP OUT.png [--mode shade|climate|slope|contours]
ranges-preview find SEED RADIUS
ranges-preview tour SEED RADIUS OUT.json
ranges-preview col SEED X Z [X Z ...]";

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
        ["find", seed, radius] => {
            let scan = tour::scan(number(seed, "seed")?, number(radius, "radius")?)?;
            println!(
                "highest ground y {:.0} at {} {}",
                scan.high.ground, scan.high.x, scan.high.z
            );
            println!("coast points: {:?}", scan.points("cliffed_coast"));
            println!("plateau points: {:?}", scan.points("plateau"));
            println!("mild peaks: {:?}", scan.points("peak"));
        }
        ["tour", seed, radius, out] => {
            let seed = number(seed, "seed")?;
            let scan = tour::scan(seed, number(radius, "radius")?)?;
            scan.write(seed, Path::new(out))?;
        }
        ["col", seed, points @ ..] if !points.is_empty() && points.len() % 2 == 0 => {
            let world = continents::world(number(seed, "seed")?);
            for point in points.chunks_exact(2) {
                let (x, z) = (number(point[0], "x")?, number(point[1], "z")?);
                let c = world.column(x, z);
                println!(
                    "{x} {z} ground {:.1} water {:.1} t {:.2} h {:.2}",
                    c.ground, c.water, c.temperature, c.humidity
                );
            }
        }
        [] | ["-h" | "--help"] => println!("{USAGE}"),
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

fn main() {
    if let Err(err) = run(&std::env::args().skip(1).collect::<Vec<_>>()) {
        eprintln!("{err}");
        std::process::exit(2);
    }
}
