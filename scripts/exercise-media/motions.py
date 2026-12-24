"""Key positions of the animated clips made by `animate.py`.

`keys` is a list of (seconds to get there, phase name, position[, easing]); the first one is
where the clip starts. Axes, units and position fields are those of `figures.py`. The last
position is the first one again, or the clip fades back to it (`fade`). `slow` stretches the
times (1.25 by default) so that each phase can be read.
"""

from __future__ import annotations

import math

from poses import RACKET

SIDE = {"l": 1, "r": -1}


def two(name: str, left, right=None) -> dict:
    return {name + "_l": left, name + "_r": left if right is None else right}


HANG = two("arm", ("d6b.6", "d5f1"))
BACK = two("arm", "b8d8")
FORWARD = two("arm", ("f2d1", "f4d.4"))
UP = two("arm", ("u6f1", "u"))
ELBOWS = two("arm", ("d4b1", "f1d.6"))
RUN_L = {"arm_l": ("d2f1", "f2u2"), "arm_r": ("d1b1.4", "d1f1.4")}  # left hand in front
RUN_R = {"arm_r": ("d2f1", "f2u2"), "arm_l": ("d1b1.4", "d1f1.4")}


def feet(x: float, z: float = 0.0, wide: float = 6, lift: float = 0.0) -> dict:
    return {"leg_l": (x, wide, z + 3 + lift), "leg_r": (x, -wide, z + 3 + lift), **({"toes": "f3d1.6"} if lift else {})}


def stand(x: float = 0, z: float = 0, **o) -> dict:
    return {"hip": (x, 0, z + 50), **feet(x, z), **HANG, **o}


def load(x: float = 0, z: float = 0, **o) -> dict:
    """Loaded, arms behind."""
    return {"hip": (x - 9, 0, z + 34), "torso": "f7u10", "head": "f3u10", **feet(x, z), **BACK, **o}


def push(x: float = 0, z: float = 0, **o) -> dict:
    """Last contact with the floor: everything straight, on the toes."""
    return {"hip": (x + 1, 0, z + 53.5), "torso": "u9f1", **feet(x, z, lift=3.6), **two("arm", "f3d.6"), **o}


def air(x: float = 0, h: float = 20, **o) -> dict:
    return {"hip": (x, 0, 50 + h), "leg_l": "d", "leg_r": "d", "toes": "f3d4", **UP, **o}


def touch(x: float = 0, z: float = 0, **o) -> dict:
    """First contact when coming down."""
    return {"hip": (x - 2, 0, z + 48), "torso": "u8f1.4", **feet(x, z), **FORWARD, **o}


def land(x: float = 0, z: float = 0, **o) -> dict:
    """Landing held: hips back, knees over the feet, arms in front."""
    return {"hip": (x - 9, 0, z + 34), "torso": "f6u10", "head": "f2u10", **feet(x, z), **FORWARD, **o}


def one_leg(side: str, x: float, y: float = 0.0, z: float = 38.0, **o) -> dict:
    """Balanced on one leg, slightly bent, with the other one folded behind."""
    s, other = SIDE[side], "r" if side == "l" else "l"
    return {
        "hip": (x - 5, y - s * 3, z), "torso": "u7f2.6", f"leg_{side}": (x, y, 3), f"leg_{other}": ("d5f1", "b5u.3"),
        f"toe_{other}": "d1b1", **FORWARD, **o,
    }


def lunge(front: str, z: float = 28) -> dict:
    back = "r" if front == "l" else "l"
    return {
        "hip": (0, 0, z), f"leg_{front}": (20, SIDE[front] * 5, 3), f"leg_{back}": (-26, SIDE[back] * 5, 6),
        f"knee_{back}": "d1f1", f"toe_{back}": "f1d1", **(RUN_R if front == "l" else RUN_L),
    }


def stride(front: str, x: float, h: float) -> dict:
    """Flying between two steps: `front` knee high, the other leg long behind."""
    back = "r" if front == "l" else "l"
    return {
        "hip": (x, 0, h), "torso": "u8f1.6", f"leg_{front}": ("f5d1.4", "d4b1"), f"leg_{back}": ("b2d3", "b3d2.4"),
        f"toe_{back}": "d2f1", **(RUN_R if front == "l" else RUN_L),
    }


def step(foot: str, x: float, behind: bool, z: float = 46) -> dict:
    """On one foot while running: hips behind it when it lands, ahead when it pushes."""
    other = "r" if foot == "l" else "l"
    hip = x - 9 if behind else x + 11
    free = ("d5b1", "b4d1.6") if behind else ("f5d2", "d4b1")
    return {
        "hip": (hip, 0, z), "torso": "u8f1.6", f"leg_{foot}": (x, SIDE[foot] * 4, 3 if behind else 6), f"toe_{foot}": "f1" if behind else "f3d2",
        f"leg_{other}": free, f"toe_{other}": "d1b.6" if behind else "f2d1", **(RUN_L if (foot == "l") == behind else RUN_R),
    }


def lunge_ball(hands: tuple, ball, hip=(-14, 0, 47), torso: str = "u8f1", back_heel: float = 4, **o) -> dict:
    """Split stance facing a wall."""
    return {
        "hip": hip, "torso": torso, "leg_l": (-2, 6, 3), "leg_r": (-24, -6, back_heel), "toe_r": "f3d1" if back_heel > 4 else "f",
        "arm_l": hands[0], "arm_r": hands[1], "elbow_l": "d1l1", "elbow_r": "d1r1", "ball": ball, **o,
    }


def side_on(y_hip: float, z: float, l: float, r: float, **o) -> dict:
    """Athletic stance seen from the front, feet at `l` and `r` across."""
    return {
        "hip": (-6, y_hip, z), "torso": "u7f3", "leg_l": (0, l, 3), "leg_r": (0, r, 3), "knee_l": "f3l1", "knee_r": "f3r1",
        **two("arm", ("d2f1", "f3u.6")), **o,
    }


def bound(side: str, y: float, z: float = 37, **o) -> dict:
    """Lateral landing (or loading) on one leg, seen from the front."""
    s, other = SIDE[side], "r" if side == "l" else "l"
    out = "l" if s > 0 else "r"
    into = "r" if s > 0 else "l"
    return {
        "hip": (-6, y - s * 5, z), "torso": "u6f2.4", f"leg_{side}": (2, y, 3), f"leg_{other}": (f"d3{into}1f1", "b3d1"), f"toe_{other}": "d1b1",
        f"arm_{side}": ("d1f1", f"f1{into}1"), f"arm_{other}": (f"d2{into}1b1", "d1f1"), f"knee_{side}": f"f4{out}.4", **o,
    }


def cross_air(to: str, y: float, h: float) -> dict:
    """Flying sideways towards `to`."""
    s, other = SIDE[to], "r" if to == "l" else "l"
    a, b = ("l", "r") if s > 0 else ("r", "l")
    return {
        "hip": (-5, y, h), "torso": "u7f2", f"leg_{to}": (f"d4{a}2f1", f"d5{a}1"), f"leg_{other}": (f"d4{b}2", f"d4{b}2b1"),
        f"toe_{other}": f"d2{b}1", f"arm_{to}": (f"d1{a}2", f"f1{a}1"), f"arm_{other}": (f"d1{b}2", f"d1f1{b}1"),
    }


def rope(t: float, joints: dict) -> list[tuple]:
    """A turning rope: a wide arc from hand to hand. One turn per jump."""
    a = math.pi * 0.5 - 2 * math.pi * (t / ROPE_TURN)
    l, r = joints["hand_l"], joints["hand_r"]
    points = []
    for i in range(13):
        v = i / 12
        reach = 58 * math.sin(math.pi * v) ** 0.62
        y = l[1] + (r[1] - l[1]) * v + math.sin(2 * math.pi * v) * 9
        mid_x, mid_z = (l[0] + r[0]) / 2, (l[2] + r[2]) / 2
        points.append((mid_x + reach * math.cos(a), y, max(0.6, mid_z + reach * math.sin(a))))
    return [("line", p, q, 1.2, 0) for p, q in zip(points, points[1:])]


ROPE_TURN = 0.56
FLOOR = lambda x=0, y=0, half=34: ("floor", x, y, half)
WALL = ("line", (46, 0, 0), (46, 0, 100), 1.5, -100)


def pogo(contact: dict, top: dict, times: int) -> list[tuple]:
    keys = [(0, "", contact)]
    for i in range(times):
        name = "Contacto muy corto" if i % 2 == 0 else "Rodillas casi rectas"
        keys += [(0.24, name, top, "up"), (0.22, name, contact, "down"), (0.05, name, contact)]
    return keys


TOES = {"hip": (0, 0, 52.3), **feet(0, lift=2.4), **ELBOWS}
TOES_UP = {"hip": (0, 0, 65), "leg_l": "d", "leg_r": "d", "toes": "f3d2", **ELBOWS}
ONE = {"leg_l": ("d5f2", "b3d1.4"), "toe_l": "d1b1", **ELBOWS}
PLANK = {
    "yaw": 14, "pitch": 9, "head": "f8u1", "leg_l": (-48.8, 4, 5), "leg_r": (-48.8, -4, 5), "toes": "d1f.5", "soles": "b1d.5",
    "hand_l": "f", "hand_r": "f", "elbows": "b2u1", "knees": "d",
}


def plank(chest_z: float, hands_z: float = 3) -> dict:
    hip_z = 5 + (chest_z - 5) * 0.63
    slope = f"f27u{max(chest_z - hip_z, 0.1):.2f}"
    return {**{k: v for k, v in PLANK.items() if k not in ("yaw", "pitch")}, "hip": (-1.5, 0, hip_z), "torso": slope, "arm_l": (27, 12, hands_z), "arm_r": (27, -12, hands_z)}


def knees_run() -> list[tuple]:
    def up(side: str) -> dict:
        other = "r" if side == "l" else "l"
        return {"hip": (0, 0, 52.5), f"leg_{side}": ("f8d.8", "d5b.4"), f"toe_{side}": "f3u.6", f"leg_{other}": (0, SIDE[other] * 5, 5.6), f"toe_{other}": "f3d1.4", **(RUN_R if side == "l" else RUN_L)}

    a, b = up("l"), up("r")
    keys = [(0, "", a)]
    for name in ("Rodilla a la cadera", "Tronco alto", "Brazo contrario"):
        keys += [(0.32, name, b), (0.32, name, a)]
    return keys


def ladder_feet() -> list[tuple]:
    """In and out of three gaps of the ladder, moving forward."""
    keys = [(0, "", {"hip": (-34, 0, 44), "torso": "u8f2", "leg_l": (-32, 5, 3), "leg_r": (-32, -5, 3), **RUN_L})]
    left, right = -32.0, -32.0
    for i in range(6):
        x = -14 + 14 * (i // 2)
        side = "l" if i % 2 == 0 else "r"
        before = {"l": left, "r": right}[side]
        spot = {"leg_l": (left, 5, 3), "leg_r": (right, -5, 3)}
        mid = {**spot, f"leg_{side}": ((before + x) / 2, SIDE[side] * 5, 11)}
        left, right = (x, right) if side == "l" else (left, x)
        hip = (left + right) / 2 - 2
        name = "Un pie, luego el otro" if i < 3 else "Apoyos cortos y ligeros"
        arms = RUN_R if side == "l" else RUN_L
        keys.append((0.17, name, {"hip": (hip - 4, 0, 45.5), "torso": "u8f2", **mid, **arms}, "lin"))
        keys.append((0.15, name, {"hip": (hip, 0, 44), "torso": "u8f2", "leg_l": (left, 5, 3), "leg_r": (right, -5, 3), **arms}, "lin"))
    keys.append((0.6, "Apoyos cortos y ligeros", keys[-1][2]))
    return keys


def shuffle() -> list[tuple]:
    """Three pushes to the left without crossing the feet, and back."""
    def at(y: float, open_: bool, z: float = 38) -> dict:
        half = 17 if open_ else 8
        return side_on(y, z, y + half, y - half)

    def lift(y: float, side: str, open_: bool) -> dict:
        p = at(y, open_, 38.5)
        q = p[f"leg_{side}"]
        return {**p, f"leg_{side}": (q[0], q[1], 7)}

    keys = [(0, "", at(-30, True))]
    for sign, name in ((1, "Empuja con la pierna de atrás"), (-1, "No cruces los pies")):
        lead, trail = ("l", "r") if sign > 0 else ("r", "l")
        for i in range(3):
            y = sign * (-30 + 20 * i)
            keys += [(0.16, name, lift(y + sign * 8, trail, False)), (0.1, name, at(y + sign * 9, False)), (0.16, name, lift(y + sign * 18, lead, True)), (0.1, name, at(y + sign * 20, True))]
        keys.append((0.35, "Cadera baja al frenar", {**keys[-1][2], "hip": (-8, sign * 32, 34)}))
    keys.append((0.3, "Cadera baja al frenar", at(-30, True)))
    return keys


def line_hops() -> list[tuple]:
    def spot(y: float) -> dict:
        return {"hip": (-4, y * 0.55, 45), "torso": "u8f1.4", "leg_l": (0, y + 3.6, 3), "leg_r": (0, y - 3.6, 3), **ELBOWS}

    top = {"hip": (-4, 0, 54), "torso": "u8f1.4", "leg_l": ("d6f2", "d6b2"), "leg_r": ("d6f2", "d6b2"), "toes": "f2d2", **ELBOWS}
    keys = [(0, "", spot(-13))]
    for name in ("Pies juntos", "Tronco quieto", "Contactos cortos"):
        for y in (13, -13):
            keys += [(0.18, name, top, "up"), (0.17, name, spot(y), "down"), (0.05, name, spot(y))]
    return keys


def bounds() -> list[tuple]:
    keys = [(0, "", step("r", -96, False))]
    x = -96
    for i, foot in enumerate("lrl"):
        name = ("Empuja lejos", "Rodilla arriba", "Pisa bajo la cadera")[i]
        nxt = x + 62
        keys += [
            (0.26, name, stride(foot, x + 32, 58), "up"),
            (0.26, name, step(foot, nxt, True), "down"),
            (0.16, name, step(foot, nxt, False), "lin"),
        ]
        x = nxt
    keys.append((0.26, "Pisa bajo la cadera", stride("r", x + 32, 58), "up"))
    return keys


def skips() -> list[tuple]:
    def high(knee: str, x: float) -> dict:
        other = "r" if knee == "l" else "l"
        return {
            "hip": (x, 0, 68), f"leg_{other}": "d", f"toe_{other}": "f3d4", f"leg_{knee}": ("f6u.4", "d5b.6"),
            f"arm_{other}": ("f2u5", "u5f1"), f"arm_{knee}": ("d1b1.4", "d1f1.4"),
        }

    keys = [(0, "", step("r", -60, False, 50))]
    x = -60
    for knee, foot, name in (("l", "r", "Rodilla y brazo contrario"), ("r", "l", "Sube, no corras")):
        keys += [
            (0.32, name, high(knee, x + 20), "up"),
            (0.3, "Cae sobre el mismo pie", step(foot, x + 34, True, 47), "down"),
            (0.2, "Cae sobre el mismo pie", step(foot, x + 34, False, 48), "lin"),
            (0.2, "Paso y cambia", step(knee, x + 60, True, 47), "lin"),
            (0.18, "Paso y cambia", step(knee, x + 60, False, 50), "lin"),
        ]
        x += 60
    return keys


SLAM_UP = {"hip": (0, 0, 53), "leg_l": (0, 7, 5.6), "leg_r": (0, -7, 5.6), "toes": "f3d1.4", "arm_l": ("u6f1", "u3r1"), "arm_r": ("u6f1", "u3l1"), "ball": "hands"}
SLAM_DOWN = {"hip": (-12, 0, 36), "torso": "f6u3", "head": "f3u.4", "leg_l": (0, 8, 3), "leg_r": (0, -8, 3), "arm_l": ("d3f2", "d3r.6"), "arm_r": ("d3f2", "d3l.6")}
SLAM_PICK = {"hip": (-15, 0, 23), "torso": "f7u6", "head": "f3u1", "leg_l": (0, 9, 3), "leg_r": (0, -9, 3), "knee_l": "f3l1", "knee_r": "f3r1", "arm_l": (15, 7, 9), "arm_r": (15, -7, 9)}
ROT = {"leg_l": (4, 15, 3)}
ROT_BACK = {**ROT, "hip": (-2, -9, 39), "torso": "u8f1r1", "shoulders": "l2f1.8", "leg_r": (2, -19, 3), "arm_l": (8, -24, 44), "arm_r": (5, -27, 44), "elbows": "d1b1", "ball": "hands"}
ROT_HIP = {**ROT, "hip": (0, -1, 42), "hips": "l3b1", "torso": "u8f1", "shoulders": "l3f.8", "leg_r": (1, -19, 5), "toe_r": "f2l1d.6", "arm_l": (15, -14, 50), "arm_r": (12, -17, 50), "elbows": "d1b1", "ball": "hands"}
ROT_THROW = {**ROT, "hip": (0, 5, 45), "hips": "l2b1", "torso": "u8l.6", "shoulders": "l1b1", "leg_r": (0, -19, 6), "toe_r": "l1f1d.6", "arm_l": ("f1l2", "l5f1u.4"), "arm_r": ("f2l2", "l5f1u.4"), "face": "l2f1", "ball": "hands"}
SEAT = {"hip": (-26, 0, 27), "leg_l": (-3, 6, 3), "leg_r": (-3, -6, 3)}
SPLIT_ARMS = {"arm_l": (17, 6, 58), "arm_r": (13, -20, 56), "elbow_l": "d", "elbow_r": "d1b1"}


def hurdle(x: float) -> list[tuple]:
    return [("line", (x, 15, 0), (x, 15, 17), 1.8, -60), ("line", (x, -15, 0), (x, -15, 17), 1.8, 60), ("line", (x, 15, 17), (x, -15, 17), 1.8)]


CLEAR = {"torso": "u8f3", "leg_l": ("f6d1.4", "d4b2"), "leg_r": ("f6d1.4", "d4b2"), "toes": "f2d1", **two("arm", ("f1d1", "f2u1"))}
TUCK = {"hip": (0, 0, 70), "torso": "u8f1.4", "leg_l": ("f5u1.6", "d5b1"), "leg_r": ("f5u1.6", "d5b1"), "toes": "f2d1.4", **two("arm", ("f3d1", "f3u.6"))}
STEP_OFF = {"hip": (-14, 0, 75), "leg_l": (-14, 6, 28), "leg_r": ("f2d3", "d3f.4"), **HANG}
FALLING = {"hip": (12, 0, 62), "leg_l": ("d5f1", "d6b.4"), "leg_r": ("d5f1", "d6b.4"), "toes": "f3d1", **two("arm", ("d1f1", "f2d1"))}
BOX = ("box", -40, -8, -13, 13, 0, 25)

MOTIONS: dict[str, dict] = {
    # --- Learn to land
    "snap-down": {
        "props": [FLOOR(half=30)],
        "keys": [
            (0, "", {"hip": (0, 0, 54), **feet(0, lift=3.6), **UP}),
            (0.6, "Arriba, de puntillas", {"hip": (0, 0, 54), **feet(0, lift=3.6), **UP}),
            (0.13, "Baja de golpe", {"hip": (-4, 0, 45), "torso": "f3u10", **feet(0), **two("arm", "f3d.6")}, "lin"),
            (0.13, "Baja de golpe", load(), "lin"),
            (1.7, "Aguanta 2 segundos", load()),
            (0.6, "Vuelve arriba", {**stand(), **two("arm", "f3d.6")}),
            (0.5, "Vuelve arriba", {"hip": (0, 0, 54), **feet(0, lift=3.6), **UP}),
        ],
    },
    "drop-landing": {
        "yaw": 11, "fade": True, "props": [BOX, FLOOR(4, -9, 46)],
        "keys": [
            (0, "", stand(-18, 25)), (0.5, "Adelanta un pie", STEP_OFF), (0.35, "Adelanta un pie", STEP_OFF),
            (0.24, "Déjate caer", FALLING, "down"), (0.1, "Dos pies a la vez", touch(18), "lin"),
            (0.2, "Dobla cadera y rodillas", land(18), "up"), (1.6, "Quieto 2 segundos", land(18)), (0.4, "Quieto 2 segundos", land(18)),
        ],
    },
    # --- Up
    "pogo-jump": {"slow": 1, "props": [FLOOR(half=30)], "keys": pogo(TOES, TOES_UP, 6)},
    "countermovement-jump": {
        "props": [FLOOR(half=30)],
        "keys": [
            (0, "", stand()), (0.4, "Prepárate", stand()), (0.36, "Baja rápido", load()), (0.16, "Salta con todo", push(), "down"),
            (0.36, "Salta con todo", air(0, 24), "up"), (0.34, "Estírate", touch(), "down"), (0.2, "Cae suave", land(), "up"),
            (0.8, "Cae suave", land()), (0.6, "Recolócate", stand()), (0.3, "Recolócate", stand()),
        ],
    },
    "jump-squat": {
        "props": [FLOOR(half=30)],
        "keys": [
            (0, "", stand(0, 0, **FORWARD)), (0.6, "Baja a media sentadilla", land()), (0.18, "Empuja el suelo", push(), "down"),
            (0.34, "Empuja el suelo", air(0, 19, **BACK), "up"), (0.32, "Cae suave", touch(), "down"), (0.2, "Cae suave", land(), "up"),
            (0.35, "Rodillas en línea con los pies", land()), (0.6, "Recoloca los pies", stand(0, 0, **FORWARD)), (0.3, "Recoloca los pies", stand(0, 0, **FORWARD)),
        ],
    },
    "tuck-jump": {
        "props": [FLOOR(half=30)],
        "keys": [
            (0, "", stand()), (0.3, "Prepárate", stand()), (0.34, "Baja rápido", load()), (0.16, "Salta", push(), "down"),
            (0.34, "Rodillas arriba, pecho alto", TUCK, "up"), (0.12, "Rodillas arriba, pecho alto", TUCK), (0.32, "Baja las piernas", touch(), "down"),
            (0.2, "Cae sin ruido", land(), "up"), (0.8, "Cae sin ruido", land()), (0.6, "Recolócate", stand()),
        ],
    },
    "box-jump": {
        "yaw": 11, "fade": True, "props": [("box", 8, 42, -13, 13, 0, 30), FLOOR(-14, -9, 50)],
        "keys": [
            (0, "", stand(-20)), (0.3, "A un paso corto", stand(-20)), (0.34, "Baja rápido", load(-20)), (0.16, "Salta", push(-20), "down"),
            (0.34, "Salta", {"hip": (8, 0, 88), **{k: v for k, v in CLEAR.items() if k != "arm_l" and k != "arm_r"}, **two("arm", "f3u1")}, "up"),
            (0.2, "Pies enteros en el cajón", touch(26, 30), "down"), (0.2, "Pies enteros en el cajón", land(26, 30), "up"),
            (0.7, "Pies enteros en el cajón", land(26, 30)), (0.5, "Ponte de pie", stand(26, 30)), (0.9, "Baja andando", stand(26, 30)),
        ],
    },
    "seated-box-jump": {
        "yaw": 11, "fade": True, "props": [("box", 20, 52, -13, 13, 0, 26), ("box", -46, -20, -13, 13, 0, 21), FLOOR(-4, -9, 52)],
        "keys": [
            (0, "", {**SEAT, "torso": "u8f1", **HANG}), (0.4, "Sentado, pies firmes", {**SEAT, "torso": "u8f1", **HANG}),
            (0.4, "Brazos atrás", {**SEAT, "torso": "u7f4", **BACK}), (0.2, "Levántate de golpe", {**load(-3), "hip": (-14, 0, 36), **two("arm", "d1")}, "down"),
            (0.14, "Levántate de golpe", push(-3), "lin"), (0.32, "Salta", {"hip": (20, 0, 84), **CLEAR, **two("arm", "f3u1")}, "up"),
            (0.2, "Pies enteros en el cajón", touch(38, 26), "down"), (0.2, "Pies enteros en el cajón", land(38, 26), "up"),
            (0.7, "Pies enteros en el cajón", land(38, 26)), (0.5, "Baja andando", stand(38, 26)), (0.6, "Baja andando", stand(38, 26)),
        ],
    },
    "drop-jump": {
        "yaw": 11, "fade": True, "props": [BOX, FLOOR(4, -9, 46)],
        "keys": [
            (0, "", stand(-18, 25)), (0.45, "Da un paso, no saltes", STEP_OFF), (0.3, "Da un paso, no saltes", STEP_OFF),
            (0.24, "Déjate caer", FALLING, "down"), (0.08, "Toca y rebota", touch(18, 0, **HANG), "lin"),
            (0.09, "Toca y rebota", {**touch(18), "hip": (14, 0, 43)}, "lin"), (0.1, "Toca y rebota", push(18), "lin"),
            (0.36, "Arriba del todo", air(20, 24), "up"), (0.34, "Arriba del todo", touch(20), "down"),
            (0.2, "Cae suave", land(20), "up"), (1.3, "Cae suave", land(20)),
        ],
    },
    "hurdle-hop": {
        "fade": True, "props": [*hurdle(-22), *hurdle(32), FLOOR(2, 0, 88)],
        "keys": [
            (0, "", stand(-50)), (0.25, "Prepárate", stand(-50)), (0.32, "Carga", load(-50)), (0.14, "Salta", push(-50), "down"),
            (0.3, "Talones al glúteo", {**CLEAR, "hip": (-20, 0, 66)}, "up"), (0.28, "Talones al glúteo", touch(6), "down"),
            (0.09, "Rebota enseguida", {**touch(6), "hip": (2, 0, 43)}, "lin"), (0.1, "Rebota enseguida", push(6), "lin"),
            (0.3, "Tronco alto", {**CLEAR, "hip": (34, 0, 66)}, "up"), (0.28, "Tronco alto", touch(60), "down"),
            (0.2, "Cae suave", land(60), "up"), (1.1, "Cae suave", land(60)),
        ],
    },
    # --- Forward
    "broad-jump": {
        "fade": True, "props": [FLOOR(2, 0, 74)],
        "keys": [
            (0, "", stand(-44)), (0.35, "Prepárate", stand(-44)), (0.36, "Brazos atrás", load(-44)),
            (0.18, "Salta adelante y arriba", push(-44, 0, hip=(-34, 0, 50), torso="f5u7"), "down"),
            (0.28, "Salta adelante y arriba", {"hip": (-4, 0, 62), "torso": "f4u8", "leg_l": ("d5f1", "b3d3"), "leg_r": ("d5f1", "b3d3"), "toes": "f1d2", **UP}, "up"),
            (0.26, "Pies por delante", {"hip": (24, 0, 47), "torso": "f5u7", "leg_l": ("f3d1.6", "f1d3"), "leg_r": ("f3d1.6", "f1d3"), "toes": "f3u1", **FORWARD}, "down"),
            (0.12, "Clava la caída", {**land(44), "hip": (32, 0, 39)}, "lin"), (0.16, "Clava la caída", land(44), "up"), (1.6, "Quieto 2 segundos", land(44)),
        ],
    },
    "single-leg-hop": {
        "fade": True, "props": [FLOOR(0, 0, 62)],
        "keys": [
            (0, "", one_leg("r", -36, -4, 45)), (0.3, "Una pierna", one_leg("r", -36, -4, 45)), (0.34, "Dobla un poco", one_leg("r", -36, -4, 38, **BACK)),
            (0.16, "Salta adelante", {**one_leg("r", -36, -4, 51), "hip": (-28, 0, 51), "leg_r": (-36, -4, 6), "toe_r": "f3d2"}, "down"),
            (0.28, "Salta adelante", {**one_leg("r", 0), "hip": (-2, 0, 60), "leg_r": ("d5f1", "d4b1"), "toe_r": "f2d2"}, "up"),
            (0.26, "Misma pierna", {**one_leg("r", 32, -4, 46), "hip": (22, 0, 46)}, "down"), (0.2, "Rodilla alineada", one_leg("r", 32, -4, 37), "up"),
            (1.7, "Quieto 2 segundos", one_leg("r", 32, -4, 37)),
        ],
    },
    "single-leg-pogo": {
        "slow": 1,
        "props": [FLOOR(half=30)],
        "keys": pogo({"hip": (0, 1, 52.3), "leg_r": (0, -3, 5.4), "toe_r": "f3d1.6", **ONE}, {"hip": (0, 1, 62), "leg_r": "d", "toe_r": "f3d2", **ONE}, 6),
    },
    "split-squat-jump": {
        "props": [FLOOR(half=40)],
        "keys": [
            (0, "", lunge("r")), (0.5, "Zancada, tronco recto", lunge("r")),
            (0.2, "Salta", {**lunge("r"), "hip": (0, 0, 47), "leg_r": (20, -5, 5), "leg_l": (-24, 5, 9)}, "down"),
            (0.3, "Cambia en el aire", {"hip": (0, 0, 68), "leg_l": ("d6f1", "d5b1"), "leg_r": ("d6b.4", "d5b2"), "toes": "f1d2", **ELBOWS}, "up"),
            (0.28, "Cambia en el aire", {**lunge("l"), "hip": (0, 0, 42)}, "down"), (0.2, "Cae suave", lunge("l"), "up"), (0.8, "Estabiliza", lunge("l")),
            (0.2, "Salta", {**lunge("l"), "hip": (0, 0, 47), "leg_l": (20, 5, 5), "leg_r": (-24, -5, 9)}, "down"),
            (0.3, "Cambia en el aire", {"hip": (0, 0, 68), "leg_r": ("d6f1", "d5b1"), "leg_l": ("d6b.4", "d5b2"), "toes": "f1d2", **ELBOWS}, "up"),
            (0.28, "Cambia en el aire", {**lunge("r"), "hip": (0, 0, 42)}, "down"), (0.2, "Cae suave", lunge("r"), "up"), (0.3, "Estabiliza", lunge("r")),
        ],
    },
    "alternate-leg-bound": {"yaw": 12, "fade": True, "props": [FLOOR(20, 0, 140)], "keys": bounds()},
    "power-skip": {"yaw": 14, "fade": True, "props": [FLOOR(6, 0, 88)], "keys": skips()},
    # --- Sideways
    "lateral-bound": {
        "yaw": 78, "props": [FLOOR(0, 0, 58)],
        "keys": [
            (0, "", bound("r", -30)), (0.3, "Cadera atrás", bound("r", -30, 33)),
            (0.2, "Empuja de lado", {**bound("r", -30), "hip": (-4, -12, 46), "leg_r": (1, -30, 5), "toe_r": "f1d1"}, "down"),
            (0.26, "Empuja de lado", cross_air("l", 4, 55), "up"), (0.24, "Cae en la otra", {**bound("l", 30), "hip": (-5, 21, 44)}, "down"),
            (0.18, "Cae en la otra", bound("l", 30, 34), "up"), (1.4, "Quieto 2 segundos", bound("l", 30)),
            (0.3, "Cadera atrás", bound("l", 30, 33)),
            (0.2, "Empuja de lado", {**bound("l", 30), "hip": (-4, 12, 46), "leg_l": (1, 30, 5), "toe_l": "f1d1"}, "down"),
            (0.26, "Empuja de lado", cross_air("r", -4, 55), "up"), (0.24, "Cae en la otra", {**bound("r", -30), "hip": (-5, -21, 44)}, "down"),
            (0.18, "Cae en la otra", bound("r", -30, 34), "up"), (1.2, "Quieto 2 segundos", bound("r", -30)),
        ],
    },
    "skater-jump": {
        "yaw": 89, "props": [FLOOR(0, 0, 58)],
        "keys": [
            (0, "", bound("r", -30, 35, leg_l=("d4r1b1", "b2r2d1"))),
            *[k for _ in range(2) for side, y in (("l", 30), ("r", -30)) for k in (
                (0.18, "Empuja de lado", {**bound("r" if side == "l" else "l", -y), "hip": (-4, -y * 0.4, 45)}, "down"),
                (0.24, "Empuja de lado", cross_air(side, 0, 53), "up"),
                (0.22, "Pierna libre por detrás", bound(side, y, 42), "down"),
                (0.2, "Encadena con ritmo", bound(side, y, 35, **{("leg_r" if side == "l" else "leg_l"): ("d4l1b1", "b2l2d1") if side == "l" else ("d4r1b1", "b2r2d1")}), "up"),
            )],
        ],
    },
    "lateral-line-hop": {"slow": 1, "yaw": 74, "pitch": 24, "props": [("line", (-42, 0, 0), (44, 0, 0), 2.6, -200)], "keys": line_hops()},
    "lateral-shuffle": {"yaw": 80, "props": [FLOOR(0, 0, 66)], "keys": shuffle()},
    "split-step": {
        "yaw": 74, "pitch": 10, "props": [*RACKET, FLOOR(0, 10, 62)],
        "keys": [
            (0, "", side_on(0, 45, 10, -10, **SPLIT_ARMS)), (0.6, "Espera, pala delante", side_on(0, 45, 10, -10, **SPLIT_ARMS)),
            (0.2, "Va a golpear: salta poco", {"hip": (-2, 0, 58), "torso": "u8f1.6", "leg_l": "d6l1.4", "leg_r": "d6r1.4", "toes": "f3d2", **SPLIT_ARMS, "arm_l": (17, 6, 70), "arm_r": (13, -20, 68)}, "up"),
            (0.2, "Cae ancho y bajo", side_on(0, 42, 19, -19, **SPLIT_ARMS), "down"), (0.16, "Cae ancho y bajo", side_on(0, 36, 19, -19, **SPLIT_ARMS), "up"),
            (0.5, "Lee la bola", side_on(0, 36, 19, -19, **SPLIT_ARMS)),
            (0.24, "Empuja y sal", side_on(12, 40, 19, -19, **SPLIT_ARMS, torso="u7f2l2") | {"leg_r": (0, -19, 6), "toe_r": "f1l1d1", "arm_l": (17, 18, 62), "arm_r": (13, -8, 58)}, "down"),
            (0.26, "Empuja y sal", side_on(34, 38, 50, 8, **SPLIT_ARMS, torso="u7f2l1") | {"arm_l": (17, 40, 58), "arm_r": (13, 14, 54)}, "lin"),
            (0.7, "Empuja y sal", side_on(38, 36, 50, 14, **SPLIT_ARMS) | {"arm_l": (17, 44, 54), "arm_r": (13, 18, 50)}),
        ],
        "fade": True,
    },
    # --- Fast feet
    "jump-rope": {
        "slow": 1,
        "yaw": 40, "props": [FLOOR(half=30)], "moving": rope,
        "keys": [
            (0, "", {**TOES, **two("arm", ("d5l1", "f2d1l2"), ("d5r1", "f2d1r2"))}),
            *[k for name in ("Salta lo justo", "Giran las muñecas", "Codos pegados") for _ in range(2) for k in (
                (0.25, name, {**TOES_UP, "hip": (0, 0, 57), **two("arm", ("d5l1", "f2d1l2"), ("d5r1", "f2d1r2"))}, "up"),
                (0.25, name, {**TOES, **two("arm", ("d5l1", "f2d1l2"), ("d5r1", "f2d1r2"))}, "down"),
                (0.06, name, {**TOES, "hip": (0, 0, 50.6), **two("arm", ("d5l1", "f2d1l2"), ("d5r1", "f2d1r2"))}),
            )],
        ],
    },
    "jumping-jack": {
        "slow": 1,
        "yaw": 84, "props": [FLOOR(0, 0, 44)],
        "keys": [
            (0, "", {"hip": (0, 0, 50), "leg_l": (0, 4, 3), "leg_r": (0, -4, 3), **two("arm", "d8l1", "d8r1")}),
            *[k for name in ("Abre a la vez", "Cae suave", "Rodillas sueltas") for k in (
                (0.2, name, {"hip": (0, 0, 57), "leg_l": "d6l1.4", "leg_r": "d6r1.4", "toes": "f2d2", **two("arm", "l8d.6", "r8d.6")}, "up"),
                (0.2, name, {"hip": (-1, 0, 45), "leg_l": (0, 21, 3), "leg_r": (0, -21, 3), **two("arm", ("u4l2.4", "u5r.6"), ("u4r2.4", "u5l.6"))}, "down"),
                (0.08, name, {"hip": (-1, 0, 44), "leg_l": (0, 21, 3), "leg_r": (0, -21, 3), **two("arm", ("u4l2.4", "u5r.6"), ("u4r2.4", "u5l.6"))}),
                (0.2, name, {"hip": (0, 0, 57), "leg_l": "d6l1", "leg_r": "d6r1", "toes": "f2d2", **two("arm", "l8d.6", "r8d.6")}, "up"),
                (0.2, name, {"hip": (0, 0, 50), "leg_l": (0, 4, 3), "leg_r": (0, -4, 3), **two("arm", "d8l1", "d8r1")}, "down"),
                (0.08, name, {"hip": (-1, 0, 48.6), "leg_l": (0, 4, 3), "leg_r": (0, -4, 3), **two("arm", "d8l1", "d8r1")}),
            )],
        ],
    },
    "high-knees": {"slow": 1, "yaw": 18, "props": [FLOOR(half=30)], "keys": knees_run()},
    "fast-feet": {
        "slow": 1,
        "yaw": 30, "pitch": 24, "fade": True,
        "props": [*[("line", (x, -13, 0), (x, 13, 0), 1.4, -200) for x in (-21, -7, 7, 21)], ("line", (-21, 13, 0), (21, 13, 0), 1.4, -200), ("line", (-21, -13, 0), (21, -13, 0), 1.4, -200)],
        "keys": ladder_feet(),
    },
    # --- Upper body
    "plyometric-push-up": {
        "yaw": 14, "pitch": 9, "props": [FLOOR(-8, 0, 58)],
        "keys": [
            (0, "", plank(32)), (0.3, "Cuerpo recto", plank(32)), (0.55, "Baja controlado", plank(13)), (0.18, "Empuja con todo", plank(32.4), "down"),
            (0.2, "Manos fuera del suelo", {**plank(41, 14), "hand_l": "f2d1", "hand_r": "f2d1"}, "up"), (0.2, "Manos fuera del suelo", plank(32), "down"),
            (0.25, "Codos blandos al caer", plank(22), "up"), (0.6, "Codos blandos al caer", plank(32)),
        ],
    },
    "medicine-ball-chest-pass": {
        "ball_r": 6, "props": [WALL, FLOOR(4, 0, 46)],
        "keys": [
            (0, "", lunge_ball(((2, 5, 68), (2, -5, 68)), "hands")), (0.4, "Balón al pecho", lunge_ball(((0, 5, 67), (0, -5, 67)), "hands", (-17, 0, 46))),
            (0.16, "Estira de golpe", lunge_ball(("f8u.6r1", "f8u.6l1"), "hands", (-10, 0, 47), "u7f2", 6), "down"),
            (0.14, "Estira de golpe", lunge_ball(("f8u.6r1", "f8u.6l1"), (39, 0, 74), (-9, 0, 47), "u7f2", 6), "lin"),
            (0.42, "Deja que vuelva", lunge_ball(("f5d.4r1", "f5d.4l1"), "hands", (-11, 0, 46), "u7f1.6"), "up"),
            (0.5, "Amortigua y repite", lunge_ball(((2, 5, 68), (2, -5, 68)), "hands")), (0.2, "Amortigua y repite", lunge_ball(((2, 5, 68), (2, -5, 68)), "hands")),
        ],
    },
    "medicine-ball-overhead-throw": {
        "ball_r": 5.5, "props": [("line", (50, 0, 0), (50, 0, 112), 1.5, -100), FLOOR(6, 0, 48)],
        "keys": [
            (0, "", lunge_ball((("u3f2", "u4f1"), ("u3f2", "u4f1")), "hands")),
            (0.5, "Balón tras la cabeza", lunge_ball((("u4f1", "b3u1"), ("u4f1", "b3u1")), "hands", (-17, 0, 47), "u8b1.2")),
            (0.2, "Pasa el peso adelante", lunge_ball((("u4f3", "u3f2"), ("u4f3", "u3f2")), "hands", (-9, 0, 47), "u8f2", 7), "down"),
            (0.18, "Suelta arriba y delante", lunge_ball(("f4u2", "f4u2"), (43, 0, 97), (-7, 0, 46), "u8f3", 7), "lin"),
            (0.46, "Recoge y repite", lunge_ball(("f4u1.6", "f4u1.6"), "hands", (-9, 0, 46), "u8f2"), "up"),
            (0.6, "Recoge y repite", lunge_ball((("u3f2", "u4f1"), ("u3f2", "u4f1")), "hands")),
        ],
    },
    "medicine-ball-slam": {
        "ball_r": 6.5, "props": [FLOOR(4, 0, 34)],
        "keys": [
            (0, "", SLAM_UP), (0.35, "Arriba, bien estirado", SLAM_UP), (0.2, "Lanza con todo el cuerpo", {**SLAM_DOWN, "ball": "hands"}, "down"),
            (0.1, "Lanza con todo el cuerpo", {**SLAM_DOWN, "ball": (18, 0, 6.5)}, "lin"), (0.25, "Delante de los pies", {**SLAM_DOWN, "ball": (18, 0, 6.5)}),
            (0.5, "Recoge con las piernas", {**SLAM_PICK, "ball": (18, 0, 6.5)}), (0.01, "Recoge con las piernas", {**SLAM_PICK, "ball": "hands"}),
            (0.45, "Recoge con las piernas", {**stand(), "arm_l": ("d2f1", "f3u1r1"), "arm_r": ("d2f1", "f3u1l1"), "ball": "hands"}), (0.4, "Arriba, bien estirado", SLAM_UP),
        ],
    },
    "medicine-ball-rotational-throw": {
        "yaw": 74, "ball_r": 6.2, "props": [("line", (0, 66, 0), (0, 66, 90), 1.5, -100), FLOOR(0, 14, 54)],
        "keys": [
            (0, "", ROT_BACK), (0.6, "Carga la pierna de atrás", ROT_BACK), (0.18, "Primero gira la cadera", ROT_HIP, "down"),
            (0.14, "Luego tronco y brazos", ROT_THROW, "lin"), (0.14, "Luego tronco y brazos", {**ROT_THROW, "ball": (3, 59, 58)}, "lin"),
            (0.45, "Recoge y repite", {**ROT_THROW, "ball": "hands"}, "up"), (0.3, "Recoge y repite", ROT_HIP), (0.45, "Recoge y repite", ROT_BACK),
        ],
    },
}
