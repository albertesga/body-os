"""Draw Body OS' own execution images: a line mannequin in two positions.

Used for exercises that no free illustration set covers. Every position is described in
`poses.py` with real-looking joint targets (hips, hands and feet in centimetre-like units,
body height = 100); this file solves elbows and knees, projects the body and draws it in
the style of the other images: one colour on a transparent 480 x 480 canvas. Both positions
of an exercise share the same framing, so the cross-fade in the app reads as movement.

    python3 -I scripts/exercise-media/figures.py            # writes data/exercises/media
    python3 -I scripts/exercise-media/figures.py --out /tmp/x --only box-jump,pogo-jump

`build.py` adds the drawings to the catalog. Requires Pillow.

Axes: x forward, y to the person's left, z up. The floor is z = 0.
"""

from __future__ import annotations

import argparse
import importlib.util
import math
import re
from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
MEDIA_DIR = HERE.parents[1] / "data/exercises/media"

SIZE = 480
SCALE = 4  # supersampling
MARGIN = 0.05
STROKE = 1.1  # half line width around a limb, in body units

TORSO, NECK, HEAD_R = 27.0, 11.8, 6.0
UPPER_ARM, FOREARM, HAND = 15.5, 14.0, 4.6
THIGH, SHIN, FOOT, ANKLE = 24.0, 23.5, 11.0, 3.0
SHOULDER_W, HIP_W = 8.6, 4.8

Vec = tuple[float, float, float]
AXES: dict[str, Vec] = {
    "f": (1, 0, 0), "b": (-1, 0, 0), "l": (0, 1, 0), "r": (0, -1, 0), "u": (0, 0, 1), "d": (0, 0, -1),
}


def add(a: Vec, b: Vec, k: float = 1.0) -> Vec:
    return (a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k)


def sub(a: Vec, b: Vec) -> Vec:
    return add(a, b, -1)


def dot(a: Vec, b: Vec) -> float:
    return sum(x * y for x, y in zip(a, b))


def cross(a: Vec, b: Vec) -> Vec:
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def unit(a: Vec) -> Vec:
    n = math.sqrt(dot(a, a)) or 1.0
    return (a[0] / n, a[1] / n, a[2] / n)


def direction(spec: str | Vec) -> Vec:
    """`"f2d1"` is twice as much forward as down; letters are f b l r u d."""
    if not isinstance(spec, str):
        return unit(spec)
    out: Vec = (0, 0, 0)
    for axis, weight in re.findall(r"([fblrud])([\d.]*)", spec):
        out = add(out, AXES[axis], float(weight or 1))
    return unit(out)


def bend(root: Vec, target: Vec, a: float, b: float, hint: Vec) -> tuple[Vec, Vec]:
    """Two-bone chain from `root` to `target`: returns the middle joint and the end."""
    d = sub(target, root)
    dist = math.sqrt(dot(d, d))
    reach = min(max(dist, abs(a - b) + 0.01), (a + b) * 0.999)
    u = unit(d)
    along = (a * a - b * b + reach * reach) / (2 * reach)
    side = add(hint, u, -dot(hint, u))
    if dot(side, side) < 1e-9:
        side = (0, 0, 1)
    height = math.sqrt(max(a * a - along * along, 0))
    mid = add(add(root, u, along), unit(side), height)
    return mid, add(root, u, reach)


def limb(root: Vec, spec, a: float, b: float, hint: Vec) -> tuple[Vec, Vec]:
    """`spec`: a point (x, y, z), a direction string (straight limb) or two directions,
    each a string or a vector."""
    if isinstance(spec, str):
        spec = (spec, spec)
    if isinstance(spec[0], (str, tuple)):
        mid = add(root, direction(spec[0]), a)
        return mid, add(mid, direction(spec[1]), b)
    return bend(root, spec, a, b, hint)


class Camera:
    def __init__(self, yaw: float, pitch: float):
        y, p = math.radians(yaw), math.radians(pitch)
        flat = (math.sin(y), -math.cos(y), 0.0)
        self.right = cross((0, 0, 1), flat)
        self.view = add((flat[0] * math.cos(p), flat[1] * math.cos(p), 0), (0, 0, 1), math.sin(p))
        self.up = cross(self.view, self.right)

    def project(self, p: Vec) -> tuple[float, float]:
        return dot(p, self.right), dot(p, self.up)

    def depth(self, p: Vec) -> float:
        return dot(p, self.view)


# A shape is a list of discs ((x, y), radius) whose convex hull is drawn: two discs make a
# limb segment, four make the torso. Segments of the same part share one outline.
Disc = tuple[tuple[float, float], float]


class Part:
    def __init__(self, depth: float, shapes: list[list[Disc]], solid: list[list[Disc]] | None = None):
        self.depth, self.shapes, self.solid = depth, shapes, solid or []


def body(pose: dict, cam: Camera) -> tuple[list[Part], dict[str, Vec]]:
    hip: Vec = pose["hip"]
    spine = direction(pose.get("torso", "u"))
    hip_left = direction(pose.get("hips", "l"))
    left = direction(pose.get("shoulders", pose.get("hips", "l")))
    waist = add(hip, direction(pose.get("waist", pose.get("torso", "u"))), TORSO * 0.45)
    chest = add(waist, spine, TORSO * 0.55)
    head = add(chest, direction(pose.get("head", pose.get("torso", "u"))), NECK)
    front = unit(cross(left, spine))
    if dot(front, front) < 0.5:
        front = (1, 0, 0)
    face = direction(pose["face"]) if "face" in pose else front

    def disc(p: Vec, r: float) -> Disc:
        return cam.project(p), r

    joints: dict[str, Vec] = {"hip": hip, "chest": chest, "head": head}
    parts: list[Part] = []
    for side, sign in (("l", 1), ("r", -1)):
        shoulder = add(chest, left, sign * SHOULDER_W)
        elbow, wrist = limb(shoulder, pose["arm_" + side], UPPER_ARM, FOREARM, direction(pose.get("elbow_" + side, pose.get("elbows", "b"))))
        hand = add(wrist, direction(pose["hand_" + side]) if "hand_" + side in pose else unit(sub(wrist, elbow)), HAND)
        joints["hand_" + side], joints["elbow_" + side] = hand, elbow
        depth = (cam.depth(shoulder) + cam.depth(elbow) + cam.depth(wrist)) / 3
        parts.append(Part(
            depth + pose.get("near_arm_" + side, 0),
            [[disc(shoulder, 3.5), disc(elbow, 2.7)], [disc(elbow, 2.7), disc(wrist, 1.9)], [disc(wrist, 1.9), disc(hand, 2.0)]],
        ))
        if pose.get("legs") is False:
            continue
        socket = add(hip, hip_left, sign * HIP_W)
        knee, ankle = limb(socket, pose["leg_" + side], THIGH, SHIN, direction(pose.get("knee_" + side, pose.get("knees", "f"))))
        joints["knee_" + side], joints["foot_" + side] = knee, ankle
        toe_dir = direction(pose.get("toe_" + side, pose.get("toes", "f")))
        heel = add(ankle, toe_dir, -1.6)
        toe = add(ankle, toe_dir, FOOT - 3.2)
        sole = direction(pose.get("sole_" + side, pose.get("soles", "d")))
        heel, toe = add(heel, sole, 1.4), add(toe, sole, 1.8)
        depth = (cam.depth(socket) + cam.depth(knee) + cam.depth(ankle)) / 3
        calf = add(knee, sub(ankle, knee), 0.3)
        mid_thigh = add(socket, sub(knee, socket), 0.55)
        parts.append(Part(
            depth + pose.get("near_leg_" + side, 0),
            [[disc(socket, 5.0), disc(knee, 3.5)], [disc(knee, 3.5), disc(calf, 3.5), disc(ankle, 2.1)], [disc(ankle, 2.1), disc(heel, 1.8), disc(toe, 1.4)]],
            [[disc(socket, 5.0), disc(mid_thigh, 4.6)], [disc(heel, 1.8), disc(toe, 1.4), disc(add(ankle, sole, 0.4), 2.0)]],
        ))
    parts.append(Part(
        (cam.depth(hip) + cam.depth(chest)) / 2 + pose.get("near_torso", 0),
        [
            [disc(add(hip, hip_left, HIP_W * 0.8), 4.8), disc(add(hip, hip_left, -HIP_W * 0.8), 4.8), disc(add(waist, left, 4.2), 4.2), disc(add(waist, left, -4.2), 4.2)],
            [disc(add(waist, left, 4.2), 4.2), disc(add(waist, left, -4.2), 4.2), disc(add(chest, left, SHOULDER_W * 0.8), 4.0), disc(add(chest, left, -SHOULDER_W * 0.8), 4.0)],
            [disc(chest, 2.6), disc(head, 2.2)],
        ],
        [[disc(add(hip, hip_left, HIP_W * 0.8), 4.5), disc(add(hip, hip_left, -HIP_W * 0.8), 4.5), disc(add(hip, sub(waist, hip), 0.3), 4.4)]],
    ))
    nose = add(add(head, face, HEAD_R + 0.7), direction(pose.get("head", pose.get("torso", "u"))), -0.6)
    hair = add(add(head, face, -1.3), direction(pose.get("head", pose.get("torso", "u"))), 1.2)
    parts.append(Part(
        cam.depth(head) + pose.get("near_head", 0.5),
        [[disc(head, HEAD_R)], [disc(add(head, face, HEAD_R - 2.4), 1.5), disc(nose, 0.8)]],
        [["hair", disc(head, HEAD_R), disc(hair, HEAD_R), cam.project(add((0, 0, 0), face))]],
    ))
    joints["hands"] = add(joints["hand_l"], sub(joints["hand_r"], joints["hand_l"]), 0.5)
    return parts, joints


def hull(points: list[tuple[float, float]]) -> list[tuple[float, float]]:
    pts = sorted(set(points))
    if len(pts) < 3:
        return pts

    def half(ps):
        out: list[tuple[float, float]] = []
        for p in ps:
            while len(out) >= 2 and (out[-1][0] - out[-2][0]) * (p[1] - out[-2][1]) - (out[-1][1] - out[-2][1]) * (p[0] - out[-2][0]) <= 0:
                out.pop()
            out.append(p)
        return out[:-1]

    return half(pts) + half(pts[::-1])


def outline(shape: list[Disc], grow: float) -> list[tuple[float, float]]:
    pts = []
    for (x, y), r in shape:
        for k in range(28):
            a = k * math.tau / 28
            pts.append((x + (r + grow) * math.cos(a), y + (r + grow) * math.sin(a)))
    return hull(pts)


def prop_parts(props: list[tuple], cam: Camera, joints: dict[str, Vec]) -> list[tuple]:
    """Props, with points as (x, y, z) or as the name of a joint plus an optional offset:

    ("floor", x, y, half width): line under the feet, level on screen.
    ("box", x0, x1, y0, y1, z0, z1), ("line", p, q, width[, depth shift]),
    ("ball", p, radius[, depth shift]).
    """

    def point(p) -> Vec:
        if isinstance(p, str):
            return joints[p]
        return add(joints[p[0]], p[1]) if isinstance(p[0], str) else p

    out: list = []
    for p in props:
        kind = p[0]
        if kind == "floor":
            _, x, y, half = p
            a, b = add((x, y, 0), cam.right, -half), add((x, y, 0), cam.right, half)
            out.append(("line", -1000, cam.project(a), cam.project(b), 1.5))
            continue
        if kind == "box":
            _, x0, x1, y0, y1, z0, z1 = p[:7]
            corners = [(x, y, z) for x in (x0, x1) for y in (y0, y1) for z in (z0, z1)]
            depth = min(cam.depth(c) for c in corners) + (p[7] if len(p) > 7 else 0)
            out.append(("poly", depth, hull([cam.project(c) for c in corners]), [
                [cam.project(c) for c in face] for face in (
                    [(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)],
                    [(x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)],
                )
            ]))
        elif kind == "line":
            a, b, width = point(p[1]), point(p[2]), p[3]
            out.append(("line", (cam.depth(a) + cam.depth(b)) / 2 + (p[4] if len(p) > 4 else 0), cam.project(a), cam.project(b), width))
        elif kind == "ball":
            c, r = point(p[1]), p[2]
            out.append(("ball", cam.depth(c) + (p[3] if len(p) > 3 else 0), cam.project(c), r))
        else:
            raise ValueError(kind)
    return out


def extent(items: list) -> tuple[float, float, float, float]:
    xs, ys = [], []
    for it in items:
        if isinstance(it, Part):
            for s in it.shapes:
                for x, y in outline(s, STROKE):
                    xs.append(x)
                    ys.append(y)
        elif it[0] == "poly":
            xs += [x for x, _ in it[2]]
            ys += [y for _, y in it[2]]
        elif it[0] == "line":
            xs += [it[2][0], it[3][0]]
            ys += [it[2][1], it[3][1]]
        elif it[0] == "ball":
            (x, y), r = it[2], it[3]
            xs += [x - r - 1, x + r + 1]
            ys += [y - r - 1, y + r + 1]
    return min(xs), min(ys), max(xs), max(ys)


def paint(items: list, size: tuple[int, int], to, k: float) -> Image.Image:
    """Ink mask of the items; `to` turns body units into pixels at `k` pixels per unit."""
    ink = Image.new("L", size, 0)
    d = ImageDraw.Draw(ink)
    depth = lambda it: it.depth if isinstance(it, Part) else it[1]
    for it in sorted(items, key=depth):
        if isinstance(it, Part):
            for s in it.shapes:
                d.polygon([to(p) for p in outline(s, STROKE)], fill=255)
            for s in it.shapes:
                d.polygon([to(p) for p in outline(s, 0)], fill=0)
            for s in it.solid:
                if s[0] == "hair":
                    paint_hair(ink, s, to, k)
                    d = ImageDraw.Draw(ink)
                else:
                    d.polygon([to(p) for p in outline(s, STROKE * 0.6)], fill=255)
        elif it[0] == "poly":
            d.polygon([to(p) for p in it[2]], fill=0)
            for face in it[3]:
                d.line([to(p) for p in [*face, face[0]]], fill=255, width=int(1.5 * k), joint="curve")
        elif it[0] == "line":
            d.line([to(it[2]), to(it[3])], fill=255, width=max(1, int(it[4] * k)))
        elif it[0] == "ball":
            (x, y), r = to(it[2]), it[3]
            for rr, fill in ((r + STROKE, 255), (r, 0)):
                d.ellipse([x - rr * k, y - rr * k, x + rr * k, y + rr * k], fill=fill)
    return ink


def draw(items: list, box: tuple[float, float, float, float]) -> Image.Image:
    px = SIZE * SCALE
    x0, y0, x1, y1 = box
    side = max(x1 - x0, y1 - y0) * (1 + 2 * MARGIN)
    k = px / side
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2

    def to(p: tuple[float, float]) -> tuple[float, float]:
        return (px / 2 + (p[0] - cx) * k, px / 2 - (p[1] - cy) * k)

    ink = paint(items, (px, px), to, k)
    alpha = ink.resize((SIZE, SIZE), Image.LANCZOS)
    step = 32
    alpha = alpha.point(lambda v: 0 if v < 16 else min(255, (v // step) * step + step - 1))
    out = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    out.putalpha(alpha)
    return out


def paint_hair(ink: Image.Image, spec: list, to, k: float) -> None:
    """Solid cap at the back and top of the head: tells where the face looks."""
    _, (head, r), (hair, hr), look = spec
    mask = Image.new("L", ink.size, 0)
    m = ImageDraw.Draw(mask)
    (hx, hy), (cx, cy) = to(head), to(hair)
    m.ellipse([hx - r * k, hy - r * k, hx + r * k, hy + r * k], fill=255)
    # The face: a disc moved towards where the person looks (hidden when facing away).
    fx, fy = hx + look[0] * r * k * 0.75, hy - look[1] * r * k * 0.75
    fr = r * k * 0.92
    dx, dy = hx - cx, hy - cy
    m.ellipse([fx + dx - fr, fy + dy - fr, fx + dx + fr, fy + dy + fr], fill=0)
    ink.paste(255, (0, 0), mask)


def render(entry: dict) -> list[tuple[str, Image.Image]]:
    cam = Camera(entry.get("yaw", 25), entry.get("pitch", 8))
    frames = []
    for role in ("start", "end"):
        if role not in entry:
            continue
        pose = {**entry.get("base", {}), **entry[role]}
        parts, joints = body(pose, cam)
        items = parts + prop_parts([*entry.get("props", []), *pose.get("props", [])], cam, joints)
        frames.append((role, items))
    boxes = [extent(i) for _, i in frames]
    box = (min(b[0] for b in boxes), min(b[1] for b in boxes), max(b[2] for b in boxes), max(b[3] for b in boxes))
    return [(role if len(frames) > 1 else "single", draw(items, box)) for role, items in frames]


def load_poses() -> dict[str, dict]:
    spec = importlib.util.spec_from_file_location("poses", HERE / "poses.py")
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module.POSES


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", type=Path, default=MEDIA_DIR)
    ap.add_argument("--only", default="")
    args = ap.parse_args()
    only = {x for x in args.only.split(",") if x}
    total = 0
    for exercise_id, entry in load_poses().items():
        if only and exercise_id not in only:
            continue
        for role, img in render(entry):
            out = args.out / exercise_id / f"{role}.webp"
            out.parent.mkdir(parents=True, exist_ok=True)
            img.save(out, "WEBP", lossless=True, quality=100, method=6)
            total += out.stat().st_size
    print(f"{total / 1024:.0f} KB")


if __name__ == "__main__":
    main()
