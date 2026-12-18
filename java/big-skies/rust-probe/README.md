# rust-probe: the weather's golden for the Java port

`sim_probe` compiles Big Skies' own `skies/mod/src/sim.rs` and `noise.rs` unchanged (by `#[path]`, as
`skies/tools/weather_stats` does) and runs them through fixed scripts. It prints every float as its bits, so the Java
port (`horizons.bigskies.sim`) can be checked against it exactly. `SimCheck` (run by `gradlew -p java
:big-skies:headlessCheck`) runs the same scripts in Java and compares its output with the probe's, line by line.

## What it prints

- The clouds' noise volume (`noise::volume(0x5C1E5C1E)`), as an FNV-1a 64 hash of its words' little-endian bytes.
- Seven runs. Each has a seed, a start on the game clock, and a climate: none, a made-up biome answer
  (`Climate::from_answer` with plains, jungle, desert, ocean, snowy slopes and taiga in patches, some columns unknown),
  or that with Ranges' land as well. Some runs also use a time-lapse speed, a held regime (thundery, rainy, overcast)
  or a held wind.
- Each run is one game day (24,000 ticks), stepped as lib.rs steps it. Before each `step(0.05, ..)`, `day` and
  `convection` are set from the game clock. The player walks slowly.
- Every 2,000 ticks: the systems (kind, x, z, r, age, life, seed), regimes, wind, background, the sample over the
  player (`at`), the freezing level, humidity and air, and the last lightning strike and its thunder.
- Every 8,000 ticks: the whole grid drawn (`raster_begin`, then `raster_rows` 16 rows at a time) into a `DATA`-word
  buffer, hashed, with its summary words.

The output is about 120 KB and 1,538 lines.

## Sine, cosine and arc tangent are pinned

sim.rs's `f64::sin`/`cos` and `f32::sin`/`cos`/`sin_cos`/`atan2` become calls of the C library's `sin`, `cos`,
`sinf`, `cosf` and `atan2f`. On Windows these come from the CRT, which is not reproducible from Java:

- its `sinf` and `cosf` are not correctly rounded. Over the floats in 0.001..8 they are a unit off in the last place
  for about 6 arguments in 10,000 (`cosf` 67,442 and `sinf` 61,842 of 108,850,577). Their code is not published, and
  the CRT may choose a code path by processor;
- its `sin` and `cos` now and then differ from fdlibm's by a unit in the last place. Within one game day, a spawn
  point's z was off by two units.

So `main.rs` defines those five symbols itself, and the linker takes them in place of the CRT's:

- `sin` and `cos` are fdlibm 5.3's (`fdlibm.rs`), which Java's `StrictMath` is specified to give;
- `sinf` and `cosf` are fdlibm's, rounded once to float, which is what the Java port does;
- `atan2f` is the CRT's double `atan2`, rounded once to float.

`sim_probe trig` prints fdlibm.rs's sine and cosine for 2,000,000 arguments, so the port can be checked against
`StrictMath`. Checked on 2026-12-16: no differences.

With the CRT's own functions (`--features crt`), 889 of the 1,538 lines stay identical. The other lines differ only in
the last bits of system positions, drifts, samples and strike places. Every count, kind, seed, regime, rng state and
grid hash stays the same.

## Regenerating the golden

Rebuild the golden whenever `sim.rs` or `noise.rs` changes, then port the change and run `headlessCheck`. From the
worktree root, in PowerShell:

```powershell
$p = "$PWD\java\big-skies\rust-probe"
$vc = "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
cmd /c "call `"$vc`" >nul && set CARGO_TARGET_DIR=$p\target&& cargo build --offline --release --manifest-path `"$p\Cargo.toml`""
cmd /c "`"$p\target\release\sim_probe.exe`" > `"$PWD\java\big-skies\src\headless\resources\sim_golden.txt`""
```

The probe has no dependencies, so it builds offline. Its `target/` stays inside this folder and is ignored by git.
