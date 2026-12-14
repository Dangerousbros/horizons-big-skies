# Big Skies and Horizon Wilds: release fixes (2026-12-14)

Branch `claude/skies-wilds-release-fixes`, from `claude/modpack-synergy` **88ca848**. These fix the should-fix items in
`Horizons/research/release-gaps/skies.md` and `wilds.md`, and add operator-only `/skies` commands, which the release
coordinator asked for. Nothing was launched, downloaded or installed.

## What and why

### Big Skies

1. **Vanilla clouds, fog and weather follow the sky** (`skies/native/glue.rs`: `vanilla_sky`, called from `tick`).
   - While the sky's pass draws, the glue turns the game's own Clouds, Fog and Weather off. When the pass stops, it turns
     them back on: `/skies off`, the Nether or the End (vanilla's fog is the look there), or the mod turned off on
     Options > Mods.
   - It acts only when the state changes, so an option the player sets by hand meanwhile stays. It saves
     `options.txt` and `horizon-graphics.txt` at once.
   - A file in the mod's data folder, `vanilla-sky.txt`, records that Skies turned them off and which cloud mode to
     restore. So they come back after a crash, or the next time the game starts with the mod off.
   - This works in any game home. It doesn't depend on `play.cmd`, `setup_home.py` or James's folders.
   - **Back on means on.** An "off" found when the sky starts is taken as an older install's hand setting (the README
     told players to turn them off), so `/skies off` restores clouds, fog and rain. A player who wants vanilla
     clouds off with Skies off must turn them off again by hand. `skies/README.md` is updated to match.
2. **No stuck rain** (`skies/mod/src/lib.rs`).
   - The weather Skies sets lasts 2 minutes (`weather rain 2400`), renewed every minute while the sky runs. Before, it
     was `weather rain 1000000`, about 14 hours.
   - On `/skies off`, `/skies sync off` and leaving the overworld (`stop_pass`, through `release_vanilla`), it sends a
     plain `weather clear`, but only if the last weather Skies set was rain or thunder. That gives vanilla its own
     clear spell, then its own cycle. Weather Skies didn't set is left alone.
   - After quitting the world or a crash, the world's own weather returns within 2 minutes.
3. **Operator-only `/skies` commands** (`skies/native/commands.rs` `FOR_OPS`, `glue.rs` `allowed`).
   - These words need operator level 2, the same as vanilla's `/weather` and `/time`:
     `storm shower front overcast fair deck clear weather mood day wind speed timelapse dawn fog aurora rainbow bolt
     sync reset`.
   - These stay open to everyone: `status`, `falls`, `on`, `off` and `quality` (they only print, or change this player's
     own screen), plus `state` (internal, not in the tree).
   - The gate works in three places:
     - The server's command tree registers the gated usages with `NativeCommand::op(u, 2)`, so non-operators are
       not offered them.
     - The window runs `/skies` before the server sees it (`client_mod_command`), so the glue's `command` also checks
       `ui.registries.permission`, the level the server gave the player. In a single player world that is the
       owner's Allow Commands (`owner_permission`: 4 with cheats on, 0 with cheats off). The Options > Mods buttons
       (weather, wind, speed, sync) go through the same check.
     - The server half (`perform_command`, the console, LAN guests) uses `lan_acting_permission`, or 4 for the
       console.
   - A refused command prints: "Only an operator can change the weather or the clock (in a single player world, turn
     cheats on)".
   - `/ranges` (status and river lookups) only prints, so it stays open. Rivers isn't in the pack build.

### Horizon Wilds

4. **Surface sounds fade earlier near open caves.**
   - In `soundscape.rs`, `surface(under) = 1 - smoothstep(0, 0.7, under)` replaces `1 - under`. It applies to
     wind, leaves, howl, creatures, rain patter, the map's rivers, surf and springs.

     | How far under (`under`) | Surface left |
     |---|---|
     | 0.3 | 61% |
     | 0.4 (a skylight) | 39% |
     | 0.5 (half under) | 20% |
     | 0.7 and deeper | none |

     Before, half under still left 50%.
   - In `lib.rs`, `under` and `enclosed` now follow the land about 2.5 times faster going under (0.5 a step, not 0.2).
     Coming out is as before, so the birds and wind don't follow the player into a cave.
   - Skylit caves keep a little: the deep lush cave's own birds and some wind under its skylight.
5. **A soft limiter on the final mix** (`synth.rs` `block`).
   - The mix already ended in a soft clip, `x/(1+|x|)`, so it could never reach full scale. But the loudest scenes
     were crushed by it: peaks of about 2.5 times its input came out at 0.715.
   - Now a look-ahead limiter runs in front of the soft clip:
     - it acts when either side would pass 1.0;
     - it holds the lowest gain the next 3 ms of sound needs, attack 1 ms, release 0.35 s;
     - the mix is heard 3 ms late, so the gain is already down when a peak arrives.
   - Below the threshold nothing changes, so the calibrated levels hold (all loudness tests unchanged).
   - Any non-finite sample resets the filter and the limiter instead of staying in them.
6. **`bank.rs` memory comment**: it now says about 200 MB (some 2,300 s of sound), not 70 MB. The new test
   `the_bank_fits_in_memory` prints the real figure and keeps it between 100 and 300 MB.

Files: `skies/native/glue.rs`, `skies/native/commands.rs`, `skies/mod/src/lib.rs`, `skies/README.md`,
`horizon-wilds/mod/api/src/{soundscape,lib,synth,bank}.rs`, `tools/commands/command_trees.rs`.

## Proof

- **Wilds dev** (`mod/api` through a scratch manifest; the repo's `dev/Cargo.toml` paths don't resolve from a
  worktree; target `Horizons/horizon-wilds/dev/target`): **122 passed, 1 ignored** (`engine_check`, as expected).
  - New test `by_a_pit_or_a_skylight_a_cave_is_a_cave`:
    - a 30-wide, 30-deep pit with a tunnel off its foot: 2, 4 and 8 blocks in, birds < 0.02 and wind, leaves and
      rain < 0.05; the pit's own floor keeps its birds and wind;
    - half under (0.5): wind under a quarter of the open sky's;
    - a deep lush chamber with a 12-wide skylight: birds and wind under the skylight, none 5 blocks in under the
      roof.
  - New test `the_loudest_storm_never_clips`. The scene is every layer at full (sea storm, surf, rain on rock and
    leaves, gale, howl, river, rush, babble, falls big and close, blizzard, geyser, springs, creak, all creatures),
    with master at 1.0. That is 2.5 times the most the settings give (`/wilds sound 100` is 0.4).

    | Case | Peak | Level (rms) |
    |---|---|---|
    | Old mix (soft clip only) | 0.715 (−2.9 dBFS) | −14.9 dBFS |
    | Old mix, at 10× | 0.962 (−0.3 dBFS) | −4.3 dBFS |
    | With the limiter | 0.512 (−5.8 dBFS) | −15.5 dBFS |
    | With the limiter, at 10× | 0.520 (−5.7 dBFS) | |

    The test asserts a peak under 0.6 and finite samples, and that the quiet forest leaves the limiter idle.
- **Wilds preview** (`horizon-wilds/preview`): **88 passed**.
- **Commands**:
  - `tools/commands/command_trees.rs`: **9 passed**, including the new `the_sky_s_weather_and_clock_are_for_operators`.
    Every `/skies` usage is either gated or in the open list, and over 50 usages are gated.
  - `tools/commands/run_tests.py`: **7 passed**. It compiles Skies' own `lib.rs` natively, so the rain changes build.
- **Full build** (`build_modpack.py --probe --server-tick --wait 60`, tree at 40f000d, `stage.lock` held 533 s
  and then released):
  - `features_probe`: vanilla **24 of 24** chunks the same in two generators; Ranges features the game can't run: 0.
  - server tick (60 s each):

    | Mode | Ticks | Slowest Skies tick | Ticks over 50 ms |
    |---|---|---|---|
    | `off` | 1170 | 0.034 ms | **0** |
    | `new` | 1170 | 3.636 ms (p99 0.98 ms) | **0** |

    The `old` mode replays the climate read as it was before, as a deliberate control, and stalls as designed.
  - The new glue (the settings, the operator check, `native_feedback`, `lan_acting_permission`) compiled in this build.

## Gaps

- **Nothing seen or heard in game.** To check:
  - the sky on, then `/skies off`, then the Nether and back: clouds, fog and rain come and go;
  - `/skies weather rainy`, then `/skies off`: the rain stops;
  - a single player world with cheats off: `/skies dawn` is refused, `/skies status` runs;
  - walking into a cave from a pit: the birds go within a second or two;
  - a storm on the coast at `/wilds sound 100`: loud, not distorted.
- The settings switch writes the options files when the sky starts or stops, that is when entering or leaving the
  overworld, and that's all. It was not measured, but it is two small files.
- The single player cheats-off case is shown by reading the engine (`owner_permission`; the integrated server's
  entity events 24-28 set `ui.registries.permission`), not by a run.
- A player who had vanilla clouds off on purpose gets them back when Skies stops (see 1).
- The Skies `cargo test` in `skies/mod` (7 `land.rs` tests) was not run. It builds a WebAssembly-SDK host crate that
  failed to link outside the build environment, and these changes don't touch `land.rs`. `run_tests.py` compiles the
  same `lib.rs`.
- Report items left alone: the water-scan cost (Wilds S3), multiplayer shared sky, laptop performance, and the
  Nether/End look.
