#!/usr/bin/env python3
"""Stress the kit packages `space`, `march` and `chance` against references that share no
formula with them: exact rationals (matrices), the matrix exponential (rotations), closed forms
(march), analytic distributions (samplers) and pair statistics (hashes).

    scripts/numeric-stress/stress.py [--only mat,rot,basis,long,march,samplers,hash,below,parity]
        [--engine tree] [--seed 1] [--wb target/debug/wb] [--package space=<dir>]

Exit status 1 when any check fails.
"""
import argparse
import json
import math
import os
import random
import shutil
import struct
import subprocess
import sys
import tempfile
from fractions import Fraction as F

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))

ARGS = None
BENCH = {}
FAILS = []


def fail(group, what):
    FAILS.append((group, what))
    n = sum(1 for g, _ in FAILS if g == group)
    if n <= ARGS.examples:
        print("  FAIL %s: %s" % (group, what), flush=True)


def check(group, ok, what):
    if not ok:
        fail(group, what)
    return ok


def summary(group, extra=""):
    n = sum(1 for g, _ in FAILS if g == group)
    print("%-32s %s %s" % (group, "ok" if n == 0 else "%d FAILED" % n, extra), flush=True)


def run(pkg, fn, args, engine=None, raw=False):
    cmd = [ARGS.wb, "bench", "run", BENCH[pkg], fn, json.dumps(args), "--engine", engine or ARGS.engine,
           "--steps", "2000000000", "--cells", "500000000"]
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode != 0:
        if raw:
            return None, r.stderr[:400]
        sys.exit("wb bench run %s %s failed: %s %s" % (pkg, fn, r.stdout[:400], r.stderr[:800]))
    if raw:
        return r.stdout, r.stderr
    return [float(x) for x in json.loads(r.stdout)]


def chunks(fn_pkg, fn, cases, per=400):
    out = []
    for i in range(0, len(cases), per):
        flat = [x for c in cases[i:i + per] for x in c]
        out += run(fn_pkg, fn, [flat])
    w = len(out) // len(cases)
    return [out[w * i: w * (i + 1)] for i in range(len(cases))]


def f32(x):
    try:
        return struct.unpack("f", struct.pack("f", x))[0]
    except OverflowError:
        return math.copysign(math.inf, x)


# ---------------------------------------------------------------- linear algebra reference

def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def norm(a):
    s = max(abs(x) for x in a)
    if s == 0:
        return 0.0
    return s * math.sqrt(sum((x / s) ** 2 for x in a))


def unit(a):
    n = norm(a)
    return [x / n for x in a]


def mv(m, v):  # m is a list of rows
    return [dot(r, v) for r in m]


def mm(a, b):
    cols = list(zip(*b))
    return [[dot(r, c) for c in cols] for r in a]


def tr(m):
    return [list(c) for c in zip(*m)]


def skew(w):
    x, y, z = w
    return [[0, -z, y], [z, 0, -x], [-y, x, 0]]


def expm(k):
    """Scaling and squaring of the Taylor series."""
    big = max(abs(x) for r in k for x in r)
    s = max(0, int(math.ceil(math.log2(big))) + 3) if big > 0 else 0
    a = [[x / 2 ** s for x in r] for r in k]
    out = [[float(i == j) for j in range(3)] for i in range(3)]
    term = [r[:] for r in out]
    for n in range(1, 18):
        term = [[x / n for x in r] for r in mm(term, a)]
        out = [[x + y for x, y in zip(r, t)] for r, t in zip(out, term)]
    for _ in range(s):
        out = mm(out, out)
    return out


def qmat(q):
    """The textbook matrix of a unit quaternion (the package instead turns the three axes)."""
    w, x, y, z = q
    return [[1 - 2 * (y * y + z * z), 2 * (x * y - w * z), 2 * (x * z + w * y)],
            [2 * (x * y + w * z), 1 - 2 * (x * x + z * z), 2 * (y * z - w * x)],
            [2 * (x * z - w * y), 2 * (y * z + w * x), 1 - 2 * (x * x + y * y)]]


def rows_of_cols(flat9):
    return [[flat9[0], flat9[3], flat9[6]], [flat9[1], flat9[4], flat9[7]], [flat9[2], flat9[5], flat9[8]]]


def close(a, b, tol):
    return all(math.isfinite(x) and abs(x - y) <= tol for x, y in zip(a, b))


def closem(a, b, tol):
    return all(close(x, y, tol) for x, y in zip(a, b))


# ---------------------------------------------------------------- matrices

def exact_det(m):
    a, b, c = m[0]
    d, e, f = m[1]
    g, h, i = m[2]
    return a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g)


def exact_inverse(m):
    det = exact_det(m)
    if det == 0:
        return None
    cof = [[0] * 3 for _ in range(3)]
    for r in range(3):
        for c in range(3):
            sub = [[m[i][j] for j in range(3) if j != c] for i in range(3) if i != r]
            cof[r][c] = (-1) ** (r + c) * (sub[0][0] * sub[1][1] - sub[0][1] * sub[1][0])
    return [[cof[c][r] / det for c in range(3)] for r in range(3)]


def gen_matrix(kind, single):
    g = random.gauss
    R = [[g(0, 1) for _ in range(3)] for _ in range(3)]  # list of columns
    wide = 12 if single else 150
    if kind == "random":
        return R
    if kind == "graded":  # every entry its own size, some zero
        e = 4 if single else 8
        return [[0.0 if random.random() < 0.3 else x * 10 ** random.uniform(-e, e) for x in c] for c in R]
    if kind == "rotation_scaled":
        e = expm(skew([g(0, 2), g(0, 2), g(0, 2)]))
        s = 10 ** random.uniform(-wide, wide)
        return [[x * s for x in c] for c in e]
    if kind == "colscaled":
        return [[x * s for x in c] for c, s in zip(R, [10 ** random.uniform(-wide, wide) for _ in range(3)])]
    if kind == "rowscaled":
        w = wide / 2
        s = [10 ** random.uniform(-w, w) for _ in range(3)]
        return [[x * k for x, k in zip(c, s)] for c in R]
    if kind == "nearsingular":
        a, b = g(0, 1), g(0, 1)
        eps = 10 ** random.uniform(-18, -1)
        return [R[0], R[1], [a * x + b * y + eps * z for x, y, z in zip(*R)]]
    if kind == "singular":
        a = [float(random.randint(-99, 99)) for _ in range(3)]
        b = [float(random.randint(-99, 99)) for _ in range(3)]
        m, n = random.randint(-7, 7), random.randint(-7, 7)
        cols = [a, b, [m * x + n * y for x, y in zip(a, b)]]
        random.shuffle(cols)
        s = 2.0 ** random.randint(-20, 20)
        return [[x * s for x in c] for c in cols]
    if kind == "singular_inexact":
        a, b = g(0, 1), g(0, 1)
        return [R[0], R[1], [a * x + b * y for x, y in zip(R[0], R[1])]]
    raise ValueError(kind)


def test_mat():
    for single in (False, True):
        eps = 2.0 ** -24 if single else 2.0 ** -53
        fn = "matsf" if single else "mats"
        group = "space.%s" % fn
        kinds = ["random", "rotation_scaled", "colscaled", "rowscaled", "nearsingular", "singular", "singular_inexact", "graded"]
        cases, meta = [], []
        for kind in kinds:
            for _ in range(ARGS.n):
                A = gen_matrix(kind, single)
                B = gen_matrix("random", single)
                flat = [x for c in A for x in c] + [x for c in B for x in c]
                if single:
                    flat = [f32(x) for x in flat]
                cases.append(flat)
                meta.append(kind)
        res = chunks("space", fn, cases)
        worst_ratio = 0.0
        worst_returned = {}
        nones = {}
        for flat, kind, out in zip(cases, meta, res):
            A = tr([[F(x) for x in flat[0:3]], [F(x) for x in flat[3:6]], [F(x) for x in flat[6:9]]])
            B = tr([[F(x) for x in flat[9:12]], [F(x) for x in flat[12:15]], [F(x) for x in flat[15:18]]])
            prod = mm(A, B)
            absprod = mm([[abs(x) for x in r] for r in A], [[abs(x) for x in r] for r in B])
            got = rows_of_cols(out[0:9])
            tol = F(8 * eps)
            check(group + " compose", all(math.isfinite(got[i][j]) and abs(F(got[i][j]) - prod[i][j]) <= tol * absprod[i][j]
                                          for i in range(3) for j in range(3)), "%s %r" % (kind, flat))
            ap = out[9:12]
            check(group + " apply", all(math.isfinite(ap[i]) and abs(F(ap[i]) - prod[i][0]) <= tol * absprod[i][0]
                                        for i in range(3)), "%s %r" % (kind, flat))
            check(group + " transpose", rows_of_cols(out[12:21]) == tr(got if False else [[float(x) for x in r] for r in A]),
                  "%s %r" % (kind, flat))
            det = out[21]
            exact = exact_det(A)
            a = [[abs(x) for x in r] for r in A]
            perm = sum(a[0][i] * a[1][j] * a[2][k] for i, j, k in ((0, 1, 2), (0, 2, 1), (1, 0, 2), (1, 2, 0), (2, 0, 1), (2, 1, 0)))
            top = F(3.4e38) if single else F(1.7e308)
            if perm < top / 10:
                floor = F(2.0 ** -140) if single else F(1e-300)
                check(group + " determinant", math.isfinite(det) and abs(F(det) - exact) <= tol * perm + floor,
                      "%s %r -> %r exact %r" % (kind, flat, det, float(exact)))
            some = out[22] == 1.0
            inv = rows_of_cols(out[23:32])
            x = exact_inverse(A)
            if x is None:
                check(group + " inverse of exactly singular", not some, "%s %r -> %r" % (kind, flat, inv))
                continue
            size = max(abs(v) for r in x for v in r)
            kappa = max(sum(abs(v) for v in r) for r in A) * max(sum(abs(v) for v in r) for r in x)
            limit = F(1e4) if single else F(1e10)
            if size > top / 100:
                continue
            if not some:
                nones[kind] = nones.get(kind, 0) + 1
                check(group + " none for a well-conditioned one", kappa > limit,
                      "%s cond %.3g %r" % (kind, float(kappa), flat))
                continue
            if not all(math.isfinite(v) for r in inv for v in r):
                fail(group + " inverse finite", "%r -> %r" % (flat, inv))
                continue
            err = float(max(abs(F(inv[i][j]) - x[i][j]) for i in range(3) for j in range(3)) / size)
            worst_returned[kind] = max(worst_returned.get(kind, 0.0), err)
            check(group + " inverse badly wrong", err <= 0.7, "%s rel err %.3g cond %.3g %r" % (kind, err, float(kappa), flat))
            if kappa <= limit:
                ratio = err / (float(kappa) * eps)
                worst_ratio = max(worst_ratio, ratio)
                check(group + " inverse accuracy", ratio <= 8, "%s rel err %.3g cond %.3g %r" % (kind, err, float(kappa), flat))
        for part in ("compose", "apply", "transpose", "determinant", "inverse of exactly singular",
                     "none for a well-conditioned one", "inverse badly wrong", "inverse accuracy"):
            summary(group + " " + part)
        print("  worst inverse err / (cond eps) at moderate cond: %.3g" % worst_ratio)
        print("  worst relative error of any returned inverse: %s" % {k: float("%.2g" % v) for k, v in worst_returned.items()})
        print("  nones by class: %s" % nones)


# ---------------------------------------------------------------- rotations

def rand_axis(single):
    v = [random.gauss(0, 1) for _ in range(3)]
    r = random.random()
    if r < 0.05:
        v = [0.0, 0.0, 0.0]
    elif r < 0.12:
        v = [x * (1e-30 if single else 1e-200) for x in v]
    elif r < 0.19:
        v = [x * (1e30 if single else 1e200) for x in v]
    elif r < 0.3:
        v = random.choice([[1.0, 0, 0], [0, -1.0, 0], [0, 0, 1.0]])
    return v


def rand_angle():
    return random.choice([random.uniform(-7, 7), 0.0, math.pi, -math.pi, 2 * math.pi, 1e-9, math.pi - 1e-7,
                          random.uniform(-200, 200), random.uniform(-7, 7)])


def log_rot(r):
    """Axis-angle vector of a rotation matrix away from a half turn."""
    s = [(r[2][1] - r[1][2]) / 2, (r[0][2] - r[2][0]) / 2, (r[1][0] - r[0][1]) / 2]
    sn = norm(s)
    c = (r[0][0] + r[1][1] + r[2][2] - 1) / 2
    th = math.atan2(sn, c)
    if sn < 1e-300:
        return [0.0, 0.0, 0.0], th
    return [x / sn * th for x in s], th


def rot_of(axis, angle):
    if norm(axis) == 0:
        return expm(skew([0.0, 0.0, 0.0]))
    return expm(skew([x * angle for x in unit(axis)]))


def test_rot():
    for single in (False, True):
        fn = "rotsf" if single else "rots"
        g = "space." + fn
        tol = 3e-5 if single else 2e-12
        cases = []
        for _ in range(4 * ARGS.n):
            v = [random.uniform(-3, 3) for _ in range(3)]
            at1 = [random.uniform(-3, 3) for _ in range(3)]
            at2 = [random.uniform(-3, 3) for _ in range(3)]
            w = [random.gauss(0, 2) for _ in range(3)]
            if random.random() < 0.05:
                w = [0.0, 0.0, 0.0]
            c = rand_axis(single) + [rand_angle()] + rand_axis(single) + [rand_angle()] + v + at1 + at2 + w + \
                [random.uniform(-0.5, 0.5), random.choice([0.0, 1.0, 0.5, random.uniform(-1, 2)])]
            if single:
                c = [f32(x) for x in c]
            cases.append(c)
        res = chunks("space", fn, cases, per=300)
        for c, o in zip(cases, res):
            ax1, a1, ax2, a2 = c[0:3], c[3], c[4:7], c[7]
            v, at1, at2, w, dt, t = c[8:11], c[11:14], c[14:17], c[17:20], c[20], c[21]
            E1, E2 = rot_of(ax1, a1), rot_of(ax2, a2)
            # the f32 half angle of a large angle carries the angle's own rounding
            tl = tol * (1 + (abs(a1) + abs(a2)) / 10)
            it = iter(o)

            def take(n):
                return [next(it) for _ in range(n)]

            q1, q2 = take(4), take(4)
            why = lambda: repr(c)
            check(g + " aboutAxis unit", abs(norm(q1) - 1) <= tol and abs(norm(q2) - 1) <= tol, why())
            check(g + " aboutAxis matrix", closem(qmat(q1), E1, tl) and closem(qmat(q2), E2, tl), why())
            M = rows_of_cols(take(9))
            check(g + " toMat3", closem(M, E1, tl), why())
            check(g + " turn", close(take(3), mv(E1, v), tl * 6), why())
            check(g + " turnBack", close(take(3), mv(tr(E1), v), tl * 6), why())
            q12 = take(4)
            check(g + " composeTurns order", closem(qmat(q12), mm(E1, E2), tl * 2), why())
            want = [a + b for a, b in zip(at1, mv(E1, [x + y for x, y in zip(at2, mv(E2, v))]))]
            check(g + " composePlacements", close(take(3), want, tl * 20), why())
            check(g + " toLocal", close(take(3), mv(tr(E1), [a - b for a, b in zip(v, at1)]), tl * 12), why())
            check(g + " inversePlacement", close(take(3), mv(tr(E1), [a - b for a, b in zip(v, at1)]), tl * 12), why())
            W = expm(skew([x * dt for x in w]))
            qa, qb = take(4), take(4)
            check(g + " advanceWorld", closem(qmat(qa), mm(W, E1), tl * 2) and abs(norm(qa) - 1) <= tol, why())
            check(g + " advanceLocal", closem(qmat(qb), mm(E1, W), tl * 2) and abs(norm(qb) - 1) <= tol, why())
            rw, rl = take(4), take(4)
            for name, r, want in (("rateWorld", rw, mm(skew(w), E1)), ("rateLocal", rl, mm(E1, skew(w)))):
                h = 1e-3
                p = qmat([a + h * b for a, b in zip(q1, r)])
                m = qmat([a - h * b for a, b in zip(q1, r)])
                d = [[(x - y) / (2 * h) for x, y in zip(pr, mr)] for pr, mr in zip(p, m)]
                check(g + " " + name, closem(d, want, (3e-2 if single else 1e-7) * (1 + norm(w))), why())
            add = take(4)
            check(g + " addScaled", close(add, [a + dt * b for a, b in zip(q1, q2)], tl), why())
            sl = take(4)
            L, th = log_rot(mm(tr(E1), E2))
            check(g + " slerp unit", abs(norm(sl) - 1) <= tol, why())
            if th < math.pi - (1e-2 if single else 1e-3):
                want = mm(E1, expm(skew([t * x for x in L])))
                check(g + " slerp", closem(qmat(sl), want, tl * 10), "th %r %r" % (th, c))
            rn = take(4)
            check(g + " renormalized", close(rn, unit(add), tl), why())
            check(g + " reversed", closem(qmat(take(4)), tr(E1), tl), why())
        for part in ("aboutAxis unit", "aboutAxis matrix", "toMat3", "turn", "turnBack", "composeTurns order",
                     "composePlacements", "toLocal", "inversePlacement", "advanceWorld", "advanceLocal", "rateWorld",
                     "rateLocal", "addScaled", "slerp unit", "slerp", "renormalized", "reversed"):
            summary(g + " " + part)


# ---------------------------------------------------------------- bases

def cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def exact_dir(v):
    """Unit vector of a vector of Fractions."""
    s = max(abs(x) for x in v)
    return unit([float(x / s) for x in v])


def test_basis():
    for single in (False, True):
        fn = "basesf" if single else "bases"
        g = "space." + fn
        tol = 2e-6 if single else 2e-13
        cases = []
        for i in range(8 * ARGS.n):
            eye = [random.uniform(-10, 10) for _ in range(3)]
            d = [random.gauss(0, 1) for _ in range(3)]
            up = [random.gauss(0, 1) for _ in range(3)]
            k = i % 8
            if k == 1:
                eye = [0.0] * 3
                up = [x + random.gauss(0, 1) * 10 ** random.uniform(-9, -2) for x in unit(d)]
                up = [x * random.choice([-3.0, 2.0]) for x in up]
            if k == 2:
                eye = [0.0] * 3
                up = [x * random.choice([-3.0, 2.0, 1.0, 0.0]) for x in d]
            if k == 3:
                d = [0.0, 0.0, 0.0]
            if k == 4:
                d = [0.0, 0.0, random.choice([-1.0, 1.0])]
                up = [0.0, 0.0, 1.0]
                if random.random() < 0.5:
                    d = [random.gauss(0, 1e-7), random.gauss(0, 1e-7), d[2]]
                eye = [0.0] * 3
            if k == 5:
                s = 10 ** random.uniform(-15, 15) if single else 10 ** random.uniform(-150, 150)
                eye = [x * s for x in eye]
                d = [x * s for x in d]
                up = [x * s for x in up]
            if k == 6:
                d = [1.0, random.choice([0.0, -0.0]), random.choice([0.0, -0.0])]
                up = random.choice([[0.0, 0, 1], [1.0, 0, 0], [0.0, 1, 0]])
            tgt = [a + b for a, b in zip(eye, d)]
            v = [random.uniform(-3, 3) for _ in range(3)]
            c = eye + tgt + up + v
            if single:
                c = [f32(x) for x in c]
            cases.append(c)
        res = chunks("space", fn, cases)
        worst = 0.0
        for c, o in zip(cases, res):
            eye, tgt, up, v = c[0:3], c[3:6], c[6:9], c[9:12]
            delta = [F(b) - F(a) for a, b in zip(eye, tgt)]
            fw = exact_dir(delta) if any(delta) else [0.0, 0.0, -1.0]
            for name, b in (("lookAt", o[0:9]), ("basisAlong", o[9:18])):
                r, u, f = b[0:3], b[3:6], b[6:9]
                if not all(math.isfinite(x) for x in b):
                    fail(g + " " + name + " finite", repr(c))
                    continue
                dev = max(abs(norm(r) - 1), abs(norm(u) - 1), abs(norm(f) - 1), abs(dot(r, u)), abs(dot(r, f)),
                          abs(dot(u, f)), max(abs(x + y) for x, y in zip(cross(r, u), f)))
                worst = max(worst, dev / tol)
                check(g + " " + name + " orthonormal right-handed", dev <= tol, "dev %.3g %r" % (dev, c))
                # forward is computed from the rounded difference target - eye
                sub = [f32(F(y) - F(x)) if single else float(F(y) - F(x)) for x, y in zip(eye, tgt)]
                want = unit(sub) if norm(sub) else [0.0, 0.0, -1.0]
                check(g + " " + name + " forward", close(f, want, tol * 2), "%r %r %r" % (f, want, c))
                if name == "lookAt" and norm(up):
                    side = cross(want, unit(up))
                    sine = norm(side)
                    if sine > (3e-5):
                        err = (4e-7 if single else 1e-15) / sine * 4 + tol
                        check(g + " lookAt right is forward x up", close(r, unit(side), err), "sine %.3g %r" % (sine, c))
                        check(g + " lookAt up toward up", dot(u, unit(up)) > 0, "sine %.3g %r" % (sine, c))
            b = o[0:9]
            want = [dot(v, b[0:3]), dot(v, b[3:6]), dot(v, b[6:9])]
            check(g + " inBasis", close(o[18:21], want, tol * 10), repr(c))
        for part in ("lookAt orthonormal right-handed", "lookAt forward", "lookAt right is forward x up",
                     "lookAt up toward up", "basisAlong orthonormal right-handed", "basisAlong forward", "inBasis"):
            summary(g + " " + part)
        print("  worst frame deviation: %.2f of the tolerance %.0e" % (worst, tol))


def test_long():
    n = 1000000
    w, dt = [0.3, -1.1, 0.7], 0.001
    o = run("space", "long", w + [dt, n])
    for single, part in ((False, o[:16]), (True, o[16:])):
        ww = [f32(x) for x in w] if single else w
        d = f32(dt) if single else dt
        wn = math.sqrt(math.fsum(x * x for x in ww))
        ang = math.fmod(n * wn * d, 4 * math.pi)
        want = [math.cos(ang / 2)] + [x / wn * math.sin(ang / 2) for x in ww]
        for i, name in enumerate(("advanceWorld", "advanceLocal", "composeTurns", "composeTurns+renormalized")):
            q = part[4 * i:4 * i + 4]
            dn = abs(norm(q) - 1)
            da = 2 * norm([a - b / norm(q) for a, b in zip(want, q)]) if norm(q) else 9
            label = "space long %s %s" % ("f32" if single else "f64", name)
            raw = name == "composeTurns"
            check(label, raw or dn <= (1e-6 if single else 1e-12), "norm off %.3g" % dn)
            check(label, da <= (0.5 if single else 1e-7), "angle off %.3g rad" % da)
            summary(label, "norm off %.2g, angle off %.2g rad after %d turns" % (dn, da, n))


# ---------------------------------------------------------------- march

def kepler_exact(e, t):
    E = t
    for _ in range(60):
        E -= (E - e * math.sin(E) - t) / (1 - e * math.cos(E))
    b = math.sqrt(1 - e * e)
    den = 1 - e * math.cos(E)
    return [math.cos(E) - e, b * math.sin(E), -math.sin(E) / den, b * math.cos(E) / den]


def order_check(label, errs, want, tol=0.3):
    rates = [math.log2(errs[i] / errs[i + 1]) if errs[i + 1] > 0 else float("inf") for i in range(len(errs) - 1)]
    check(label, abs(rates[-1] - want) <= tol, "orders %r errors %r" % (rates, errs))
    summary(label, "measured order %.2f (want %s)" % (rates[-1], want))


def test_march():
    e, T = 0.5, 2.0
    exact = kepler_exact(e, T)
    for m, name, order, base in ((0, "eulerStep", 1, 4000), (1, "verletStep", 2, 800), (2, "rk4Step", 4, 200)):
        errs = []
        for n in (base, 2 * base, 4 * base):
            s = run("march", "kepler", [m, e, T / n, n])
            errs.append(norm([a - b for a, b in zip(s[:4], exact)]))
        order_check("march %s Kepler" % name, errs, order)
        n = base
        s = run("march", "kepler", [m, e, T / n, n])
        sf = run("march", "keplerf", [m, e, T / n, n])
        check("march %sf" % name, close(sf[:4], s[:4], 3e-4), "%r vs %r" % (sf, s))
        summary("march %sf" % name, "off by %.2g from f64" % norm([a - b for a, b in zip(sf[:4], s[:4])]))
    for m, name in ((0, "eulerStep"), (1, "verletStep")):
        short = run("march", "kepler", [m, e, 0.01, 2000])[4]
        long_ = run("march", "kepler", [m, e, 0.01, 200000])[4]
        check("march %s energy bounded" % name, long_ <= 1.2 * short, "%r then %r" % (short, long_))
        summary("march %s energy bounded" % name, "worst %.3g over 3 orbits, %.3g over 318" % (short, long_))
    y0, t = 0.1, 3.0
    want = 1 / (1 + (1 / y0 - 1) * math.exp(-t))
    order_check("march rk4 logistic number",
                [abs(run("march", "logistic", [y0, t / n, n])[0] - want) for n in (10, 20, 40, 80)], 4)
    order_check("march rk4 list state",
                [abs(run("march", "listState", [3.0 / n, n])[1] - math.exp(math.sin(3.0))) for n in (20, 40, 80, 160)], 4)
    om = math.sqrt(3) / 2
    x = math.exp(-1.5) * (math.cos(om * 3) + math.sin(om * 3) / (2 * om))
    order_check("march verlet damped",
                [abs(run("march", "damped", [3.0 / n, n])[0] - x) for n in (100, 200, 400, 800)], 1)
    ref = run("march", "tumble", [0, 4.0 / 12800, 12800])
    for inside, label, want in ((0, "march rk4 rigid body (space.addScaled)", 4),
                                (1, "march rk4 body, renormalized inside addScaled", 2)):
        errs = [norm([a - b for a, b in zip(run("march", "tumble", [inside, 4.0 / n, n])[:7], ref[:7])])
                for n in (50, 100, 200, 400)]
        order_check(label, errs, want, 0.4)


# ---------------------------------------------------------------- samplers

def chi_z(counts, expected):
    chi = sum((c - expected) ** 2 / expected for c in counts)
    df = len(counts) - 1
    return (chi - df) / math.sqrt(2 * df)


def binned(pairs, na, nb):
    c = [0] * (na * nb)
    for a, b in pairs:
        c[min(na - 1, max(0, int(a * na))) * nb + min(nb - 1, max(0, int(b * nb)))] += 1
    return c


def even(label, pairs, na=20, nb=24, slack=0.06):  # a grid: bins are near exact
    c = binned(pairs, na, nb)
    ex = len(pairs) / (na * nb)
    worst = max(abs(x - ex) / ex for x in c)
    check(label, worst <= slack, "worst bin off %.3f of expected %.0f" % (worst, ex))
    summary(label, "worst bin %.3f off" % worst)


def azimuth(x, y):
    return (math.atan2(y, x) / (2 * math.pi)) % 1.0


def test_samplers():
    n = 480
    normals = [[0.0, 0, 1], [0.0, 0, -1], [1.0, 0, 0], unit([0.3, -0.5, -0.8]), unit([1e-4, 2e-4, -1.0]),
               unit([0.7, 0.7, 0.0]), [0.0, -1.0, 0.0]]
    for single in (False, True):
        k0 = 4 if single else 0
        suf = "f" if single else ""
        jobs = [(k0, "normalPair", [0, 0, 1]), (k0 + 1, "inDisk", [0, 0, 1]), (k0 + 2, "onSphere", [0, 0, 1])]
        jobs += [(k0 + 3, "cosineDirection", nv) for nv in normals]
        for kind, name, nv in jobs:
            o = run("chance", "grid", [kind, n, 0.37, 0.61] + list(nv))
            pts = [o[3 * i:3 * i + 3] for i in range(n * n)]
            label = "chance %s%s %s" % (name, suf, [round(x, 4) for x in nv] if name == "cosineDirection" else "")
            if not check(label + " finite", all(math.isfinite(x) for x in o), "non-finite output"):
                continue
            N = len(pts)
            if name == "normalPair":
                for i in (0, 1):
                    m = sum(p[i] for p in pts) / N
                    v = sum(p[i] ** 2 for p in pts) / N
                    s4 = sum(p[i] ** 4 for p in pts) / N
                    check(label + " moments", abs(m) < 2e-3 and abs(v - 1) < 1e-2 and abs(s4 - 3) < 0.1,
                          "mean %r var %r m4 %r" % (m, v, s4))
                cov = sum(p[0] * p[1] for p in pts) / N
                sq = sum((p[0] ** 2 - 1) * (p[1] ** 2 - 1) for p in pts) / N
                check(label + " moments", abs(cov) < 3e-3 and abs(sq) < 2e-2, "cov %r cov of squares %r" % (cov, sq))
                summary(label + " moments")
                even(label + " radius x angle", [(1 - math.exp(-(p[0] ** 2 + p[1] ** 2) / 2), azimuth(p[0], p[1])) for p in pts])
                c, s = math.cos(0.7), math.sin(0.7)
                even(label + " on a tilted axis",
                     [(0.5 * (1 + math.erf((c * p[0] + s * p[1]) / math.sqrt(2))), 0.0) for p in pts], nb=1)
            elif name == "inDisk":
                even(label + " r^2 x angle", [(p[0] ** 2 + p[1] ** 2, azimuth(p[0], p[1])) for p in pts])
            elif name == "onSphere":
                check(label + " unit", all(abs(norm(p) - 1) < (1e-6 if single else 1e-12) for p in pts), "length")
                summary(label + " unit")
                for axis, a, b in (([0, 0, 1], [1, 0, 0], [0, 1, 0]), (unit([1, 2, 3]), unit([2, -1, 0]), None),
                                   (unit([1, 1, 0]), unit([1, -1, 0]), None)):
                    b = b or cross(axis, a)
                    even(label + " about axis %s" % [round(x, 2) for x in axis], na=10, nb=12, slack=0.06, pairs=[((dot(p, axis) + 1) / 2, azimuth(dot(p, a), dot(p, b))) for p in pts])
            else:
                helper = [1.0, 0, 0] if abs(nv[0]) < 0.5 else [0.0, 1, 0]
                a = unit(cross(helper, nv))
                b = cross(nv, a)
                tl = 2e-6 if single else 1e-12
                check(label + " unit", all(abs(norm(p) - 1) < tl for p in pts), "length")
                check(label + " above", all(dot(p, nv) >= -tl for p in pts), "below the surface")
                summary(label + " unit")
                summary(label + " above")
                even(label + " cos^2 x azimuth", [(dot(p, nv) ** 2, azimuth(dot(p, a), dot(p, b))) for p in pts])
    # the extremes of the uniforms, and f32 beside f64
    edge = [0.0, 5e-324, 1e-300, 1e-30, 2.0 ** -53, 2.0 ** -25, 2.0 ** -24, 1e-7, 0.25, 0.5, 0.75,
            1 - 2.0 ** -24, 1 - 2.0 ** -25, 1 - 2.0 ** -53]
    us = [x for a in edge for b in edge for x in (a, b)]
    o = run("chance", "points", [us])
    check("chance extremes finite", all(math.isfinite(x) for x in o), "non-finite")
    summary("chance extremes finite")
    us = [random.random() * 0.999 for _ in range(4000)]
    o = run("chance", "points", [us])
    ok = all(abs(o[20 * i + j] - o[20 * i + 10 + j]) < 3e-3 for i in range(2000) for j in range(10))
    check("chance f32 beside f64", ok, "differ")
    summary("chance f32 beside f64")


# ---------------------------------------------------------------- hashes

def test_hash():
    N = 1 << 18

    def get(key0, step, stream, single=False, n=N):
        return run("chance", "hashesf" if single else "hashes", [key0, step, n, stream])

    def uniform(label, xs, bins=1024):
        c = [0] * bins
        for x in xs:
            c[int(x * bins)] += 1
        z = chi_z(c, len(xs) / bins)
        check(label, abs(z) < 5, "chi z %.1f" % z)
        summary(label, "z %.1f" % z)

    def pair(label, xs, ys, bins=64):
        z = chi_z(binned(list(zip(xs, ys)), bins, bins), len(xs) / bins ** 2)
        mx, my = sum(xs) / len(xs), sum(ys) / len(ys)
        r = sum((a - mx) * (b - my) for a, b in zip(xs, ys)) / math.sqrt(
            sum((a - mx) ** 2 for a in xs) * sum((b - my) ** 2 for b in ys))
        # the difference mod 1 catches a shift or a reflection of one by the other
        d = [0] * 1024
        s = [0] * 1024
        for a, b in zip(xs, ys):
            d[int(((a - b) % 1.0) * 1024) % 1024] += 1
            s[int(((a + b) % 1.0) * 1024) % 1024] += 1
        zd, zs = chi_z(d, len(xs) / 1024), chi_z(s, len(xs) / 1024)
        same = sum(1 for a, b in zip(xs, ys) if a == b)
        ok = abs(z) < 5 and abs(r) < 6 / math.sqrt(len(xs)) and abs(zd) < 5 and abs(zs) < 5 and same <= 3
        check(label, ok, "chi z %.1f r %.4f diff z %.1f sum z %.1f equal %d" % (z, r, zd, zs, same))

    for single in (False, True):
        suf = "f" if single else ""
        base = {s: get(0, 1, s, single) for s in range(4)}
        for s, xs in base.items():
            uniform("chance hashUniform%s stream %d uniform" % (suf, s), xs)
        top = (2.0 ** 24 if single else 2.0 ** 30)
        check("chance hashUniform%s grain" % suf, all(0 <= x < 1 and x * top == int(x * top) for x in base[0]), "range")
        summary("chance hashUniform%s grain" % suf)
        for bit in range(24 if single else 30):
            f = sum((int(x * top) >> bit) & 1 for x in base[0]) / N
            check("chance hashUniform%s bits" % suf, abs(f - 0.5) < 0.006, "bit %d set %.4f" % (bit, f))
        summary("chance hashUniform%s bits" % suf)
        g = "chance hashUniform%s pairs" % suf
        for lag in (1, 2, 3, 640, 1920, 4096, 65536):
            pair(g, base[0][:-lag], base[0][lag:])
        for a, b in ((0, 1), (0, 2), (1, 2), (2, 3)):
            pair(g, base[a], base[b])
            for lag in (1, 2):
                pair(g, base[a][lag:], base[b][:-lag])
                pair(g, base[a][:-lag], base[b][lag:])
        frame = get(0, 1, 1000, single)
        nxt = get(0, 1, 1001, single)
        pair(g, frame, nxt)
        pair(g, frame[1:], nxt[:-1])
        pair(g, base[0], get(0, 1, -1, single))
        neg = get(0, -1, 0, single)
        pair(g, base[0][1:], neg[1:])
        for step in (4096, 65536, 1920 * 1080):
            # i * step wraps after 2^32 / gcd(step, 2^32) keys: stay below that, or keys repeat
            xs = get(0, step, 0, single, min(N, (1 << 32) // (step & -step)))
            uniform("chance hashUniform%s keys step %d uniform" % (suf, step), xs)
            pair(g, xs[:-1], xs[1:])
        summary(g)
        # streams as keys: (key, stream) against (stream, key) over small numbers
        a, b = [], []
        for s in range(64):
            a += run("chance", "hashesf" if single else "hashes", [0, 1, 64, s])
        for k in range(64):
            for s in range(64):
                if s > k:
                    b.append((a[s * 64 + k], a[k * 64 + s]))
        check("chance hashUniform%s swap" % suf, sum(1 for x, y in b if x == y) <= 1, "symmetric")
        uniform("chance hashUniform%s 64x64 key/stream uniform" % suf, a, 64)
        summary("chance hashUniform%s swap" % suf)
    # every pair of many small streams, and of many small keys: the largest correlation and
    # chi-square a random table would show
    nk, ns = 2048, 128
    t = run("chance", "table", [nk, ns])
    for label, vecs in (("streams", [t[s * nk:(s + 1) * nk] for s in range(ns)]),
                        ("keys", [[t[s * nk + k] for s in range(ns)] for k in range(256)])):
        c = [[x - 0.5 for x in v] for v in vecs]
        ln = len(c[0])
        worst = max(abs(dot(c[i], c[j]) * 12 / ln) * math.sqrt(ln) for i in range(len(c)) for j in range(i))
        check("chance hashUniform table " + label, worst < 5.5, "largest correlation %.2f sigma" % worst)
        summary("chance hashUniform table " + label, "largest correlation %.2f sigma over every pair" % worst)
    xs = get(0, 1, 0)
    c = [0] * 4096
    for i in range(len(xs) - 2):
        c[int(xs[i] * 16) * 256 + int(xs[i + 1] * 16) * 16 + int(xs[i + 2] * 16)] += 1
    z = chi_z(c, (len(xs) - 2) / 4096)
    check("chance hashUniform triples", abs(z) < 5, "z %.1f" % z)
    summary("chance hashUniform triples", "z %.1f" % z)


def test_below():
    counts = [1, 2, 3, 6, 7, 100, 16777216, 16777217, 1000000007, 2147483647]
    us = [0.0, 1 - 2.0 ** -53, 1 - 2.0 ** -24, 0.5, 1.0 / 3, 2.0 / 3] + [random.random() for _ in range(300)]
    o = run("chance", "below", [us, counts])
    i = 0
    for u in us:
        for c in counts:
            a, b = int(o[i]), int(o[i + 1])
            i += 2
            exact = math.floor(F(u) * c)
            check("chance intBelow", 0 <= a < c and abs(a - exact) <= 1, "u %r count %d -> %d" % (u, c, a))
            fu = F(f32(u))
            ex = min(c - 1, math.floor(fu * c))
            check("chance intBelowf", 0 <= b < c and abs(b - ex) <= 1 + c * 2 ** -23, "u %r count %d -> %d" % (u, c, b))
    summary("chance intBelow")
    summary("chance intBelowf")
    for count in (0, -5):
        out = run("chance", "below", [[0.5], [count]], raw=True)
        check("chance intBelow traps", out[0] is None and "index" in out[1], repr(out))
    summary("chance intBelow traps")


# ---------------------------------------------------------------- engines

def test_parity():
    random.seed(ARGS.seed + 1)
    mats = [x for _ in range(40) for _ in range(2) for c in gen_matrix(random.choice(["random", "nearsingular", "colscaled"]), True) for x in c]
    rots = [x for _ in range(60) for x in rand_axis(False) + [rand_angle()] + rand_axis(False) + [rand_angle()]
            + [random.uniform(-3, 3) for _ in range(12)] + [0.1, 0.3]]
    bases = [random.gauss(0, 3) for _ in range(12 * 60)]
    us = [random.random() for _ in range(200)] + [0.0, 0.0, 1 - 2.0 ** -53, 1 - 2.0 ** -53]
    jobs = [("space", "mats", [mats]), ("space", "matsf", [mats]), ("space", "rots", [rots]), ("space", "rotsf", [rots]),
            ("space", "bases", [bases]), ("space", "basesf", [bases]), ("space", "long", [0.3, -1.1, 0.7, 0.01, 500]),
            ("march", "kepler", [2, 0.5, 0.01, 500]), ("march", "kepler", [0, 0.5, 0.01, 500]),
            ("march", "kepler", [1, 0.5, 0.01, 500]), ("march", "keplerf", [2, 0.5, 0.01, 500]),
            ("march", "keplerf", [1, 0.5, 0.01, 500]), ("march", "tumble", [0, 0.02, 200]),
            ("march", "listState", [0.02, 100]), ("chance", "points", [us]),
            ("chance", "hashes", [-100, 16777619, 500, -3]), ("chance", "hashesf", [2147483000, 7, 500, 5]),
            ("chance", "below", [us[:20], [1, 7, 2147483647]])]
    for engine in ("ir", "lir", "wasm", "c"):
        for pkg, fn, args in jobs:
            a = run(pkg, fn, args, "tree", raw=True)
            b = run(pkg, fn, args, engine, raw=True)
            check("parity " + engine, a[0] is not None and a[0] == b[0],
                  "%s.%s differs or failed: %s" % (pkg, fn, b[1][:200]))
        summary("parity " + engine)


# ---------------------------------------------------------------- main

def setup(overrides, tmp):
    for pkg in ("space", "march", "chance"):
        src = os.path.join(HERE, pkg + ".bench")
        BENCH[pkg] = src
    if not overrides:
        return
    text = {p: open(BENCH[p]).read() for p in BENCH}
    for spec in overrides:
        name, folder = spec.split("=", 1)
        # A project package under a built-in's name is refused (A078), so the copy goes in
        # under another name and every batch file's `use` and qualifier is rewritten to it.
        alias = name + "copy"
        dest = os.path.join(tmp, "packages", alias)
        shutil.copytree(folder, dest)
        if os.path.exists(os.path.join(dest, name + ".bench")):
            os.rename(os.path.join(dest, name + ".bench"), os.path.join(dest, alias + ".bench"))
        mf = os.path.join(dest, "wb-package.json")
        manifest = json.load(open(mf))
        manifest["name"] = alias
        manifest["modules"] = [alias + ".bench" if m == name + ".bench" else m for m in manifest.get("modules", [])]
        manifest["files"] = {}
        json.dump(manifest, open(mf, "w"), indent=2)
        r = subprocess.run([ARGS.wb, "package", "hash", dest], capture_output=True, text=True)
        if r.returncode != 0:
            sys.exit("wb package hash failed: " + r.stdout + r.stderr)
        for p in text:
            text[p] = text[p].replace("use %s\n" % name, "use %s\n" % alias).replace(name + ".", alias + ".")
    for p in text:
        BENCH[p] = os.path.join(tmp, p + ".bench")
        open(BENCH[p], "w").write(text[p])


def main():
    global ARGS
    tests = {"mat": test_mat, "rot": test_rot, "basis": test_basis, "long": test_long, "march": test_march,
             "samplers": test_samplers, "hash": test_hash, "below": test_below, "parity": test_parity}
    ap = argparse.ArgumentParser()
    ap.add_argument("--only", default=",".join(tests))
    ap.add_argument("--n", type=int, default=300, help="cases per class")
    ap.add_argument("--engine", default="tree")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--wb", default=os.path.join(ROOT, "target", "debug", "wb"))
    ap.add_argument("--package", action="append", default=[], help="<name>=<folder>: test that copy instead")
    ap.add_argument("--examples", type=int, default=2)
    ARGS = ap.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        setup(ARGS.package, tmp)
        for name in ARGS.only.split(","):
            random.seed(ARGS.seed)
            tests[name]()
    groups = sorted({g for g, _ in FAILS})
    print("TOTAL failures: %d in %d groups" % (len(FAILS), len(groups)))
    for g in groups:
        print("  %s: %d" % (g, sum(1 for x, _ in FAILS if x == g)))
    sys.exit(1 if FAILS else 0)


main()
