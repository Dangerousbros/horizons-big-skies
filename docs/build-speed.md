# Build speed: where a modpack build's time goes, and what to change (phase 1)

Base: `claude/modpack-synergy` f6797bc, measured 2026-12-12 on this machine (16 logical CPUs, 16 GB RAM, NTFS `C:` with
63 GB free, rustc/cargo 1.99.1 stable, Defender real-time scanning on). No shared file was changed. Every measurement build
ran under `stage.lock` (session `build-speed (measuring)`), held across each series so no other build ran in between. The
builds used an instrumented copy of `tools/build_modpack.py`, untracked in this worktree. It is the same script with a
time on every line and `cargo build -v --timings`. Logs and cargo timing reports are in the session scratchpad.

## 1. Current timings

Each row is one `build_modpack.py --probe` run (no `--server-tick`), in seconds. The phases are, in order:

- **bundle:** the three mods' bundles;
- **mixins:** `horizon-mixins apply` into a scratch stage;
- **sync+api:** the scratch stage synced into `stage-features`, then the `[api]` packages and `native-game` staged;
- **cargo:** the game build;
- **probe-c:** the `features_probe` build;
- **probe-run:** running it.

The lock is taken after "bundle", so everything right of that column runs under `stage.lock`.

| Run | bundle | mixins | sync+api | cargo | probe-c | probe-run | **total** |
|---|---:|---:|---:|---:|---:|---:|---:|
| first build of this tip | 4 | 69 | 31 | 35 | 7 | 19 | **171** |
| no change | 4 | 67 | 10 | 33 | 6 | 23 | **148** |
| no change (again) | 1 | 48 | 6 | 29 | 6 | 17 | **112** |
| Ranges: one literal in `continents/scree.rs` (horizon-core) | 1 | 67 | 19 | 75 | 26 | 18 | **210** |
| ... and back | 2 | 64 | 19 | 67 | 24 | 19 | **200** |
| Ranges: one constant in `terrain.rs` (horizon-world) | 1 | 54 | 6 | 47 | 29 | 30 | **173** |
| ... and back | 4 | 69 | 40 | 62 | 32 | 29 | **243** |
| Ranges: one constant in `glue.rs` (horizon-client) | 3 | 66 | 36 | **214** | 6 | 28 | **359** |
| ... and back | 1 | 65 | 33 | **239** | 7 | 28 | **379** |
| Wilds: one expression in `mod/api/src/lib.rs` | 1 | 59 | 7 | 33 | 6 | 17 | **128** |
| ... and back | 1 | 61 | 21 | 31 | 5 | 17 | **142** |
| **cargo alone, nothing restaged** (the floor) | | | | **4** | | | |

`--server-tick` adds its own build and **3 × 60 s** of runs, plus 60 s for each `--tick-at`, all under the lock. So the
usual `--probe --server-tick --tick-at X,Z` holds the lock for about **6–8 minutes even when nothing changed**. Two
sessions queued behind one another explain the 25-minute waits without any slow compile.

**Codex's 9–11 minutes is not what a one-mod change costs here, with one exception.**

- A `continents/` or `terrain.rs` edit compiles in 47–75 s, and the whole build takes 170–245 s.
- **An edit that lands in `horizon-client` compiles in 3.5–4 minutes**, and the build takes about 6 minutes. That
  covers Ranges' `glue.rs`, `commands.rs` and its named hooks, and Big Skies' two `game.rs` modules. See 2.8.
- Section 2.6 covers the cases that cost even more: cold configurations and copied incremental caches.

Per-crate times for the Ranges continents edit (cargo `--timings`):

| crate | s |
|---|---:|
| horizon-client (600k lines) | 39.0 |
| horizon-world (144k) | 30.2 |
| horizon-client-lib | 13.5 |
| horizon-client-render (215k) | 9.2 |
| horizon-core (22k + Ranges' 15k-line map) | 7.4 |
| horizon-ctl and horizon-client links | 4.0 + 3.4 |
| mod-wilds | 2.4 |
| everything else | < 2 each |

## 2. Causes, with evidence

### 2.1 Every build rewrites `Cargo.lock`, so `horizon-world` and everything after it recompile, even with no change

`cargo -v` on the no-change run starts with:

```
Dirty horizon-world v0.1.0: the file `crates\horizon-world\../../Cargo.lock` has changed (... 2m 28s after last build)
Dirty horizon-client-core: the dependency `horizon-world` was rebuilt
... horizon-protocol, -items, -client-input, -command, -server-files, -client-render, -client-lib, -client,
    mod-ranges, mod-big-skies, mod-wilds, horizon-native-game
```

Why the file changes:

- `horizon-world/build.rs` says `rerun-if-changed` on the workspace `Cargo.lock`. It hashes `Cargo.lock` with its sources
  into `HORIZON_WORLD_SOURCES`.
- `sync()` copies horizon-mixins' `Cargo.lock` over the stage's, and that copy does not list the trait-mod packages.
- cargo then adds `horizon-native-game` and the three `mod-*` packages back.
- The lock's bytes end up the same, but its mtime is new on every build. So the build script reruns and the 13 crates
  after it rebuild.

What it costs:

- Incremental compilation makes each rebuild cheap: **29–35 s of cargo against a 4 s floor**.
- That is 25–30 s on every build that doesn't touch `horizon-core` or `horizon-world`, which covers Wilds, Big Skies and
  Lost Realms changes and no-change rebuilds.

### 2.2 Generated packages are deleted and recreated on every build

`stage: 2 files changed, 167 removed` appears on every run:

- `sync()` deletes all of `native-api/*` and `crates/native-game` because they are not in horizon-mixins' output.
- `stage_api()` then copies them back from bundles that the mod scripts have just written, so every file has a new mtime.
- `main.rs` and `Cargo.toml` of `native-game` are rewritten too.

Today 2.1 hides this, because everything is rebuilt anyway. Once 2.1 is fixed, this is what would still rebuild
`mod-ranges`, `mod-big-skies` and `mod-wilds` (about 4 s together) and relink (about 4 s) on a no-change build.

### 2.3 horizon-mixins runs on every build, inside the lock: 48–69 s

`"transformation_seconds": 68.99` comes from horizon-mixins' own report:

- It transforms on a single thread (there is no rayon or other threading in `mixins/crates`).
- It always writes into a fresh scratch folder.
- Its inputs are the pinned source, which never changes, and the bundles of the mods that have injections (Ranges and
  Big Skies).
- **It runs after `take_lock()`.** The scratch output is private, so nothing about it needs the lock.
- When neither Ranges' nor Big Skies' bundle changed, as for a Wilds-only, Lost Realms-only or no-change build, the
  output is byte for byte the last one.
  - Checked: one more apply of this tip's bundles into scratch (40 s) matched `stage-features`, from an earlier
    process, in all 5,605 files.
  - The only exceptions are `Cargo.lock` and `Cargo.toml`, which `build_modpack.py` edits after the sync.
- After that, `sync()` walks and byte-compares the whole 140 MB stage under the lock: 6–31 s, depending on the file
  cache.

### 2.4 The probe compiles a second copy of `horizon-world`: 5–26 s

`cargo build -p horizon-world --example features_probe` resolves features for `horizon-world` with its dev-dependencies,
so the unit differs from the game's:

- The game's unit is `-C metadata=64bba39f…` and the probe's is `0bc1d068…`.
- After a terrain edit it recompiles in 24–26 s, on top of the game's own 30 s for the same crate.
- `--server-tick` and `--water-probe` build in the same probe configuration.

Building the probe in the same cargo call as the game made it **worse**: 125 s. The dev-dependency features then reached
the whole game chain:

```
Dirty horizon-client-render: the dependency `horizon-assets` was rebuilt
Dirty horizon-client: the dependency `horizon-assets` was rebuilt ...
```

The fix that keeps one configuration is a generated `native-probes` package. It would have normal dependencies only,
on crates the game already builds: `horizon-core`, `horizon-world` and `serde_json` (these are the probes' imports). It
would carry the probes as `[[bin]]`s and be built in the game's own cargo call.

### 2.5 Probes and server-tick runs hold the lock

The examples are run from `stage-features-target`:

- probe: 17–23 s;
- server tick: 180 s plus 60 s for each `--tick-at`;
- `--install` copies from the target.

The lock is held through all of it. Copying the few exes to scratch and releasing the lock before running them frees
the stage for the next session about 4–5 minutes sooner on a usual build.

### 2.6 What makes a build take minutes: cold configurations, not one-mod edits

`stage-features-target/fast/incremental` is **31 GB in 174 folders**, with **22 `horizon_client-*` configurations**:

- Each new combination of features or dependencies across the graph gets new `-C metadata` hashes.
- Each such combination compiles the whole chain cold, with no incremental state: `horizon-client` alone is 600k lines.
- Today's build and a 16:35 build by another session used different `horizon_client` configurations (`2n2jkq…` and
  `2hcyn…` against `2i0d91…`).

Likely sources:

- `--test` and `--frames`, which pull `native-game`'s dev-dependencies (png, pollster, bytemuck, horizon-client-render)
  into unification, the same effect as in 2.4;
- branches whose bundles change a shared crate's features;
- `--without`.

Alternating between such builds, or switching to a terrain revision far from the last one built in that configuration,
gives the 9–11-minute builds Codex measured.

**This needs one more measurement in Phase 2:** the `-C metadata` of `horizon-client` in a `--test` build, compared with
a plain one.

Stale incremental folders older than a week hold **10.7 GB in 86 folders**. Cargo never removes them. They don't slow
builds, but disk is at 63 GB free.

### 2.7 The "incremental cache hard-link failed, falling back to copy" warnings

I could not reproduce them:

- **Zero** occurrences in 13 builds here, on the same stage and cache, from Claude's shell.
- No Claude session's transcript has ever recorded one.
- `C:` is NTFS and the target is on the same volume as everything else, so it is not a cross-volume path.

The likeliest cause is Codex's own process: a sandboxed or restricted token can deny `CreateHardLinkW` even on NTFS.
When rustc falls back, it copies the whole previous session folder, which is **0.8–2.1 GB per big crate**
(`horizon_world-*` 2.1 GB, `horizon_client-*` 1.7 GB), on every build. That alone could add minutes to Codex's builds.
Antivirus is a lesser candidate: Defender is on for everyone, and the warnings appear only in Codex's runs.

**Check (for Codex, in its own shell):** create a hard link to a file in its worktree with `fsutil hardlink create`. If
that fails, run builds from an unsandboxed shell.

### 2.8 One edit inside `horizon-client` re-optimises a sixteenth of 600k lines: 187–218 s

Changing one constant in `glue.rs`, which is injected into `crates/horizon-client/src/game.rs`, gave these crate
times:

| crate | edit | back |
|---|---:|---:|
| horizon-client | 186.6 s | 217.5 s |
| every other crate | under 9 s each | under 9 s each |

Why:

- The `fast` profile sets `codegen-units = 16` explicitly, which also overrides rustc's default of 256 units for
  incremental builds.
- So a change in one function re-optimises (opt-level 3) and re-emits the whole codegen unit holding it. That unit is
  about 1/16 of the crate, roughly 37k lines.
- Units that inlined the changed code are redone too.
- The same goes for Big Skies' two modules in `game.rs`, and for every Ranges named hook that lands in `horizon-client`.

A cargo option can raise it for this one crate without touching the pinned source:
`--config 'profile.fast.package.horizon-client.codegen-units=256'`. I expect this edit to drop from about 3.5 min to
well under a minute. The cost:

- one cold rebuild of `horizon-client` (and the crates that depend on it) for everyone;
- possibly a little runtime speed, which the server-tick probe has to confirm.

**This is the biggest single gain for client-side edits, and needs measuring in Phase 2.**

### 2.9 Ranges' map inside `horizon-core`

How the map code is built in:

- `continents/` (15.3k lines, **std only**: no `horizon_*` imports) is injected as `horizon_core::ranges_continents`.
- Inside `horizon-core` it has exactly one caller, the `noise` hook (`surface::MARK_FLOOR`, `field_id`, `field`).
- The other callers are `terrain.rs` (horizon-world, 104 uses), `glue.rs` (horizon-client) and three hooks in
  horizon-world, horizon-client-lib and horizon-client.
- Ranges edits since 2026-11-12: `continents/` 84 commits, `terrain.rs` 47, `hooks/` 19, `glue.rs` 10.

A continents edit costs 75 s of cargo. Of that:

- horizon-core: 7 s;
- horizon-world: 30 s, rerun anyway, since its build script hashes all of `horizon-core/src`;
- everything after `horizon-world`: 38 s;
- the probe's second `horizon-world` (2.4): 26 s.

Options:

- **A crate of its own, still under `horizon-core`.** Ranges' bundle would carry `continents/` as a `[[crate]]`
  (horizon-mixins already supports these; Big Skies' `engine` is one) with `dependent = "horizon-core"`. The injected
  module becomes `pub use ranges_continents::*;`.
  - Every `horizon_core::ranges_continents::…` path still works.
  - Terrain branches keep editing the same files; only `build_native.py` and `horizon-mixin.toml` change.
  - Gain: small. `horizon-core` and everything downstream still rerun, because their dependency changed. I estimate
    5–10 s, mostly from not re-hashing a 15k-line module through `horizon-world`'s build script.
- **Inverted, behind a stable interface.**
  - `horizon-core` and `horizon-world` would hold only a small registered table of function pointers.
  - The map crate's dependent would be a leaf (`mod-ranges`).
  - Then a continents edit rebuilds the map crate, `mod-ranges` and the link: an estimated **15–25 s instead of
    75 + 26 s**.
  - It means rewriting `terrain.rs`'s 104 uses and the hooks to go through that table.
  - Those are the files the terrain sessions change most. **High merge risk, high gain only for `continents/` edits.**
    `terrain.rs` edits (47 commits) would still rebuild from `horizon-world` down.

## 3. Proposed changes, ranked

The gains are per build and come from the measurements above. "Shared" names what each change touches beyond my branch.

| # | Change | Gain | Risk | Touches |
|---|---|---|---|---|
| 1 | **Keep `Cargo.lock` and the generated packages unless their content changes.** Generate `native-api/*`, `native-game` and the root manifest into the scratch stage *before* `sync()`, so sync only writes files whose bytes differ and deletes nothing it shouldn't. Keep the stage's `Cargo.lock` when, with the generated members taken out, it equals the new one. | 25–30 s of cargo on every build not touching core or world. No-change cargo goes from 33 s to about 4 s. | Low. If the comparison is unsure it copies, which is today's behaviour. | `build_modpack.py` only |
| 2 | **Run horizon-mixins before taking the lock, and skip it when its inputs are unchanged.** The key is a hash of the horizon-mixins exe, the stripped bundles and the pinned revision. It is recorded in a small file in the stage with the stat list of what was synced. If the stage still matches that record, skip the apply and the sync. If anyone else touched it, sync fully. | 48–69 s off every Wilds, Big Skies [api], Lost Realms or no-change build. Ranges changes: the same seconds come out of the lock. Plus 6–31 s of sync. | Low to medium. Must never trust a stale record: the stat check guards against manual stagings. | `build_modpack.py`. One new small file inside `stage-features` (not a new folder). |
| 3 | **Release the lock before running anything.** Copy the probe, server-tick and game exes to scratch, release, then run and install from there. | 20 s (probe) to about 5 min (server tick) of lock time per build. Other sessions wait that much less. | Low. Runs the same exes. | `build_modpack.py` |
| 4 | **One configuration for probes:** generated `crates/native-probes` (normal dependencies only), built in the game's cargo call. | 5–26 s per build, and no second `horizon-world`. | Low to medium. The probe then runs with the game's features: that is what ships, but check 24/24 and the tick numbers match. | `build_modpack.py`, generated package in the stage |
| 4b | **`codegen-units = 256` for `horizon-client` only** (cargo `--config` from the build script; the pinned `Cargo.toml` is untouched). | Estimated 2.5–3 min off every edit that lands in `horizon-client` (Ranges glue, commands and hooks; Big Skies modules). | Medium: one cold `horizon-client` build for all sessions. Runtime speed must be re-checked with server-tick. | `build_modpack.py` |
| 5 | **Name the configuration problem:** measure `--test` and `--frames` metadata and, if they fork, build their dev-dependencies into the default configuration, or warn. Batch full builds by configuration. | Avoids the 9–11 min cold builds when sessions alternate. | Low (measure first). | `build_modpack.py`, maybe `tools/modpack` |
| 6 | Codex checks hard links in its own shell (2.7). | Possibly minutes per Codex build. | None for us. | nothing shared |
| 7 | Prune `fast/incremental` folders older than 2 weeks. | Disk: about 10 GB. Not speed. | Low, but it deletes from the shared cache: **only with James's OK**. | the cache |
| 8 | Ranges map as its own crate (2.9): the `[[crate]]` under `horizon-core` first; the inverted interface only if terrain work calms down. | 5–10 s, or 60–80 s per continents edit for the inverted one. | Low, or **high merge risk** for the inverted one. | Ranges packaging, or Ranges sources |

**Not recommended:**

- **`rust-lld`.** It is on the machine (stable toolchain), but the two links take 3.4 s and 4.0 s and run in parallel, so
  at most about 2 s comes off. It also changes the exe and its PDB.
- **`codegen-units` / `incremental` for the whole profile.** `fast` already has `incremental = true`. Raising
  `codegen-units` for every crate means one cold 10-minute build for everyone, and the incremental reuse measured here
  (13 crates rerun in 33 s) leaves little to gain outside `horizon-client` (4b).
- **`CARGO_INCREMENTAL`.** It is already effectively on through the profile.
- **sccache.** It is not installed, and it doesn't cache incremental workspace crates anyway.

### Expected result after 1–4 and 4b

| Case | Now (`--probe`) | After (estimate) |
|---|---:|---:|
| No change | 112–148 s | about 25 s (4 s cargo + probe run), lock held about 10 s |
| Wilds-only | 128–142 s | about 35 s |
| Ranges `continents/` or `terrain.rs` edit | 170–245 s | about 110–125 s (mixins outside the lock, no second `horizon-world`); lock held about 90–100 s |
| Ranges `glue.rs` or Big Skies `game.rs` edit | 360–380 s | about 300 s with 1–4; **under 2 min with 4b** (to measure) |
| Usual `--probe --server-tick --tick-at` | lock held 6–8+ min | lock held for the compile only |

With 1–4 and 4b, the 2–3-minute aim is met for every one-mod change measured. A terrain edit stays at 1–2 minutes of
compile because `horizon-world` and `horizon-client` must re-check against the new map. Only change 8's inverted form
takes that out.

## 4. Phase 2 plan (after James's OK)

Changes 1–4 and 4b go on `claude/build-speed`, each its own commit, with before and after timings for:

- no change;
- Ranges-only;
- Wilds-only;
- a full build (cold, which needs a scratch target: **I'll ask first**).

Proof: `features_probe` 24/24, server-tick numbers as before, and the same behaviour from the exe. Change 5 is measured
first. Changes 7 and 8 wait for separate approval.
