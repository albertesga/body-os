"""Build the exercise demo images bundled with Body OS.

Reads the hand-reviewed `mapping.json` (exercise id -> source illustration and frames; source
`body-os` means our own drawing, made by `figures.py`), converts each frame into a single-colour line drawing on a transparent background
(480 x 480 lossless WebP) under `data/exercises/media/<exercise_id>/<role>.webp`, and writes
the `media` field (file, role, match, note and per-image credit) into
`data/exercises/catalog.json`.

The sources are cloned outside the repository and passed as arguments, so the script is
reproducible and never downloads anything itself:

    python3 -I scripts/exercise-media/build.py \
        --everkinetic /path/to/everkinetic/data \
        --workout-guide /path/to/bryllim/workout-guide \
        [--only box-jump,cat-cow]

Requires Pillow. Both sources are licensed CC BY-SA 4.0 (verified 2026-12-11):
- https://github.com/everkinetic/data (LICENSE.md)
- https://github.com/bryllim/workout-guide (LICENSE-ASSETS, per-frame attribution in
  packages/workout-guide/manifest.json)
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageChops

sys.path.insert(0, str(Path(__file__).resolve().parent))
import figures  # noqa: E402  (our own drawings, next to this file)

ROOT = Path(__file__).resolve().parents[2]
MAPPING = Path(__file__).with_name("mapping.json")
CATALOG = ROOT / "data/exercises/catalog.json"
MEDIA_DIR = ROOT / "data/exercises/media"

SIZE = 480
MARGIN = 0.04
LICENSE = "CC BY-SA 4.0"
LICENSE_URL = "https://creativecommons.org/licenses/by-sa/4.0/"
CHANGES = (
    "Convertida a trazo de un solo color sobre fondo transparente, recortada y "
    "redimensionada a 480 × 480 px (WebP sin pérdida)."
)


def git_head(repo: Path) -> str:
    return subprocess.check_output(["git", "-C", str(repo), "rev-parse", "HEAD"], text=True).strip()


def alpha_from_dark_on_white(img: Image.Image) -> Image.Image:
    """Everkinetic PNGs: black lines on white. Alpha = darkness."""
    gray = img.convert("L")
    return gray.point(lambda v: 255 - v)


def stretch(alpha: Image.Image) -> Image.Image:
    """Scale so the strongest 5 % of stroke pixels reach full opacity: faint "ghost"
    frames then read like the others."""
    hist = alpha.histogram()
    total = sum(hist[16:])
    acc, peak = 0, 255
    for value in range(255, 15, -1):
        acc += hist[value]
        if acc >= total * 0.05:
            peak = max(value, 1)
            break
    return alpha.point(lambda v: min(255, v * 255 // peak))


def alpha_from_light_on_transparent(img: Image.Image) -> Image.Image:
    """Workout Guide PNGs: white/grey lines on transparency. Alpha = coverage x brightness."""
    rgba = img.convert("RGBA")
    lum = rgba.convert("L")
    a = rgba.getchannel("A")
    combined = ImageChops.multiply(lum, a)
    return stretch(combined)


ALPHA_LEVELS = 8


def quantise(v: int) -> int:
    if v < 16:
        return 0
    step = 256 // ALPHA_LEVELS
    return min(255, (v // step) * step + step - 1)


def normalise(alpha: Image.Image) -> Image.Image:
    """Crop to the drawing, pad to a square with a small margin, resize and return RGBA
    (black RGB, drawing in alpha)."""
    mask = alpha.point(lambda v: 255 if v > 16 else 0)
    bbox = mask.getbbox()
    if bbox is None:
        raise ValueError("empty image")
    alpha = alpha.crop(bbox)
    w, h = alpha.size
    side = int(max(w, h) * (1 + 2 * MARGIN))
    canvas = Image.new("L", (side, side), 0)
    canvas.paste(alpha, ((side - w) // 2, (side - h) // 2))
    canvas = canvas.resize((SIZE, SIZE), Image.LANCZOS)
    # Drop near-invisible noise and quantise the alpha to 8 levels: anti-aliasing still
    # reads smoothly and the lossless encoder output shrinks to about a third.
    canvas = canvas.point(quantise)
    out = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    out.putalpha(canvas)
    return out


def everkinetic_frame(repo: Path, sha: str, source_id: str, frame: str):
    path = repo / "dist/png" / f"{source_id}-{frame}.png"
    alpha = alpha_from_dark_on_white(Image.open(path))
    credit = {
        "creator": "Everkinetic",
        "source_name": "Everkinetic open data",
        "source_url": f"https://github.com/everkinetic/data/blob/{sha}/dist/png/{source_id}-{frame}.png",
        "license": LICENSE,
        "license_url": LICENSE_URL,
        "changes": CHANGES,
    }
    return alpha, credit


def workout_guide_frame(repo: Path, sha: str, manifest: dict, slug: str, frame: int):
    pkg = repo / "packages/workout-guide"
    path = pkg / "assets" / slug / f"frame-{frame}.png"
    alpha = alpha_from_light_on_transparent(Image.open(path))
    meta = next(f for f in manifest[slug]["frames"] if f["index"] == frame)["attribution"]
    if meta.get("license") != LICENSE:
        raise ValueError(f"{slug} frame {frame}: unexpected license {meta.get('license')}")
    credit = {
        "creator": meta["creator"],
        "source_name": "Workout Guide",
        "source_url": (
            f"https://github.com/bryllim/workout-guide/blob/{sha}/packages/workout-guide/"
            f"assets/{slug}/frame-{frame}.svg"
        ),
        "license": LICENSE,
        "license_url": LICENSE_URL,
        "changes": CHANGES,
    }
    upstream = meta.get("source")
    if upstream:
        credit["based_on"] = f"{upstream['name']} ({upstream['license']}): {upstream['url']}"
    return alpha, credit


OWN_CREDIT = {
    "creator": "Body OS",
    "source_name": "Body OS",
    "source_url": "https://github.com/albertesga/body-os/blob/main/scripts/exercise-media/poses.py",
    "license": LICENSE,
    "license_url": LICENSE_URL,
    "changes": "Ninguno: dibujo original del proyecto.",
}


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--everkinetic", type=Path, required=True)
    ap.add_argument("--workout-guide", type=Path, required=True)
    ap.add_argument("--only", default="", help="comma separated exercise ids; the rest stay as they are")
    args = ap.parse_args()
    only = {x for x in args.only.split(",") if x}

    ek_sha = git_head(args.everkinetic)
    wg_sha = git_head(args.workout_guide)
    manifest = {
        e["slug"]: e
        for e in json.loads((args.workout_guide / "packages/workout-guide/manifest.json").read_text())
    }
    mapping = {k: v for k, v in json.loads(MAPPING.read_text()).items() if not only or k in only}
    catalog = json.loads(CATALOG.read_text())

    for ex in catalog["exercises"]:
        if not only or ex["id"] in only:
            ex.pop("media", None)
    by_id = {e["id"]: e for e in catalog["exercises"]}

    poses = figures.load_poses()
    total = 0
    for exercise_id, entry in mapping.items():
        if exercise_id not in by_id:
            raise KeyError(f"unknown exercise {exercise_id}")
        media = []
        if entry["source"] == "body-os":
            for role, image in figures.render(poses[exercise_id]):
                out = MEDIA_DIR / exercise_id / f"{role}.webp"
                out.parent.mkdir(parents=True, exist_ok=True)
                image.save(out, "WEBP", lossless=True, quality=100, method=6)
                total += out.stat().st_size
                media.append({"file": f"{exercise_id}/{role}.webp", "role": role, "match": entry["match"], "credit": OWN_CREDIT})
        for role, frame in entry.get("frames", []):
            if entry["source"] == "everkinetic":
                alpha, credit = everkinetic_frame(args.everkinetic, ek_sha, entry["source_id"], frame)
            else:
                alpha, credit = workout_guide_frame(
                    args.workout_guide, wg_sha, manifest, entry["source_id"], frame
                )
            out = MEDIA_DIR / exercise_id / f"{role}.webp"
            out.parent.mkdir(parents=True, exist_ok=True)
            normalise(alpha).save(out, "WEBP", lossless=True, quality=100, method=6)
            total += out.stat().st_size
            item = {
                "file": f"{exercise_id}/{role}.webp",
                "role": role,
                "match": entry["match"],
            }
            if entry.get("note_es"):
                item["note_es"] = entry["note_es"]
            item["credit"] = credit
            media.append(item)
        ex = by_id[exercise_id]
        # Keep `media` right after `technique`/`requirements` for readability.
        new = {}
        for k, v in ex.items():
            new[k] = v
            if k == "requirements":
                new["media"] = media
        ex.clear()
        ex.update(new)

    CATALOG.write_text(json.dumps(catalog, indent=1, ensure_ascii=False))
    print(f"{len(mapping)} exercises, {total / 1024:.0f} KiB of images")


if __name__ == "__main__":
    main()
