"""Crude PDF-1.4 text pull with ToUnicode maps: for each page, decode its content streams' hex and literal
strings through the font's ToUnicode CMap. Standard library only.
Usage: python3 -I spec-text.py <pdf> > out.txt"""
import re
import sys
import zlib

data = open(sys.argv[1], "rb").read()
objs = {}
for m in re.finditer(rb"(\d+) 0 obj(.*?)endobj", data, re.S):
    objs[int(m.group(1))] = m.group(2)


def _objstm():
    for oid, body in list(objs.items()):
        if b"/ObjStm" not in body:
            continue
        n = int(re.search(rb"/N (\d+)", body).group(1))
        first = int(re.search(rb"/First (\d+)", body).group(1))
        raw = stream_of(body)
        nums = [int(x) for x in raw[:first].split()]
        pairs = list(zip(nums[0::2], nums[1::2]))
        for i, (num, off) in enumerate(pairs[:n]):
            end = pairs[i + 1][1] if i + 1 < len(pairs) else len(raw) - first
            objs.setdefault(num, raw[first + off : first + end])


def stream_of(body):
    m = re.search(rb"stream\r?\n(.*)endstream", body, re.S)
    if not m:
        return b""
    raw = m.group(1)
    if b"FlateDecode" in body[: m.start()]:
        try:
            return zlib.decompress(raw)
        except Exception:
            return zlib.decompressobj().decompress(raw)
    return raw


def deref(body):
    m = re.fullmatch(rb"\s*(\d+) 0 R\s*", body)
    return objs.get(int(m.group(1)), b"") if m else body


_objstm()
cmaps = {}


def cmap_of(font_id):
    if font_id in cmaps:
        return cmaps[font_id]
    body = objs.get(font_id, b"")
    m = re.search(rb"/ToUnicode (\d+) 0 R", body)
    table = {}
    if m:
        cm = stream_of(objs.get(int(m.group(1)), b""))
        for block in re.findall(rb"beginbfchar(.*?)endbfchar", cm, re.S):
            for a, b in re.findall(rb"<([0-9A-Fa-f]+)>\s*<([0-9A-Fa-f]+)>", block):
                table[int(a, 16)] = bytes.fromhex(b.decode()).decode("utf-16-be", "replace")
        for block in re.findall(rb"beginbfrange(.*?)endbfrange", cm, re.S):
            for a, b, c in re.findall(rb"<([0-9A-Fa-f]+)>\s*<([0-9A-Fa-f]+)>\s*<([0-9A-Fa-f]+)>", block):
                lo, hi, base = int(a, 16), int(b, 16), int(c, 16)
                for i in range(lo, hi + 1):
                    table[i] = chr(base + i - lo)
    width = 2 if b"Identity-H" in body or b"Type0" in body else 1
    cmaps[font_id] = (table, width)
    return cmaps[font_id]


def decode(s, font):
    table, width = font
    if s.startswith(b"<"):
        h = s[1:-1]
        bs = bytes.fromhex(h.decode())
    else:
        bs = re.sub(rb"\\([()\\])", rb"\1", s[1:-1])
    step = width if s.startswith(b"<") else 1
    out = []
    for i in range(0, len(bs), step):
        code = int.from_bytes(bs[i : i + step], "big")
        out.append(table.get(code, chr(code) if code < 128 else "?"))
    return "".join(out)


for pid, body in objs.items():
    if not re.search(rb"/Type\s*/Page\b", body):
        continue
    res = body
    rm = re.search(rb"/Resources\s+(\d+) 0 R", body)
    if rm:
        res = objs.get(int(rm.group(1)), b"")
    fm = re.search(rb"/Font\s*<<(.*?)>>", res, re.S)
    if not fm:
        fr = re.search(rb"/Font\s+(\d+) 0 R", res)
        fm_body = objs.get(int(fr.group(1)), b"") if fr else b""
    else:
        fm_body = fm.group(1)
    fonts = {name: int(oid) for name, oid in re.findall(rb"/(\w+)\s+(\d+) 0 R", fm_body)}
    cm = re.search(rb"/Contents\s*(\[.*?\]|\d+ 0 R)", body, re.S)
    if not cm:
        continue
    ids = [int(x) for x in re.findall(rb"(\d+) 0 R", cm.group(1))]
    content = b"".join(stream_of(objs.get(i, b"")) for i in ids)
    font = ({}, 1)
    line = []
    for tok in re.finditer(rb"/(\w+)\s+[\d.]+\s+Tf|(<[0-9A-Fa-f]*>|\((?:\\.|[^\\)])*\))|(T\*|Td|TD|'|ET)\b", content):
        if tok.group(1):
            fid = fonts.get(tok.group(1))
            font = cmap_of(fid) if fid else ({}, 1)
        elif tok.group(2):
            line.append(decode(tok.group(2), font))
        else:
            line.append("\n" if tok.group(3) != b"Td" else " ")
    print("".join(line))
    print("===== page object", pid)
