#!/usr/bin/env python3
"""Build, capture deterministic views, and produce reviewable videos/contact sheets."""
import argparse
import datetime
import json
import hashlib
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]

def run(args, **kwargs):
    return subprocess.run([str(a) for a in args], check=True, cwd=ROOT, **kwargs)

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--output", type=Path, default=ROOT / "captures" / datetime.datetime.now().strftime("%Y%m%d-%H%M%S"))
    p.add_argument("--view", choices=["all", "meadow", "grove", "vista", "woodland"], default="all")
    p.add_argument("--wind-preset", choices=["calm", "cinematic", "strong"], default=None)
    p.add_argument("--weather", choices=["clear", "cloudy", "foggy", "rain"], default="clear")
    p.add_argument("--weather-transition-to", choices=["clear", "cloudy", "foggy", "rain"])
    p.add_argument("--weather-cycle", action="store_true")
    p.add_argument("--cloud-quality", choices=["half", "quarter"], default="half")
    p.add_argument("--duration", type=float, default=8)
    p.add_argument("--capture-fps", type=int, default=30)
    p.add_argument("--no-build", action="store_true")
    p.add_argument("--time-of-day", type=float, default=15.)
    p.add_argument("--day-length", type=float, default=1440.)
    p.add_argument("--time-cycle", action="store_true")
    p.add_argument("--camera-travel", action="store_true")
    p.add_argument("--live-lighting-noise", action="store_true")
    p.add_argument("--review-matrix", action="store_true", help="64 stills: four views × four times × four weather states")
    p.add_argument("--look", choices=["baseline", "ethereal"], default="ethereal")
    p.add_argument("--exposure-ev100", type=float)
    p.add_argument("--lighting-profile", type=Path)
    a = p.parse_args()
    if not 0 < a.duration <= 120 or a.capture_fps not in (1, 2, 3, 4, 5, 6, 10, 12, 15, 20, 30, 60):
        p.error("duration must be (0,120]; fps must divide 60")
    if not shutil.which("ffmpeg"):
        p.error("ffmpeg is required for videos and contact sheets")
    output = a.output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    if not a.no_build:
        run(["cargo", "build", "--release", "--offline"])
    metadata = dict(vars(a), output=str(output), width=1920, height=1080, simulation_hz=60)
    metadata["binary_sha256"] = hashlib.sha256((ROOT / "target/release/tsushima").read_bytes()).hexdigest()
    metadata["revision"] = run(["git", "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
    metadata["worktree"] = run(["git", "status", "--short"], capture_output=True, text=True).stdout
    metadata["sources"] = {
        str(path.relative_to(ROOT)): hashlib.sha256(path.read_bytes()).hexdigest()
        for folder in ("src", "assets/shaders")
        for path in sorted((ROOT / folder).glob("*")) if path.is_file()
    }
    (output / "source.diff").write_text(run(["git", "diff"], capture_output=True, text=True).stdout)
    (output / "metadata.json").write_text(json.dumps(metadata, indent=2))
    for view in (["matrix"] if a.review_matrix else (["meadow", "grove", "vista", "woodland"] if a.view == "all" else [a.view])):
        frames = output / view
        frames.mkdir()
        weather_args = ["--weather", a.weather, "--cloud-quality", a.cloud_quality, "--time-of-day", str(a.time_of_day), "--day-length", str(a.day_length)]
        weather_args += ["--look", a.look]
        if a.lighting_profile:
            weather_args += ["--lighting-profile", str(a.lighting_profile.resolve())]
        if a.review_matrix:
            weather_args += ["--review-matrix"]
        if a.exposure_ev100 is not None:
            weather_args += ["--exposure-ev100", str(a.exposure_ev100)]
        if a.live_lighting_noise:
            weather_args += ["--live-lighting-noise"]
        if a.camera_travel:
            weather_args += ["--camera-travel"]
        if a.time_cycle:
            weather_args += ["--time-cycle"]
        if a.wind_preset:
            weather_args += ["--wind-preset", a.wind_preset]
        if a.weather_transition_to:
            weather_args += ["--weather-transition-to", a.weather_transition_to]
        if a.weather_cycle:
            weather_args += ["--weather-cycle"]
        with (output / f"{view}.log").open("w") as log:
            run([ROOT / "target/release/tsushima", "--visual-test", "--view", "meadow" if a.review_matrix else view,
                 *weather_args, "--output", frames,
                 "--duration", a.duration, "--capture-fps", a.capture_fps],
                stdout=log, stderr=subprocess.STDOUT, timeout=1800 if a.review_matrix else max(240, a.duration * a.capture_fps * 3))
        log_text = (output / f"{view}.log").read_text()
        if "VISUAL complete:" not in log_text or " ERROR " in log_text:
            raise RuntimeError(f"renderer validation failed: inspect {view}.log")
        count = 64 if a.review_matrix else max(1, int(a.duration * a.capture_fps + .5))
        if any(not (frames / f"{i:06}.png").is_file() for i in range(count)):
            raise RuntimeError(f"incomplete capture: inspect {output / (view + '.log')}")
        # These outdoor review cases retain visible sky even at midnight. Catch
        # pipeline/resource regressions that otherwise produce valid black PNGs.
        black_check = run(["ffmpeg", "-v", "info", "-i", frames / "%06d.png",
                           "-vf", "format=gray,blackframe=amount=100:threshold=1",
                           "-f", "null", "-"], capture_output=True, text=True)
        if "pblack:100" in black_check.stderr:
            raise RuntimeError(f"fully black review frame: inspect {frames}")
        run(["ffmpeg", "-v", "error", "-framerate", a.capture_fps, "-i", frames / "%06d.png",
             "-c:v", "libx264", "-crf", "18", "-pix_fmt", "yuv420p", output / f"{view}.mp4"])
        if a.review_matrix:
            run(["ffmpeg", "-v", "error", "-i", frames / "%06d.png", "-vf",
                 "scale=384:216,tile=4x4", "-frames:v", "4", output / "view-%02d.png"])
        stride = max(1, count // 6)
        run(["ffmpeg", "-v", "error", "-i", frames / "%06d.png", "-vf",
             f"select=not(mod(n\\,{stride})),scale=640:-1,tile=3x2", "-frames:v", "1",
             output / f"{view}-contact.png"])
        print(f"Captured {view}: {output / (view + '.mp4')}", flush=True)
    print(output)

if __name__ == "__main__":
    try:
        main()
    except (subprocess.SubprocessError, OSError, RuntimeError) as error:
        print(f"Capture failed: {error}", file=sys.stderr)
        sys.exit(1)
