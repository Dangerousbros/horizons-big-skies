# Hydrology 1.0: release checklist

Prepared 2026-12-14 on `claude/release-hydrology`. Part 1 is done by the coordinator session. **Part 2 is James's, and
nothing in it is done for him**: pushing, making the repo public, publishing the release and submitting to the registry
all need his own go.

## Part 1: before James (coordinator)

- [ ] Merge `claude/ranges-release-fixes` and `claude/skies-wilds-release-fixes` into `claude/modpack-synergy`, then
      rebase or merge this branch onto it. Re-read `README.md` (settings, commands, known issues) and
      `docs/release-notes-1.0.md` against what the fixes changed (for example if Big Skies now sets Clouds, Fog and
      Weather itself, or a test command is now operator-only).
- [ ] Full gate on the release commit: `python tools/build_modpack.py --probe --server-tick --session <name>`:
      `features_probe` 24/24 and no server tick over 50 ms. Put the numbers in the release notes if wanted.
- [ ] Build the final files (nothing is built yet; versions are all 1.0.0):
      ```powershell
      python ranges/tools/build_native.py     # ranges/dist/ranges.hnmod
      python skies/tools/build_native.py      # skies/dist/big_skies.hnmod
      python horizon-wilds/tools/build.py     # horizon-wilds/dist/wilds.hnmod
      ```
- [ ] Run `cargo horizon-mod check <file>` on each (the checker is built from `src-fdc87ae/crates/cargo-horizon-mod`;
      it is not installed). Each must say `1.0.0 (native-mod, format native-1/fdc87aec…, for 26.3)` with no error. On
      2026-12-14 all three passed on this branch's content (Wilds is 22 MB, limit 64 MiB).
- [ ] Copy the three files to one folder, `Get-FileHash <file> -Algorithm SHA256` each, and fill the hashes into
      `docs/release-notes-1.0.md`.
- [ ] Commit the final notes. Note the release commit's SHA.

## Part 2: James

Each step says what it changes. Nothing below has been done.

**1. Decide the repo and branch.** `Dangerousbros/horizons-big-skies` has 50+ branches and its `main` is the old fork-era
pack. Easiest: when the coordinator says the release commit is ready, you fast-forward or merge `main` to it, so the
public front page is the new README. (Or make a new repo with only the release branch: the registry wants a public
repo with a licence players can run; the MIT `LICENSE` is already there.)

**2. Push only what you mean to.**
```powershell
git push origin <release-commit>:main        # or the release branch
git tag -a v1.0.0 <release-commit> -m "Hydrology 1.0"
git push origin v1.0.0
```
Do not push all branches. The `claude/*` and `gpt/*` branches are working branches.

**3. Make the repository public** (GitHub > the repo > Settings > Danger Zone > Change visibility). This publishes
all the history you pushed, so look at what is on the branch first. `docs/history.md`, `deprecated/` and the notes in
`docs/` are all in it.

**4. Publish the GitHub release.** Releases > Draft a new release > tag `v1.0.0`, title **Hydrology 1.0**. Paste
`docs/release-notes-1.0.md` as the notes. Attach `ranges.hnmod`, `big_skies.hnmod` and `wilds.hnmod`. Click
**Publish release** (not a draft, not a pre-release: the registry skips those).
Optionally sign each file (minisign) and attach its `.minisig`; unsigned files are allowed and show an "unsigned" mark.

**5. Test one install on a clean launcher yourself** (agents don't launch the game). A fresh instance on Nightly
`fdc87ae`: put the three files in `horizon-native-mods/`, trust and build, make a Default world, check that the sky,
the sound and the terrain are there, and that each mod also works alone. Do this before step 6, since a listing is
public.

**6. Submit each mod to the registry.** Go to <https://playhorizon.dev/mods/submit>, sign in with GitHub, and submit
**Ranges**, **Big Skies** and **Horizon Wilds** one at a time (three entries; ids `ranges`, `big_skies`, `wilds`), each
with a name, one-line summary (up to 160 characters), licence MIT, categories (1 to 3), and a square PNG **icon**
(64 to 1024 px, 256 KiB or less) that must be in the repository. Screenshots are optional (up to 8, 1 MiB each).
A reviewer reads the repository and merges the listing; later releases are checked by machine.
- **Icons:** `skies/media/icon.png` exists. Ranges and Wilds have none yet: they need one each (your call what they
  show). Screenshots for Skies are in `skies/media/`.
- **One repo, three mods:** the registry reads one `.hnmod` per release for a repository-linked entry. The submission
  form may upload each file itself instead (what Horizon's `docs/api/mod-index.md` describes for new projects). If the form asks
  for a `repo` and the release holds all three files, it may not know which is which: then publish three releases
  (tags `ranges-v1.0.0`, `big-skies-v1.0.0`, `wilds-v1.0.0`) with one file each, instead of the single Hydrology
  release. The form will say; this is the one open point.
- A `horizon-registry.toml` at the repo root can carry the page text so the form needs less typing. It is not written
  yet.

**7. Tell people.** The release page is the link. A `.hpack` that installs all three at once (named Hydrology) is
possible later; no builder exists in this repo yet.

## If something is wrong after publishing

A published file never changes: fix it, bump the version (1.0.1), build, check and publish a new release. A bad
version can be taken down by a pull request to the registry's `revoked.toml`.
