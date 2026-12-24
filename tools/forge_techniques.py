"""Choreographs the sword techniques from key poses. Run with Blender's Python:

    "C:/Program Files/Blender Foundation/Blender 5.3/5.3/python/bin/python.exe" tools/forge_techniques.py

It writes, next to the character model:
  techniques.gltf, techniques.bin   the clips, for our skeleton
  techniques.txt                    where joints and blade are, for the simulation

Everything is in the model's space: +Z is ahead, +X is to the body's left, metres
and degrees. Directions are (azimuth, elevation): azimuth 0 is ahead and positive
to the left; an elevation past 90 points up and over backwards.
Hands are placed from the base of the neck, and arms and legs solved to reach.
"""
import json
from math import acos, cos, pi, radians, sin

import numpy as np

DIR = "assets/characters/mannequin/"
FPS, FINE = 60, 240
g = json.load(open(DIR + "AnimationLibrary_Godot_Standard.gltf"))
binary = open(DIR + "AnimationLibrary_Godot_Standard.bin", "rb").read()
N = g["nodes"]
ID = {n["name"]: i for i, n in enumerate(N)}
PAR = {c: i for i, n in enumerate(N) for c in n.get("children", [])}
unit = lambda v: np.asarray(v, float) / max(np.linalg.norm(v), 1e-9)


def mat(q):
    x, y, z, w = q
    return np.array([[1-2*(y*y+z*z), 2*(x*y-z*w), 2*(x*z+y*w)], [2*(x*y+z*w), 1-2*(x*x+z*z), 2*(y*z-x*w)], [2*(x*z-y*w), 2*(y*z+x*w), 1-2*(x*x+y*y)]])


def quat(m):
    k = np.array([[m[0, 0]-m[1, 1]-m[2, 2], 0, 0, 0], [m[1, 0]+m[0, 1], m[1, 1]-m[0, 0]-m[2, 2], 0, 0],
                  [m[2, 0]+m[0, 2], m[2, 1]+m[1, 2], m[2, 2]-m[0, 0]-m[1, 1], 0],
                  [m[2, 1]-m[1, 2], m[0, 2]-m[2, 0], m[1, 0]-m[0, 1], np.trace(m)]]) / 3
    values, vectors = np.linalg.eigh(k)
    return vectors[:, np.argmax(values)]


def turn(axis, angle):
    a, s, c = unit(axis), sin(angle), cos(angle)
    k = np.array([[0, -a[2], a[1]], [a[2], 0, -a[0]], [-a[1], a[0], 0]])
    return np.eye(3) + s * k + (1 - c) * k @ k


def posed(yaw=0, pitch=0, roll=0):
    """Pitch leans forward, roll leans to the right."""
    return turn([0, 1, 0], radians(yaw)) @ turn([1, 0, 0], radians(pitch)) @ turn([0, 0, 1], radians(roll))


def swing(a, b):
    """The shortest turn that brings direction a onto b."""
    a, b = unit(a), unit(b)
    axis = np.cross(a, b)
    s = np.linalg.norm(axis)
    if s < 1e-7:
        return np.eye(3)
    return turn(axis, np.arctan2(s, a @ b))


def part(m, w):
    """A share of a rotation."""
    q = quat(m)
    q = q if q[3] >= 0 else -q
    angle = 2 * acos(min(q[3], 1))
    return turn(q[:3], angle * w) if angle > 1e-6 else np.eye(3)


def toward(az, el):
    az, el = radians(az), radians(el)
    return np.array([sin(az) * cos(el), sin(el), cos(az) * cos(el)])


REST_L = [mat(n.get("rotation", [0, 0, 0, 1])) for n in N]
REST_T = [np.array(n.get("translation", [0, 0, 0]), float) for n in N]


def world(local, place):
    R, P = {}, {}

    def go(i):
        if i in R:
            return
        if i in PAR:
            q = PAR[i]
            go(q)
            R[i], P[i] = R[q] @ local[i], P[q] + R[q] @ place[i]
        else:
            R[i], P[i] = local[i], place[i]
    for i in range(len(N)):
        go(i)
    return R, P


REST_R, REST_P = world(REST_L, REST_T)


def sampled(name, time):
    """Local rotations of a clip we already have, for the hands."""
    out = list(REST_L)
    clip = next(a for a in g["animations"] if a["name"] == name)

    def read(x, n):
        a = g["accessors"][x]
        v = g["bufferViews"][a["bufferView"]]
        at = v.get("byteOffset", 0) + a.get("byteOffset", 0)
        return np.frombuffer(binary, "<f4", a["count"] * n, at).reshape(-1, n)
    for c in clip["channels"]:
        if c["target"]["path"] == "rotation":
            s = clip["samplers"][c["sampler"]]
            k = min(int(np.searchsorted(read(s["input"], 1)[:, 0], time)), g["accessors"][s["input"]]["count"] - 1)
            out[c["target"]["node"]] = mat(read(s["output"], 4)[k])
    return out


GUARD = sampled("Sword_Idle", 0.0)

# ---------------------------------------------------------------- choreography
# What a pose is made of, as it is on guard. `r_hand` and `l_hand` are azimuth,
# elevation and distance; `blade` a direction; feet are x, height, z, yaw, pitch.
STAND = dict(hips=(0.04, 0.76, -0.08), lean=(-30, 6, 0), chest=(-38, 8, 0), look=(0, 0),
             r_hand=(-120, -52, 0.50), blade=(-62, 24), l_hand=(38, -40, 0.48), fingers=(0,), two=(0,),
             l_foot=(0.17, 0, 0.16, -4, 0), r_foot=(-0.17, 0, -0.27, -46, 0),
             spin=(0,), lift=(0,), far=(0,))

TECHNIQUES = {
    # Three great waves: rising, level, and down from overhead.
    "Moon_Tide": (2.05, {
        0.16: dict(hips=(0.0, 0.66, -0.14), lean=(-50, 12, 0), chest=(-72, 20, 4), r_hand=(-125, -48, 0.50), blade=(-150, -22), l_hand=(20, -10, 0.45), far=(0,)),
        0.25: dict(hips=(0.0, 0.64, -0.08), lean=(-30, 12, 0), chest=(-45, 20, 4), r_hand=(-78, -42, 0.53), blade=(-92, -28), far=(0.12,)),
        0.30: dict(r_hand=(-25, -18, 0.54), blade=(-28, -8), chest=(5, 8, 0)),
        0.35: dict(hips=(0.02, 0.80, 0.04), lean=(20, 0, -4), chest=(42, -4, -8), r_hand=(38, 28, 0.52), blade=(42, 38), l_hand=(120, -30, 0.45), l_foot=(0.15, 0, 0.30, 10, 0), r_foot=(-0.14, 0, -0.30, -40, 24), far=(0.42,)),
        0.46: dict(hips=(0.03, 0.83, 0.04), lean=(34, -2, -4), chest=(62, -8, -8), r_hand=(78, 44, 0.46), blade=(118, 46), far=(0.50,)),
        0.62: dict(hips=(0.02, 0.70, 0.02), lean=(40, 8, 0), chest=(76, 12, 0), r_hand=(92, 4, 0.44), blade=(150, 6), l_hand=(70, -20, 0.40), r_foot=(-0.16, 0, -0.26, -30, 0), far=(0.55,)),
        0.70: dict(hips=(0.0, 0.67, 0.04), lean=(18, 10, 0), chest=(38, 14, 0), r_hand=(48, 0, 0.52), blade=(78, 2), l_hand=(80, -25, 0.45), far=(0.70,)),
        0.75: dict(r_hand=(-6, 0, 0.545), blade=(-2, 0), chest=(-12, 12, 0)),
        0.80: dict(hips=(0.0, 0.67, 0.08), lean=(-26, 10, 0), chest=(-56, 10, 0), r_hand=(-66, 0, 0.54), blade=(-86, 2), l_hand=(75, 5, 0.50), far=(0.95,)),
        0.92: dict(hips=(0.0, 0.70, 0.06), lean=(-34, 6, 0), chest=(-70, 6, 0), r_hand=(-105, 4, 0.50), blade=(-150, 14), l_hand=(50, 15, 0.50), far=(1.0,)),
        1.08: dict(hips=(0.0, 0.84, -0.02), lean=(-18, -6, 0), chest=(-30, -14, 0), r_hand=(-48, 66, 0.52), blade=(-170, 62), l_hand=(18, 30, 0.50), two=(0,), l_foot=(0.12, 0.16, 0.26, 0, -10), far=(1.05,), look=(0, 0)),
        1.17: dict(hips=(0.0, 0.86, 0.0), lean=(-10, -6, 0), chest=(-16, -16, 0), r_hand=(-20, 82, 0.53), blade=(0, 112), l_hand=(-6, 78, 0.50), two=(1,), l_foot=(0.12, 0.18, 0.36, 0, -14), far=(1.15,)),
        1.23: dict(hips=(0.0, 0.72, 0.10), lean=(0, 16, 0), chest=(0, 22, 0), r_hand=(-4, 34, 0.54), blade=(0, 58), l_foot=(0.12, 0.02, 0.46, 0, 0), far=(1.40,)),
        1.28: dict(hips=(0.0, 0.60, 0.14), lean=(0, 24, 0), chest=(0, 38, 0), r_hand=(-2, -22, 0.53), blade=(0, -4), two=(1,), l_foot=(0.12, 0, 0.48, 0, 0), r_foot=(-0.15, 0, -0.42, -30, 34), far=(1.55,)),
        1.36: dict(hips=(0.0, 0.57, 0.13), chest=(0, 42, 0), r_hand=(-2, -34, 0.50), blade=(0, -16), look=(0, -4)),
        1.58: dict(hips=(0.0, 0.59, 0.11), lean=(-2, 22, 0), chest=(-4, 36, 0), r_hand=(-6, -36, 0.50), blade=(-4, -14), two=(1,), l_foot=(0.12, 0, 0.44, 0, 0), r_foot=(-0.15, 0, -0.42, -30, 30), far=(1.55,)),
    }),
    # Two turns on a rising wind, the blade held out flat, then a low, still pose.
    "Lotus": (1.95, {
        0.14: dict(hips=(0.0, 0.64, -0.06), lean=(-50, 12, 0), chest=(-82, 18, 0), r_hand=(-130, -20, 0.52), blade=(-172, -4), l_hand=(10, -4, 0.50), fingers=(1,), spin=(0,), far=(0,)),
        0.30: dict(hips=(0.0, 0.56, -0.04), lean=(-58, 16, 0), chest=(-98, 24, 0), r_hand=(-138, -22, 0.53), blade=(-188, -6), l_hand=(-10, -4, 0.50), spin=(0,), lift=(0,), far=(0,)),
        0.40: dict(hips=(0.0, 0.72, 0.0), lean=(-30, 8, 0), chest=(-50, 10, 6), r_hand=(-90, -12, 0.545), blade=(-112, -9), l_hand=(70, 0, 0.52), spin=(95,), lift=(0.06,), far=(0.10,), l_foot=(0.12, 0, 0.10, 0, 20), r_foot=(-0.12, 0, -0.10, -30, 20)),
        0.55: dict(hips=(0.0, 0.84, 0.0), lean=(-10, 2, 4), chest=(-24, 2, 10), r_hand=(-84, -14, 0.545), blade=(-98, -13), l_hand=(86, 14, 0.52), spin=(300,), lift=(0.16,), l_foot=(0.10, 0.10, 0.02, 0, 40), r_foot=(-0.12, 0.26, -0.16, -20, 46), far=(0.30,)),
        0.72: dict(hips=(0.0, 0.82, 0.0), lean=(-10, 4, 4), chest=(-22, 6, 10), r_hand=(-82, -14, 0.545), blade=(-94, -13), l_hand=(90, 16, 0.52), spin=(545,), lift=(0.18,), l_foot=(0.10, 0.08, 0.04, 0, 40), r_foot=(-0.14, 0.24, -0.18, -20, 46), far=(0.45,)),
        0.90: dict(hips=(0.0, 0.62, 0.0), lean=(-20, 14, 0), chest=(-40, 18, 4), r_hand=(-78, -8, 0.545), blade=(-86, -4), l_hand=(80, 20, 0.52), spin=(708,), lift=(0.02,), l_foot=(0.18, 0, 0.26, 0, 0), r_foot=(-0.20, 0, -0.34, -60, 10), far=(0.55,)),
        1.02: dict(hips=(0.02, 0.48, -0.02), lean=(-24, 16, 0), chest=(-52, 20, 0), r_hand=(-96, 2, 0.54), blade=(-112, 8), l_hand=(36, 26, 0.52), fingers=(1,), spin=(720,), lift=(0,), l_foot=(0.24, 0, 0.36, 10, 0), r_foot=(-0.24, 0, -0.40, -70, 0), far=(0.58,), look=(0, 4)),
        1.34: dict(hips=(0.02, 0.50, -0.02), lean=(-24, 14, 0), chest=(-54, 16, 0), r_hand=(-100, 4, 0.53), blade=(-118, 12), l_hand=(34, 24, 0.52), fingers=(1,), spin=(720,), l_foot=(0.24, 0, 0.36, 10, 0), r_foot=(-0.24, 0, -0.40, -70, 0), far=(0.58,)),
        1.95: dict(spin=(720,), far=(0.58,), fingers=(0,)),
    }),
    # A leap, a breath at the top with the blade to the sky, and all of it down.
    "Heaven_Splitter": (2.75, {
        0.16: dict(hips=(0.0, 0.56, -0.08), lean=(-34, 20, 0), chest=(-52, 26, 0), r_hand=(-120, -44, 0.52), blade=(-140, -10), l_hand=(60, -40, 0.45), lift=(0,), far=(0,)),
        0.28: dict(hips=(0.0, 0.50, -0.06), lean=(-34, 24, 0), chest=(-52, 32, 0), r_hand=(-126, -46, 0.52), blade=(-152, -14), lift=(0,), far=(0,), r_foot=(-0.17, 0, -0.25, -40, 0)),
        0.40: dict(hips=(0.0, 0.86, 0.02), lean=(-14, 0, 0), chest=(-20, -6, 0), r_hand=(-58, 40, 0.53), blade=(-110, 70), l_hand=(16, 50, 0.50), lift=(0.42,), l_foot=(0.12, 0.10, 0.08, 0, 40), r_foot=(-0.10, 0.02, -0.18, -10, 60), far=(0.35,)),
        0.62: dict(hips=(0.0, 0.88, 0.0), lean=(-4, -10, 0), chest=(-8, -20, 0), r_hand=(-16, 84, 0.54), blade=(-4, 104), l_hand=(6, 80, 0.50), two=(1,), lift=(1.55,), l_foot=(0.13, 0.34, 0.14, 0, 30), r_foot=(-0.12, 0.22, -0.26, -10, 66), far=(1.05,), look=(0, -14)),
        0.86: dict(hips=(0.0, 0.88, -0.02), lean=(0, -14, 0), chest=(0, -28, 0), r_hand=(-14, 92, 0.545), blade=(0, 118), two=(1,), lift=(1.95,), l_foot=(0.13, 0.40, 0.12, 0, 30), r_foot=(-0.12, 0.30, -0.34, -10, 72), far=(1.50,), look=(0, -20)),
        1.02: dict(hips=(0.0, 0.88, -0.02), lean=(0, -15, 0), chest=(0, -31, 0), r_hand=(-14, 94, 0.545), blade=(0, 122), two=(1,), lift=(1.90,), l_foot=(0.13, 0.42, 0.12, 0, 30), r_foot=(-0.12, 0.32, -0.36, -10, 72), far=(1.62,), look=(0, -22)),
        1.10: dict(hips=(0.0, 0.80, 0.06), lean=(0, 12, 0), chest=(0, 10, 0), r_hand=(-6, 58, 0.545), blade=(0, 74), two=(1,), lift=(1.20,), l_foot=(0.13, 0.26, 0.30, 0, 10), r_foot=(-0.13, 0.16, -0.30, -10, 50), far=(2.05,)),
        1.18: dict(hips=(0.0, 0.56, 0.10), lean=(0, 28, 0), chest=(0, 44, 0), r_hand=(-2, -14, 0.54), blade=(0, -1), two=(1,), lift=(0.0,), l_foot=(0.15, 0, 0.46, 0, 0), r_foot=(-0.17, 0, -0.42, -30, 36), far=(2.50,), look=(0, -6)),
        1.27: dict(hips=(0.0, 0.49, 0.08), lean=(0, 30, 0), chest=(0, 50, 0), r_hand=(-2, -26, 0.52), blade=(0, -6), two=(1,), lift=(0,), far=(2.55,)),
        1.80: dict(hips=(0.0, 0.51, 0.07), lean=(0, 28, 0), chest=(0, 46, 0), r_hand=(-3, -28, 0.52), blade=(0, -6), two=(1,), l_foot=(0.15, 0, 0.46, 0, 0), r_foot=(-0.17, 0, -0.42, -30, 34), far=(2.55,), look=(0, 0)),
    }),
    # Two fingers at the lips, then the sky, then the enemy. The swords obey.
    "Myriad_Swords": (3.0, {
        0.22: dict(hips=(0.0, 0.86, -0.04), lean=(-14, 0, 0), chest=(-20, -2, 0), r_hand=(-128, -56, 0.50), blade=(-168, -24), l_hand=(4, 2, 0.30), fingers=(1,), l_foot=(0.10, 0, 0.06, 4, 0), r_foot=(-0.12, 0, -0.10, -30, 0), lift=(0,)),
        0.42: dict(hips=(0.0, 0.88, -0.02), lean=(-8, -2, 0), chest=(-12, -4, 0), r_hand=(-132, -54, 0.51), blade=(-172, -26), l_hand=(0, 8, 0.29), fingers=(1,), lift=(0.02,)),
        0.66: dict(hips=(0.0, 0.90, 0.0), lean=(-6, -6, 0), chest=(-10, -14, 0), r_hand=(-124, -48, 0.53), blade=(-160, -30), l_hand=(14, 84, 0.545), lift=(0.30,), l_foot=(0.09, 0.02, 0.03, 4, 46), r_foot=(-0.10, 0.12, -0.12, -14, 56), look=(0, 12)),
        1.02: dict(hips=(0.0, 0.90, 0.0), lean=(-6, -8, 0), chest=(-12, -16, 0), r_hand=(-120, -44, 0.53), blade=(-158, -28), l_hand=(16, 86, 0.545), fingers=(1,), lift=(0.42,), l_foot=(0.09, 0.02, 0.03, 4, 46), r_foot=(-0.10, 0.14, -0.13, -14, 56), look=(0, 8)),
        1.20: dict(hips=(0.0, 0.89, 0.02), lean=(-26, 0, 0), chest=(-46, 2, 0), r_hand=(-126, -30, 0.53), blade=(-172, -8), l_hand=(6, 2, 0.545), fingers=(1,), lift=(0.38,), look=(0, 0)),
        2.10: dict(hips=(0.0, 0.89, 0.02), lean=(-28, 0, 0), chest=(-48, 2, 0), r_hand=(-128, -28, 0.53), blade=(-174, -6), l_hand=(4, 0, 0.545), fingers=(1,), lift=(0.34,), l_foot=(0.10, 0.02, 0.06, 4, 40), r_foot=(-0.10, 0.10, -0.16, -14, 52)),
        2.42: dict(hips=(0.0, 0.80, 0.0), lean=(-26, 4, 0), chest=(-40, 6, 0), r_hand=(-124, -44, 0.51), blade=(-150, -4), l_hand=(22, -24, 0.50), fingers=(1,), lift=(0,), l_foot=(0.14, 0, 0.12, 0, 0), r_foot=(-0.15, 0, -0.20, -40, 0)),
    }),
    # Through the heart, a held breath, then out and around.
    "Execution": (2.30, {
        0.12: dict(hips=(0.0, 0.70, -0.16), lean=(-50, 6, 0), chest=(-84, 6, 0), r_hand=(-128, 0, 0.44), blade=(-4, 2), l_hand=(6, 0, 0.52), fingers=(1,), far=(0,)),
        0.20: dict(hips=(0.0, 0.68, -0.18), lean=(-52, 6, 0), chest=(-90, 6, 0), r_hand=(-134, 0, 0.45), blade=(-2, 0), l_hand=(4, 0, 0.52), far=(0.05,)),
        0.28: dict(hips=(0.0, 0.62, 0.16), lean=(20, 14, 0), chest=(56, 14, 0), r_hand=(-4, -6, 0.545), blade=(0, 1), l_hand=(150, -14, 0.52), l_foot=(0.12, 0, 0.52, 0, 0), r_foot=(-0.14, 0, -0.44, -40, 36), far=(0.75,)),
        0.66: dict(hips=(0.0, 0.61, 0.18), lean=(22, 15, 0), chest=(60, 15, 0), r_hand=(-3, -5, 0.545), blade=(0, 2), l_hand=(152, -12, 0.52), fingers=(1,), l_foot=(0.12, 0, 0.52, 0, 0), r_foot=(-0.14, 0, -0.44, -40, 36), spin=(0,), far=(0.80,)),
        0.76: dict(hips=(0.0, 0.70, 0.06), lean=(-6, 8, 0), chest=(10, 8, 0), r_hand=(-50, -14, 0.52), blade=(-34, -10), l_hand=(110, 0, 0.50), spin=(40,), l_foot=(0.14, 0, 0.18, 0, 10), r_foot=(-0.14, 0, -0.14, -30, 30), far=(0.80,)),
        0.86: dict(hips=(0.0, 0.76, 0.0), lean=(-16, 4, 4), chest=(-30, 6, 8), r_hand=(-84, -20, 0.545), blade=(-96, -15), l_hand=(90, 10, 0.52), spin=(190,), l_foot=(0.12, 0, 0.06, 0, 20), r_foot=(-0.14, 0.05, -0.12, -20, 40), far=(0.85,)),
        0.98: dict(hips=(0.0, 0.70, 0.0), lean=(-10, 8, 0), chest=(-24, 10, 0), r_hand=(-76, -18, 0.545), blade=(-80, -13), spin=(338,), far=(0.95,), l_foot=(0.16, 0, 0.24, 0, 0), r_foot=(-0.18, 0, -0.26, -50, 10)),
        1.10: dict(hips=(0.0, 0.66, 0.0), lean=(6, 10, 0), chest=(8, 12, 0), r_hand=(-58, 14, 0.54), blade=(-40, 18), l_hand=(80, -20, 0.50), spin=(360,), far=(0.98,)),
        1.40: dict(hips=(0.0, 0.70, 0.0), lean=(4, 8, 0), chest=(2, 10, 0), r_hand=(-62, 16, 0.53), blade=(-44, 26), spin=(360,), l_foot=(0.16, 0, 0.24, 0, 0), r_foot=(-0.18, 0, -0.26, -50, 0), far=(0.98,)),
        1.52: dict(hips=(0.0, 0.76, -0.02), lean=(-14, 4, 0), chest=(-26, 4, 0), r_hand=(-88, -50, 0.54), blade=(-78, -40), l_hand=(60, -40, 0.46), fingers=(0,), spin=(360,)),
        1.80: dict(r_hand=(-92, -50, 0.53), blade=(-82, -36), hips=(0.0, 0.78, -0.03), spin=(360,)),
        2.30: dict(spin=(360,), far=(0.98,)),
    }),
    # One quick step each way, without turning from the enemy. The body travels
    # as the simulation says; here one foot drives off and the other catches.
    "Step_Ahead": (0.50, {
        0.07: dict(hips=(0.03, 0.66, 0.04), lean=(-26, 22, 0), chest=(-34, 26, 0), blade=(-84, 8), l_foot=(0.15, 0.07, 0.36, 0, 0), r_foot=(-0.16, 0, -0.52, -34, 44), lift=(0,)),
        0.17: dict(hips=(0.03, 0.70, 0.02), lean=(-26, 18, 0), chest=(-34, 20, 0), blade=(-90, 4), l_foot=(0.15, 0.05, 0.32, 0, -8), r_foot=(-0.16, 0.10, -0.40, -34, 40), lift=(0.04,)),
        0.29: dict(hips=(0.03, 0.64, 0.02), lean=(-28, 12, 0), chest=(-36, 14, 0), blade=(-70, 18), l_foot=(0.17, 0, 0.28, -2, 0), r_foot=(-0.17, 0, -0.30, -42, 10), lift=(0,)),
    }),
    "Step_Back": (0.50, {
        0.07: dict(hips=(0.03, 0.66, -0.18), lean=(-32, 8, 0), chest=(-44, 16, 0), blade=(-56, 20), l_foot=(0.17, 0, 0.42, -4, 20), r_foot=(-0.17, 0.07, -0.40, -46, 14), lift=(0,)),
        0.17: dict(hips=(0.03, 0.70, -0.14), lean=(-32, 6, 0), chest=(-44, 12, 0), blade=(-50, 26), l_foot=(0.17, 0.08, 0.26, -4, 24), r_foot=(-0.17, 0.05, -0.40, -46, 16), lift=(0.04,)),
        0.29: dict(hips=(0.03, 0.62, -0.14), lean=(-32, 14, 0), chest=(-42, 18, 0), blade=(-60, 22), l_foot=(0.17, 0, 0.18, -4, 0), r_foot=(-0.18, 0, -0.38, -48, 0), lift=(0,)),
    }),
    "Step_Left": (0.50, {
        0.07: dict(hips=(0.12, 0.66, -0.07), lean=(-28, 8, -16), chest=(-36, 12, -20), blade=(-78, 14), l_foot=(0.40, 0.07, 0.14, 4, 0), r_foot=(-0.42, 0, -0.22, -46, 40), lift=(0,)),
        0.17: dict(hips=(0.08, 0.70, -0.07), lean=(-28, 6, -10), chest=(-36, 10, -12), blade=(-86, 10), l_foot=(0.34, 0.05, 0.15, 2, 0), r_foot=(-0.24, 0.10, -0.22, -46, 26), lift=(0.04,)),
        0.29: dict(hips=(0.06, 0.63, -0.08), lean=(-30, 9, 5), chest=(-38, 12, 7), blade=(-66, 20), l_foot=(0.28, 0, 0.16, -2, 0), r_foot=(-0.18, 0, -0.26, -46, 0), lift=(0,)),
    }),
    "Step_Right": (0.50, {
        0.07: dict(hips=(-0.08, 0.66, -0.08), lean=(-34, 8, 16), chest=(-42, 12, 20), blade=(-50, 22), l_foot=(0.42, 0, 0.12, -4, 40), r_foot=(-0.40, 0.07, -0.24, -50, 0), lift=(0,)),
        0.17: dict(hips=(-0.03, 0.70, -0.08), lean=(-34, 6, 10), chest=(-42, 10, 12), blade=(-46, 26), l_foot=(0.24, 0.10, 0.14, -4, 26), r_foot=(-0.34, 0.05, -0.26, -48, 0), lift=(0.04,)),
        0.29: dict(hips=(0.01, 0.63, -0.08), lean=(-30, 9, -5), chest=(-38, 12, -7), blade=(-60, 22), l_foot=(0.18, 0, 0.16, -4, 0), r_foot=(-0.28, 0, -0.27, -46, 0), lift=(0,)),
    }),
    # Out of a roll: the blade comes up from the ground as the legs do.
    "Roll_Cut": (1.10, {
        0.0: dict(hips=(0.0, 0.52, -0.06), lean=(-40, 26, 0), chest=(-62, 34, 0), r_hand=(-124, -46, 0.50), blade=(-150, -8)),
        0.13: dict(hips=(0.0, 0.52, -0.06), lean=(-48, 20, 0), chest=(-76, 28, 4), r_hand=(-130, -40, 0.52), blade=(-168, -10), l_hand=(20, -14, 0.46), l_foot=(0.17, 0, 0.30, 0, 0), r_foot=(-0.17, 0, -0.32, -44, 14), far=(0.08,)),
        0.20: dict(hips=(0.0, 0.58, 0.0), lean=(-18, 14, 0), chest=(-24, 20, 2), r_hand=(-62, -34, 0.54), blade=(-78, -18), far=(0.42,)),
        0.25: dict(r_hand=(-8, -10, 0.545), blade=(-8, -2), chest=(18, 8, -2)),
        0.30: dict(hips=(0.02, 0.78, 0.05), lean=(22, 0, -4), chest=(48, -4, -8), r_hand=(42, 24, 0.52), blade=(48, 32), l_hand=(120, -30, 0.46), l_foot=(0.16, 0, 0.32, 8, 0), r_foot=(-0.15, 0, -0.34, -40, 26), far=(0.82,)),
        0.40: dict(hips=(0.03, 0.80, 0.04), lean=(30, -2, -4), chest=(62, -8, -8), r_hand=(80, 38, 0.47), blade=(122, 42), far=(0.95,)),
        0.58: dict(hips=(0.03, 0.75, 0.02), lean=(24, 4, 0), chest=(46, 4, -2), r_hand=(72, 12, 0.44), blade=(112, 34), far=(1.0,)),
    }),
    # An answer to a blade that just went past: from the left hip, and through.
    "Counter": (1.15, {
        0.0: dict(hips=(0.0, 0.64, -0.06)),
        0.12: dict(hips=(0.0, 0.56, -0.08), lean=(26, 18, 0), chest=(52, 24, 0), r_hand=(70, -26, 0.42), blade=(158, -10), l_hand=(66, -34, 0.40), l_foot=(0.17, 0, 0.30, 0, 0), r_foot=(-0.16, 0, -0.34, -40, 26), far=(0.12,)),
        0.17: dict(hips=(0.0, 0.55, -0.02), lean=(20, 18, 0), chest=(44, 24, 0), r_hand=(54, -20, 0.48), blade=(128, -10), far=(0.40,)),
        0.22: dict(hips=(0.0, 0.57, 0.06), lean=(-8, 16, 0), chest=(-10, 20, 0), r_hand=(-12, -4, 0.545), blade=(4, -4), l_hand=(110, -20, 0.50), far=(0.95,)),
        0.27: dict(hips=(0.0, 0.58, 0.08), lean=(-32, 14, 0), chest=(-60, 16, 0), r_hand=(-78, 4, 0.545), blade=(-100, 4), l_foot=(0.17, 0, 0.46, 4, 0), r_foot=(-0.18, 0, -0.44, -50, 38), far=(1.35,)),
        0.38: dict(hips=(0.0, 0.57, 0.06), lean=(-38, 14, 0), chest=(-74, 14, 0), r_hand=(-108, 10, 0.53), blade=(-146, 14), l_hand=(84, 4, 0.52), far=(1.52,)),
        0.62: dict(hips=(0.0, 0.58, 0.05), lean=(-38, 14, 0), chest=(-72, 14, 0), r_hand=(-110, 8, 0.52), blade=(-150, 12), l_foot=(0.17, 0, 0.46, 4, 0), r_foot=(-0.18, 0, -0.44, -50, 30), far=(1.55,)),
    }),
}

# ---------------------------------------------------------------- the sword combos
# Every cut begins and ends with the blade drawn back on the right or the left,
# in exactly these poses, so that any of them can follow any other. The back foot
# steps through each time; the front one stays where it is on the ground.
RIGHT = dict(hips=(0.0, 0.73, -0.05), lean=(-36, 8, 0), chest=(-60, 12, 0), r_hand=(-108, -14, 0.50), blade=(-156, 12), l_hand=(34, -22, 0.46), two=(0,), lift=(0,),
             l_foot=(0.15, 0, 0.24, -4, 0), r_foot=(-0.16, 0, -0.28, -46, 10))
LEFT = dict(hips=(0.0, 0.73, -0.03), lean=(32, 8, 0), chest=(58, 11, 0), r_hand=(86, -3, 0.44), blade=(150, 12), l_hand=(112, -32, 0.44), two=(0,), lift=(0,),
            l_foot=(0.16, 0, -0.28, 46, 12), r_foot=(-0.15, 0, 0.24, 6, 0))


def cut(length, start, end, exit, far, keys, wait=0.0, spin=0):
    """A cut from one pose to the other, reached at `exit`. A combo starts it
    after `wait` seconds; those before are for coming in from elsewhere."""
    out = {0.0: dict(start, far=(0,), spin=(0,))}
    if wait:
        out[wait] = dict(start, far=(0,), spin=(0,))
    for t, pose in keys.items():
        out[round(t + wait, 4)] = pose
    done = round(exit + wait, 4)
    out[done] = dict(end, far=(far,), spin=(spin,))
    # With nothing to follow, it hangs there, then the feet walk back on guard.
    out[done + 0.12] = dict({k: v for k, v in end.items() if not k.endswith("foot")}, far=(far,), spin=(spin,))
    if end is LEFT:
        out[done + 0.12].update(l_foot=end["l_foot"], r_foot=end["r_foot"])
        out[done + 0.22] = dict(r_foot=(-0.16, 0.07, 0.0, -20, 10))
        out[done + 0.32] = dict(r_foot=(-0.17, 0, -0.27, -46, 0), l_foot=(0.16, 0, -0.26, 40, 14))
        out[done + 0.42] = dict(l_foot=(0.16, 0.07, -0.04, 16, 8))
        out[done + 0.52] = dict(l_foot=(0.17, 0, 0.16, -4, 0))
    out = {round(t, 4): pose for t, pose in out.items()}
    return round(length + wait, 4), out


# Feet through a step of `far` metres so far: the front one planted, the back one
# coming past it at height y to z.
def on_left(far, y, z, heel=0):
    return dict(far=(far,), l_foot=(0.15, 0, 0.24 - far, -4 + 60 * max(0, far - 0.2), heel), r_foot=(-0.16, y, z, -20 if z < 0 else 4, 0))


def on_right(far, y, z, heel=0):
    return dict(far=(far,), r_foot=(-0.16, 0, 0.24 - far, 4 - 80 * max(0, far - 0.15), heel), l_foot=(0.15, y, z, 20 if z < 0 else -2, 0))


TECHNIQUES.update({
    # Four quick ones: down across, back level, up across, and a whole turn.
    "Light_1": cut(0.98, RIGHT, LEFT, 0.32, 0.52, wait=0.12, keys={
        0.06: dict(hips=(0.0, 0.74, -0.03), lean=(-32, 6, 0), chest=(-54, 8, 2), r_hand=(-86, 20, 0.51), blade=(-134, 44), **on_left(0.05, 0.04, -0.20)),
        0.12: dict(hips=(0.0, 0.73, 0.0), lean=(-10, 8, 0), chest=(-20, 12, 0), r_hand=(-44, 18, 0.54), blade=(-58, 34), **on_left(0.20, 0.07, -0.02)),
        0.16: dict(lean=(4, 9, 0), chest=(8, 14, -2), r_hand=(2, 0, 0.545), blade=(2, 2), **on_left(0.33, 0.04, 0.12)),
        0.21: dict(hips=(0.0, 0.70, 0.02), lean=(24, 10, 0), chest=(42, 16, -2), r_hand=(52, -18, 0.52), blade=(70, -18), **on_left(0.44, 0, 0.23, 8)),
        0.26: dict(r_hand=(76, -14, 0.47), blade=(118, -6), chest=(55, 13, 0)),
    }),
    "Light_2": cut(0.86, LEFT, RIGHT, 0.32, 0.52, wait=0.12, keys={
        0.06: dict(lean=(32, 9, 0), chest=(56, 13, 0), r_hand=(76, -6, 0.46), blade=(134, 2), **on_right(0.05, 0.04, -0.20)),
        0.12: dict(hips=(0.0, 0.71, 0.0), lean=(12, 9, 0), chest=(22, 12, 0), r_hand=(34, -4, 0.53), blade=(58, -5), **on_right(0.20, 0.07, -0.02)),
        0.16: dict(lean=(-4, 8, 0), chest=(-6, 11, 0), r_hand=(-14, 0, 0.545), blade=(-6, -2), l_hand=(90, -16, 0.48), **on_right(0.33, 0.04, 0.12)),
        0.21: dict(hips=(0.0, 0.71, 0.02), lean=(-24, 7, 0), chest=(-40, 9, 0), r_hand=(-60, 6, 0.545), blade=(-72, 6), l_hand=(72, -8, 0.50), **on_right(0.44, 0, 0.23, 8)),
        0.26: dict(r_hand=(-90, 0, 0.53), blade=(-118, 10), chest=(-54, 11, 0)),
    }),
    "Light_3": cut(1.02, RIGHT, LEFT, 0.36, 0.56, wait=0.12, keys={
        0.08: dict(hips=(0.0, 0.65, -0.03), lean=(-32, 14, 0), chest=(-52, 22, 0), r_hand=(-92, -44, 0.52), blade=(-124, -24), **on_left(0.06, 0.04, -0.20)),
        0.14: dict(hips=(0.0, 0.67, 0.0), lean=(-12, 11, 0), chest=(-20, 17, 0), r_hand=(-50, -32, 0.54), blade=(-60, -24), **on_left(0.22, 0.07, -0.02)),
        0.18: dict(hips=(0.0, 0.74, 0.02), lean=(4, 4, 0), chest=(10, 6, -4), r_hand=(-4, -2, 0.545), blade=(-2, 6), **on_left(0.36, 0.04, 0.12)),
        0.23: dict(hips=(0.0, 0.79, 0.03), lean=(22, 0, -4), chest=(42, -4, -8), r_hand=(46, 28, 0.52), blade=(50, 42), l_hand=(120, -30, 0.46), **on_left(0.46, 0, 0.23, 14)),
        0.29: dict(hips=(0.0, 0.78, 0.0), lean=(30, 2, -2), chest=(56, 2, -4), r_hand=(76, 26, 0.47), blade=(120, 44)),
    }),
    "Light_4": cut(1.18, LEFT, RIGHT, 0.56, 0.80, wait=0.10, spin=-360, keys={
        0.09: dict(hips=(0.0, 0.64, -0.03), lean=(40, 12, 0), chest=(68, 16, 0), r_hand=(92, -8, 0.43), blade=(158, 2), l_hand=(108, -18, 0.42), spin=(6,), far=(0.05,), l_foot=(0.15, 0.03, -0.18, 36, 10), r_foot=(-0.14, 0, 0.19, 0, 0)),
        0.17: dict(hips=(0.0, 0.72, 0.0), lean=(16, 6, 0), chest=(30, 9, 0), r_hand=(40, -6, 0.53), blade=(64, -6), l_hand=(96, 0, 0.50), spin=(-52,), far=(0.22,), l_foot=(0.12, 0.10, 0.06, 0, 20), r_foot=(-0.10, 0, 0.02, -10, 24)),
        0.26: dict(hips=(0.0, 0.80, 0.0), lean=(-6, 3, 3), chest=(-14, 4, 6), r_hand=(-50, -3, 0.545), blade=(-62, -4), l_hand=(86, 10, 0.52), spin=(-190,), far=(0.42,), l_foot=(0.12, 0.06, 0.06, 0, 30), r_foot=(-0.11, 0.05, -0.08, -10, 36)),
        0.35: dict(hips=(0.0, 0.74, 0.0), lean=(-16, 6, 2), chest=(-30, 8, 4), r_hand=(-74, -3, 0.545), blade=(-86, -3), l_hand=(78, 6, 0.52), spin=(-318,), far=(0.62,), l_foot=(0.15, 0, 0.18, 0, 10), r_foot=(-0.14, 0.02, -0.18, -30, 26)),
        0.43: dict(hips=(0.0, 0.68, 0.0), lean=(-30, 9, 0), chest=(-52, 12, 0), r_hand=(-94, -4, 0.54), blade=(-114, 4), l_hand=(62, -6, 0.50), spin=(-356,), far=(0.74,), l_foot=(0.16, 0, 0.27, 0, 0), r_foot=(-0.17, 0, -0.31, -44, 14)),
    }),
    # Three heavy ones, from the hips: over the shoulder, all the way around, and
    # off the ground.
    "Heavy_1": cut(1.40, RIGHT, LEFT, 0.66, 0.80, keys={
        0.14: dict(hips=(0.0, 0.78, -0.13), lean=(-38, 0, 0), chest=(-64, -6, 0), r_hand=(-74, 52, 0.50), blade=(-158, 58), l_hand=(-34, 44, 0.44), two=(1,), far=(0.03,), l_foot=(0.15, 0.03, 0.24, -4, 0)),
        0.25: dict(hips=(0.0, 0.79, -0.13), lean=(-40, -2, 0), chest=(-68, -10, 0), r_hand=(-66, 60, 0.50), blade=(-172, 48), two=(1,), far=(0.08,), l_foot=(0.15, 0, 0.30, -4, 0), r_foot=(-0.16, 0.03, -0.24, -40, 14)),
        0.32: dict(hips=(0.0, 0.76, -0.03), lean=(-16, 6, 0), chest=(-30, 8, 0), r_hand=(-40, 50, 0.53), blade=(-62, 74), two=(1,), far=(0.26,), l_foot=(0.15, 0, 0.12, -2, 0), r_foot=(-0.16, 0.08, 0.0, -20, 0)),
        0.37: dict(hips=(0.0, 0.70, 0.05), lean=(6, 14, 0), chest=(4, 22, 0), r_hand=(-6, 12, 0.545), blade=(-4, 20), two=(1,), far=(0.48,), l_foot=(0.15, 0, -0.10, 10, 8), r_foot=(-0.16, 0.02, 0.28, 0, 0)),
        0.42: dict(hips=(0.0, 0.62, 0.08), lean=(24, 17, 0), chest=(38, 28, 0), r_hand=(40, -26, 0.53), blade=(46, -30), two=(1,), far=(0.64,), l_foot=(0.16, 0, -0.26, 26, 20), r_foot=(-0.16, 0, 0.32, 4, 0)),
        0.50: dict(hips=(0.0, 0.60, 0.06), lean=(34, 15, 0), chest=(58, 24, 0), r_hand=(74, -32, 0.48), blade=(108, -24), two=(0.6,), far=(0.74,), l_foot=(0.16, 0, -0.34, 38, 24), r_foot=(-0.16, 0, 0.30, 6, 0)),
    }),
    "Heavy_2": cut(1.30, LEFT, RIGHT, 0.68, 0.84, keys={
        0.15: dict(hips=(0.0, 0.66, -0.12), lean=(48, 12, 0), chest=(82, 17, 0), r_hand=(100, -12, 0.42), blade=(172, 0), l_hand=(98, -20, 0.42), two=(1,), far=(0.03,), r_foot=(-0.15, 0.03, 0.24, 6, 0)),
        0.26: dict(hips=(0.0, 0.63, -0.13), lean=(52, 14, 0), chest=(90, 20, 0), r_hand=(106, -14, 0.42), blade=(182, -2), two=(1,), far=(0.08,), r_foot=(-0.15, 0, 0.30, 6, 0), l_foot=(0.16, 0.03, -0.24, 40, 14)),
        0.33: dict(hips=(0.0, 0.66, -0.02), lean=(24, 11, 0), chest=(44, 16, 0), r_hand=(60, -12, 0.50), blade=(98, -8), two=(0.7,), far=(0.28,), r_foot=(-0.16, 0, 0.10, 0, 0), l_foot=(0.16, 0.08, 0.0, 20, 0)),
        0.38: dict(hips=(0.0, 0.67, 0.05), lean=(0, 11, 0), chest=(-2, 14, 0), r_hand=(6, -6, 0.545), blade=(12, -6), l_hand=(80, -10, 0.48), two=(0,), far=(0.50,), r_foot=(-0.16, 0, -0.12, -14, 8), l_foot=(0.16, 0.02, 0.28, 0, 0)),
        0.43: dict(hips=(0.0, 0.66, 0.08), lean=(-26, 10, 0), chest=(-48, 12, 0), r_hand=(-54, 0, 0.545), blade=(-68, 0), l_hand=(82, 4, 0.52), far=(0.66,), r_foot=(-0.17, 0, -0.28, -34, 20), l_foot=(0.16, 0, 0.32, -4, 0)),
        0.52: dict(hips=(0.0, 0.67, 0.04), lean=(-44, 9, 0), chest=(-78, 10, 0), r_hand=(-106, 4, 0.53), blade=(-152, 10), l_hand=(66, 6, 0.52), far=(0.78,), r_foot=(-0.17, 0, -0.34, -44, 22), l_foot=(0.16, 0, 0.29, -4, 0)),
    }),
    "Heavy_3": cut(1.62, RIGHT, RIGHT, 1.16, 1.40, keys={
        0.16: dict(hips=(0.0, 0.58, -0.08), lean=(-28, 18, 0), chest=(-44, 26, 0), r_hand=(-98, -10, 0.51), blade=(-160, 26), l_hand=(20, -20, 0.44), far=(0.04,)),
        0.32: dict(hips=(0.0, 0.87, 0.0), lean=(-8, -8, 0), chest=(-14, -18, 0), r_hand=(-26, 78, 0.53), blade=(-20, 112), l_hand=(4, 74, 0.50), two=(1,), lift=(0.34,), far=(0.36,), l_foot=(0.13, 0.18, 0.12, 0, 26), r_foot=(-0.12, 0.10, -0.24, -10, 54)),
        0.44: dict(hips=(0.0, 0.88, 0.0), lean=(0, -13, 0), chest=(0, -28, 0), r_hand=(-14, 92, 0.545), blade=(0, 122), two=(1,), lift=(0.46,), far=(0.68,), l_foot=(0.13, 0.26, 0.14, 0, 24), r_foot=(-0.12, 0.20, -0.32, -10, 66)),
        0.52: dict(hips=(0.0, 0.78, 0.06), lean=(0, 10, 0), chest=(0, 8, 0), r_hand=(-6, 52, 0.545), blade=(0, 70), two=(1,), lift=(0.24,), far=(0.98,), l_foot=(0.13, 0.12, 0.34, 0, 6), r_foot=(-0.13, 0.10, -0.32, -10, 46)),
        0.58: dict(hips=(0.0, 0.57, 0.10), lean=(0, 26, 0), chest=(0, 42, 0), r_hand=(-2, -16, 0.54), blade=(0, -2), two=(1,), lift=(0,), far=(1.25,), l_foot=(0.15, 0, 0.46, 0, 0), r_foot=(-0.16, 0, -0.40, -30, 36)),
        0.66: dict(hips=(0.0, 0.52, 0.08), lean=(0, 28, 0), chest=(0, 47, 0), r_hand=(-2, -28, 0.52), blade=(0, -8), two=(1,), far=(1.28,)),
        0.86: dict(hips=(0.0, 0.54, 0.07), lean=(-2, 26, 0), chest=(-4, 43, 0), r_hand=(-4, -30, 0.52), blade=(-4, -8), two=(1,), far=(1.28,), l_foot=(0.15, 0, 0.44, 0, 0), r_foot=(-0.16, 0, -0.40, -30, 32)),
    }),
    # A heavy one after one, two or three quick ones: up from the ground, down
    # from overhead, and twice around.
    "Launcher": cut(1.18, LEFT, RIGHT, 0.60, 0.66, keys={
        0.11: dict(hips=(0.0, 0.58, -0.04), lean=(38, 18, 0), chest=(64, 28, 0), r_hand=(82, -40, 0.47), blade=(126, -18), l_hand=(100, -40, 0.42), far=(0.04,), r_foot=(-0.15, 0, 0.20, 6, 0), l_foot=(0.16, 0.03, -0.20, 34, 10)),
        0.19: dict(hips=(0.0, 0.55, -0.02), lean=(34, 20, 0), chest=(56, 31, 0), r_hand=(72, -42, 0.49), blade=(100, -27), two=(1,), far=(0.12,), r_foot=(-0.15, 0, 0.12, 4, 0), l_foot=(0.16, 0.05, 0.02, 14, 0)),
        0.25: dict(hips=(0.0, 0.62, 0.02), lean=(14, 12, 0), chest=(22, 16, 0), r_hand=(26, -30, 0.53), blade=(32, -24), two=(0.8,), far=(0.32,), r_foot=(-0.16, 0, -0.08, -8, 6), l_foot=(0.15, 0, 0.24, 0, 0)),
        0.30: dict(hips=(0.0, 0.78, 0.03), lean=(-6, 0, 2), chest=(-10, -6, 4), r_hand=(-12, 8, 0.545), blade=(-10, 14), two=(0,), l_hand=(84, -20, 0.48), far=(0.48,), r_foot=(-0.16, 0, -0.24, -26, 24)),
        0.35: dict(hips=(0.0, 0.86, 0.02), lean=(-22, -5, 4), chest=(-36, -16, 7), r_hand=(-42, 54, 0.53), blade=(-34, 66), l_hand=(80, -34, 0.50), far=(0.58,), r_foot=(-0.16, 0, -0.30, -36, 34), l_foot=(0.15, 0, 0.22, -2, 0)),
        0.44: dict(hips=(0.0, 0.85, -0.01), lean=(-32, -3, 3), chest=(-52, -10, 5), r_hand=(-74, 58, 0.51), blade=(-132, 70), far=(0.63,)),
    }),
    "Cleave": cut(1.42, RIGHT, LEFT, 0.72, 0.84, keys={
        0.12: dict(hips=(0.0, 0.82, -0.08), lean=(-24, -4, 0), chest=(-38, -12, 0), r_hand=(-58, 66, 0.52), blade=(-160, 70), l_hand=(-14, 58, 0.48), two=(1,), far=(0.06,), l_foot=(0.15, 0, 0.18, -4, 0), r_foot=(-0.16, 0.05, -0.16, -36, 10)),
        0.23: dict(hips=(0.0, 0.86, -0.06), lean=(-10, -9, 0), chest=(-16, -22, 0), r_hand=(-26, 84, 0.54), blade=(-10, 124), two=(1,), far=(0.20,), l_foot=(0.15, 0, 0.04, 0, 16), r_foot=(-0.15, 0.20, 0.10, -10, 0)),
        0.30: dict(hips=(0.0, 0.76, 0.03), lean=(0, 6, 0), chest=(-2, 6, 0), r_hand=(-10, 46, 0.545), blade=(-2, 64), two=(1,), far=(0.46,), l_foot=(0.15, 0, -0.22, 14, 24), r_foot=(-0.15, 0.08, 0.36, 0, 0)),
        0.35: dict(hips=(0.0, 0.60, 0.09), lean=(4, 23, 0), chest=(6, 37, 0), r_hand=(0, -16, 0.54), blade=(2, -3), two=(1,), far=(0.70,), l_foot=(0.16, 0, -0.38, 24, 34), r_foot=(-0.15, 0, 0.40, 2, 0)),
        0.43: dict(hips=(0.0, 0.55, 0.08), lean=(8, 25, 0), chest=(14, 41, 0), r_hand=(12, -32, 0.51), blade=(14, -18), two=(1,), far=(0.78,), l_foot=(0.16, 0, -0.42, 30, 34), r_foot=(-0.15, 0, 0.37, 4, 0)),
        0.56: dict(hips=(0.0, 0.62, 0.02), lean=(22, 16, 0), chest=(40, 24, 0), r_hand=(58, -28, 0.47), blade=(94, -14), two=(0.4,), far=(0.82,), l_foot=(0.16, 0, -0.34, 38, 22), r_foot=(-0.15, 0, 0.30, 5, 0)),
    }),
    "Whirl": cut(1.72, LEFT, RIGHT, 0.98, 1.10, spin=-720, keys={
        0.13: dict(hips=(0.0, 0.60, -0.04), lean=(44, 14, 0), chest=(76, 20, 0), r_hand=(98, -16, 0.43), blade=(168, -4), l_hand=(104, -20, 0.42), spin=(10,), far=(0.04,), l_foot=(0.16, 0.02, -0.22, 36, 12)),
        0.24: dict(hips=(0.0, 0.62, 0.0), lean=(18, 10, 0), chest=(32, 15, 0), r_hand=(44, -22, 0.53), blade=(66, -20), l_hand=(96, 0, 0.50), spin=(-50,), far=(0.20,), l_foot=(0.13, 0.08, 0.04, 0, 20), r_foot=(-0.12, 0, 0.0, -10, 24)),
        0.36: dict(hips=(0.0, 0.70, 0.0), lean=(-8, 7, 4), chest=(-18, 9, 8), r_hand=(-60, -20, 0.545), blade=(-72, -18), l_hand=(88, 16, 0.52), spin=(-230,), far=(0.45,), l_foot=(0.12, 0.04, 0.06, 0, 30), r_foot=(-0.13, 0.08, -0.08, -10, 36)),
        0.50: dict(hips=(0.0, 0.82, 0.0), lean=(-10, 2, 2), chest=(-22, 2, 4), r_hand=(-76, 0, 0.545), blade=(-88, 2), l_hand=(86, 16, 0.52), spin=(-470,), lift=(0.10,), far=(0.75,), l_foot=(0.11, 0.08, 0.06, 0, 38), r_foot=(-0.12, 0.10, -0.12, -14, 44)),
        0.62: dict(hips=(0.0, 0.74, 0.0), lean=(-16, 7, 0), chest=(-32, 10, 0), r_hand=(-78, 8, 0.545), blade=(-90, 10), l_hand=(78, 10, 0.52), spin=(-662,), lift=(0.03,), far=(0.96,), l_foot=(0.16, 0.01, 0.24, 0, 10), r_foot=(-0.16, 0.03, -0.24, -36, 26)),
        0.72: dict(hips=(0.0, 0.58, 0.0), lean=(-34, 14, 0), chest=(-62, 18, 0), r_hand=(-96, 2, 0.54), blade=(-114, 6), l_hand=(56, 8, 0.52), spin=(-716,), lift=(0,), far=(1.06,), l_foot=(0.20, 0, 0.34, 2, 0), r_foot=(-0.20, 0, -0.38, -56, 8)),
        0.86: dict(hips=(0.0, 0.58, 0.0), lean=(-38, 14, 0), chest=(-68, 17, 0), r_hand=(-104, 4, 0.53), blade=(-132, 10), l_hand=(50, 10, 0.52), spin=(-720,), far=(1.10,), l_foot=(0.20, 0, 0.33, 2, 0), r_foot=(-0.20, 0, -0.37, -56, 6)),
    }),
    # At a run: a long, low bound with the blade trailing, then through.
    "Run_Cut": cut(1.10, RIGHT, LEFT, 0.44, 1.70, keys={
        0.09: dict(hips=(0.0, 0.70, 0.02), lean=(-34, 16, 0), chest=(-58, 22, 0), r_hand=(-110, -26, 0.52), blade=(-158, -6), lift=(0.02,), far=(0.36,), l_foot=(0.14, 0, -0.10, 0, 26), r_foot=(-0.14, 0.16, 0.0, -10, 10)),
        0.17: dict(hips=(0.0, 0.72, 0.04), lean=(-24, 15, 0), chest=(-42, 20, 0), r_hand=(-88, -18, 0.535), blade=(-112, -8), lift=(0.09,), far=(0.76,), l_foot=(0.14, 0.12, -0.36, 4, 56), r_foot=(-0.14, 0.12, 0.34, 0, -8)),
        0.22: dict(hips=(0.0, 0.67, 0.07), lean=(-6, 15, 0), chest=(-10, 20, 0), r_hand=(-34, -8, 0.545), blade=(-34, -8), lift=(0.04,), far=(1.02,), l_foot=(0.14, 0.06, -0.40, 10, 50), r_foot=(-0.14, 0.02, 0.44, 0, 0)),
        0.26: dict(hips=(0.0, 0.60, 0.08), lean=(14, 15, 0), chest=(24, 20, 0), r_hand=(20, -4, 0.54), blade=(28, -4), lift=(0,), far=(1.26,), l_foot=(0.15, 0, -0.42, 22, 40), r_foot=(-0.15, 0, 0.42, 2, 0)),
        0.32: dict(hips=(0.0, 0.58, 0.06), lean=(32, 13, 0), chest=(54, 17, 0), r_hand=(68, 2, 0.50), blade=(94, 6), lift=(0,), far=(1.52,), l_foot=(0.16, 0, -0.38, 34, 28), r_foot=(-0.15, 0, 0.36, 4, 0)),
    }),
})

DIRECTIONS = {"blade"}
HANDS = {"r_hand", "l_hand"}


def value(name, v):
    if name in DIRECTIONS:
        return toward(*v)
    if name in HANDS:
        return toward(v[0], v[1]) * v[2]
    return np.array(v, float)


def tracks(length, keys):
    out = {}
    for name, base in STAND.items():
        at = {0.0: value(name, keys.get(0.0, {}).get(name, base))}
        for t in sorted(keys):
            if name in keys[t]:
                at[t] = value(name, keys[t][name])
        # Back on guard, wherever the technique has gone or turned to.
        if length not in at:
            at[length] = at[max(at)] if name in ("spin", "far") else value(name, base)
        T = np.array(sorted(at))
        V = np.array([at[t] for t in T])
        d = np.diff(V, axis=0) / np.diff(T)[:, None]
        m = np.zeros_like(V)
        for k in range(1, len(T) - 1):
            a, b = T[k] - T[k-1], T[k+1] - T[k]
            m[k] = (d[k-1] * b + d[k] * a) / (a + b)
            if name not in DIRECTIONS and name not in HANDS:
                # Nothing overshoots a pose that is meant to be held.
                flat = d[k-1] * d[k] <= 0
                limit = 3 * np.minimum(abs(d[k-1]), abs(d[k]))
                m[k] = np.where(flat, 0, np.clip(m[k], -limit, limit))
        out[name] = (T, V, m)
    return out


def at(track, t):
    T, V, m = track
    k = int(np.clip(np.searchsorted(T, t, "right") - 1, 0, len(T) - 2))
    h = T[k+1] - T[k]
    x = min(max((t - T[k]) / h, 0), 1)
    return ((2*x**3 - 3*x**2 + 1) * V[k] + (x**3 - 2*x**2 + x) * h * m[k]
            + (3*x**2 - 2*x**3) * V[k+1] + (x**3 - x**2) * h * m[k+1])


def reach(root, target, a, b, pole):
    """The middle joint of a limb from root to target, bent towards pole."""
    way = target - root
    length = min(np.linalg.norm(way), (a + b) * 0.998)
    way = unit(way)
    side = unit(pole - way * (pole @ way))
    along = (a*a - b*b + length*length) / (2 * length)
    out = np.sqrt(max(a*a - along*along, 0))
    return root + way * along + side * out, root + way * length


LONG = lambda a, b: np.linalg.norm(REST_P[ID[a]] - REST_P[ID[b]])


def eased(old, new, most):
    """From one angle towards another, the short way round, by a limited step."""
    off = (new - old + np.pi) % (2 * np.pi) - np.pi
    return old + float(np.clip(off, -most, most))


# How the right hand was held one frame ago. Along the arm, a blade says nothing
# about its roll, so without this the hand would flip over on its way through.
held = {}


def solve(pose):
    """World rotations and positions of every bone for one pose."""
    R, P, D = {}, {}, {}

    def put(name, delta):
        i = ID[name]
        q = PAR[i]
        D[name], R[i] = delta, delta @ REST_R[i]
        P[i] = P[q] + R[q] @ REST_T[i]
    for i in (ID["Rig"], ID["root"], ID["Mannequin"]):
        R[i], P[i] = REST_R[i], REST_P[i]
    hips = posed(*pose["lean"])
    chest = posed(*pose["chest"])
    i = ID["DEF-hips"]
    D["DEF-hips"], R[i], P[i] = hips, hips @ REST_R[i], np.array(pose["hips"])
    way = chest @ hips.T
    for k, w in ((1, 0.33), (2, 0.67), (3, 1.0)):
        put(f"DEF-spine.00{k}", part(way, w) @ hips)
    look = posed(pose["look"][0], -pose["look"][1])
    put("DEF-neck", part(look @ chest.T, 0.45) @ chest)
    put("DEF-head", part(look @ chest.T, 0.9) @ chest)
    base = P[ID["DEF-neck"]] - np.array([0, 0.05, 0])
    level = posed(pose["chest"][0])
    blade = unit(pose["blade"])
    grips = {"R": base + pose["r_hand"]}
    grips["L"] = base + pose["l_hand"]
    for s, side in (("R", -1), ("L", 1)):
        target = grips[s]
        if s == "L" and pose["two"][0] > 0.01:
            hilt = P[ID["DEF-hand.R"]] + R[ID["DEF-hand.R"]] @ np.array([0, 0.0, -0.09])
            target = target + (hilt - target) * min(pose["two"][0], 1)
        i = ID[f"DEF-shoulder.{s}"]
        put(f"DEF-shoulder.{s}", chest)
        joint = P[i] + R[i] @ REST_T[ID[f"DEF-upper_arm.{s}"]]
        # The collar bone gives a little towards where the arm goes.
        put(f"DEF-shoulder.{s}", part(swing(joint - P[i], target - P[i]), 0.22) @ chest)
        root = P[ID[f"DEF-shoulder.{s}"]] + R[ID[f"DEF-shoulder.{s}"]] @ REST_T[ID[f"DEF-upper_arm.{s}"]]
        a, b = LONG(f"DEF-upper_arm.{s}", f"DEF-forearm.{s}"), LONG(f"DEF-forearm.{s}", f"DEF-hand.{s}")
        high = max(0, unit(target - root)[1])
        elbow, wrist = reach(root, target, a, b, level @ np.array([side * (0.55 + high), -1 + 0.6 * high, -0.35 + 0.5 * high]))
        upper = swing(D[f"DEF-shoulder.{s}"] @ np.array([side, 0, 0.0]), elbow - root) @ D[f"DEF-shoulder.{s}"]
        put(f"DEF-upper_arm.{s}", upper)
        lower = swing(upper @ np.array([side, 0, 0.0]), wrist - elbow) @ upper
        along = unit(wrist - elbow)
        if s == "R":
            knuckles = along - blade * (along @ blade)
            # Along the arm, a blade says nothing about which way up the hand is.
            straight = max(0, abs(along @ blade) - 0.75) * 4
            down = np.array([0, -1.0, 0]) - blade * -blade[1]
            knuckles = unit(unit(knuckles) * (1 - 0.7 * straight) + down * 0.7 * straight)
            if "knuckles" in held:
                carried = swing(held["blade"], blade) @ held["knuckles"]
                off = np.arctan2(np.cross(carried, knuckles) @ blade, carried @ knuckles)
                knuckles = unit(turn(blade, eased(0, off, radians(16))) @ carried)
            held.update(knuckles=knuckles, blade=blade)
            hand = np.column_stack([np.cross(knuckles, blade), knuckles, blade]) @ REST_R[ID["DEF-hand.R"]].T
        else:
            hand = lower
        # The forearm shares the hand's roll, as two bones crossing would.
        q = quat(hand @ lower.T)
        q = q if q[3] >= 0 else -q
        roll = 2 * np.arctan2(q[:3] @ along, q[3])
        roll = held[f"roll_{s}"] = eased(held.get(f"roll_{s}", roll), roll, radians(24))
        put(f"DEF-forearm.{s}", turn(along, 0.5 * roll) @ lower)
        put(f"DEF-hand.{s}", hand)
    for s, side in (("L", 1), ("R", -1)):
        x, y, z, yaw, pitch = pose[f"{s.lower()}_foot"]
        heading = posed(yaw)
        foot = heading @ turn([1, 0, 0], radians(pitch))
        # Pitch raises the heel off the ball of the foot.
        ball = np.array([0, -0.089, 0.149])
        ankle = np.array([x, 0.104 + y, z]) + heading @ ball - foot @ ball
        root = P[ID["DEF-hips"]] + R[ID["DEF-hips"]] @ REST_T[ID[f"DEF-thigh.{s}"]]
        a, b = LONG(f"DEF-thigh.{s}", f"DEF-shin.{s}"), LONG(f"DEF-shin.{s}", f"DEF-foot.{s}")
        knee, end = reach(root, ankle, a, b, heading @ np.array([side * 0.12, 0.1, 1]) + hips @ np.array([0, 0, 0.6]))
        thigh = swing(hips @ np.array([0, -1.0, 0]), knee - root) @ hips
        put(f"DEF-thigh.{s}", thigh)
        put(f"DEF-shin.{s}", swing(thigh @ np.array([0, -1.0, 0]), end - knee) @ thigh)
        put(f"DEF-foot.{s}", foot)
        put(f"DEF-toe.{s}", heading @ turn([1, 0, 0], radians(min(pitch, 60) * (0.0 if y < 0.02 else 0.7))))
    # Fingers: a grip on the right; the left opens into two straight fingers.
    for i, n in enumerate(N):
        name = n["name"]
        if i in R or not name.startswith("DEF"):
            continue
        local = GUARD[i]
        if name.endswith(".L"):
            tale = name.startswith(("DEF-f_index", "DEF-f_middle"))
            grip = min(max(pose["two"][0], 0), 1)
            curl = turn([1, 0, 0], radians(4 + 72 * grip if tale else 82 if name.startswith("DEF-f_") else 30))
            local = local @ part(local.T @ REST_L[i] @ curl, min(max(pose["fingers"][0], grip), 1))
        n_ = i
        chain = [n_]
        while chain[-1] not in R:
            chain.append(PAR[chain[-1]])
        for j in reversed(chain[:-1]):
            l = GUARD[j] if j != i else local
            R[j], P[j] = R[PAR[j]] @ l, P[PAR[j]] + R[PAR[j]] @ REST_T[j]
    # The whole body, turned and lifted.
    around, up = posed(pose["spin"][0]), np.array([0, pose["lift"][0], 0])
    for i in R:
        if N[i]["name"].startswith("DEF"):
            R[i], P[i] = around @ R[i], around @ P[i] + up
    return R, P


JOINTS = [("hips", "hips", 0, 0), ("chest", "spine.003", 0, 0), ("neck", "neck", 0, 0), ("head", "head", 0.1, 0)]
for s in "LR":
    JOINTS += [(f"{a}_{s}", f"{b}.{s}", y, 0) for a, b, y in (("shoulder", "upper_arm", 0), ("elbow", "forearm", 0), ("hand", "hand", 0.06), ("thigh", "thigh", 0), ("knee", "shin", 0), ("foot", "foot", 0), ("toe", "toe", 0))]
JOINTS += [("nose", "head", 0.08, 0.12), ("hilt", "hand.R", 0.09, 0.12), ("tip", "hand.R", 0.09, 0.97)]

blob, views, accessors, animations = bytearray(), [], [], []


def store(values, kind, bounds=False):
    values = np.asarray(values, "<f4")
    views.append(dict(buffer=0, byteOffset=len(blob), byteLength=values.nbytes))
    blob.extend(values.tobytes())
    a = dict(bufferView=len(views) - 1, componentType=5126, count=len(values), type=kind)
    if bounds:
        a.update(min=[float(values.min())], max=[float(values.max())])
    accessors.append(a)
    return len(accessors) - 1


text = ["# Made by tools/forge_techniques.py, as poses.txt is.", "joints " + " ".join(j[0] for j in JOINTS)]
BONES = [i for i, n in enumerate(N) if n["name"].startswith("DEF")]
HIPS = ID["DEF-hips"]
for name, (length, keys) in TECHNIQUES.items():
    moves = tracks(length, keys)
    count = round(length * FPS) + 1
    turns, places = {i: [] for i in BONES}, []
    held.clear()
    for k in range(count):
        R, P = solve({n: at(t, k / FPS) for n, t in moves.items()})
        for i in BONES:
            q = quat(R[PAR[i]].T @ R[i])
            if turns[i] and turns[i][-1] @ q < 0:
                q = -q
            turns[i].append(q)
        places.append(R[PAR[HIPS]].T @ (P[HIPS] - P[PAR[HIPS]]))
    time = store([k / FPS for k in range(count)], "SCALAR", True)
    samplers = [dict(input=time, output=store(turns[i], "VEC4"), interpolation="LINEAR") for i in BONES]
    channels = [dict(sampler=k, target=dict(node=i, path="rotation")) for k, i in enumerate(BONES)]
    samplers.append(dict(input=time, output=store(places, "VEC3"), interpolation="LINEAR"))
    channels.append(dict(sampler=len(samplers) - 1, target=dict(node=HIPS, path="translation")))
    animations.append(dict(name=name, channels=channels, samplers=samplers))
    # The game shows straight blends of those frames, so the blade is baked from
    # the same blends, finely enough to follow its arc.
    fine = (count - 1) * FINE // FPS + 1
    text.append(f"clip {name} {fine} {FINE}")
    for k in range(fine):
        j, x = divmod(k * FPS / FINE, 1)
        j = int(j)
        o = min(j + 1, count - 1)
        local, place = list(REST_L), list(REST_T)
        for i in BONES:
            q = turns[i][j] * (1 - x) + turns[i][o] * x
            local[i] = mat(q / np.linalg.norm(q))
        place[HIPS] = places[j] * (1 - x) + places[o] * x
        R, P = world(local, place)
        row = [at(moves["far"], k / FINE)[0]]
        for _, bone, y, z in JOINTS:
            i = ID["DEF-" + bone]
            row.extend(P[i] + R[i] @ np.array([0, y, z]))
        text.append(" ".join(f"{v * 1000:.0f}" for v in row))
    print(name, count, "frames")

nodes = [{k: v for k, v in n.items() if k not in ("mesh", "skin")} for n in N]
json.dump(dict(asset=dict(version="2.0", generator="tools/forge_techniques.py"), scene=0, scenes=g["scenes"], nodes=nodes, animations=animations,
               accessors=accessors, bufferViews=views, buffers=[dict(uri="techniques.bin", byteLength=len(blob))]), open(DIR + "techniques.gltf", "w"))
open(DIR + "techniques.bin", "wb").write(blob)
open(DIR + "techniques.txt", "w", newline="\n").write("\n".join(text) + "\n")
