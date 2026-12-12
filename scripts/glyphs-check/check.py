#!/usr/bin/env python3
"""Check .glyphs exports with the real consumers: glyphsLib loads them, glyphsLib.to_ufos converts
them and ufo2ft.compileTTF compiles them, and the file carries at least one glyph, no duplicate
glyph name and no zero-length segment (a segment with no extent: coincident on-curve nodes, or a
curve whose start, two handles and end are all one point; a closed path's closing pair included).

Usage: check.py <file.glyphs> [...]
Exit codes: 0 every file is clean, 1 a file has a finding, 2 the checker cannot run (usage, a
missing interpreter, or an interpreter without glyphsLib, fontTools and ufo2ft).

The interpreter comes from $GLYPHS_PYTHON, default ~/wb-trials/glyphs-venv/bin/python; this
script re-runs itself under it. Make that venv with:
  python3 -m venv ~/wb-trials/glyphs-venv
  ~/wb-trials/glyphs-venv/bin/pip install glyphsLib fontTools ufo2ft
"""
import os
import re
import sys

DEFAULT_PYTHON = os.path.expanduser("~/wb-trials/glyphs-venv/bin/python")
DEFAULT_VENV = os.path.dirname(os.path.dirname(DEFAULT_PYTHON))
INSIDE = "GLYPHS_CHECK_INSIDE"

NAME_RE = re.compile(r"^glyphname = (.+);$")
CLOSED_RE = re.compile(r"^closed = (\d);$")
NODE_RE = re.compile(r'^"([^" ]+ [^" ]+)(?: ([A-Z]+))?')
# A node's type describes the segment ending at it; None is a file that names no type.
ON_CURVE = ("LINE", "CURVE", "QCURVE", None)


def venv_hint(python):
    return (
        "needs an interpreter with glyphsLib, fontTools and ufo2ft; this one ({}) does not have them. "
        "Make the venv with:\n"
        "  python3 -m venv {}\n"
        "  {} -m pip install glyphsLib fontTools ufo2ft\n"
        "or point GLYPHS_PYTHON at one that does.".format(python, DEFAULT_VENV, DEFAULT_PYTHON)
    )


def enter_venv():
    """Re-run under $GLYPHS_PYTHON (the default venv); None when it is not there."""
    python = os.environ.get("GLYPHS_PYTHON", DEFAULT_PYTHON)
    if os.environ.get(INSIDE) == "1":
        return python
    if not os.path.exists(python):
        print("no interpreter at {}: set GLYPHS_PYTHON, or".format(python))
        print(venv_hint(python))
        return None
    os.environ[INSIDE] = "1"
    os.execv(python, [python, os.path.abspath(__file__), *sys.argv[1:]])


def unquote(name):
    name = name.strip()
    return name[1:-1] if len(name) > 1 and name.startswith('"') and name.endswith('"') else name


def scan_text(path):
    """What the file's own text says: duplicate glyph names and zero-length segments.

    The text is scanned before anything loads, so a file glyphsLib refuses (a duplicate name is a
    KeyError) still reports every finding in one pass. Contours are numbered from 0 per glyph.
    """
    findings = []
    seen = {}
    order = 0
    glyph = "?"
    contour = -1
    closed = True
    nodes = None
    with open(path, encoding="utf-8") as handle:
        for line in handle:
            line = line.strip()
            m = NAME_RE.match(line)
            if m:
                glyph = unquote(m.group(1))
                order += 1
                seen.setdefault(glyph, []).append(order)
                continue
            if line == "paths = (":
                contour = -1
                continue
            m = CLOSED_RE.match(line)
            if m:
                closed = m.group(1) != "0"
                continue
            if line == "nodes = (":
                contour += 1
                nodes = []
                continue
            if line == ");":
                if nodes is not None:
                    for i, finding in enumerate(zero_lengths(glyph, contour, nodes, closed)):
                        findings.append(finding)
                    nodes = None
                continue
            m = NODE_RE.match(line)
            if m and nodes is not None:
                x, y = m.group(1).split()
                nodes.append((float(x), float(y), m.group(2)))
    for name, used in seen.items():
        if len(used) > 1:
            where = " and ".join(str(n) for n in used)
            findings.append('glyph name "{}" is on glyphs {} of {}: a font editor rejects or merges it'.format(name, where, order))
    return findings, order


def zero_lengths(glyph, contour, nodes, closed):
    """One message per segment that has no extent: a coincident pair of on-curve nodes, or a
    curve segment whose on-curve start, two handles and end are all one point. A retracted handle
    on a segment that still has extent is legal and is not flagged. A closed path's closing pair
    counts; an open path has none."""
    findings = []

    def flag(i, j):
        closing = " (the closing segment)" if j == 0 else ""
        findings.append(
            "{}: zero-length segment in contour {} between nodes {} and {}{}".format(glyph, contour, i, j, closing)
        )

    pairs = [(i, i + 1) for i in range(len(nodes) - 1)]
    if closed and len(nodes) > 2:
        pairs.append((len(nodes) - 1, 0))
    for i, j in pairs:
        if nodes[i][2] in ON_CURVE and nodes[j][2] in ON_CURVE and nodes[i][:2] == nodes[j][:2]:
            flag(i, j)
    for j in range(3, len(nodes)):
        if (
            nodes[j][2] == "CURVE"
            and nodes[j - 1][2] == "OFFCURVE"
            and nodes[j - 2][2] == "OFFCURVE"
            and nodes[j - 3][2] in ON_CURVE
            and nodes[j][0:2] == nodes[j - 1][0:2] == nodes[j - 2][0:2] == nodes[j - 3][0:2]
        ):
            flag(j - 3, j)
    return findings


def check(path):
    """Every finding for one file. A list of findings, or None when the packages are missing."""
    findings, count = scan_text(path)
    if count == 0:
        findings.append("the file carries no glyphs")
    try:
        from glyphsLib import GSFont, to_ufos
        from ufo2ft import compileTTF
    except ImportError:
        return None
    try:
        font = GSFont(path)
    except Exception as e:
        findings.append("glyphsLib does not load it: {}: {}".format(type(e).__name__, e))
        return findings
    try:
        ufos = to_ufos(font)
    except Exception as e:
        findings.append("glyphsLib.to_ufos does not convert it: {}: {}".format(type(e).__name__, e))
        return findings
    for ufo in ufos:
        try:
            compileTTF(ufo)
        except Exception as e:
            findings.append("ufo2ft.compileTTF does not compile it: {}: {}".format(type(e).__name__, e))
    return findings


def main(argv):
    if len(argv) < 2:
        print("usage: check.py <file.glyphs> [...]")
        return 2
    if enter_venv() is None:
        return 2
    bad = 0
    for path in argv[1:]:
        try:
            findings = check(path)
        except OSError as e:
            print("{}: {}".format(path, e))
            bad = max(bad, 2)
            continue
        if findings is None:
            print("{}: {}".format(path, venv_hint(sys.executable)))
            bad = max(bad, 2)
            continue
        for finding in findings:
            print("{}: {}".format(path, finding))
        if findings:
            bad = max(bad, 1)
        else:
            print("{}: ok".format(path))
    return bad


if __name__ == "__main__":
    sys.exit(main(sys.argv))
