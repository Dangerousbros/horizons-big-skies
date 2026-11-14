"""Capture a Ranges tour from a throwaway Horizon world and compare heights with the preview."""

import argparse
import contextlib
import ctypes
from ctypes import wintypes
import json
import math
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time

from world_gen_settings import world_gen_settings

RANGES = Path(__file__).resolve().parents[1]
LOG_ERRORS = re.compile(r"panic|\bERROR\b|unknown density|missing noise", re.IGNORECASE)
NON_TERRAIN = {"air", "water", "lava", "bubble_column", "snow", "short_grass", "tall_grass", "seagrass",
               "tall_seagrass", "fern", "large_fern", "kelp", "kelp_plant", "vine", "lily_pad", "dead_bush"}
NON_TERRAIN_SUFFIXES = ("_leaves", "_log", "_wood", "_sapling", "_flower", "_mushroom", "_coral", "_coral_fan")
HEIGHT_OFFSETS = ((0, 0), (16, 0), (0, 16))


def run(*args, env=None, cwd=None, timeout=30):
    result = subprocess.run(args, env=env, cwd=cwd, capture_output=True, encoding="utf-8", errors="replace",
                            timeout=timeout)
    if result.returncode:
        label = args[3] if args[1] == "--timeout" else args[1]
        raise RuntimeError(f"{Path(args[0]).name} {label}: {result.stdout.strip() or result.stderr.strip()}")
    return result.stdout.strip()


class ProcessEntry(ctypes.Structure):
    _fields_ = [
        ("dwSize", wintypes.DWORD), ("cntUsage", wintypes.DWORD), ("th32ProcessID", wintypes.DWORD),
        ("th32DefaultHeapID", ctypes.c_size_t), ("th32ModuleID", wintypes.DWORD),
        ("cntThreads", wintypes.DWORD), ("th32ParentProcessID", wintypes.DWORD),
        ("pcPriClassBase", wintypes.LONG), ("dwFlags", wintypes.DWORD), ("szExeFile", wintypes.WCHAR * 260),
    ]


def running_clients():
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.CreateToolhelp32Snapshot.argtypes = (wintypes.DWORD, wintypes.DWORD)
    kernel.CreateToolhelp32Snapshot.restype = wintypes.HANDLE
    kernel.Process32FirstW.argtypes = (wintypes.HANDLE, ctypes.POINTER(ProcessEntry))
    kernel.Process32NextW.argtypes = kernel.Process32FirstW.argtypes
    kernel.CloseHandle.argtypes = (wintypes.HANDLE,)
    snapshot = kernel.CreateToolhelp32Snapshot(2, 0)  # TH32CS_SNAPPROCESS
    if snapshot == ctypes.c_void_p(-1).value:
        raise ctypes.WinError(ctypes.get_last_error())
    entry = ProcessEntry(dwSize=ctypes.sizeof(ProcessEntry))
    try:
        if not kernel.Process32FirstW(snapshot, ctypes.byref(entry)):
            raise ctypes.WinError(ctypes.get_last_error())
        clients = set()
        while True:
            if entry.szExeFile.lower() == "horizon-client.exe":
                clients.add(entry.th32ProcessID)
            if not kernel.Process32NextW(snapshot, ctypes.byref(entry)):
                if ctypes.get_last_error() != 18:  # ERROR_NO_MORE_FILES
                    raise ctypes.WinError(ctypes.get_last_error())
                return clients
    finally:
        kernel.CloseHandle(snapshot)


@contextlib.contextmanager
def game_process(pid):
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.OpenProcess.argtypes = (wintypes.DWORD, wintypes.BOOL, wintypes.DWORD)
    kernel.OpenProcess.restype = wintypes.HANDLE
    kernel.WaitForSingleObject.argtypes = (wintypes.HANDLE, wintypes.DWORD)
    kernel.WaitForSingleObject.restype = wintypes.DWORD
    kernel.CloseHandle.argtypes = (wintypes.HANDLE,)
    handle = kernel.OpenProcess(0x100000, False, pid)  # SYNCHRONIZE
    if not handle:
        raise ctypes.WinError(ctypes.get_last_error())
    try:
        yield lambda seconds: kernel.WaitForSingleObject(handle, seconds * 1000) == 0
    finally:
        kernel.CloseHandle(handle)


def settings(source, home, seed):
    graphics = home / "horizon-graphics.txt"
    if source is not None:
        for name in ("options.txt", "horizon-graphics.txt"):
            shutil.copyfile(source / name, home / name)
    overrides = {"lodDistance": "1024", "farTerrain": "smooth"}
    lines = graphics.read_text(encoding="utf-8-sig").splitlines() if graphics.exists() else []
    lines = [line for line in lines if line.partition(":")[0].strip() not in overrides]
    lines.extend(f"{key}:{value}" for key, value in overrides.items())
    graphics.write_text("\n".join(lines) + "\n", encoding="utf-8")
    data = home / "saves" / "cont" / "data" / "minecraft"
    data.mkdir(parents=True)
    (data / "world_gen_settings.dat").write_bytes(world_gen_settings(seed, "ranges:continents"))


def load_tour(path, landforms=False):
    tour = json.loads(path.read_text(encoding="utf-8"))
    seed = tour["seed"]
    if type(seed) is not int or not -(2**63) <= seed < 2**63 or not tour["spots"]:
        raise ValueError("tour requires a 64-bit integer seed and at least one spot")
    for spot in tour["spots"]:
        if not re.fullmatch(r"[a-z_]+", spot["kind"]):
            raise ValueError("tour spot kind must contain lower-case letters or underscores")
        for key in ("x", "z"):
            if type(spot["target"][key]) is not int:
                raise ValueError(f"tour target {key} must be an integer")
        if landforms:
            direction = spot["direction"]
            if len(direction) != 2 or not all(isinstance(v, (int, float)) and math.isfinite(v) for v in direction):
                raise ValueError("landform direction must be a finite X/Z pair")
            if math.hypot(*direction) == 0 or not math.isfinite(spot["target"]["y"]):
                raise ValueError("landform needs a nonzero direction and a finite target height")
            continue
        for key in ("x", "y", "z", "yaw", "pitch"):
            val = spot["camera"][key]
            if type(val) not in (int, float) or not math.isfinite(val):
                raise ValueError(f"tour camera {key} must be finite")
    return seed, tour["spots"]


def check_height(ctl, x, z, expected):
    # The bulk query also returns an empty list for unloaded chunks.
    if ctl("block", x, -64, z)["loaded"] is False:
        return {"x": x, "z": z, "preview_ground": expected, "top_solid": None, "delta": None,
                "outside_tolerance": True, "chunk_loaded": False}
    blocks = ctl("blocks", x, -64, z, x, 319, z)["blocks"]
    heights = []
    for _, y, _, state in blocks:
        name = state.split("[", 1)[0].removeprefix("minecraft:")
        if name not in NON_TERRAIN and not name.endswith(NON_TERRAIN_SUFFIXES):
            heights.append(y)
    top = max(heights, default=None)
    delta = None if top is None else round(top - expected, 1)
    return {"x": x, "z": z, "preview_ground": expected, "top_solid": top, "delta": delta,
            "outside_tolerance": delta is None or abs(delta) > 8, "chunk_loaded": True}


def sample_heights(preview, seed, points):
    # Overlapping tour stops can request the same column. Ask for each column once so duplicates in the reply
    # are detectable instead of silently overwriting an earlier height.
    requested = dict.fromkeys(points)
    output = run(preview, "col", str(seed), "--surface", *(str(coord) for point in requested for coord in point),
                 timeout=90)
    heights = {}
    for line in output.splitlines():
        try:
            x, z, label, value, *_ = line.split()
            point = int(x), int(z)
            height = float(value)
        except ValueError as exc:
            raise RuntimeError(f"malformed preview column: {line}") from exc
        if label != "ground" or not math.isfinite(height):
            raise RuntimeError(f"invalid preview ground: {line}")
        if point not in requested:
            raise RuntimeError(f"unexpected preview column: {point}")
        if point in heights:
            raise RuntimeError(f"duplicate preview column: {point}")
        heights[point] = height
    if heights.keys() != requested.keys():
        raise RuntimeError(f"preview omitted {len(requested) - len(heights)} requested columns")
    return heights


def preview_heights(preview, seed, spots):
    points = [(spot["target"]["x"] + dx, spot["target"]["z"] + dz)
              for spot in spots for dx, dz in HEIGHT_OFFSETS]
    return sample_heights(preview, seed, points)


def shot_pose(target, direction, distance, ground, minimum_y=-math.inf):
    """Direction points from the target towards the camera, in world X/Z."""
    tx, ty, tz = target
    dx, dz = direction
    length = math.hypot(dx, dz)
    if not all(map(math.isfinite, (*target, length, distance, ground))) or length == 0 or distance <= 0:
        raise ValueError("shot needs a finite target, ground, nonzero direction and positive distance")
    x, z = tx + dx / length * distance, tz + dz / length * distance
    y = max(ground + 18, ty + 8, minimum_y)
    yaw = math.degrees(math.atan2(x - tx, tz - z))
    pitch = math.degrees(math.atan2(y + 1.62 - ty, distance))
    return (x, y, z), (yaw, pitch)


def move_camera(ctl, position, rotation, settle=0, *, wait_ready=True):
    for attempt in range(2):
        # Integrated commands move the server player. Direct ctl tp only moves the client copy.
        reply = ctl("command", "tp @s " + " ".join(f"{value:.6f}" for value in (*position, *rotation)))
        if wait_ready:
            ctl("wait-ready", 180, timeout=190)
        if settle:
            time.sleep(settle)
        state = ctl("state")
        player = state.get("player") or {}
        actual = player.get("position", [])
        if len(actual) == 3 and math.dist(actual, position) <= 0.25:
            if (abs(math.remainder(player["yaw"] - rotation[0], 360)) <= 0.25
                    and abs(player["pitch"] - rotation[1]) <= 0.25):
                return {"position": actual, "yaw": player["yaw"], "pitch": player["pitch"]}
    feedback = reply.get("chat", [])
    raise RuntimeError(f"camera position or rotation did not settle at {position}: {actual}. Command feedback: {feedback}")


def shot(ctl, preview, seed, target, direction, distance, image, settle=0, minimum_y=-math.inf):
    # Use the same integer column as the preview and the block coordinate under the spectator.
    position, _ = shot_pose(target, direction, distance, target[1])
    column = math.floor(position[0]), math.floor(position[2])
    ground = sample_heights(preview, seed, [column])[column]
    position, rotation = shot_pose(target, direction, distance, ground, minimum_y)
    return capture_pose(ctl, position, rotation, image, settle)


def prepare_camera(ctl):
    deadline = time.monotonic() + 120
    while True:
        try:
            ctl("options-get", "pauseOnLostFocus", timeout=10)
            break
        except (RuntimeError, subprocess.TimeoutExpired):
            if time.monotonic() >= deadline:
                raise
            time.sleep(1)
    ctl("options-set", "pauseOnLostFocus", "false")
    ctl("wait-ready", 180, timeout=190)
    for command in ("time set 5000", "gamerule minecraft:advance_time false", "weather clear",
                    "gamerule minecraft:advance_weather false"):
        ctl("command", command)
    ctl("key", "f1", "tap")
    ctl("command", "gamemode spectator")


def capture_pose(ctl, position, rotation, image, settle):
    move_camera(ctl, position, rotation, settle)
    pose = move_camera(ctl, position, rotation, 1.0, wait_ready=False)
    ctl("screenshot", image, timeout=60)
    if not image.is_file() or image.stat().st_size == 0:
        raise RuntimeError(f"game did not write screenshot {image.name}")
    return pose


def visit_landforms(ctl, preview, seed, spots, out, settle, results):
    # Probe the intended viewing ray. The foot should be clear of the feature, and the aerial seat should
    # still be at exactly 30 degrees if steep foreground forces it farther out.
    distances = (12, 18, 26, 36, 48, 64, 80, 100, 120, 150, 190, 230)
    ranges = {"mesa": 48, "fin": 18, "inselberg": 48, "kopje": 12, "cirque": 80, "sea_arch": 36, "desert_arch": 36}

    def ray(spot):
        x, z = spot["target"]["x"], spot["target"]["z"]
        dx, dz = spot["direction"]
        length = math.hypot(dx, dz)
        return [(x + d * dx / length, z + d * dz / length) for d in distances]

    rays = [ray(spot) for spot in spots]
    heights = sample_heights(preview, seed, [(math.floor(x), math.floor(z)) for points in rays for x, z in points])
    for i, (spot, points) in enumerate(zip(spots, rays), 1):
        target = spot["target"]
        y = target["y"]
        kind = spot["kind"]
        trace = [(d, x, z, heights[math.floor(x), math.floor(z)]) for d, (x, z) in zip(distances, points)]
        feet = [p for p in trace if p[0] >= ranges.get(kind, 36)]
        foot = next((p for p in feet if p[3] < y - 2), feet[0])
        aerial = next((p for p in trace if p[0] >= max(64, foot[0])
                       and y + p[0] * math.tan(math.pi / 6) - 1.62 >= p[3] + 8), None)
        if aerial is None:
            raise RuntimeError(f"no clear aerial pose for {kind} at {target}")

        def aim(x, feet_y, z, distance):
            yaw = math.degrees(math.atan2(x - target["x"], target["z"] - z))
            pitch = math.degrees(math.atan2(feet_y + 1.62 - y, distance))
            return yaw, pitch

        # Enter the area from above, so the chunks used to verify the foot position have loaded.
        samples = []
        for label, point in (("above", aerial), ("foot", foot)):
            distance, x, z, ground = point
            if label == "foot":
                # The map is only a guide. Density interpolation and the ocean can raise the actual surface.
                bx, bz = math.floor(x), math.floor(z)
                surface = check_height(ctl, bx, bz, ground)
                if surface["top_solid"] is None:
                    raise RuntimeError(f"foot column is not loaded at {bx} {bz}")
                feet_y = max(surface["top_solid"] + 1.1, 63.1 if kind == "sea_arch" else -64.0)
            else:
                feet_y = y + distance * math.tan(math.pi / 6) - 1.62
            yaw, pitch = aim(x, feet_y, z, distance)
            name = f"{i:02d}-{kind}-{label}.png"
            pose = capture_pose(ctl, (x, feet_y, z), (yaw, pitch), out / name, settle)
            print(f"Captured {name} at pitch {pitch:.1f}", flush=True)
            samples.append({"image": name, "position": [x, feet_y, z], "rotation": [yaw, pitch],
                            "pose_before_shot": pose})
        results.append({"kind": kind, "target": target, "shots": samples, "heights": []})


def visit(ctl, preview, seed, spots, heights, out, settle, results):
    for i, spot in enumerate(spots, 1):
        camera, target = spot["camera"], spot["target"]
        name = f"{i:02d}-{spot['kind']}"
        print(f"Visiting {name} at {target['x']} {target['z']}", flush=True)
        dx, dz = camera["x"] - target["x"], camera["z"] - target["z"]
        image = out / f"{name}.png"
        y = target.get("y", heights[target["x"], target["z"]])
        pose = shot(ctl, preview, seed, (target["x"], y, target["z"]), (dx, dz), math.hypot(dx, dz), image,
             settle, minimum_y=camera["y"])
        samples = []
        for dx, dz in HEIGHT_OFFSETS:
            x, z = target["x"] + dx, target["z"] + dz
            sample = check_height(ctl, x, z, heights[x, z])
            samples.append(sample)
            if sample["outside_tolerance"]:
                if sample["chunk_loaded"]:
                    print(f"  {x} {z}: game {sample['top_solid']}, preview {sample['preview_ground']}", flush=True)
                else:
                    print(f"  {x} {z}: chunk is not loaded", flush=True)
        results.append({"kind": spot["kind"], "screenshot": image.name, "pose_before_shot": pose,
                        "heights": samples})


def check(args, seed, spots, source, home):
    if running_clients():
        raise RuntimeError("horizon-client is already running. Close it before starting the check.")
    heights = {} if args.landforms else preview_heights(args.preview, seed, spots)
    resources = Path(run(sys.executable, RANGES / "make_world.py", "--print-resources"))
    if not resources.is_dir():
        raise RuntimeError(f"prepared resource directory does not exist: {resources}")
    if args.out.is_relative_to(home):
        raise ValueError("screenshot output must be outside the throwaway home")
    args.out.mkdir(parents=True, exist_ok=True)
    if (args.out / "report.json").exists() or any(args.out.glob("[0-9][0-9]-*.png")):
        raise RuntimeError("output folder already contains results from a tour")
    if running_clients():
        raise RuntimeError("horizon-client started while the check was preparing")
    home.mkdir()
    env = dict(os.environ, HORIZON_HOME=str(home), HORIZON_CONTROL=str(home / "control.json"))
    env.pop("RANGES_NEW_WORLDS", None)

    def ctl(*command, timeout=30):
        output = run(args.ctl, "--timeout", str(timeout - 2), *(str(arg) for arg in command),
                     env=env, cwd=home, timeout=timeout)
        return json.loads(output)

    report = {"seed": seed, "spots": [], "log_matches": []}
    launch_attempted = False
    process = None
    launch_log = None
    exited = False
    try:
        settings(None if args.landforms else source, home, seed)
        launch_attempted = True
        if args.landforms:
            # Launch the already-built client in this isolated home and keep its process handle for cleanup.
            launch_log = (home / "control.log").open("wb")
            env.update(WGPU_BACKEND="dx12", HORIZON_NO_AUDIO="1")
            process = subprocess.Popen([args.game, "--world", "cont", "--seed", str(seed), "--creative",
                                        "--resources", resources, "--game-dir", home, "--home", home,
                                        "--player-dir", home, "--control-socket", env["HORIZON_CONTROL"],
                                        "--render-distance", "12"],
                                       env=env, cwd=home, stdout=launch_log, stderr=subprocess.STDOUT)
            pid = process.pid
        else:
            info = ctl("launch", "--world", "cont", "--seed", seed, "--creative", "--game", args.game,
                       "--resources", resources, "--game-dir", home, "--home", home, "--player-dir", home, timeout=315)
            pid = info["pid"]
        with game_process(pid) as wait_for_exit:
            try:
                prepare_camera(ctl)
                if args.landforms:
                    visit_landforms(ctl, args.preview, seed, spots, args.out, args.settle, report["spots"])
                else:
                    visit(ctl, args.preview, seed, spots, heights, args.out, args.settle, report["spots"])
            finally:
                try:
                    ctl("quit")
                finally:
                    exited = wait_for_exit(30)
    except (OSError, RuntimeError, ValueError, subprocess.TimeoutExpired) as exc:
        report["error"] = str(exc)
        raise
    finally:
        if process is not None and process.poll() is None:
            process.terminate()
            process.wait(timeout=20)
            exited = True
        if launch_log is not None:
            launch_log.close()
        try:
            logs = ""
            if (home / "logs" / "latest.log").is_file():
                logs = run(args.ctl, "logs", "--lines", "100000", env=env, cwd=home)
            launcher_log = home / "control.log"
            if launcher_log.is_file():
                logs += "\n" + launcher_log.read_text(encoding="utf-8", errors="replace")
            report["log_matches"] = list(dict.fromkeys(line for line in logs.splitlines() if LOG_ERRORS.search(line)))
        except (OSError, RuntimeError, ValueError, subprocess.TimeoutExpired) as exc:
            report["log_error"] = str(exc)
        try:
            if launch_attempted and not exited and (home / "control.json").exists():
                with contextlib.suppress(OSError, RuntimeError, ValueError, subprocess.TimeoutExpired):
                    ctl("quit", timeout=10)
            if not launch_attempted or exited or not running_clients():
                # This exact, newly created path belongs to this invocation.
                shutil.rmtree(home)
            else:
                report["cleanup_error"] = f"Horizon is still running; retained {home}"
                print(report["cleanup_error"], file=sys.stderr)
        finally:
            (args.out / "report.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"Wrote {args.out / 'report.json'} with {len(report['log_matches'])} matching log lines", flush=True)
    terrain_errors = [line for line in report["log_matches"]
                      if not (args.landforms and "Failed to request Minecraft Services public key" in line)]
    return int(bool(report.get("cleanup_error") or report.get("log_error") or terrain_errors or any(
        sample["outside_tolerance"] for spot in report["spots"] for sample in spot["heights"])))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tour", type=Path)
    parser.add_argument("out", type=lambda path: Path(path).resolve())
    parser.add_argument("--game", required=True, type=lambda path: Path(path).resolve())
    parser.add_argument("--preview", required=True, type=lambda path: Path(path).resolve())
    parser.add_argument("--ctl", type=lambda path: Path(path).resolve(),
                        help="defaults to horizon-ctl.exe alongside --game")
    parser.add_argument("--landforms", action="store_true", help="capture foot and 30-degree shots from a site list")
    parser.add_argument("--settle", type=float, default=30.0, help="seconds to settle after each wait-ready")
    args = parser.parse_args()
    if os.name != "nt":
        parser.error("the Horizon check is for Windows")
    if not math.isfinite(args.settle) or args.settle < 0:
        parser.error("--settle must be a finite non-negative number")
    args.ctl = args.ctl or args.game.with_name("horizon-ctl.exe")
    try:
        seed, spots = load_tour(args.tour, args.landforms)
        for executable in (args.ctl, args.game, args.preview):
            if not executable.is_file():
                raise FileNotFoundError(executable)
        source = Path(os.environ["APPDATA"]) / "horizon"
        temp = Path(tempfile.gettempdir()).resolve()
        return check(args, seed, spots, source, temp / "ranges-check")
    except (OSError, RuntimeError, ValueError, TypeError, KeyError, subprocess.TimeoutExpired) as exc:
        print(exc, file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
