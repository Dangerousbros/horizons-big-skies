"""Measure a stationary Continents far-terrain fill in an isolated home."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

TOOLS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(TOOLS))
from ingame_check import running_clients, settings


def measure(game, ctl, resources, limit):
    if limit <= 0:
        raise ValueError("LOD fill timeout must be positive")
    if game.name.lower() != "horizon-client.exe":
        raise ValueError("use an executable named horizon-client.exe so the running-client check can detect it")
    if running_clients():
        raise RuntimeError("A Horizon client is already running")
    with tempfile.TemporaryDirectory(prefix="ranges-lod-") as location:
        home = Path(location)
        seed = 20261112
        settings(None, home, seed)
        endpoint = home / "control.json"
        env = dict(os.environ, WGPU_BACKEND="dx12", HORIZON_NO_AUDIO="1", HORIZON_HOME=location,
                   HORIZON_CONTROL=str(endpoint), XDG_DATA_HOME=location, XDG_CONFIG_HOME=location,
                   HORIZON_LAUNCHER_HOME=location, HORIZON_LAUNCHER_NO_SELF_UPDATE="1")
        env.pop("RANGES_NEW_WORLDS", None)
        args = [game, "--world", "cont", "--seed", str(seed), "--creative", "--resources", resources,
                "--game-dir", home, "--home", home, "--player-dir", home, "--control-socket", endpoint,
                "--render-distance", "8"]
        if running_clients():
            raise RuntimeError("A Horizon client started during setup")

        def query(command):
            r = subprocess.run([ctl, "--timeout", "5", command], cwd=home, env=env, capture_output=True,
                               encoding="utf-8", timeout=8, check=True)
            return json.loads(r.stdout)
        start = time.monotonic()
        first = None
        reached = {}
        with (home / "client.log").open("wb") as log, subprocess.Popen(
            args, env=env, cwd=home, stdout=log, stderr=subprocess.STDOUT
        ) as process:
            try:
                seen_target = None
                while process.poll() is None and time.monotonic() - start < limit:
                    try:
                        raw = query("status") if endpoint.exists() else {}
                        lod = raw.get("lod", {})
                        target, sampled = lod.get("target_tiles", 0), lod.get("sampled_target_tiles", 0)
                        if target:
                            if lod.get("effective_distance") != 1024 or lod.get("far_detail") != "full":
                                raise RuntimeError(f"expected Full far detail at distance 1024: {lod}")
                            now = time.monotonic()
                            first = first or now
                            if seen_target != target:
                                reached.clear()
                                seen_target = target
                            status = {"since_launch": round(now-start, 2), "since_target": round(now-first, 2),
                                      **lod, "render_distance": raw["render_distance"],
                                      "pending_chunks": raw["pending_chunks"]}
                            print(json.dumps(status), flush=True)
                            for pct in (50, 90, 95, 99, 100):
                                if sampled * 100 >= target * pct:
                                    reached.setdefault(pct, status["since_target"])
                            if sampled >= target and raw["pending_chunks"] == 0 and lod.get("active_tiles", 0):
                                return
                    except (subprocess.SubprocessError, ValueError):
                        pass
                    time.sleep(1.5)
                if process.poll() is not None:
                    raise RuntimeError(f"Horizon exited during the LOD fill ({process.returncode})")
                raise RuntimeError("LOD fill timed out; see the final progress record")
            finally:
                print(json.dumps({"milestones": reached, "target": seen_target}), flush=True)
                if process.poll() is None:
                    try:
                        query("quit")
                        process.wait(timeout=15)
                    except (subprocess.SubprocessError, ValueError):
                        process.terminate()
                        process.wait(timeout=15)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("game", type=Path)
    parser.add_argument("ctl", type=Path)
    parser.add_argument("resources", type=Path, help="prepared, read-only Horizon resource directory")
    parser.add_argument("--limit", type=float, default=240)
    args = parser.parse_args()
    measure(args.game.resolve(), args.ctl.resolve(), args.resources.resolve(), args.limit)

if __name__ == "__main__":
    main()
