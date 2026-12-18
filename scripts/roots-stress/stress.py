#!/usr/bin/env python3
"""Stress the `roots` package against an exact reference.

Each case is a polynomial built from known roots in exact rational arithmetic (Fractions) and
rounded to f64 coefficients; the reference counts and locates its real roots exactly with a
Sturm sequence; the package runs through `wb bench run` (any engine); the answers are compared.

    scripts/roots-stress/stress.py [--n 1500] [--engine tree] [--seed 1] [--wb target/debug/wb]
                                   [--class plain,double] [--degree 2,3,4]

A case is MISSING when the package returns fewer roots than the reference has, SPURIOUS when more,
WALLED when the count differs only because a critical point of the polynomial has |P| within
NOISE (1e-14) of the sum of its terms' magnitudes, so f64 cannot tell the roots around it from a
double root (the package's stated resolvability wall, see its doc comments). BADROOT is a returned
root whose residual, relative to the sum of its terms' magnitudes, exceeds 1e-9 (a value that is
not a root of the polynomial), walled case or not. DROPPED counts missing roots that are all smaller than SPAN (1e-60) of the largest root: the
cubic and quartic may drop those (documented), the quadratic may not. NONFINITE and UNSORTED
count cases with an inf/nan root or an answer not ascending. Exit status 1 when any class has a
nonzero MISSING, SPURIOUS, BADROOT, NONFINITE or UNSORTED.
"""
import argparse
import json
import math
import os
import random
import subprocess
import sys
from collections import defaultdict
from fractions import Fraction as F

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))


def pmul(a, b):
    out = [F(0)] * (len(a) + len(b) - 1)
    for i, x in enumerate(a):
        for j, y in enumerate(b):
            out[i + j] += x * y
    return out


def from_factors(real_roots, quads):
    p = [F(1)]
    for r in real_roots:
        p = pmul(p, [F(1), -F(r)])
    for (pp, qq) in quads:
        p = pmul(p, [F(1), F(pp), F(qq)])
    return p


def rnd_scale(lo=-3, hi=3):
    return 10 ** random.uniform(lo, hi)


def rroot(s):
    return random.choice([-1, 1]) * s * random.uniform(0.2, 1)


def quad_pair(s):
    a = rroot(s)
    b = s * random.uniform(0.01, 1)
    return (-2 * a, a * a + b * b)


def gen(deg, cls):
    s = rnd_scale()
    n = deg
    reals, quads = [], []
    scale_k = F(rnd_scale(-2, 2)) if random.random() < 0.5 else F(1)
    if cls == "plain":
        reals = [rroot(s) for _ in range(n)]
    elif cls == "scales":
        reals = [rroot(rnd_scale(-3, 3)) for _ in range(n)]
    elif cls == "clustered":
        c = rroot(s)
        reals = [c + s * random.uniform(-1e-2, 1e-2) for _ in range(n)]
    elif cls == "hugetiny":
        reals = [rroot(1e3), rroot(1e-3)] + [rroot(s) for _ in range(n - 2)]
    elif cls == "neardbl1e-4":
        c = rroot(s)
        reals = [c, c + 1e-4 * s] + [rroot(s) for _ in range(n - 2)]
    elif cls == "neardbl1e-6":
        c = rroot(s)
        reals = [c, c + 1e-6 * s] + [rroot(s) for _ in range(n - 2)]
    elif cls == "double":
        c = rroot(s)
        reals = [c, c] + [rroot(s) for _ in range(n - 2)]
    elif cls == "triple":
        if n < 3:
            return None
        c = rroot(s)
        reals = [c, c, c] + [rroot(s) for _ in range(n - 3)]
    elif cls == "quad":
        if n < 4:
            return None
        reals = [rroot(s)] * 4
    elif cls == "mixed":
        k = random.randint(0, n // 2)
        quads = [quad_pair(s) for _ in range(k)]
        reals = [rroot(s) for _ in range(n - 2 * k)]
    elif cls == "allcomplex":
        if n % 2:
            return None
        quads = [quad_pair(rnd_scale()) for _ in range(n // 2)]
    elif cls == "zeroroot":
        reals = [0.0] + [rroot(s) for _ in range(n - 1)]
    elif cls == "intmult":
        pool = [random.randint(-6, 6) for _ in range(random.randint(1, 2))]
        while len(reals) < n:
            reals.append(random.choice(pool))
        scale_k = F(1)
    elif cls == "symm":
        a, b = rroot(s), rroot(s)
        if n == 4:
            reals = [a, -a, b, -b]
        elif n == 2:
            reals = [a, -a]
        else:
            return None
    elif cls == "tiny":
        reals = [rroot(1e-12) for _ in range(n)]
    elif cls == "wide":
        reals = [rroot(10 ** random.uniform(-25, 25)) for _ in range(n)]
    elif cls == "extreme":
        # coefficient exponents uniform in +-60, any sign; the roots are whatever they are
        co = [random.choice((-1, 1)) * 10 ** random.uniform(-60, 60) for _ in range(deg + 1)]
        return [float(c) for c in co]
    elif cls == "ratio":
        # one root 1e100 to 1e170 times the others: the small ones may be dropped, no value may be wrong
        big = 10 ** random.uniform(100, 170)
        reals = [rroot(big)] + [rroot(1.0) for _ in range(n - 1)]
    elif cls == "bigscale":
        reals = [rroot(s) for _ in range(n)]
        scale_k = F(10) ** random.randint(-250, 250)
    else:
        raise SystemExit("unknown class " + cls)
    reals = [float(r) for r in reals]
    quads = [(float(a), float(b)) for a, b in quads]
    p = from_factors(reals, quads)
    try:
        co = [float(c * scale_k) for c in p]
    except OverflowError:
        return None
    if not all(math.isfinite(c) for c in co) or co[0] == 0.0:
        return None
    return co


CLASSES = ["plain", "scales", "clustered", "hugetiny", "neardbl1e-4", "neardbl1e-6", "double",
           "triple", "quad", "mixed", "allcomplex", "zeroroot", "symm", "intmult", "tiny", "wide",
           "bigscale", "extreme", "ratio"]


def peval(p, x):
    v = F(0)
    for c in p:
        v = v * x + c
    return v


def trim(p):
    while p and p[0] == 0:
        p = p[1:]
    return p


def deriv(p):
    n = len(p) - 1
    return [c * (n - i) for i, c in enumerate(p[:-1])]


def prem(a, b):
    a = list(a)
    while len(a) >= len(b) and a:
        f = a[0] / b[0]
        for i in range(len(b)):
            a[i] -= f * b[i]
        a = trim(a[1:])
        if not a:
            break
    return trim(a)


def sturm(p):
    seq = [trim(p), deriv(trim(p))]
    while True:
        r = prem(seq[-2], seq[-1])
        if not r:
            break
        seq.append([-c for c in r])
    return seq


def var(seq, x):
    vals = [v for v in (peval(s, x) for s in seq) if v != 0]
    return sum(1 for i in range(len(vals) - 1) if (vals[i] > 0) != (vals[i + 1] > 0))


def pdiv(a, b):
    """The exact quotient of `a` by `b` (b divides a)."""
    a = list(a)
    q = []
    while len(a) >= len(b):
        f = a[0] / b[0]
        q.append(f)
        for i in range(len(b)):
            a[i] -= f * b[i]
        a = a[1:]
    return q


def ref_roots(co):
    """The distinct real roots: Sturm on the square-free part (so a multiple root is counted
    once and a root sitting on an interval end is not lost), midpoints of tiny intervals."""
    p = [F(c) for c in co]
    g = sturm(p)[-1]  # the sequence ends at the gcd of p and p', up to a factor
    if len(g) > 1:
        p = pdiv(p, g)
    seq = sturm(p)
    bound = 1 + max(abs(c / p[0]) for c in p[1:])
    out = []
    stack = [(-bound, bound, var(seq, -bound), var(seq, bound))]
    tiny = F(1, 10 ** 330)
    while stack:
        a, b, va, vb = stack.pop()
        cnt = va - vb
        if cnt == 0:
            continue
        width = b - a
        size = max(abs(a), abs(b))
        if (cnt == 1 and width < F(1, 10 ** 30) * size) or width < F(1, 10 ** 40) * size or width < tiny:
            out.append((a + b) / 2)
            continue
        m = (a + b) / 2
        if m == 0 or peval(p, m) == 0:
            pass
        vm = var(seq, m)
        stack.append((a, m, va, vm))
        stack.append((m, b, vm, vb))
    return sorted(out)


def run(wb, engine, deg, cases):
    flat = [c for co in cases for c in co]
    r = subprocess.run([wb, "bench", "run", os.path.join(HERE, "batch.bench"), "batch",
                        json.dumps([deg, flat]), "--engine", engine],
                       capture_output=True, text=True)
    if r.returncode != 0:
        sys.exit("wb bench run failed: " + (r.stdout[:300] + r.stderr[:500]))
    out = [float(v) for v in json.loads(r.stdout)]  # inf and nan come back as strings
    return [out[5 * i + 1: 5 * i + 1 + int(out[5 * i])] for i in range(len(cases))]


def backward(co, x):
    xf = F(x)
    v = s = F(0)
    for c in co:
        v = v * xf + F(c)
        s = s * abs(xf) + abs(F(c))
    return float(abs(v) / s) if s else 0.0


NOISE = 1e-14
# the cubic and quartic may drop a root smaller than this fraction of the largest (documented)
SPAN = 1e-60


def only_small_missing(ref, rs):
    """Whether every reference root with no returned root beside it is below SPAN of the largest."""
    big = max(abs(r) for r in ref)
    for r in ref:
        near = any(abs(F(x) - r) <= F(1, 10 ** 5) * abs(r) for x in rs if math.isfinite(x))
        if not near and abs(r) >= F(SPAN) * big:
            return False
    return True


def near_multiple(co):
    """Whether some critical point of the polynomial has |P| within `NOISE` of the sum of its
    terms' sizes there: a (near) multiple root or a pair too close for f64 to tell from one,
    where the count of real roots is not computable from rounded arithmetic."""
    for c in ref_roots(deriv([F(x) for x in co])):
        v = F(0)
        size = F(0)
        for x in co:
            v = v * c + F(x)
            size = size * abs(c) + abs(F(x))
        if size and abs(v) <= F(NOISE) * size:
            return True
    return False


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--n", type=int, default=1500)
    ap.add_argument("--engine", default="tree")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--wb", default=os.path.join(ROOT, "target", "debug", "wb"))
    ap.add_argument("--class", dest="classes", default=",".join(CLASSES))
    ap.add_argument("--degree", default="2,3,4")
    ap.add_argument("--examples", type=int, default=2, help="failing cases printed per class")
    args = ap.parse_args()
    random.seed(args.seed)
    keys = ("n", "missing", "spurious", "walled", "dropped", "badroot", "nonfinite", "unsorted")
    totals = defaultdict(int)
    print("degree class".ljust(22) + "".join(k.rjust(10) for k in keys) + "   worst scaled fwd err")
    for deg in [int(d) for d in args.degree.split(",")]:
        for cls in args.classes.split(","):
            cases = []
            for _ in range(args.n):
                co = gen(deg, cls)
                if co is not None:
                    cases.append(co)
            if not cases:
                continue
            res = run(args.wb, args.engine, deg, cases)
            st = defaultdict(int)
            worst = 0.0
            shown = 0
            for co, rs in zip(cases, res):
                st["n"] += 1
                bad = None
                if any(not math.isfinite(x) for x in rs):
                    st["nonfinite"] += 1
                    bad = "nonfinite"
                if rs != sorted(rs):
                    st["unsorted"] += 1
                    bad = "unsorted"
                ref = ref_roots(co)
                wall = False
                if len(ref) != len(rs):
                    if near_multiple(co):
                        wall = True
                        st["walled"] += 1
                    elif len(rs) < len(ref) and only_small_missing(ref, rs):
                        st["dropped"] += 1
                    else:
                        kind = "missing" if len(rs) < len(ref) else "spurious"
                        st[kind] += 1
                        bad = kind
                elif not wall:
                    big = max(abs(z) for z in ref) if ref else F(1)
                    for x, y in zip(rs, ref):
                        if math.isfinite(x):
                            worst = max(worst, float(abs(F(x) - y) / max(big, F(1, 10 ** 300))))
                if any(math.isfinite(x) and backward(co, x) > 1e-9 for x in rs):
                    st["badroot"] += 1
                    bad = bad or "badroot"
                if bad and shown < args.examples:
                    shown += 1
                    print("   %s %s: coeffs %r -> %r, exact %r" % (bad, cls, co, rs, [float(z) for z in ref]))
            for k in keys:
                totals[k] += st[k]
            print(("%d %s" % (deg, cls)).ljust(22) + "".join(str(st[k]).rjust(10) for k in keys)
                  + "   %.2e" % worst, flush=True)
    print("TOTAL".ljust(22) + "".join(str(totals[k]).rjust(10) for k in keys))
    sys.exit(1 if any(totals[k] for k in ("missing", "spurious", "badroot", "nonfinite", "unsorted")) else 0)


main()
