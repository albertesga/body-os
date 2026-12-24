"""Animate Body OS' own clips (`data/exercises/media/<id>/clip.mp4`): the line mannequin of
`figures.py` going through the key positions of `motions.py`, with the name of each phase.

    python3 scripts/exercise-media/animate.py                      # every clip + catalog credit
    python3 scripts/exercise-media/animate.py --only box-jump --out /tmp/x --sheet

`--sheet` writes a contact sheet per exercise instead of a video, to review the movement.
Requires Pillow (with WOFF2 support) and ffmpeg.

Between two key positions the hips travel in a straight line and every bone turns by the
shortest way. A foot or hand given as a point in both positions stays put, so planted feet do
not slide. The easing of each step gives the rhythm: `up` slows down like a body in the air,
`down` speeds up like a falling one.
"""

from __future__ import annotations

import argparse
import json
import math
import subprocess
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

import figures as f
from motions import MOTIONS

ROOT = f.HERE.parents[1]
FONT = ROOT / "src/app/fonts/archivo.woff2"
CATALOG = ROOT / "data/exercises/catalog.json"
W, H, FPS = 960, 540, 25
SS = 2  # supersampling
TOP, PAD = 84, 22  # room for the phase name, and margin
FADE = 0.32
BG, INK = (0xFF, 0x7A, 0x1A), (0x11, 0x11, 0x11)  # the plyometrics zone (src/shared/zones.ts)
MAX_BYTES = 300 * 1024
CREDIT = {
    "creator": "Body OS",
    "source_name": "Body OS",
    "source_url": "https://github.com/albertesga/body-os/blob/main/scripts/exercise-media/motions.py",
    "license": "CC BY-SA 4.0",
    "license_url": "https://creativecommons.org/licenses/by-sa/4.0/",
    "changes": "Ninguno: animación original del proyecto.",
}

EASE = {
    "s": lambda u: u * u * (3 - 2 * u),
    "lin": lambda u: u,
    "up": lambda u: 1 - (1 - u) ** 2,
    "down": lambda u: u * u,
}


def mix(a, b, u: float):
    return tuple(x + (y - x) * u for x, y in zip(a, b))


def slerp(a, b, u: float):
    d = max(-1.0, min(1.0, f.dot(a, b)))
    w = math.acos(d)
    if w < 1e-4:
        return a
    if math.pi - w < 1e-2:  # opposite: go round by the front
        return slerp(a, (1, 0, 0), u * 2) if u < 0.5 else slerp((1, 0, 0), b, u * 2 - 1)
    return f.unit(f.add(tuple(x * math.sin((1 - u) * w) for x in a), b, math.sin(u * w)))


def is_point(spec) -> bool:
    return not isinstance(spec, str) and not isinstance(spec[0], (str, tuple))


def resolve(pose: dict) -> dict:
    """Every joint direction of a position, as vectors, plus the points it was given."""
    d = f.direction
    torso = d(pose.get("torso", "u"))
    hips = d(pose.get("hips", "l"))
    shoulders = d(pose.get("shoulders", pose.get("hips", "l")))
    front = f.unit(f.cross(shoulders, torso))
    out = {
        "hip": pose["hip"], "torso": torso, "waist": d(pose.get("waist", pose.get("torso", "u"))),
        "head": d(pose.get("head", pose.get("torso", "u"))), "hips": hips, "shoulders": shoulders,
        "face": d(pose["face"]) if "face" in pose else front,
    }
    chest = f.add(f.add(pose["hip"], out["waist"], f.TORSO * 0.45), torso, f.TORSO * 0.55)
    for side, sign in (("l", 1), ("r", -1)):
        for limb, root, a, b, hint in (
            ("arm", f.add(chest, shoulders, sign * f.SHOULDER_W), f.UPPER_ARM, f.FOREARM, pose.get("elbow_" + side, pose.get("elbows", "b"))),
            ("leg", f.add(pose["hip"], hips, sign * f.HIP_W), f.THIGH, f.SHIN, pose.get("knee_" + side, pose.get("knees", "f"))),
        ):
            key = f"{limb}_{side}"
            spec = pose[key]
            mid, end = f.limb(root, spec, a, b, d(hint))
            out[key] = (f.unit(f.sub(mid, root)), f.unit(f.sub(end, mid)))
            out[key + "_at"] = spec if is_point(spec) else None
            out[key + "_hint"] = d(hint)
        out["hand_" + side] = d(pose["hand_" + side]) if "hand_" + side in pose else out["arm_" + side][1]
        out["toe_" + side] = d(pose.get("toe_" + side, pose.get("toes", "f")))
        out["sole_" + side] = d(pose.get("sole_" + side, pose.get("soles", "d")))
    out["ball"] = pose.get("ball")
    out["near"] = {k: v for k, v in pose.items() if k.startswith("near_")}
    return out


def between(a: dict, b: dict, u: float) -> dict:
    """The position between two resolved ones, in the form `figures.body` takes."""
    out = {"hip": mix(a["hip"], b["hip"], u), **(b if u > 0.5 else a)["near"]}
    for k in ("torso", "waist", "head", "hips", "shoulders", "face", "hand_l", "hand_r", "toe_l", "toe_r", "sole_l", "sole_r"):
        out[k] = slerp(a[k], b[k], u)
    for k, joint in (("arm_l", "elbow_l"), ("arm_r", "elbow_r"), ("leg_l", "knee_l"), ("leg_r", "knee_r")):
        if a[k + "_at"] and b[k + "_at"]:
            out[k] = mix(a[k + "_at"], b[k + "_at"], u)
            out[joint] = slerp(a[k + "_hint"], b[k + "_hint"], u)
        else:
            out[k] = tuple(slerp(p, q, u) for p, q in zip(a[k], b[k]))
    return out


def ball_at(spec, joints: dict):
    if isinstance(spec, str):
        return joints[spec]
    return f.add(joints[spec[0]], spec[1]) if isinstance(spec[0], str) else spec


def timeline(motion: dict) -> list[tuple[str, list]]:
    """(phase name, drawable items) of every frame."""
    cam = f.Camera(motion.get("yaw", 25), motion.get("pitch", 8))
    slow = motion.get("slow", 1.25)
    keys = [(k[0] * slow, *k[1:]) for k in motion["keys"]]
    base = motion.get("base", {})
    done = [resolve({**base, **k[2]}) for k in keys]
    frames, clock, total = [], 0.0, sum(k[0] for k in keys[1:])
    ends = []
    for k in keys[1:]:
        clock += k[0]
        ends.append(clock)
    joints_of = lambda r: f.body(between(r, r, 0), cam)[1]
    i = 0
    for n in range(round(total * FPS)):
        t = n / FPS
        while i < len(ends) - 1 and t >= ends[i]:
            i += 1
        length = keys[i + 1][0]
        u = min(1, max(0, 1 - (ends[i] - t) / length))
        u = EASE[keys[i + 1][3] if len(keys[i + 1]) > 3 else "s"](u)
        a, b = done[i], done[i + 1]
        parts, joints = f.body(between(a, b, u), cam)
        extra = list(motion.get("props", []))
        if a["ball"] and b["ball"]:
            here = joints if a["ball"] == b["ball"] else None
            p = ball_at(a["ball"], here) if here else mix(ball_at(a["ball"], joints_of(a)), ball_at(b["ball"], joints_of(b)), u)
            extra.append(("ball", p, motion.get("ball_r", 6), 30))
        if "moving" in motion:
            extra += motion["moving"](t / slow, joints)
        frames.append((keys[i + 1][1], parts + f.prop_parts(extra, cam, joints)))
    return frames


def pictures(motion: dict) -> list[Image.Image]:
    frames = timeline(motion)
    boxes = [f.extent(items) for _, items in frames]
    x0, y0 = min(b[0] for b in boxes), min(b[1] for b in boxes)
    x1, y1 = max(b[2] for b in boxes), max(b[3] for b in boxes)
    k = min((W - 2 * PAD) / (x1 - x0), (H - TOP - PAD) / (y1 - y0)) * SS
    left, bottom = W * SS / 2 - (x0 + x1) / 2 * k, (H - PAD) * SS

    def to(p):
        return left + p[0] * k, bottom - (p[1] - y0) * k

    font = ImageFont.truetype(str(FONT), 50)
    font.set_variation_by_axes([800, 118])
    out = []
    for label, items in frames:
        ink = f.paint(items, (W * SS, H * SS), to, k).reduce(SS)
        img = Image.new("RGB", (W, H), BG)
        img.paste(INK, (0, 0), ink)
        out.append(img)
    if motion.get("fade"):
        n, first = round(FADE * FPS), out[0].copy()
        for j in range(n):
            out[-n + j] = Image.blend(out[-n + j], first, (j + 1) / (n + 1))
    for j, img in enumerate(out):
        # While fading, the name changes at once: two of them blended cannot be read.
        starting = motion.get("fade") and j >= len(out) - round(FADE * FPS / 2)
        ImageDraw.Draw(img).text((34, 20), frames[0 if starting else j][0], font=font, fill=INK)
    return out


def encode(images: list[Image.Image], path: Path) -> int:
    path.parent.mkdir(parents=True, exist_ok=True)
    cmd = [
        "ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-",
        "-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p", "-an", "-threads", "1", "-c:v", "libx264", "-preset", "slow", "-crf", "24",
        "-profile:v", "high", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv",
        "-map_metadata", "-1", "-movflags", "+faststart", str(path),
    ]
    subprocess.run(cmd, input=b"".join(i.tobytes() for i in images), check=True)
    size = path.stat().st_size
    if size > MAX_BYTES:
        raise SystemExit(f"{path}: {size} bytes")
    return size


def sheet(images: list[Image.Image], path: Path, count: int = 12) -> None:
    out = Image.new("RGB", (4 * 480, math.ceil(count / 4) * 272), "white")
    for j in range(count):
        out.paste(images[round(j * (len(images) - 1) / (count - 1))].resize((478, 269)), (j % 4 * 480, j // 4 * 272))
    path.parent.mkdir(parents=True, exist_ok=True)
    out.save(path)


def make(job: tuple[str, Path, bool]) -> str:
    exercise_id, out, only_sheet = job
    images = pictures(MOTIONS[exercise_id])
    if only_sheet:
        sheet(images, out / f"{exercise_id}.png")
        return f"{exercise_id} {len(images) / FPS:.1f} s"
    size = encode(images, out / exercise_id / "clip.mp4")
    return f"{exercise_id} {len(images) / FPS:.1f} s {size // 1024} KB"


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", type=Path, default=f.MEDIA_DIR)
    ap.add_argument("--only", default="")
    ap.add_argument("--sheet", action="store_true")
    args = ap.parse_args()
    ids = [x for x in args.only.split(",") if x] or list(MOTIONS)
    with ProcessPoolExecutor() as pool:
        for line in pool.map(make, [(i, args.out, args.sheet) for i in ids]):
            print(line, flush=True)
    if args.sheet or args.out != f.MEDIA_DIR:
        return
    catalog = json.loads(CATALOG.read_text())
    for e in catalog["exercises"]:
        if e["id"] in ids:
            e["clip"] = {"file": f"{e['id']}/clip.mp4", "credit": CREDIT}
    CATALOG.write_text(json.dumps(catalog, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main()
