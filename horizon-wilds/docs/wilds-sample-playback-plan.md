# Horizon Wilds: sample playback

James asked for Wilds' sounds to come from free-to-use recordings instead of being generated in code. The shortlist of
recordings is a separate document (`docs/wilds-sounds-shortlist.md`, written by another session); this is the engine
side. James approved it on 2026-11-28, and it is built. The plan follows as written; first, where the build differs.

## As built

- **Files.** 77 OGG Vorbis files (q4, mono, 44.1 kHz), **13.1 MB** in `mod/api/data/sounds` with `NOTICE.md` (every
  shipped file, its source and the sources' CC0 notice). Decoded they are about 122 MB of 16-bit samples.
  `tools/sounds.py` cuts them from `horizon-wilds/sounds/src` (never shipped), high-passes them (25 Hz; the leaves
  120 Hz and the tree gusts 60 Hz), brings beds to RMS −24 dBFS with their rare loud moments (a wave's slap, a bird
  close by) held under −1 dBFS by a limiter doing at most 12 dB (the shore lapping, whose slaps are 40 dB over its
  quiet, comes out at −30 dBFS and the mix makes up the rest), peak-normalises one-shots to −1 dBFS, and writes the
  table the mod builds them in with (`src/bank_files.rs`, `include_bytes!`). There's no separate manifest: the cut
  list is in the script.
- **Code.** `bank.rs` decodes everything on a thread of its own when the stream opens (a second or two; the layers
  fade in over 2 s once it's done). `sampler.rs` has the beds (two read heads, equal-power crossfade loops, a wide
  bed's ears on independent heads, the air's low-pass by level) and a 32-voice one-shot pool (pitch ±7%, gain
  ±3 dB, a direction in the world kept as the head turns, distance as gain and low-pass). `synth.rs` is now only the
  mix: the layers' levels (`gain`), the cave's echo, the muffle under water, the master. It keeps its name.
- **Everything is recorded; nothing is synthesised any more.** Beds: wind and its moan on a ridge (pitch riding the
  gusts), leaves in a breeze and gusts through trees (by the gust), a blizzard (from Big Skies' snow), a cave's air,
  a brook (a mountain stream on high open ground), falls near and far, a shore lapping, the big river, surf on
  rock, hot springs (hiss, bubbles, mud), the geyser's roar, glacier ice, rain on leaves and on a stone floor,
  crickets (pitch by warmth; the jungle's night in a jungle), cicadas, frogs, and the birds by cast (woodland
  songbirds with a dawn chorus at dawn, open country's chorus over a steppe's quiet, the taiga's quiet, the jungle's
  day, gulls over a harbour). One-shots: woodpeckers, crows, gulls and egrets, ducks on still water inland, owls,
  drips in a cave, ice cracking near and calving far off, and a geyser's burst as each column goes up.
- **Sources not used** (on disk, not shipped): the second picks where the first was used (leaves 574553, brook
  583754, shore 819703, cicadas 320113, rain on stone 454133, mountain stream 401129, dawn chorus 692113, songbirds
  853112, crows 577265, ducks 175273, cricket 583811), the earlier heavy rain 200272 and the OpenGameArt crickets loop
  (both replaced), and the mosquito 662970.
- **The jungle by day** has distant voices now and then in the source; its 80–130 s window was picked as the
  quietest in the speech band by a scan. Nobody has listened to any of the files yet.
- **Loudness** (`the_pack_layers_are_balanced_with_the_rest`, `--nocapture`): each recorded layer that replaced a
  generated one is held within 4 dB of the level that one had (as tuned, all within 2.1 dB, most within 1); the
  pack's layers stay within 0.05× to 2× a near waterfall; everything at once peaks at 0.6.
- Not built: the `/wilds sound samples|synth` switch, streaming (the bank fits in memory), the counting-allocator
  test (the render path allocates nothing by construction: fixed arrays, no `Vec` growth).

## The plan (2026-11-28, before the files)

### What stays as it is

- `soundscape.rs` and `Scene`: what the place and the pack say (levels, `*_pan`, `right`, `enclosed`, `underwater`,
  `temp`, `birdsong`) stay the inputs. Ranges' and Big Skies' readings (`env.rs`, `lib.rs` `read_land`/`read_sky`)
  don't change.
- `audio.rs`: the cpal stream, its restart on device loss, and `Audio::set(scene)`. The callback still calls one
  `render(scene, out)`.
- `Synth::follow`: the smoothing of every level (and the quick ones: master, underwater, gust, geyser).
- The processing that isn't synthesis: the cave echo (`Echo`, `Comb`, `Allpass`), the underwater muffle and the
  `Svf` filters, now used for distance (air absorption) instead of shaping noise.

### Files: format, where they live, how they are built in

- **OGG Vorbis only.** Horizon's own `Cargo.lock` already has `symphonia` 0.5 with `ogg` and `vorbis`
  (horizon-client-render uses it), so Wilds adds `symphonia = { version = "0.5", default-features = false,
  features = ["ogg", "vorbis"] }` and the launcher's offline build gains no new crate. WAV would need symphonia's
  `wav` feature, which isn't in the lock: any WAV on the shortlist is converted to OGG before it's committed (q4,
  44.1 or 48 kHz; mono for point sources, stereo for beds).
- **In the bundle under `mod/api/data/sounds/<layer>/`.** A native bundle may carry any file under `data/`
  (`docs/api/mod-files.md`: 512 entries, 64 MiB unpacked for all of a bundle's native files). `tools/build.py` packs
  `api/data` as text today; it gains a binary branch for `data/sounds`. Budget: **15 MB of OGG in all**, which keeps
  the `.hnmod` well under the registry's 64 MiB.
- **Compiled in with `include_bytes!`** through one generated table, `sounds.rs`
  (`tools/sounds.py` writes it from `data/sounds/manifest.toml`). Each entry has the file, its layer, bed or
  one-shot, its loop points or crossfade length, its gain trim (below), and its licence id. Nothing is read from disk
  at run time, so a missing file is a build error, not a silent layer.
- **`data/sounds/CREDITS.md`**: every file's source URL, author, licence and what was done to it (cut, converted,
  normalised). A CC0 file still gets a line. CC-BY files can't ship without one.
- The alternative was a content half (`assets/wilds/sounds.json`, played by the game's own sound engine). It was
  rejected because those sounds can't be held, crossfaded and steered by Ranges' and Skies' directions every block.
  It would also put Wilds' sounds under the game's Ambient slider twice.

### Decoding (never on the audio thread)

- **When:** when `Audio::start` runs, a loader thread decodes every file with symphonia into `Arc<[i16]>` buffers
  at the file's own rate. The stream starts at once and stays silent (master held at 0) until the bank is ready, then
  fades in over 2 s. Loading takes well under a second for about 15 MB of OGG.
- **Memory:** a 30 s stereo bed is 5.3 MB as i16. With about 12 beds of 20 to 40 s plus about 150 short one-shots,
  that's roughly 60 to 80 MB. If the shortlist's beds come out longer, beds switch to **streaming**: the compressed
  bytes stay in memory, and a decoder thread keeps a 2 s ring of PCM per playing bed ahead of the read head. The ring
  is a lock-free single-producer, single-consumer buffer with atomic read and write positions. The callback never
  blocks, and on underrun it plays silence and logs once.
- **Rate:** files are played at a fractional step (`rate_file / rate_device × pitch`) with 4-point Hermite
  interpolation. One reader handles the device's own rate, pitch variation and Doppler-free bends, so there's no
  separate resampling pass and no extra crate.

### Beds: looped layers with crossfades

These are the layers that are always there when their level is up: wind (low and gust), leaves, howl, brook, falls,
shore wash, river, surf wash, springs' hiss and bubbles, rain on leaves, rain on rock, crickets' chorus, cicadas,
underwater, and the cave room tone.

- **Two read heads per bed.** A file marked `loop = "clean"` (sample-accurate loop points in the manifest, checked
  by a test) wraps on one head. Any other file uses an **equal-power crossfade loop**: when head A is `fade` seconds
  from the end (2 to 4 s, set per file), head B starts at a random offset in the file's first third, and the two cross
  over `fade` with `cos`/`sin` gains. With two or three takes of a layer, each new head picks a different take from
  the last one, so a 30 s file doesn't sound like 30 s on repeat.
- **Level:** the bed's gain is `trim × level` (the smoothed `Scene` level). A bed whose level is 0 for 2 s stops its
  heads, which costs nothing. When the level comes back it starts on a fresh random offset, fading in over 0.5 s.
- **Where it is:** beds that come from somewhere (river, surf, falls, springs, shore) are mono or narrowed stereo
  through the existing `ears(dir, right)` pan with their `*_pan`, so they keep their place as the head turns. Beds
  that surround you (wind, leaves, rain, insects' chorus) stay stereo and wide.
- **Distance:** the far part of a level becomes a low-pass. River heard from 300 blocks is mostly its low roar; falls
  out of sight lose their hiss. `Svf` cutoff runs from 18 kHz near to 1.5 kHz far, driven by the same distance terms
  `read_land` already uses for the level.

### One-shots: randomised and placed

These are birds (by `Birdsong` cast), owls, frogs and peepers, drips, ice creaks and cracks, surf booms, a geyser's
burst on top of its roar bed, bubbles bursting in hot pools, and branches knocking in gusts.

- **A fixed voice pool** of 32 voices, allocated once. A new voice takes a free one or steals the quietest. The
  callback never allocates.
- **Timing:** each layer's scheduler keeps today's rules: Poisson-like waits `range(a, b) / level.max(floor)`, dawn
  and dusk choruses by `sun`/`dawn`/`dusk`, crickets keeping time by `temp`, and hush after a near thunderclap
  (`startle`). Only the sound each one plays changes, from a generated voice to a file.
- **Variation per play:** a random file from the layer's pool (never the same twice in a row), pitch ±4% (birds ±8%,
  ice ±10%), gain ±3 dB, and a start offset of 0 to 30 ms for clustered sounds (drips, bubbles).
- **Where:**
  - Ambient life gets a random direction, biased by habitat. Birds come from the canopy side (Wilds' canopy scan) and
    sit 10 to 60 blocks off. Frogs come from the water's side (`water_pan`).
  - Pack sources come from their reading. Ice cracks come from `on_ice`/`ice` (near, wide), surf booms from
    `sea_dir`, a geyser's burst from `geyser_dir`, bubbles from `springs_dir`.
  - Distance gives gain (`1 / (1 + (d / d0)²)`, the curve `read_land` uses) and the same air low-pass as the beds. In
    a cave (`enclosed`) more of each voice goes to the echo send.
- **Geysers:** the roar is a bed whose level is `geyser`, which follows the game's own block (`ranges::geyser`,
  docs/modpack-synergy.md). A one-shot "burst" plays as `geyser` rises through 0.5, so the onset lands on the block's
  eruption.

### Loudness: files normalised, the balance test kept

- **Trim per file, measured, not guessed.** `tools/sounds.py` measures each file's loudness: K-weighted RMS for
  beds, and peak plus RMS over the loudest 200 ms for one-shots. It writes `trim` into the manifest so every bed
  reaches its layer's target at level 1. The targets are today's balance: falls 0.067, river 0.091, surf 0.070,
  springs 0.042, geyser 0.045, ice 0.009, rain on leaves 0.010, rain on rock 0.008, measured at full by
  `the_pack_layers_are_balanced_with_the_rest`. The old layers keep their own present levels.
- **The tests run on the real files.** The preview crate (`horizon-wilds/preview`) links the same sampler and the
  decoded bank:
  - `the_pack_layers_are_balanced_with_the_rest`, unchanged in what it asserts, renders each layer from its files.
  - **Headroom:** everything at once at full stays under −1 dBFS before the master.
  - **Loop seams:** at every clean loop point and through every crossfade, no sample-to-sample jump above 4× the
    file's median jump, and no level dip deeper than 1.5 dB.
  - **Files:** every file decodes, with its declared rate and channels and a length within its manifest range, and
    `CREDITS.md` names every file in the manifest.
  - **Direction:** a source at `geyser_dir` on the listener's right is louder on the right; turning the head moves it.
  - **No allocation in `render`:** checked with a counting allocator in the test.
- The preview's place renders (geyser-basin, big-river, cliff-coast, glacier, rain-canopy and the rest) stay, so the
  result can be listened to before anyone plays.

### Removing the synthesis

One layer at a time, in this order: the pack's layers (river, surf, springs, geyser, ice, patter), then water
(brook, falls, shore), wind and leaves, insects, then birds and the other voices. For each layer:

1. its files land with credits and a trim;
2. the sampler plays it, and its tests and the balance test pass;
3. the layer's generator code goes: `Pack`'s layer blocks, `Blip`, `Cricket`, the cicada swells, `Voice`, `bird`,
   `owl`, `croak`, `peeper`, `drop`, and the noise sources `Pink`/`Rng` where nothing else uses them.

When the last layer has moved, `synth.rs` becomes the sampler plus the effects. Its name changes to `mixer.rs`, and
the generated-sound tests are dropped.

### Steps, and what waits on whom

| Step | Waits on |
| --- | --- |
| 1. The shortlist (other session) | — |
| 2. James approves the shortlist; the files are downloaded, cut and converted, with `CREDITS.md` | James |
| 3. `symphonia` dependency, `tools/sounds.py` (manifest, trims, `sounds.rs`), the binary `data/sounds` branch in `tools/build.py` | 2 |
| 4. Sampler: bank loader, beds with crossfade loops, the one-shot pool, distance and direction; behind a switch (`/wilds sound samples|synth`) while layers move over | 3 |
| 5. Layers moved one by one, with their tests and the balance test on the real files; synthesis removed per layer | 4 |
| 6. Combined build (`tools/build_modpack.py --probe --test`), install, checklist lines for the new sounds | 5 |

Each step is its own commit. The bundle's size and the loaded bank's memory are stated in the commit that moves the
last layer.
