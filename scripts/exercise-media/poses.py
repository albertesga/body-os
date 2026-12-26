"""Positions of the drawings made by `figures.py`. See its docstring for axes and units.

Standing height of the hips is 50.5 and of the shoulders 77.5; the ankle is at 3.
"""

from __future__ import annotations

BOTH_DOWN = {"leg_l": "d", "leg_r": "d"}
ARMS_BACK = {"arm_l": "b8d8", "arm_r": "b8d8"}
ARMS_UP = {"arm_l": ("u6f1", "u"), "arm_r": ("u6f1", "u")}
READY = {"arm_l": ("d3b1", "f3u1"), "arm_r": ("d3b1", "f3u1")}
FLOOR = [("floor", 0, 0, 24)]
RACKET = [
    ("line", "hand_r", ("hand_r", (2, -5, 8)), 2.4, 30), ("ball", ("hand_r", (3, -9, 15)), 7.4, 40),
    *[("ball", ("hand_r", (3, y - 9, 15 + z)), 0.2, 60) for y, z in ((0, 0), (3, 3), (-3, 3), (3, -3), (-3, -3))],
]


def kettlebell(hand: str) -> list[tuple]:
    return [("ball", (hand, (-2, -3 if hand == "hand_r" else 3, -4)), 4.6, 25)]


def plate(joint: str, radius: float = 9.5) -> list[tuple]:
    """Barbell seen from the side: the near plate and the end of the bar."""
    return [("ball", (joint, (0, -14, 0)), radius, 40), ("ball", (joint, (0, -14, 0)), 0.6, 60)]


def dumbbell(joint: str) -> list[tuple]:
    return [("line", (joint, (-6, 0, 0)), (joint, (6, 0, 0)), 1.6, 60), *[("line", (joint, (x, 0, 3)), (joint, (x, 0, -3)), 3, 61) for x in (-6, 6)]]


def at(x: float, z: float = 0.0, **extra) -> dict:
    """Loaded position before a jump (or landing) with the feet at `x`, floor at `z`."""
    return {"hip": (x - 9, 0, z + 33), "torso": "f7u10", "leg_l": (x, 6, z + 3), "leg_r": (x, -6, z + 3), **ARMS_BACK, **extra}


ALL_FOURS = {
    "hip": (-14, 0, 27), "torso": "f10u1.5", "head": "f6d1", "leg_l": ("d", "b"), "leg_r": ("d", "b"),
    "toes": "b", "soles": "u", "arm_l": "d", "arm_r": "d", "hand_l": "f", "hand_r": "f",
}
SITTING = {"hip": (0, 0, 6), "torso": "u7b2", "arm_l": (-17, 14, 4), "arm_r": (-17, -14, 4), "hand_l": "b", "hand_r": "b"}

POSES: dict[str, dict] = {
    # --- Mobility
    "hip-90-90-switch": {
        "yaw": 78, "pitch": 22, "base": SITTING,
        "start": {"leg_l": (26, 20, 3), "leg_r": (26, -20, 3), "knees": "u"},
        "end": {"leg_l": (24, 2, 3), "knee_l": "l", "leg_r": (4, -34, 3), "knee_r": "f2u.3", "toe_r": "b1r1", "toe_l": "r1f1"},
    },
    "knee-to-wall-ankle-rock": {
        "yaw": 15,
        "base": {"leg_r": (8, -5, 3), "toe_l": "b", "sole_l": "u", "arm_l": (20, 8, 58), "arm_r": (20, -8, 58), "elbows": "d", "hand_l": "u", "hand_r": "u"},
        "start": {"hip": (-14, 0, 27), "leg_l": ("d", "b")},
        "end": {"hip": (-5, 0, 27), "leg_l": ("d6b2.5", "b")},
        "props": [("line", (24, 0, 0), (24, 0, 74), 1.5, -100), ("floor", 0, 0, 40)],
    },
    "quadruped-thoracic-rotation": {
        "yaw": 20, "base": ALL_FOURS,
        "start": {"arm_r": (22, -6, 30), "elbow_r": "d", "shoulders": "l4u1"},
        "end": {"arm_r": (20, -8, 34), "elbow_r": "u1r1", "shoulders": "l3d3", "face": "r2d1f1"},
    },
    "side-lying-open-book": {
        "yaw": 0, "pitch": 76,
        "base": {"hip": (0, 0, 6), "torso": "f", "hips": "d", "leg_l": ("r3b1", "b4r1"), "leg_r": ("r3b.6", "b4r.6"), "toes": "b1r1", "soles": "b1l1"},
        "start": {"shoulders": "d", "arm_l": "r", "arm_r": "r1u.2", "face": "r"},
        "end": {"shoulders": "d1r2", "arm_l": "r", "arm_r": "l", "face": "u2l1"},
    },
    "thread-the-needle": {
        "yaw": 58, "pitch": 14, "base": ALL_FOURS,
        "start": {"shoulders": "l3d2", "arm_r": "r1u3", "hand_r": "u", "face": "r1d1"},
        "end": {"torso": "f8d3", "shoulders": "l3u2.4", "head": "f3d1", "arm_r": "l4d.4", "hand_r": "l", "arm_l": (26, 16, 3), "elbow_l": "u1l1", "face": "l1d1"},
    },
    "hip-controlled-circles": {
        "yaw": 48,
        "base": {"hip": (0, 0, 50.5), "leg_l": "d", "arm_l": (6, 24, 62), "arm_r": ("d1r.6", "l1f1d.4")},
        "start": {"leg_r": ("f5d.4", "d")},
        "end": {"leg_r": ("r3b1d.6", "b2d1"), "toe_r": "r1d1"},
        "props": [("line", (6, 27, 0), (6, 27, 86), 2.4, -60), ("floor", 0, 4, 28)],
    },
    "shoulder-controlled-circles": {
        "yaw": 20, "base": {"hip": (0, 0, 50.5), **BOTH_DOWN, "arm_l": "d"},
        "start": {"arm_r": "u1f1"}, "end": {"arm_r": "b2d1"},
        "props": FLOOR,
    },
    "wall-slide": {
        "yaw": 90, "pitch": 4, "base": {"hip": (0, 0, 50.5), **BOTH_DOWN},
        "start": {"arm_l": ("l3d2", "u"), "arm_r": ("r3d2", "u")},
        "end": {"arm_l": ("l2u3", "u5l1"), "arm_r": ("r2u3", "u5r1")},
        "props": [
            ("line", (-9, -34, 0), (-9, 34, 0), 1.5, -100), ("line", (-9, -34, 112), (-9, 34, 112), 1.5, -100),
            ("line", (-9, -34, 0), (-9, -34, 112), 1.5, -100), ("line", (-9, 34, 0), (-9, 34, 112), 1.5, -100),
        ],
    },
    "band-pass-through": {
        "yaw": 58, "base": {"hip": (0, 0, 50.5), **BOTH_DOWN},
        "start": {"arm_l": "f2d2l2", "arm_r": "f2d2r2"}, "end": {"arm_l": "u3b1l2", "arm_r": "u3b1r2"},
        "props": [("line", "hand_l", "hand_r", 1.6, 20), ("floor", 0, 0, 24)],
    },
    "frog-stretch": {
        "yaw": 52, "pitch": 22,
        "base": {"torso": "f", "head": "f4u1", "toe_l": "l1b1", "toe_r": "r1b1", "soles": "u", "hand_l": "f", "hand_r": "f"},
        "start": {"hip": (-2, 0, 17), "leg_l": ("l5d3", "b"), "leg_r": ("r5d3", "b"), "arm_l": ("d", "f"), "arm_r": ("d", "f")},
        "end": {"hip": (-16, 0, 15), "leg_l": ("l5d3f3", "b"), "leg_r": ("r5d3f3", "b"), "arm_l": ("f3d3", "f"), "arm_r": ("f3d3", "f")},
    },
    "pigeon-stretch": {
        "yaw": 30, "pitch": 12,
        "base": {"hip": (0, 0, 8), "leg_r": (12, 8, 3), "knee_r": "f2r2", "toe_r": "l", "leg_l": "b8d.8", "toe_l": "b", "sole_l": "u"},
        "start": {"torso": "u8f1", "arm_l": (13, 13, 4), "arm_r": (13, -13, 4), "hand_l": "f", "hand_r": "f"},
        "end": {"torso": "f3u1", "head": "f4d1", "arm_l": (50, 9, 3), "arm_r": (50, -9, 3), "hand_l": "f", "hand_r": "f"},
    },
    "figure-four-stretch": {
        "yaw": 22, "pitch": 14,
        "base": {"hip": (0, 0, 6), "torso": "b", "toe_r": "l1u1", "knee_r": "r3f1", "elbows": "l"},
        "start": {"leg_l": (22, 5, 3), "knee_l": "u", "leg_r": (13, 7, 31), "arm_l": "f6l1", "arm_r": "f6r1"},
        "end": {"leg_l": ("u5b2", "f"), "toe_l": "u1f.3", "leg_r": (-6, 8, 33), "arm_l": (-4, 9, 22), "arm_r": (-4, 0, 22), "head": "b", "elbow_l": "u1l1", "elbow_r": "u1r1"},
    },
    "deep-squat-hold": {
        "yaw": 42,
        "start": {"hip": (0, 0, 49), "leg_l": (2, 10, 3), "leg_r": (2, -10, 3), "arm_l": ("d1f.6", "f1u.3r.5"), "arm_r": ("d1f.6", "f1u.3l.5"), "toe_l": "f2l1", "toe_r": "f2r1"},
        "end": {"hip": (-9, 0, 15), "torso": "u5f2.4", "leg_l": (2, 11, 3), "leg_r": (2, -11, 3), "knee_l": "f3l1", "knee_r": "f3r1", "arm_l": (17, 2, 34), "arm_r": (17, -2, 34), "elbows": "d", "toe_l": "f2l1", "toe_r": "f2r1"},
        "props": FLOOR,
    },
    "sleeper-stretch": {
        "yaw": 38, "pitch": 24,
        "base": {"hip": (0, 0, 11), "torso": "f", "hips": "d", "shoulders": "d", "head": "f5u.8", "leg_l": ("b3r1.6", "b3l1"), "leg_r": ("b3r2", "b3l.6"), "toes": "b1r1", "soles": "b1l1", "near_arm_l": 40, "near_arm_r": 45},
        "start": {"arm_l": ("r", "u"), "arm_r": ("b", "b5r1")},
        "end": {"arm_l": ("r", "b5u2"), "arm_r": ("r2b1", "r2b.6d2")},
    },
    "cobra-stretch": {
        "yaw": 15, "pitch": 10,
        "base": {"hip": (0, 0, 5), "leg_l": "b9d.4", "leg_r": "b9d.4", "toes": "b", "soles": "u", "hand_l": "f", "hand_r": "f"},
        "start": {"torso": "f", "arm_l": (18, 11, 3), "arm_r": (18, -11, 3), "elbows": "u1b1"},
        "end": {"waist": "f4u2", "torso": "u3f1", "head": "u4f.4", "arm_l": (21, 11, 3), "arm_r": (21, -11, 3), "elbows": "b"},
    },
    "foam-roller-thoracic-extension": {
        "yaw": 14, "pitch": 10,
        "base": {"hip": (0, 0, 9), "leg_l": (24, 6, 3), "leg_r": (24, -6, 3), "knees": "u", "near_torso": 6},
        "start": {"waist": "b4u1.2", "torso": "b3u2", "head": "b3u3", "arm_l": (-34, 6, 29), "arm_r": (-34, -6, 29), "elbow_l": "u2l1", "elbow_r": "u2r1"},
        "end": {"waist": "b4u1.4", "torso": "b4d1", "head": "b4d2", "arm_l": (-36, 6, 6), "arm_r": (-36, -6, 6), "elbow_l": "u2l1b1", "elbow_r": "u2r1b1"},
        "props": [("line", (-17, 14, 4.2), (-17, -14, 4.2), 1.2, -60), ("ball", (-17, -14, 4.2), 4.2, 10), ("floor", 0, 0, 44)],
    },
    "bent-knee-calf-stretch": {
        "yaw": 15,
        "base": {"leg_l": (4, 5, 3), "leg_r": (-26, -5, 3), "arm_l": (22, 8, 68), "arm_r": (22, -8, 68), "elbows": "d", "hand_l": "u", "hand_r": "u", "torso": "u6f1"},
        "start": {"hip": (-11, 0, 47)}, "end": {"hip": (-11, 0, 39)},
        "props": [("line", (25.5, 0, 0), (25.5, 0, 92), 1.5, -100), ("floor", 0, 0, 34)],
    },
    "wrist-extensor-stretch": {
        "yaw": 28, "base": {"hip": (0, 0, 0), "legs": False, "arm_r": "f8d1"},
        "start": {"hand_r": "f", "arm_l": "d"},
        "end": {"hand_r": "d5b1", "arm_l": (31, -5, 17), "elbow_l": "d1l1", "hand_l": "r1b.4", "near_arm_r": -20},
    },
    "couch-stretch": {
        "yaw": 16,
        "base": {"leg_l": (20, 6, 3), "toe_r": "u", "sole_r": "f"},
        "start": {"hip": (-2, 0, 25), "torso": "f5u4", "leg_r": ("d6b3", "u8b.5"), "arm_l": (24, 14, 3), "arm_r": (24, -10, 3), "hand_l": "f", "hand_r": "f"},
        "end": {"hip": (-6, 0, 27), "torso": "u", "leg_r": ("d8b1.6", "u8b.5"), "arm_l": (11, 6, 35), "arm_r": (11, 0, 35), "elbows": "b"},
        "props": [("line", (-19, 0, 0), (-19, 0, 66), 1.5, -100), ("floor", 4, 0, 34)],
    },
    "adductor-rock-back": {
        "yaw": 62, "pitch": 18,
        "base": {"leg_l": (-12, 47, 3), "toe_l": "f", "toe_r": "b", "sole_r": "u", "hand_l": "f", "hand_r": "f", "arm_l": (13, 9, 3), "arm_r": (13, -9, 3)},
        "start": {"hip": (-12, 0, 27), "torso": "f10u1.5", "head": "f", "leg_r": ("d", "b")},
        "end": {"hip": (-27, 0, 21), "torso": "f8d.5", "head": "f", "leg_r": ("f15d18", "b")},
    },
    "seated-windshield-wiper": {
        "yaw": 66, "pitch": 20, "base": {**SITTING, "leg_l": (28, 17, 3), "leg_r": (28, -17, 3), "toe_l": "f2l1", "toe_r": "f2r1"},
        "start": {"knee_l": "l3u1", "knee_r": "l2u1.6"},
        "end": {"knee_l": "r2u1.6", "knee_r": "r3u1"},
    },
    "downward-dog": {
        "yaw": 12,
        "base": {"arm_l": (39, 9, 4), "arm_r": (39, -9, 4), "hand_l": "f", "hand_r": "f"},
        "start": {"hip": (10, 0, 27), "torso": "f10u1.5", "leg_l": ("d", "b"), "leg_r": ("d", "b"), "toes": "b", "soles": "u"},
        "end": {"hip": (0, 0, 47), "torso": "f2.2d2", "head": "f1d1.4", "leg_l": (-20, 5, 3), "leg_r": (-20, -5, 3)},
        "props": [("floor", 10, 0, 44)],
    },
    # --- Plyometrics
    "pogo-jump": {
        "base": {"arm_l": ("d4b1", "f1d1.4"), "arm_r": ("d4b1", "f1d1.4")},
        "start": {"hip": (0, 0, 51), "leg_l": (0, 5, 5), "leg_r": (0, -5, 5), "toes": "f3d1"},
        "end": {"hip": (0, 0, 64), **BOTH_DOWN, "toes": "f3d2"},
        "props": FLOOR,
    },
    "snap-down": {
        "start": {"hip": (0, 0, 54), "leg_l": (0, 6, 6.5), "leg_r": (0, -6, 6.5), "toes": "f3d1.6", **ARMS_UP},
        "end": at(0), "props": FLOOR,
    },
    "countermovement-jump": {
        "start": at(0), "end": {"hip": (0, 0, 70), **BOTH_DOWN, "toes": "f3d4", **ARMS_UP}, "props": FLOOR,
    },
    "box-jump": {
        "yaw": 11,
        "start": at(-26), "end": {**at(24, 30), "hip": (14, 0, 62), "torso": "f5u10", "arm_l": ("f6d3", "f6u3"), "arm_r": ("f6d3", "f6u3")},
        "props": [("box", 8, 42, -13, 13, 0, 30), ("floor", -8, -9, 44)],
    },
    "drop-jump": {
        "yaw": 11,
        "start": {"hip": (-14, 0, 76), "leg_l": "d", "leg_r": ("f2d2", "d3f.4"), "arm_l": "d5b1", "arm_r": "d5b1"},
        "end": {"hip": (20, 0, 66), **BOTH_DOWN, "toes": "f3d4", **ARMS_UP},
        "props": [("box", -40, -8, -13, 13, 0, 25), ("floor", 4, -9, 40)],
    },
    "drop-landing": {
        "yaw": 11,
        "start": {"hip": (-14, 0, 76), "leg_l": "d", "leg_r": ("f2d2", "d3f.4"), "arm_l": "d5b1", "arm_r": "d5b1"},
        "end": at(20), "props": [("box", -40, -8, -13, 13, 0, 25), ("floor", 4, -9, 40)],
    },
    "broad-jump": {
        "start": at(-34), "end": {"hip": (20, 0, 46), "torso": "f5u6", "leg_l": ("f3d1.6", "f1d3"), "leg_r": ("f3d2", "f1d3"), "toes": "f3u1", "arm_l": "f4u1", "arm_r": "f4u1"},
        "props": [("floor", 0, 0, 54)],
    },
    "lateral-bound": {
        "yaw": 78,
        "start": {"hip": (-4, -22, 38), "torso": "u5f2", "leg_r": (2, -28, 3), "leg_l": ("d3l1f1", "b3d1"), "toe_l": "d1b1", "arm_l": ("d1f1", "f1r1"), "arm_r": ("d2r1b1", "d1f1")},
        "end": {"hip": (-4, 24, 38), "torso": "u5f2", "leg_l": (2, 30, 3), "leg_r": ("d3r1f1", "b3d1"), "toe_r": "d1b1", "arm_r": ("d1f1", "f1l1"), "arm_l": ("d2l1b1", "d1f1")},
        "props": [("floor", 0, 0, 48)],
    },
    "single-leg-hop": {
        "start": {"hip": (-34, 0, 41), "torso": "f4u8", "leg_r": (-29, -5, 3), "leg_l": ("d3f1", "b3d.6"), "toe_l": "d1b1", **ARMS_BACK},
        "end": {"hip": (18, 0, 58), "torso": "f2u8", "leg_r": ("f2d4", "d4f1"), "leg_l": ("d4b1", "b3d.6"), "toe_l": "d1b1", "arm_l": ("d2f1", "f2u1"), "arm_r": ("d2f1", "f2u1")},
        "props": [("floor", 0, 0, 46)],
    },
    "single-leg-pogo": {
        "base": {"arm_l": ("d4b1", "f1d1.4"), "arm_r": ("d4b1", "f1d1.4"), "leg_l": ("d5f2", "b3d1.4"), "toe_l": "d1b1"},
        "start": {"hip": (0, 0, 51), "leg_r": (0, -5, 5), "toe_r": "f3d1"},
        "end": {"hip": (0, 0, 62), "leg_r": "d", "toe_r": "f3d2"},
        "props": FLOOR,
    },
    "split-squat-jump": {
        "start": {"hip": (0, 0, 28), "leg_r": (20, -5, 3), "leg_l": (-26, 5, 6), "knee_l": "d1f1", "toe_l": "f1d1", "arm_l": ("d2f1", "f2u1"), "arm_r": ("d1b1.4", "d1f1")},
        "end": {"hip": (0, 0, 66), "leg_l": ("f2d3", "d5b1"), "leg_r": ("b2d3", "b2d3"), "toe_r": "d2f1", "arm_r": ("d2f1", "f2u1"), "arm_l": ("d1b1.4", "d1f1")},
        "props": [("floor", 0, 0, 34)],
    },
    "tuck-jump": {
        "start": at(0), "end": {"hip": (0, 0, 66), "torso": "u8f2", "leg_l": ("f5u1.6", "d5b1"), "leg_r": ("f5u1.6", "d5b1"), "toes": "f2d2", "arm_l": (22, 11, 76), "arm_r": (22, -11, 76), "elbows": "d"},
        "props": FLOOR,
    },
    "hurdle-hop": {
        "start": at(-22), "end": {"hip": (16, 0, 60), "torso": "u8f3", "leg_l": ("f6d1", "d4b2"), "leg_r": ("f6d1", "d4b2"), "toes": "f2d1", "arm_l": ("f1d1", "f2u1"), "arm_r": ("f1d1", "f2u1")},
        "props": [
            ("line", (18, 15, 0), (18, 15, 21), 1.8, -60), ("line", (18, -15, 0), (18, -15, 21), 1.8, 60),
            ("line", (18, 15, 21), (18, -15, 21), 1.8), ("floor", 0, 0, 42),
        ],
    },
    "lateral-line-hop": {
        "yaw": 74, "pitch": 18, "base": {"arm_l": ("d3l1", "f2d1"), "arm_r": ("d3r1", "f2d1"), "torso": "u8f1.4"},
        "start": {"hip": (-4, -17, 45), "leg_l": (0, -13, 3), "leg_r": (0, -21, 3)},
        "end": {"hip": (-4, 17, 57), "leg_l": ("d6f2", "d6b2"), "leg_r": ("d6f2", "d6b2"), "toes": "f2d2"},
        "props": [("line", (-22, 0, 0), (26, 0, 0), 2.6, -200)],
    },
    "alternate-leg-bound": {
        "yaw": 14,
        "start": {"hip": (-14, 0, 58), "torso": "u8f2", "leg_l": ("f5d1", "d4b1"), "leg_r": ("b2d3", "b3d2"), "toe_r": "d2f1", "arm_r": ("d2f1.6", "f2u2"), "arm_l": ("b2d2", "d2f1")},
        "end": {"hip": (14, 0, 58), "torso": "u8f2", "leg_r": ("f5d1", "d4b1"), "leg_l": ("b2d3", "b3d2"), "toe_l": "d2f1", "arm_l": ("d2f1.6", "f2u2"), "arm_r": ("b2d2", "d2f1")},
        "props": [("floor", 0, 0, 44)],
    },
    "power-skip": {
        "yaw": 18,
        "start": {"hip": (0, 0, 49), "torso": "u8f1", "leg_r": (2, -5, 3), "leg_l": ("d4f.4", "b3d2"), "toe_l": "d1b.4", "arm_l": ("d2f1", "f2u.6"), "arm_r": ("b2d2", "d2f1")},
        "end": {"hip": (0, 0, 66), "leg_r": "d", "toe_r": "f3d4", "leg_l": ("f6u.4", "d5b.6"), "arm_r": "u5f1.4", "arm_l": ("b2d2", "d2f1")},
        "props": FLOOR,
    },
    "seated-box-jump": {
        "yaw": 11,
        "start": {"hip": (-26, 0, 27), "torso": "u7f3", "leg_l": (-3, 6, 3), "leg_r": (-3, -6, 3), "arm_l": "b3d5", "arm_r": "b3d5"},
        "end": {**at(34, 30), "hip": (24, 0, 62), "torso": "f5u10", "arm_l": ("f6d3", "f6u3"), "arm_r": ("f6d3", "f6u3")},
        "props": [("box", 20, 52, -13, 13, 0, 30), ("box", -46, -20, -13, 13, 0, 21), ("floor", 0, -9, 44)],
    },
    "split-step": {
        "yaw": 60, "pitch": 12,
        "start": {"hip": (0, 0, 60), "torso": "u8f1", "leg_l": "d6l1", "leg_r": "d6r1", "toes": "f3d2", "arm_l": (16, 8, 70), "arm_r": (13, -22, 68), "elbow_l": "d", "elbow_r": "d1b1"},
        "end": {"hip": (-6, 0, 38), "torso": "u6f3", "leg_l": (0, 19, 3), "leg_r": (0, -19, 3), "knee_l": "f2l1", "knee_r": "f2r1", "arm_l": (22, 8, 50), "arm_r": (17, -23, 47), "elbow_l": "d", "elbow_r": "d1b1"},
        "props": [*RACKET, ("floor", 0, 0, 34)],
    },
    "medicine-ball-slam": {
        "start": {"hip": (0, 0, 52), "leg_l": (0, 7, 4), "leg_r": (0, -7, 4), "arm_l": ("u6f1", "u3r1"), "arm_r": ("u6f1", "u3l1")},
        "end": {"hip": (-12, 0, 33), "torso": "f6u2", "head": "f3d.4", "leg_l": (0, 8, 3), "leg_r": (0, -8, 3), "arm_l": ("d3f1", "d3r1"), "arm_r": ("d3f1", "d3l1"), "ball": 1},
        "props": [("ball", "hands", 6.5, 30), ("floor", 0, 0, 28)],
    },
    "medicine-ball-chest-pass": {
        "base": {"hip": (-14, 0, 47), "torso": "u8f1", "leg_l": (-2, 6, 3), "leg_r": (-24, -6, 4)},
        "start": {"arm_l": (2, 5, 68), "arm_r": (2, -5, 68), "elbow_l": "d1l1", "elbow_r": "d1r1", "props": [("ball", "hands", 6, 30)]},
        "end": {"arm_l": "f8u.6r1", "arm_r": "f8u.6l1", "props": [("ball", ("hands", (15, 0, 1)), 6, 30)]},
        "props": [("line", (46, 0, 0), (46, 0, 92), 1.5, -100), ("floor", 4, 0, 42)],
    },
    "medicine-ball-rotational-throw": {
        "yaw": 74,
        "start": {"hip": (0, -8, 42), "torso": "u8f1r1", "shoulders": "l2f1.6", "leg_l": (4, 12, 3), "leg_r": (2, -20, 3), "arm_l": (6, -28, 46), "arm_r": (4, -30, 46), "props": [("ball", "hands", 6.2, 30)]},
        "end": {"hip": (0, 2, 45), "torso": "u8f1l1", "shoulders": "l2b1.6", "leg_l": (4, 14, 3), "leg_r": (0, -20, 4), "toe_r": "l1f1d.6", "arm_l": "l5f2u.6", "arm_r": "l5f2u.6", "face": "l1f1", "props": [("ball", ("hands", (0, 14, 2)), 6.2, 30)]},
        "props": [("line", (0, 66, 0), (0, 66, 90), 1.5, -100), ("floor", 0, 14, 52)],
    },
    "medicine-ball-overhead-throw": {
        "start": {"hip": (-16, 0, 48), "torso": "u8b1.4", "leg_l": (-4, 6, 3), "leg_r": (-28, -6, 4), "arm_l": ("u4f1", "b3u1"), "arm_r": ("u4f1", "b3u1"), "props": [("ball", "hands", 6, -10)]},
        "end": {"hip": (-12, 0, 47), "torso": "u8f3", "leg_l": (0, 6, 3), "leg_r": (-28, -6, 5), "toe_r": "f2d1", "arm_l": "f4u3", "arm_r": "f4u3", "props": [("ball", ("hands", (15, 0, 6)), 6, 30)]},
        "props": [("line", (46, 0, 0), (46, 0, 110), 1.5, -100), ("floor", 4, 0, 42)],
    },
    # --- Strength
    "band-external-rotation": {
        "yaw": 84, "base": {"hip": (0, 0, 50.5), **BOTH_DOWN, "arm_l": "d"},
        "start": {"arm_r": ("d", "l2f1")}, "end": {"arm_r": ("d", "r3f1")},
        "props": [("line", (2, 40, 62), "hand_r", 1.3, 20), ("line", (2, 40, 30), (2, 40, 94), 2.2, -60), ("floor", 0, 8, 34)],
    },
    "single-leg-glute-bridge": {
        "yaw": 14,
        "base": {"torso": "b", "leg_l": (24, 6, 3), "knees": "u"},
        "start": {"hip": (0, 0, 6), "leg_r": "f6u2", "toe_r": "u1f1", "arm_l": "f6l1", "arm_r": "f6r1"},
        "end": {"hip": (3, 0, 21), "torso": "b6d3.6", "head": "b", "leg_r": "f6u3.4", "toe_r": "u1f1", "arm_l": "f6l1d.6", "arm_r": "f6r1d.6"},
        "props": [("floor", 4, 0, 50)],
    },
    "hamstring-walkout": {
        "yaw": 14,
        "base": {"torso": "b6d3", "head": "b", "knees": "u", "toes": "f1u1.6", "arm_l": "f6l1d.4", "arm_r": "f6r1d.4"},
        "start": {"hip": (0, 0, 19), "leg_l": (22, 5, 3), "leg_r": (22, -5, 3)},
        "end": {"hip": (0, 0, 16), "leg_l": (41, 5, 3), "leg_r": (43, -5, 3)},
        "props": [("floor", 4, 0, 52)],
    },
    "step-down": {
        "yaw": 14,
        "base": {"toe_l": "f2u.6", "arm_l": "f1d.3", "arm_r": "f1d.3"},
        "start": {"hip": (-3, 0, 71), "leg_r": (-2, -5, 25), "leg_l": "d5f1.6"},
        "end": {"hip": (-9, 0, 50), "torso": "u7f3", "leg_r": (-2, -5, 25), "leg_l": (22, 5, 5)},
        "props": [("box", -22, 8, -13, 13, 0, 22, -20), ("floor", 6, -8, 34)],
    },
    "band-chest-press": {
        "base": {"hip": (0, 0, 49), "leg_l": (9, 6, 3), "leg_r": (-9, -6, 3)},
        "start": {"arm_l": (6, 11, 69), "arm_r": (6, -11, 69), "elbow_l": "b2l1d1", "elbow_r": "b2r1d1"},
        "end": {"arm_l": "f8r.6", "arm_r": "f8l.6"},
        "props": [("line", (-46, 0, 70), "hand_l", 1.2, -60), ("line", (-46, 0, 70), "hand_r", 1.2, 30), ("line", (-46, 0, 40), (-46, 0, 96), 2.2, -60), ("floor", -8, 0, 40)],
    },
    "kettlebell-one-arm-press": {
        "yaw": 72, "base": {"hip": (0, 0, 50.5), **BOTH_DOWN, "arm_l": "d"},
        "start": {"arm_r": ("d3f1r1.4", "u5b.6l.6")}, "end": {"arm_r": "u"},
        "props": [("ball", ("hand_r", (-2, -5, 1)), 5, 25), ("floor", 0, 0, 24)],
    },
    "band-lateral-raise": {
        "yaw": 82, "base": {"hip": (0, 0, 50.5), "leg_l": "d7l1", "leg_r": "d7r1"},
        "start": {"arm_l": "d6l1", "arm_r": "d6r1"}, "end": {"arm_l": "l8d.6f1", "arm_r": "r8d.6f1"},
        "props": [("line", (3, 9, 2), "hand_l", 1.2, 30), ("line", (3, -9, 2), "hand_r", 1.2, 30), ("floor", 0, 0, 28)],
    },
    "band-triceps-pushdown": {
        "base": {"hip": (0, 0, 49), "torso": "u8f1", "leg_l": (3, 6, 3), "leg_r": (-3, -6, 3)},
        "start": {"arm_l": ("d6f1", "f3u2"), "arm_r": ("d6f1", "f3u2")}, "end": {"arm_l": ("d6f1", "d5f1"), "arm_r": ("d6f1", "d5f1")},
        "props": [("line", (30, 0, 106), "hand_l", 1.2, -20), ("line", (30, 0, 106), "hand_r", 1.2, 30), ("line", (30, 0, 0), (30, 0, 110), 2.2, -60), ("floor", 6, 0, 32)],
    },
    "wrist-curl": {
        "yaw": 30,
        "base": {"hip": (-24, 0, 27), "torso": "f4u7", "leg_l": (2, 8, 3), "leg_r": (2, -8, 3), "arm_l": (3, 8, 33), "arm_r": (3, -8, 33), "elbows": "d1b1"},
        "start": {"hand_l": "d2f1", "hand_r": "d2f1"}, "end": {"hand_l": "u2f1", "hand_r": "u2f1"},
        "props": [("line", "hand_l", "hand_r", 1.6, 30), *plate("hands", 5.5), ("box", -44, -16, -13, 13, 0, 21), ("floor", -8, -9, 36)],
    },
    "wrist-extension": {
        "yaw": 30,
        "base": {"hip": (-24, 0, 27), "torso": "f4u7", "leg_l": (2, 8, 3), "leg_r": (2, -8, 3), "arm_l": ("d2b1", "f3d.4"), "arm_r": (3, -8, 33), "elbow_r": "d1b1"},
        "start": {"hand_r": "d2f1"}, "end": {"hand_r": "u2f1"},
        "props": [("ball", "hand_r", 4.4, 40), ("ball", "hand_r", 0.5, 60), ("box", -44, -16, -13, 13, 0, 21), ("floor", -8, -9, 36)],
    },
    "curl-up": {
        "yaw": 12, "pitch": 10,
        "base": {"hip": (0, 0, 6), "leg_l": (22, 6, 3), "knee_l": "u", "leg_r": "f9d.6", "toe_r": "u1f.3", "arm_l": ("f4l2", "f1d1r2"), "arm_r": ("f4r2", "f1d1l2")},
        "start": {"torso": "b", "head": "b"}, "end": {"waist": "b", "torso": "b4u1", "head": "b3u1.5"},
        "props": [("floor", 4, 0, 46)],
    },
    "machine-crunch": {
        "yaw": 14,
        "base": {"hip": (-10, 0, 30), "leg_l": (15, 6, 8), "leg_r": (15, -6, 8), "elbows": "f1d1"},
        "start": {"torso": "u", "arm_l": (-1, 9, 70), "arm_r": (-1, -9, 70)},
        "end": {"waist": "u6f1", "torso": "f5u4", "head": "f4u2", "arm_l": (23, 9, 50), "arm_r": (23, -9, 50)},
        "props": [
            ("box", -24, 4, -11, 11, 16, 23), ("line", (-22, 0, 22), (-22, 0, 92), 3.4, -60),
            ("line", (-10, 0, 0), (-10, 0, 16), 3, -60), ("line", "hand_l", "hand_r", 2.6, 30), ("floor", -2, 0, 34),
        ],
    },
    "suitcase-carry": {
        "yaw": 32, "base": {"hip": (0, 0, 50), "arm_l": ("d3l1", "d3f1"), "arm_r": "d"},
        "start": {"leg_l": (14, 5, 3), "leg_r": (-13, -5, 5), "toe_r": "f2d1"}, "end": {"leg_r": (14, -5, 3), "leg_l": (-13, 5, 5), "toe_l": "f2d1"},
        "props": [*dumbbell("hand_r"), ("floor", 0, 0, 32)],
    },
    "single-leg-dumbbell-hip-thrust": {
        "yaw": 14,
        "base": {"leg_l": (24, 6, 3), "knees": "u", "near_torso": 2},
        "start": {"hip": (0, 0, 12), "torso": "b5u5", "head": "b2u5", "leg_r": ("f3u2", "f5d1"), "arm_l": (0, 10, 22), "arm_r": (0, -10, 22), "elbows": "u1b1"},
        "end": {"hip": (3, 0, 27), "torso": "b", "head": "b5u1.6", "leg_r": ("f6u1", "f6u.6"), "arm_l": (0, 10, 33), "arm_r": (0, -10, 33), "elbows": "u1b1"},
        "props": [("line", ("hip", (1, -11, 8)), ("hip", (1, 11, 8)), 1.6, 40), ("ball", ("hip", (1, -11, 8)), 4, 41), ("box", -46, -20, -16, 16, 0, 20, -20), ("floor", 0, -8, 46)],
    },
    "kettlebell-front-squat": {
        "yaw": 38,
        "base": {"toe_l": "f3l1", "toe_r": "f3r1", "arm_l": ("d3f2", "u4r1"), "arm_r": ("d3f2", "u4l1")},
        "start": {"hip": (0, 0, 49.5), "leg_l": (2, 9, 3), "leg_r": (2, -9, 3)},
        "end": {"hip": (-11, 0, 24), "torso": "u5f2", "leg_l": (2, 10, 3), "leg_r": (2, -10, 3), "knee_l": "f3l1", "knee_r": "f3r1"},
        "props": [("ball", ("hand_l", (1, 5, -4)), 4.6, 10), ("ball", ("hand_r", (1, -5, -4)), 4.6, 30), ("floor", 0, 0, 26)],
    },
    "stiff-leg-deadlift": {
        "base": {"leg_l": (0, 6, 3), "leg_r": (0, -6, 3)},
        "start": {"hip": (0, 0, 50), "arm_l": "d8f1", "arm_r": "d8f1"},
        "end": {"hip": (-9, 0, 48), "torso": "f8d1", "head": "f5u1", "arm_l": "d", "arm_r": "d"},
        "props": [("line", "hand_l", "hand_r", 1.6, -10), *plate("hands"), ("floor", 0, 0, 34)],
    },
    "glute-ham-raise": {
        "yaw": 14,
        "base": {"toes": "d", "soles": "b", "arm_l": ("d1f1", "u1r.6"), "arm_r": ("d1f1", "u1l.6")},
        "start": {"hip": (22, 0, 34), "torso": "f", "leg_l": ("b8d.4", "b"), "leg_r": ("b8d.4", "b"), "arm_l": ("d2f1", "f1u2"), "arm_r": ("d2f1", "f1u2")},
        "end": {"hip": (4, 0, 56), "torso": "u8f1.4", "leg_l": ("d8b1.6", "b"), "leg_r": ("d8b1.6", "b"), "arm_l": ("d3f1", "u3f.4"), "arm_r": ("d3f1", "u3f.4")},
        "props": [("ball", (2, -8, 25), 6, -10), ("line", (2, 0, 0), (2, 0, 20), 2.4, -60), ("line", (-24, 0, 0), (-24, 0, 38), 2.4, -60), ("line", (-24, -9, 38), (-24, 9, 38), 3.4, 30), ("floor", 0, 0, 40)],
    },
    "wall-tibialis-raise": {
        "yaw": 14,
        "base": {"hip": (-9, 0, 47), "torso": "u9b.6", "leg_l": (10, 5, 3), "leg_r": (10, -5, 3), "arm_l": "d", "arm_r": "d"},
        "start": {"toes": "f"}, "end": {"toes": "f2u2", "soles": "d2f1"},
        "props": [("line", (-17, 0, 0), (-17, 0, 98), 1.5, -100), ("floor", 0, 0, 30)],
    },
    "band-dorsiflexion": {
        "yaw": 18, "pitch": 10,
        "base": {**SITTING, "leg_r": "f9d.5", "leg_l": (24, 7, 3), "knee_l": "u", "sole_r": "f"},
        "start": {"toe_r": "u1f1.3", "sole_r": "f1d1"}, "end": {"toe_r": "u2b1", "sole_r": "f2u.6"},
        "props": [("line", ("foot_r", (4, 0, 6)), (80, 0, 5), 1.3, 30), ("line", (80, 0, 0), (80, 0, 26), 2.4, -60), ("floor", 30, 0, 52)],
    },
    "heel-walk": {
        "yaw": 18, "base": {"hip": (0, 0, 50), "toes": "f2u1.6", "soles": "d2f1", "arm_l": "d5b.6", "arm_r": "d5f.6"},
        "start": {"leg_l": (12, 5, 3.4), "leg_r": (-9, -5, 3.4)}, "end": {"leg_r": (12, -5, 3.4), "leg_l": (-9, 5, 3.4), "arm_l": "d5f.6", "arm_r": "d5b.6"},
        "props": [("floor", 0, 0, 32)],
    },
    # --- Flexibility
    "jefferson-curl": {
        "yaw": 14,
        "base": {"leg_l": (0, 5, 15), "leg_r": (0, -5, 15)},
        "start": {"hip": (0, 0, 62), "arm_l": "d9f1", "arm_r": "d9f1"},
        "end": {"hip": (-9, 0, 60), "waist": "f3u1", "torso": "f3d4", "head": "d5f1.5", "face": "b1d.4", "near_head": 60, "arm_l": "d9b1", "arm_r": "d9b1"},
        "props": [("box", -13, 8, -12, 12, 0, 12, -40), *dumbbell("hands"), ("floor", 0, 0, 30)],
    },
    "seated-straddle-good-morning": {
        "yaw": 38, "pitch": 20,
        "base": {"hip": (0, 0, 6), "leg_l": (33, 32, 3), "leg_r": (33, -32, 3), "knees": "u", "toes": "u", "soles": "f", "arm_l": ("d3f1", "u2f.6r2"), "arm_r": ("d3f1", "u2f.6l2")},
        "start": {"torso": "u"}, "end": {"torso": "f5u3", "head": "f3u3"},
    },
    "atg-split-squat": {
        "yaw": 14,
        "base": {"leg_l": (16, 6, 11), "leg_r": (-34, -6, 6), "toe_r": "f1d1", "arm_l": "d", "arm_r": "d"},
        "start": {"hip": (-8, 0, 43)}, "end": {"hip": (6, 0, 25)},
        "props": [("box", 8, 32, -2, 14, 0, 8, -40), ("floor", -4, 0, 42)],
    },
    "contract-relax-hamstring-stretch": {
        "yaw": 12, "pitch": 10,
        "base": {"hip": (0, 0, 6), "torso": "b", "leg_l": "f9d.6", "toe_l": "u1f.3"},
        "start": {"leg_r": "u5f4", "toe_r": "u1b2", "sole_r": "f1u1", "arm_r": ("u2f2", "u1f3"), "arm_l": ("u2f2", "u1f3")},
        "end": {"leg_r": "u8f.4", "toe_r": "b4u1", "sole_r": "u", "arm_r": ("u3f1", "u2f2"), "arm_l": ("u3f1", "u2f2")},
        "props": [("line", "hand_r", ("foot_r", (0, 0, 0)), 1.2, 60), ("line", "hand_l", ("foot_r", (0, 0, 0)), 1.2, -10), ("floor", 0, -8, 50)],
    },
    "double-knee-to-chest": {
        "yaw": 14, "pitch": 10,
        "base": {"hip": (0, 0, 6), "torso": "b"},
        "start": {"leg_l": (22, 6, 3), "leg_r": (22, -6, 3), "knees": "u", "arm_l": "f6l1", "arm_r": "f6r1"},
        "end": {"hip": (0, 0, 8), "leg_l": ("b3u3", "f3d.6"), "leg_r": ("b3u3", "f3d.6"), "toes": "f1u1", "arm_l": (-8, 7, 24), "arm_r": (-8, -7, 24), "elbows": "u1f.4"},
        "props": [("floor", 0, -8, 40)],
    },
    "supine-trunk-rotation": {
        "yaw": 62, "pitch": 48,
        "base": {"hip": (0, 0, 6), "torso": "b", "arm_l": "l", "arm_r": "r", "shoulders": "l", "face": "u"},
        "start": {"leg_l": (19, 4, 3), "leg_r": (19, -4, 3), "knees": "u"},
        "end": {"hips": "u2l1", "leg_l": ("r3f1.4u.5", "f3d.3"), "leg_r": ("r3f1.4", "f3"), "toes": "f"},
    },
    "seated-trunk-rotation": {
        "yaw": 58, "pitch": 14,
        "base": {"hip": (0, 0, 30), "leg_l": ("f", "d"), "leg_r": ("f", "d")},
        "start": {"arm_l": ("d2f2", "r3u1"), "arm_r": ("d2f2", "l3u1")},
        "end": {"shoulders": "l2b2.4", "arm_l": ("d2f1l1", "b1f2r1u1"), "arm_r": ("d2f1l2", "l2b1u1")},
        "props": [("box", -16, 12, -15, 15, 0, 25, -40)],
    },
    "kettlebell-windmill": {
        "yaw": 74, "pitch": 6,
        "base": {"leg_l": (6, 15, 3), "leg_r": (-4, -13, 3), "toe_l": "f2l1", "toe_r": "f2l1"},
        "start": {"hip": (0, 0, 48), "arm_r": "u", "arm_l": "d6l1"},
        "end": {"hip": (-5, -7, 46), "torso": "l6f3u1.4", "shoulders": "d", "head": "l5f3u2", "face": "u3f1", "arm_r": "u", "arm_l": "d"},
        "props": [("ball", ("hand_r", (-2, -4, 0)), 5, 25), ("floor", 0, 0, 30)],
    },
}
