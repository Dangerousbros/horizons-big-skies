# Build speed: where a modpack build's time goes, and what changed

Sections 1–4 are phase 1: measurements and proposals. Section 5 is phase 2: what was built on `claude/build-speed`
after James approved 1–4, 4b and the cache prune, with before-and-after timings. Section 6 is for `AGENTS.md`.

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

- The game's unit is `-C metadata=0bc1d068…` and the probe's is `64bba39f…`. (The first version of this doc had
  the two the wrong way round.)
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
would carry the probes as `[[bin]]`s and share the game's cache configuration. (Phase 2 first built it in the game's
  own cargo call; 5.6 moved it to a second call so it can't change the game's features.)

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

**Phase 2 correction:** the codegen-unit explanation was wrong. With 256 units the same edit still took 216 s.
Sampling rustc's core use showed about 25 s of parallel codegen, then about 120 s of serial work at about 1.5
cores, which codegen units don't touch. 4b was measured and reverted (section 5.4). The original reasoning follows.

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

## 4. Phase 2 plan (as proposed; section 5 has what was done)

Changes 1–4 and 4b go on `claude/build-speed`, each its own commit, with before and after timings for:

- no change;
- Ranges-only;
- Wilds-only;
- a full build (cold, which needs a scratch target: **I'll ask first**).

Proof: `features_probe` 24/24, server-tick numbers as before, and the same behaviour from the exe. Change 5 is measured
first. Changes 7 and 8 wait for separate approval.

## 5. Phase 2: what changed, and the numbers

### 5.0 What and why

Branch `claude/build-speed`, started from `claude/modpack-synergy` f6797bc. Only `tools/build_modpack.py` changed.

Commits:

- a9144de: changes 1–4 and 4b;
- 4bf8e01: the sync from hashes;
- 69f9fed: 4b reverted;
- this doc.

James approved 1–4, 4b and the prune. The Ranges crate split (8) was rejected and is not done: Ranges' injection is
untouched.

**1. Nothing is rewritten unless its bytes change:**

- The generated packages (`native-api/*`, `crates/native-game`, `crates/native-probes`) are built in memory and written
  only when they differ. Stale files are removed; nothing is deleted and recreated.
- The root `Cargo.toml` is horizon-mixins' with the members added, written only if it differs.
- `Cargo.lock` is kept while it is horizon-mixins' lock plus the entries cargo added for the generated members.
- With this, a no-change build no longer reruns `horizon-world`'s build script and the 13 crates after it.

**2. horizon-mixins runs before the lock, or not at all:**

- The key is a SHA-256 of the horizon-mixins exe (size and time), the pinned source's revision (`git rev-parse HEAD`
  and `git status`) and the bundles it reads.
- `stage-features/.modpack-stage.json` records:
  - the key the stage was built from;
  - horizon-mixins' `Cargo.toml` and `Cargo.lock`;
  - a SHA-1 of each file horizon-mixins wrote;
  - the size and time of every stage file, as left after cargo.
- Under the lock, the stage is listed again:
  - If the listing and the key match, horizon-mixins and the sync are skipped. This happens for no change, Wilds,
    Big Skies `[api]` and Lost Realms builds.
  - If only the key differs (a Ranges or Big Skies injection change), horizon-mixins has already run in scratch
    before the lock and was hashed there. Under the lock only the files whose hash changed are copied.
  - If anything else touched the stage (an older script, a manual staging), it falls back to the old byte-compare sync.
- The record is dropped before the stage is changed and written again after, so a stopped build never leaves one to
  trust.

**3. The lock is released once everything is built:**

- The probe, server-tick and water-probe exes, the frames example and the game exes (for `--install`) are copied to the
  scratch folder.
- Then the lock is released, and they run and install from there.
- The script says `released stage.lock (held N s)`.
- `--test` still runs under the lock, because `cargo test` builds and runs in one call.

**4. The probes are a generated package:**

- `crates/native-probes` holds `features_probe`, `server_tick` and `water_probe` as `[[bin]]`s, from the same sources.
- Its dependencies are normal ones only: `horizon-core`, `horizon-world`, and `serde_json` as horizon-world declares it.
- It is built in a second cargo call, right after the game's own call. That call names the game's packages too, so
  cargo resolves the same features and reuses the game's `horizon-world`. The game is built alone first, so nothing
  the probes ask for can reach it (5.6).
- It is always staged, so the workspace and `Cargo.lock` don't change when `--probe` is toggled. A build without
  `--probe` took 10 s.

**4b. 256 codegen units for horizon-client: tried, measured, reverted.** See 5.4.

**Also:** `--cargo-timings` (optional) passes `--timings` to cargo's builds, and every line of output carries the
seconds since start.

### 5.1 Timings, before and after

Each row is one `build_modpack.py --probe` run unless the row says otherwise. Times are wall seconds; "held" is how
long `stage.lock` was held. The edits are the same one-constant edits as in section 1:

- **terrain:** `JAGGED` in `ranges/native/terrain.rs`;
- **glue:** `BELOW` in `ranges/native/glue.rs`;
- **Wilds:** `step_sound` in `horizon-wilds/mod/api/src/lib.rs`.

Each edit was timed going in and going back out. The "after" rows are the final script (69f9fed), except the Wilds and
no-`--probe` rows, which were measured with 4b in place; 4b only changes `horizon-client`, which those builds don't
compile.

| Case | Before: total | Before: held | Before: cargo | **After: total** | **After: held** | After: cargo |
|---|---:|---:|---:|---:|---:|---:|
| No change | 112–148 | 111–144 | 29–33 (+6 probe) | **36–40** | **9–11** | 1.3–2.2 |
| No change, without `--probe` | not run (by its parts about 100–125) | the same | 29–33 | **10** | **8** | 1.4 |
| Wilds only | 128–142 | 127–141 | 31–33 (+5–6 probe) | **44–48** | **18–21** | 10–11 |
| Ranges `terrain.rs` | 173–243 | 172–239 | 47–62 (+29–32 probe) | **160–170** | **60–62** | 49–52 |
| Ranges `glue.rs` (horizon-client) | 359–379 | 356–378 | 214–239 (+6–7 probe) | **256–272** | **175–179** | 166–170 |
| Full `--probe --server-tick --tick-at 56,82`, no change | 440 | 437 | 34 + 6 + 1 | **291–304** | **9–10** | 2.6–3.0 |

What made the "after" totals:

- The remaining wall time on a terrain or glue edit is horizon-mixins: 45–72 s, now **outside** the lock.
- On the full run it is the 4 minutes of server-tick runs, also outside the lock.
- Every other session now waits only for the "held" column.

**A full cold build (empty target) was not run.** It needs a new target folder, which this task's rules ask about
first. The closest measurement is the cold `horizon-client` rebuild that 4b forced:

- 390 s of cargo, with `horizon-client` alone taking 336 s;
- 595 s for the whole build;
- consistent with Codex's 9–11 minutes for a cold chain.

The cache keeps both configurations side by side (different `-C metadata`). So switching back to 16 units took 66 s,
not another cold build.

**Switching branches:**

- After a build by Codex's branch with the old script, my next build fell back to the full sync, as designed: 335 s,
  with the lock held 236 s.
- That build also carried 4b's own `horizon-client` rebuild. Mixed old- and new-script builds work in the same stage;
  they only cost the full sync and one `Cargo.lock` cascade (about 30 s) each time they alternate.

### 5.2 Proof

**`features_probe`:** 24 of 24 chunks identical to vanilla in every run that ran it: **30 of 30**. That is 13 with the
old script and 17 with the new one.

**Server-tick:** `--probe --server-tick --tick-at 56,82`, 60 s a mode, ticks over 50 ms:

| Run | off: max | new at spawn: max (over 50 ms) | new at 56,82: max (over 50 ms) | worldgen at 56,82 |
|---|---:|---:|---:|---:|
| before (old script) | 0.10 ms | 2.78 ms (0) | **65.36 ms (2)** | 9.01 s |
| after, with 4b | 0.02 ms | 10.44 ms (0) | 4.81 ms (0) | 3.26 s |
| after, final (4b reverted) | 0.05 ms | 2.93 ms (0) | 3.02 ms (0) | 3.36 s |

- `old` stalls as it always has (its END line). The current path never goes over 50 ms in either after-run.
- The "with 4b" spawn max of 10.4 ms is one tick, still a fifth of the budget. It did not repeat in the final build, so
  4b caused no slowdown that shows here; it was reverted for its cost (5.4), not for this.

**The lock is released before the probes and the install.** Every new-script log shows
`released stage.lock (held N s)` before the first `run\features_probe.exe` line. The probes run from
`%TEMP%\horizons-modpack-*\run\`, not from the shared cache.

- Within minutes of the first release, another session (Codex, `gpt-land-tower`) took the lock during my probe runs.
  That is the point of the change.
- My measurement series then waited for it, which is why one terrain run in the "with 4b" series is a branch switch.

**The produced exe:**

- **Size:** 138.7 MB before and after with the final script. It was 139.0 MB with 4b in place.
- **Same code:** the workspace, features and profile are the same. The only addition is the separate probes package,
  which the game exe doesn't link. 5.6 has the byte-level check the merge asked for.

### 5.3 The 65 ms ticks at 56,82 before: machine load, not the terrain

**Machine load during the before-run** (`gpt-seal-peaks` had just released the lock):

- It wasn't sampled: the question came after the run.
- Its 56,82 run generated its 2,401 chunks in **9.01 s**, against **3.26 s and 3.36 s** in the two after-runs.
- Its first tile took 4.09 s, against 3.33 and 2.84 s.

**Both after-runs were sampled every 3 s** through the whole 56,82 run:

- No cargo or rustc ran.
- The probe used about 10–15 cores during worldgen (its own threads, as designed: all cores but two), then the machine
  was 3–16% busy.
- Other desktop apps used 1–3 cores in the final run. Neither run went over 50 ms; the maxima were 4.8 ms and 3.0 ms.

**When they happened:**

- `server_tick` only reports totals per mode (max, p99, count over 50 ms), not when each slow tick happened. It has no
  server log.
- Big Skies' climate reads start at tick 100 (5 s).
- So in the before-run they overlapped about 4 s of worldgen that was running three times slower than on a quiet
  machine.
- The two slow ticks are most likely in that window: **first worldgen, under outside CPU load**. This is inferred, not
  timed.

**For the terrain session:** nothing to fix that these runs show. To pin it down, the probe would need a timestamp per
slow tick.

### 5.4 4b, 256 codegen units for horizon-client: measured, no gain, reverted

| | horizon-client, glue edit | the build's cargo |
|---|---:|---:|
| 16 units (before) | 187–218 s | 214–239 s |
| 256 units | 182–216 s | 221 s and 182 s |
| 16 units, final script | (not split out) | **166–170 s** |

Sampling rustc during the 256-unit build showed where the time goes:

- about 25 s at full width (codegen);
- about 120 s at about 1.5 cores.

That serial tail is untouched by codegen units. The candidates are:

- writing the crate's metadata and its incremental cache (1.7 GB a configuration);
- the serial part of ThinLTO across the crate's own codegen units.

The cost of 4b was a cold `horizon-client` build for every configuration, 336 s. **Reverted in 69f9fed.**

The real gain for edits in `horizon-client` would come from the code being outside it: Ranges' glue in its `[api]`
package, for instance. That is a change to Ranges' injection, which James has ruled out for now. Without it, a glue
edit costs 256–272 s, down from 359–379 s.

### 5.5 Cache prune (done under `stage.lock`, 2026-12-12 18:33)

Deleted: every folder in `stage-features-target/fast/incremental` last used more than 7 days earlier. That is
**86 folders, 11.46 GB**, last used between 2026-11-15 10:25 and 2026-11-29 21:57.

Nothing else was deleted:

- No `deps/` files, and no other profile.
- No folder used in the last 7 days, which keeps every configuration built this week, Codex's `gpt/lost-realms`
  builds included.
- Codex's `quick-test.cmd` reads only `fast/deps/libhorizon_client-*.rlib` and `fast/build/*/output` (its
  `quick-test.ps1`, read on `gpt/lost-realms`). Both are untouched.

By crate:

| crate | folders | MB |
|---|---:|---:|
| horizon_client | 16 | 8,211 |
| horizon_client_lib | 3 | 1,068 |
| horizon_client_render | 2 | 475 |
| horizon_world | 2 | 452 |
| naga | 2 | 252 |
| wgpu_hal | 2 | 147 |
| horizon_protocol | 2 | 94 |
| mod_wilds | 2 | 93 |
| 47 others (build scripts, small crates) | 55 | 668 |
| **total** | **86** | **11,460** |

The full list, folder by folder with sizes, is in appendix A.

### 5.6 The game exe after the merge: same features, one cache key differs

The merge (e6ba224) produced exe `9ea53afe`, 138,728,960 bytes. `bin` has `cf629612`, 138,721,792 bytes. The merge
session asked whether building the probes in the game's cargo call had changed the game's features (for example
`serde_json`'s `raw_value`).

**The fix anyway.** The probes no longer share the game's cargo call:

- The game is built alone first, with the same arguments the old script used.
- Then a second call builds `horizon-native-probes`. It names the game's packages too, so the features are the same and
  only the probes compile (about 2 s).
- If a probe ever asked for a feature the game doesn't have, the probes would get a configuration of their own. The game
  would not change.

**No feature differs.** All of the following were built from e6ba224:

- **`cargo tree -e features`** for the game's packages (`-p horizon-native-game -p horizon-client-lib`):
  - The old script's stage and the new one each list 289 packages, with identical features on every package,
    horizon-* and `mod-*` included.
  - Adding `-p horizon-native-probes` adds that one package and changes no other package's features.
  - `serde_json` is `default, raw_value, std` in the game in both. `raw_value` comes from horizon-world's own manifest,
    not from the probes.
- **`-C metadata` of every unit the game's cargo call compiled:** the old script (run 50) and the new one (run 53) give
  the same 15 units with the same hashes. This hash covers features, profile and dependencies.

**Where the 7 KB came from.** The old script, run on e6ba224, also gives 138,728,960 bytes. Its `.text` is 7.8 KB larger
than `bin`'s. So `bin` (built at 17:15) was built from older code than e6ba224, not from different features.

**Byte for byte, old script against new, both on e6ba224:**

- **Old against old (runs 50 and 51):** they differ in 24 bytes. link.exe stamps each build: the COFF time stamp, three
  debug-directory stamps and the PDB GUID. No two builds are byte-identical, with either script.
- **Old against new (runs 51 and 53):**
  - The size and every section are the same.
  - They differ in those 24 bytes plus one 32-character run: horizon-world's snapshot cache key `HORIZON_WORLD_SOURCES`
    (`ecccab6b…` old, `5405c247…` new).
  - `horizon-world/build.rs` hashes the sources, the manifests and the workspace `Cargo.lock`. The new lock lists
    `horizon-native-probes`, so the hash changes.
  - The effect in game: the first launch rebuilds the resolved-behaviour snapshot once, as it does after any engine
    change.

**For byte-identical exes,** take `native-probes` out of the workspace and give it a workspace and lock of its own. It
would then build its own `horizon-world`, which is the old 5–26 s per terrain build (2.4). I didn't do this: the cache
key is the only difference and nothing in the game's behaviour depends on it.

**Rerun with the fix** (e6ba224 plus this commit; quiet machine, no cargo or rustc running during the server tick):

| Run | Whole build | Lock held | `features_probe` |
|---|---:|---:|---|
| first new build after an old-script build | 173 s | 69 s* | 24/24 |
| no change | 41 s | 12 s | 24/24 |
| Wilds edit | 48 s | 18 s | 24/24 |
| Wilds edit reverted | 48 s | 17 s | 24/24 |
| full, `--probe --server-tick --tick-at 56,82` | 303 s | 12 s | 24/24 |

\* This is the switch cost from section 6. horizon-mixins runs again before the lock, then under it come the full sync
and the `Cargo.lock` cascade.

The full run's server tick, 60 s a mode, had no ticks over 50 ms:

- off: max 0.07 ms;
- new at spawn: max 3.92 ms;
- new at 56,82: max 6.94 ms, worldgen 3.12 s.

The machine was at 7–16% CPU with no cargo or rustc running (`load-5682-fix.txt`). The probe call took 2 s in every
run. With the fix, every `features_probe` run gave 24/24, which makes 35 of 35 across Phase 2.

### 5.7 Stale builds after a lock wait (found 2026-12-14, fixed)

**The fault.** It came with change 2 (5.0), which moved horizon-mixins before the lock:

1. horizon-mixins writes its output into the scratch folder before the lock, so the files get that moment's time.
2. The build waits for the lock while another session's tree compiles in the stage. That compile is later than the
   scratch files.
3. `sync()` copied the changed files with `shutil.copy2`, which keeps the source's time. The new files landed in the
   stage older than the crates compiled from the other tree.
4. Cargo goes by times, so it kept those crates. The game "built" with the other session's code. Only a probe that
   used something new failed. The upper caves session hit this: `no desert in ranges_continents::caves::upper`.
5. The record then said the stage matched, so the next builds skipped the sync, and the stale crates stayed until a
   later build changed one of their files.

Before change 2, horizon-mixins ran under the lock seconds before the sync, so a scratch file was never older than a
compile.

**The fix** (`tools/build_modpack.py`):

- **Fresh times:** `sync()` copies with `shutil.copyfile`, so every file written into the stage gets the time it is
  written, under the lock.
- **Record what was compiled:** `stage-features/.modpack-compiled.json` holds the tree (stage path and SHA-1 of every
  file: horizon-mixins' output, the generated packages, `Cargo.toml`, `Cargo.lock`) the game was last compiled from.
  - It is written only after the game's cargo call and its check succeed.
  - Before cargo, every file whose hash differs from it is touched, whatever the stage's record says.
  - If it is missing, every file counts: an older script's sync deletes it, and so does a stale stop. That costs one
    rebuild of the workspace's own 50 crates: 46–105 s of cargo, measured. Third-party crates stay built.
  - The log says `tree: N of 5795 files differ from the last compiled tree, touched`.
- **Self-check:** the game's cargo call now runs with `--message-format=json-render-diagnostics`. For every unit cargo
  calls fresh, the script reads rustc's dep-info beside its output. If the unit was built from a stage file that
  changed since the recorded compile, cargo didn't rebuild what changed. The build then stops with
  `stale build: ... horizon_core: crates/horizon-core/src/lib.rs`, deletes `.modpack-compiled.json` so the next build
  rebuilds everything, and nothing is installed or probed. A good build says
  `checked: N units rebuilt, M fresh, none fresh with a changed source`.
- **One tree per build:** the probe, test and frames sources are now read from the worktree with the bundles, before
  the lock. Before this, they were read after the wait, so an edit made in the worktree during the wait went into the
  probes but not into the bundles.

**The test** (scratch drivers; three trees that differ in `ranges/native/continents/scree.rs`; tree B adds
`stale_test_marker()`, which B's `features_probe` calls):

Each race went like this:

1. B starts, runs horizon-mixins before the lock, then waits on a lock held by the test.
2. A, with the test's lock, compiles tree A into the stage after B's horizon-mixins has finished.
3. The lock is released and B goes on.

| Race | B's script | What happened to B |
|---|---|---|
| s7 | old (4da012c) | Waited 214 s while A compiled `horizon-core` (1 min 08 s), then synced 2 files. cargo: `Finished ... in 1.33s`, nothing compiled. The probe failed: `cannot find function stale_test_marker in module rc::scree`. **The fault, reproduced.** |
| s3 | new, with `copy2` and the touch switched off (test copy only) | Same race. cargo: `Finished ... in 1.33s`. The self-check stopped it: `stale build: ... horizon_core: crates/horizon-core/src/lib.rs`. |
| s2 | new | Synced 2 files, `tree: 2 of 5795 files differ ..., touched`. cargo rebuilt `horizon-core` and 18 more units: `checked: 19 units rebuilt, 329 fresh, none fresh with a changed source`. features_probe 24/24. |
| s10 | new, with B's probe calling the marker | **Not run** (stopped to unblock builds). s2 shows the rebuild; s7 shows the
probe that would have caught it. |

The other new-script builds in the test:

- **First build** (no compiled tree recorded yet): `tree: 5795 of 5795 files differ`, 50 units rebuilt. cargo took
  1 min 45 s; the whole build took 163 s.
- **Heal after the stale stop:** 50 units rebuilt, cargo 46 s, the whole build 120 s, 24/24.
- **No change:** the whole build took 43 s, with the lock held 12 s. `tree: 0 of 5795`, `checked: 0 units rebuilt,
  348 fresh`, 24/24. The check adds about 1 s.
- **Full with `--server-tick`, after the old script's stale state:** every file touched, 50 units rebuilt; the whole
  build took 321 s, with the lock held 57 s.
  - 24/24, and no tick over 50 ms: `off` max 0.04 ms, `new` max 4.09 ms.
  - The `--tick-at 56,82` run was not done.
- **No change after that:** 40 s, with the lock held 11 s, and 24/24.

**Was the playtest exe 4da012c (SHA-1 7eb6016c) fresh? Yes.**

- After the heal, every stage file had been touched and all 50 workspace units rebuilt from tree 4da012c. That exe
  differs from `ranges-playtest-5\bin\horizon-client.exe` (7eb6016c, 142,414,848 bytes) in only 24 bytes.
- Those 24 bytes are the link stamps and the PDB ID, which differ between any two builds (5.6).
- The sizes, every section and the HORIZON_WORLD_SOURCES key are identical. So 7eb6016c holds exactly the code of
  4da012c.

**Which earlier builds may be stale:** a read-only audit of the build logs since bcbd856 found 70 runs (the list is
in the session's report).

- **At risk (8 runs):** these applied horizon-mixins before the lock, then waited more than 30 s while another tree
  compiled. Two failed to compile and six passed:
  - caves-upper builds 4, 6, 19 and 22;
  - wilds-visuals 43 and its first try;
  - ranges-caves build 1, which failed with `rc::caves::deep::Deep`;
  - desert-caves build 26, which failed with `no desert`.
- **Possibly stale too:** some runs reused a stage that was at risk before them without syncing: caves-upper build 7,
  ranges-caves builds 8 and 9, wilds-visuals 43's second try.
- **Not affected:** the modpack-synergy session's builds, which waited 1–2 s each. That includes the 4da012c playtest,
  which is proven above.

## 6. For `AGENTS.md` (Codex) and the other sessions: what changed in the build

- **The same command.** `python tools/build_modpack.py --probe --server-tick --session NAME --wait 60` is unchanged.
  - There are no new required flags, and no change to the `fast` profile or codegen settings.
  - `--cargo-timings` is new and optional.
- **The lock is shorter.** `stage.lock` is held only while staging and compiling. The probes, server-tick runs,
  `--water-probe`, `--frames` and `--install` run after it is released, from copies in the build's scratch folder.
  - The log line `released stage.lock (held N s)` says when.
  - `--test` still runs under the lock.
- **The probes moved.**
  - They are binaries of the generated workspace member `crates/native-probes`, no longer `horizon-world` examples.
  - Their exes are `stage-features-target/fast/features_probe.exe`, `server_tick.exe` and `water_probe.exe`.
  - The script builds the game alone first, in the same cargo call as before (`-p horizon-native-game` or
    `-p horizon-client`, with `-p horizon-client-lib`). Then it builds the probes in a second call that also names the
    game's packages, so both calls share one feature set and one cache. The second call takes about 2 s.
  - `cargo build --example features_probe -p horizon-world` is no longer how the pack builds them. Don't use it: it
    builds a second `horizon-world` with dev-dependency features.
- **Builds check themselves (5.7).** A build that cargo didn't rebuild from the current tree stops with
  `stale build: ...` before any probe or install. Run it again: the next build rebuilds the workspace's crates.
  Use the script from this fix or later. Earlier scripts since e6ba224 can build stale after a lock wait.
- **There is a new file, `stage-features/.modpack-compiled.json`:** the tree the game was last compiled from. Don't
  edit it; deleting it costs one rebuild of the workspace's crates (about 1–2 min of cargo).
- **There is a new file, `stage-features/.modpack-stage.json`:** the stage's record.
  - Don't edit it.
  - Any change to the stage by anything else (an older `build_modpack.py`, a manual `horizon-mixins --out`) is noticed
    by its file times, and the next build does a full sync.
  - An older script deletes the record; that is safe.
- **Old and new scripts in one stage.**
  - Branches still on the old script (for example `gpt/lost-realms`, until it is rebased on this) build as before.
  - Alternating old- and new-script builds costs the full sync and one `Cargo.lock` cascade (about 30 s) on each switch.
  - It is cheapest to rebase onto the new script.
- **Hard-link warnings.** If Codex's builds print "hard linking files in the incremental compilation cache failed",
  check that Codex's shell can make hard links (`fsutil hardlink create` in its worktree). They never appeared in 30
  builds from Claude's shell (2.7).
- **Big costs that remain:**
  - horizon-mixins: 45–72 s, single-threaded, outside the lock;
  - any edit that lands in `horizon-client` (Ranges' glue, commands and hooks; Big Skies' `game.rs` modules): about
    170 s of compile;
  - a branch switch or a new feature combination (`--test`, `--frames`): a cold `horizon-client`, 5–6 min.
  - Batch full builds by branch where you can.

## Appendix A: the pruned folders

Every folder deleted from `stage-features-target/fast/incremental`, with its size and when it was last used:

```
build_script_build-0hj24bazwiyt2	1 MB	last used 2026-11-15 10:25
ground_probe-3vcehsgyhc53s	16 MB	last used 2026-11-28 12:38
horizon_anticheat-1sicmcmysf990	2 MB	last used 2026-11-15 10:25
horizon_anticheat-353tenx8m7xql	7 MB	last used 2026-11-15 10:25
horizon_assets-0wr2toubzko0a	8 MB	last used 2026-11-15 10:25
horizon_assets-2eq5el9g71a7m	29 MB	last used 2026-11-15 10:25
horizon_bench-2kbsnhy01iifn	9 MB	last used 2026-11-15 10:25
horizon_bench-3dvc7fv26oeqo	3 MB	last used 2026-11-15 10:25
horizon_chat_filter-18cuzkenr6ohy	8 MB	last used 2026-11-15 10:25
horizon_chat_filter-1vlli1fdi2r5l	2 MB	last used 2026-11-15 10:25
horizon_client-078k8wf5qeq0d	882 MB	last used 2026-11-15 10:26
horizon_client-0f27hirvdr1f9	1 MB	last used 2026-11-29 17:26
horizon_client-0wuybmiyy4blk	1872 MB	last used 2026-11-28 13:03
horizon_client-1dhpo3lh7g738	181 MB	last used 2026-11-15 10:25
horizon_client-1t1wdwwnxq04b	1813 MB	last used 2026-11-15 10:26
horizon_client-1u8lfglj3lorz	3 MB	last used 2026-11-28 18:16
horizon_client-1ximwdmhir2et	1 MB	last used 2026-11-15 10:25
horizon_client-1ztty38e9l0dn	2 MB	last used 2026-11-15 10:26
horizon_client-24f2xla97medo	1825 MB	last used 2026-11-15 10:26
horizon_client-2g4yg2w0b8ub5	739 MB	last used 2026-11-15 10:25
horizon_client-2uy7n6bg8ppfz	2 MB	last used 2026-11-15 10:26
horizon_client-32ljw7jy3qgqf	2 MB	last used 2026-11-28 13:03
horizon_client-35089tpek7hfp	1 MB	last used 2026-11-15 10:25
horizon_client-3bgdsn0dwoa6h	883 MB	last used 2026-11-29 17:26
horizon_client-3f9rl0pg55vhh	3 MB	last used 2026-11-28 18:17
horizon_client-3gjq0o9yjew85	1 MB	last used 2026-11-15 10:26
horizon_client_core-2t9umhhyhbz1c	31 MB	last used 2026-11-15 10:26
horizon_client_core-3w4y7t9itib2a	8 MB	last used 2026-11-15 10:25
horizon_client_input-1zlbx2pj8ka8g	5 MB	last used 2026-11-15 10:25
horizon_client_input-3lur0p72jvfh2	13 MB	last used 2026-11-15 10:25
horizon_client_lib-02jbgv6wm6w3f	457 MB	last used 2026-11-15 10:25
horizon_client_lib-1xxljnon3m5mv	154 MB	last used 2026-11-15 10:25
horizon_client_lib-2e2choclol85r	457 MB	last used 2026-11-15 10:25
horizon_client_render-00ttyd48dz82m	358 MB	last used 2026-11-15 10:25
horizon_client_render-0mb4ifay4obgt	117 MB	last used 2026-11-15 10:25
horizon_command-09sl2tevx7vs4	25 MB	last used 2026-11-15 10:26
horizon_command-1z261lgwx74jz	8 MB	last used 2026-11-15 10:25
horizon_core-3n9zahiud85um	16 MB	last used 2026-11-15 10:25
horizon_cosmetics-23q7r9ihd1bky	5 MB	last used 2026-11-15 10:25
horizon_cosmetics-2ss6rqdfdq80q	16 MB	last used 2026-11-15 10:25
horizon_ctl-2l2clo7ivvn7b	12 MB	last used 2026-11-15 10:25
horizon_dualsense-19hdff7rbqtan	6 MB	last used 2026-11-15 10:25
horizon_dualsense-1ajkpa9cfre4v	2 MB	last used 2026-11-15 10:25
horizon_friends-0nqe80jzfqkgv	20 MB	last used 2026-11-15 10:25
horizon_friends-324v5xibjy3pm	6 MB	last used 2026-11-15 10:25
horizon_hdr-0zofo80yfhtr4	8 MB	last used 2026-11-15 10:25
horizon_hdr-10mfw1hvvyard	1 MB	last used 2026-11-15 10:26
horizon_items-28o9bpc83ttic	8 MB	last used 2026-11-15 10:25
horizon_items-3qm5x3utwt1xy	34 MB	last used 2026-11-15 10:25
horizon_mcp-0jywg1w6l6sfm	0 MB	last used 2026-11-15 10:25
horizon_mods-0iwj3lbbuji8o	10 MB	last used 2026-11-15 10:25
horizon_mods-1mppisi9zbdaj	39 MB	last used 2026-11-15 10:25
horizon_narrator-1hcba0chykdnu	1 MB	last used 2026-11-15 10:25
horizon_narrator-2iwfk2c08vjo1	4 MB	last used 2026-11-15 10:26
horizon_optifine-13c2ob3levlzm	9 MB	last used 2026-11-15 10:25
horizon_protocol-2nzucp94yqh22	65 MB	last used 2026-11-15 10:25
horizon_protocol-2u4ni2r9jmu8o	29 MB	last used 2026-11-15 10:25
horizon_rivers-2ismjohifnk72	18 MB	last used 2026-11-29 17:19
horizon_server_files-1smvo7k2vy0uv	9 MB	last used 2026-11-15 10:25
horizon_server_files-1vewqryrl6fi0	3 MB	last used 2026-11-15 10:25
horizon_shader_api-1u0h2p1q2o562	8 MB	last used 2026-11-15 10:25
horizon_shader_api-2z8d9frx7z0od	34 MB	last used 2026-11-15 10:25
horizon_shaders-064xml2v5n6rk	11 MB	last used 2026-11-15 10:25
horizon_shaders-11zm72lmyyfir	48 MB	last used 2026-11-15 10:26
horizon_skies-1nu4508saptpl	29 MB	last used 2026-11-15 10:25
horizon_skies-2svv74k5zgcy2	14 MB	last used 2026-11-15 10:26
horizon_skies-3bxyq8k23xtl0	4 MB	last used 2026-11-15 10:25
horizon_telemetry-0nd6gx1dw6ufy	7 MB	last used 2026-11-15 10:25
horizon_telemetry-1gi0gvxcjx86l	21 MB	last used 2026-11-15 10:25
horizon_theme-24j7s8ai53avw	9 MB	last used 2026-11-15 10:25
horizon_threads-0k9ceiex3st00	3 MB	last used 2026-11-15 10:25
horizon_threads-31ebdjfbijjak	6 MB	last used 2026-11-15 10:25
horizon_world-124jqo7t7cmyr	336 MB	last used 2026-11-15 10:26
horizon_world-1u2a3qf7ftmes	116 MB	last used 2026-11-15 10:25
libmimalloc_sys-2cpkovk9qc43x	0 MB	last used 2026-11-15 10:25
mod_wilds-02rigm11ie43x	46 MB	last used 2026-11-28 18:17
mod_wilds-3pkcgn4civ2fl	47 MB	last used 2026-11-28 18:16
naga-15ugtdj4jqd2q	79 MB	last used 2026-11-15 10:25
naga-2m03qilgszdcb	173 MB	last used 2026-11-15 10:25
pack_shared_state-1akq56kdcgtvy	5 MB	last used 2026-11-28 17:33
pack_shared_state-1yjfypw110dxj	11 MB	last used 2026-11-28 18:17
pit_probe-0jixo6v00hge0	13 MB	last used 2026-11-29 21:57
ranges_probe-1kjdm3nk186uh	13 MB	last used 2026-11-15 10:26
skies_frames-1u4t82iy40k9x	30 MB	last used 2026-11-28 18:13
wgpu_hal-2o8tu8nez0a3e	99 MB	last used 2026-11-15 10:26
wgpu_hal-3do4cejb66yv3	48 MB	last used 2026-11-15 10:25
TOTAL 86 folders 11.46 GB
```
