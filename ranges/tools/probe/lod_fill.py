"""Measure Continents far-terrain fill at spawn or during a controlled flight in an isolated home."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import math
import os
from pathlib import Path
import subprocess
import sys
from statistics import mean
import tempfile
import time

TOOLS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(TOOLS))
from ingame_check import running_clients, settings


def measure(game, ctl, resources, limit, route=None, far_detail="full"):
    if not math.isfinite(limit) or limit <= 0:
        raise ValueError("LOD fill timeout must be positive")
    if route:
        if not all(math.isfinite(v) and abs(v) <= 29_999_000 for v in route[:6]):
            raise ValueError("flight coordinates must be finite and within the world border")
        if not 2 <= route[6] <= 120:
            raise ValueError("flight duration must be between 2 and 120 seconds")
    if game.name.lower() != "horizon-client.exe":
        raise ValueError("use an executable named horizon-client.exe so the running-client check can detect it")
    if running_clients():
        raise RuntimeError("A Horizon client is already running")
    with tempfile.TemporaryDirectory(prefix="ranges-lod-") as location:
        home = Path(location)
        seed = 20261112
        settings(None, home, seed)
        with (home / "horizon-graphics.txt").open("a", encoding="utf-8") as graphics:
            graphics.write(f"farDetail:{far_detail}\n")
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

        def query(*command, timeout=8):
            result = subprocess.run([ctl, "--timeout", str(timeout - 3), *map(str, command)],
                                    cwd=home, env=env, capture_output=True,
                                    encoding="utf-8", timeout=timeout, check=True)
            return json.loads(result.stdout)
        start = time.monotonic()
        first = None
        reached = {}
        with (home / "client.log").open("wb") as log, subprocess.Popen(
            args, env=env, cwd=home, stdout=log, stderr=subprocess.STDOUT
        ) as process:
            if route:
                try:
                    return flight(query, process, endpoint, start + limit, route, far_detail)
                finally:
                    close_game(query, process)
            try:
                seen_target = None
                while process.poll() is None and time.monotonic() - start < limit:
                    try:
                        raw = query("status") if endpoint.exists() else {}
                        lod = raw.get("lod", {})
                        target, sampled = lod.get("target_tiles", 0), lod.get("sampled_target_tiles", 0)
                        if target:
                            check_lod(lod, far_detail)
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
                close_game(query, process)


def close_game(query, process):
    if process.poll() is not None:
        return
    try:
        query("quit")
        process.wait(timeout=15)
    except (subprocess.SubprocessError, ValueError):
        process.terminate()
        process.wait(timeout=15)


def check_lod(lod, far_detail):
    if lod.get("effective_distance") != 1024 or lod.get("far_detail") != far_detail:
        raise RuntimeError(f"expected {far_detail} far detail at distance 1024: {lod}")


def flight(query, process, endpoint, deadline, route, far_detail):
    def poll():
        if process.poll() is not None:
            raise RuntimeError(f"Horizon exited during the flight benchmark ({process.returncode})")
        if time.monotonic() >= deadline:
            raise RuntimeError("flight benchmark deadline exceeded")
        try:
            raw = query("status") if endpoint.exists() else {}
        except (subprocess.SubprocessError, ValueError):
            return {}
        lod = raw.get("lod", {})
        if lod.get("target_tiles"):
            check_lod(lod, far_detail)
            return {**lod, "pending_chunks": raw["pending_chunks"]}
        return {}

    def complete(status):
        return (status and status["sampled_target_tiles"] >= status["target_tiles"]
                and status["pending_chunks"] == 0)

    while not complete(poll()):
        time.sleep(0.5)
    query("command", "gamemode spectator")
    endpoint_xyz = route[3:6]
    start = time.monotonic()
    coverage = []
    with ThreadPoolExecutor(max_workers=1) as pool:
        result = pool.submit(query, "fly", *route, 10, "raw", timeout=int(route[6]) + 20)
        while not result.done():
            status = poll()
            if status and not result.done():
                coverage.append(status["sampled_target_tiles"] / status["target_tiles"])
                print(json.dumps({"phase": "flight", "seconds": time.monotonic() - start, **status}), flush=True)
            time.sleep(0.5)
        stats = result.result()
    end = time.monotonic()
    milestones = {}
    while True:
        status = poll()
        if status:
            elapsed = time.monotonic() - end
            for pct in (50, 90, 99, 100):
                if status["sampled_target_tiles"] * 100 >= status["target_tiles"] * pct:
                    milestones.setdefault(pct, elapsed)
            if complete(status):
                break
        time.sleep(0.5)
    recovered = time.monotonic()
    player = query("state").get("player") or {}
    xyz = player.get("position", [])
    if len(xyz) != 3 or any(abs(a - b) > 1 for a, b in zip(xyz, endpoint_xyz)):
        raise RuntimeError(f"flight did not finish at {endpoint_xyz}: {xyz}")
    frames = len(stats.pop("frame_ms", []))
    stats.pop("cpu_ms", None)
    stats.pop("gpu_ms", None)
    if not coverage:
        raise RuntimeError("no LOD coverage was observed during the flight")
    print(json.dumps({"flight": stats, "frames": frames, "observations": len(coverage),
                      "min_coverage": min(coverage), "mean_coverage": mean(coverage),
                      "flight_seconds": end - start, "recovery_seconds": recovered - end,
                      "recovery_milestones": milestones, "final_position": xyz}), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("game", type=Path)
    parser.add_argument("ctl", type=Path)
    parser.add_argument("resources", type=Path, help="prepared, read-only Horizon resource directory")
    parser.add_argument("--limit", type=float, default=240)
    parser.add_argument("--flight", nargs=7, type=float, metavar="N",
                        help="fly X1 Y1 Z1 X2 Y2 Z2 SECONDS after the spawn view fills")
    parser.add_argument("--far-detail", choices=("full", "reduced"), default="full")
    args = parser.parse_args()
    measure(args.game.resolve(), args.ctl.resolve(), args.resources.resolve(),
            args.limit, args.flight, args.far_detail)

if __name__ == "__main__":
    main()
