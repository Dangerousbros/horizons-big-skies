"""Build and sign a Ranges release locally. Defaults to a read-only preview."""

import argparse
import hashlib
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

TOOLS = Path(__file__).resolve().parent
REPO = TOOLS.parents[1]
DIST = TOOLS.parent / "dist"
PACKAGE = "ranges.hnmod"
SIGNATURE = PACKAGE + ".minisig"
NOTES = """# Ranges {version}

{baseline}

## Changes

{changes}
"""


def version_number(value):
    component = r"(0|[1-9][0-9]*)"
    identifier = r"[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*"
    match = re.fullmatch(fr"{component}\.{component}\.{component}(?:-({identifier}))?(?:\+{identifier})?", value)
    if not match or any(part.isdecimal() and len(part) > 1 and part.startswith("0")
                        for part in (match[4] or "").split(".")):
        raise argparse.ArgumentTypeError("use a semantic version such as 0.2.0 or 0.2.0-rc.1")
    return value


def git(*args):
    return subprocess.run(["git", *args], cwd=REPO, check=True, capture_output=True, encoding="utf-8")


def notes(version):
    tags = git("tag", "--merged", "HEAD", "--list", "ranges-v*").stdout.splitlines()
    if tags:
        tag = git("describe", "--tags", "--abbrev=0", "--match", "ranges-v*", "HEAD").stdout.strip()
        baseline, revisions = f"Since `{tag}`.", f"{tag}..HEAD"
    else:
        baseline, revisions = "First release. Includes Ranges changes through HEAD.", "HEAD"
    changes = git("log", "--no-merges", "--format=- %s (%h)", revisions, "--", "ranges/").stdout.strip()
    return NOTES.format(version=version, baseline=baseline, changes=changes or "No Ranges commits in this range.")


def release(version, key, release_notes):
    minisign = shutil.which("minisign")
    if minisign is None:
        raise RuntimeError("minisign was not found on PATH")
    try:
        key = key.resolve(strict=True)
        valid_key = key.is_file()
    except OSError:
        valid_key = False
    if not valid_key:
        raise RuntimeError("the signing key is not an existing file")

    DIST.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".release-", dir=DIST) as temp:
        stage = Path(temp)
        package = stage / PACKAGE
        subprocess.run([sys.executable, TOOLS / "build_native.py", "--version", version, "--out", package],
                       cwd=REPO, check=True)
        result = subprocess.run([minisign, "-S", "-s", key, "-m", package, "-t", f"ranges {version}"],
                                cwd=REPO, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        if result.returncode or not (stage / SIGNATURE).is_file():
            raise RuntimeError("minisign did not produce a signature")
        sums = []
        for name in (PACKAGE, SIGNATURE):
            with (stage / name).open("rb") as f:
                sums.append(f"{hashlib.file_digest(f, 'sha256').hexdigest()}  {name}\n")
        (stage / "SHA256SUMS").write_text("".join(sums), encoding="utf-8", newline="\n")
        (stage / "RELEASE_NOTES.md").write_text(release_notes, encoding="utf-8", newline="\n")
        for name in (PACKAGE, SIGNATURE, "RELEASE_NOTES.md", "SHA256SUMS"):
            (stage / name).replace(DIST / name)
    print(f"Built and signed Ranges {version} in {DIST}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version", type=version_number)
    parser.add_argument("--key", required=True, type=Path, help="existing minisign secret key")
    parser.add_argument("--sign", action="store_true", help="build and sign the package in ranges/dist")
    args = parser.parse_args()
    try:
        release_notes = notes(args.version)
        if args.sign:
            release(args.version, args.key, release_notes)
        else:
            print(f"Dry run for Ranges {args.version}. Pass --sign to build and sign in {DIST}.")
            print(release_notes, end="")
    except (OSError, RuntimeError, subprocess.CalledProcessError) as exc:
        print(exc, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
