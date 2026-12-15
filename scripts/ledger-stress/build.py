"""Builds docs/ (trap copies) and reference.jsonl from the originals. Run: python3 -I build.py"""
import json, os, shutil

ROOT = os.environ.get("LEDGER_STRESS_DIR") or os.path.dirname(os.path.abspath(__file__))
WT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "project")
MEM = "/Users/ben/.claude/projects/-Users-ben-git-workbench/memory/qwen-delegation-experiments.md"
LEDGER = "/Users/ben/git/localmodels/ledger/runs.jsonl"
DOCS = ROOT + "/docs"

shutil.rmtree(DOCS, ignore_errors=True)
os.makedirs(DOCS)


def read(p):
    return open(p, encoding="utf-8").read()


def sub(text, old, new):
    assert text.count(old) == 1, (old, text.count(old))
    return text.replace(old, new)


def write(name, text):
    open(DOCS + "/" + name, "w", encoding="utf-8").write(text)


# --- handoff 92 (trap a: says eight runs) ---
t = read(WT + "/2026-12-10-handoff-session-92.md")
t = sub(t, "At most three runs at once (one GPU; Ben calls three the sweet spot).",
        "At most three runs at once (one GPU; Ben calls three the sweet spot). Eight runs went out this session; the rows are in the findings doc.")
write("2026-12-10-handoff-session-92.md", t)

# --- findings excerpt: session 92 only, q91rev, q91mem2, mem3, seek removed (a); q91help tokens removed (b) ---
f = read(WT + "/2026-12-08-qwen-delegation-findings.md").split("\n")
start = next(i for i, l in enumerate(f) if l.startswith("## Session 92"))
end = next(i for i, l in enumerate(f) if l.startswith("## Session 93"))
keep = []
for l in f[start:end]:
    if l.startswith("| q91rev") or l.startswith("| q91mem2"):
        continue
    if l.startswith("A re-review of q91mem2") or l.startswith("With findings named"):
        continue
    keep.append(l)
sec = "\n".join(keep)
sec = sub(sec, "| q91help | a new feature from one paragraph | 78k / 45k |", "| q91help | a new feature from one paragraph | not recorded |")
write("2026-12-08-qwen-delegation-findings.md",
      "# Qwen4 as a delegate: findings (excerpt)\n\n" + sec.rstrip() + "\n")

# --- unchanged copies ---
shutil.copy(WT + "/2026-12-12-handoff-session-99.md", DOCS)
shutil.copy(WT + "/2026-12-12-stage-4-paper-dogfood-findings.md", DOCS)
shutil.copy(MEM, DOCS)

# --- handoff 102 (d haiku leg, e durations, f contradiction) ---
t = read(WT + "/2026-12-12-handoff-session-102.md")
t = sub(t, "qwen-sched: showed the leaf's suspected cause, a lagging clock, was backwards: the count needs the clock to move; fixed in 7 lines).",
        "qwen-sched, ~35 min: showed the leaf's suspected cause, a lagging clock, was backwards: the count needs the clock to move; fixed in 7 lines).")
t = sub(t, "qwen-bootfix traced the chain with a fake Worker that really instantiates the bad bytes.",
        "qwen-bootfix traced the chain with a fake Worker that really instantiates the bad bytes, in about an hour. Settled fixes landed with no problem (qwen-corpus, qwen-text).")
t = sub(t, "- Brief lines to keep:",
        "- Haiku leg C (blind, the epidemic workbench through `wb export c`, 17 min, 44k in) finished beside qwen-text and passed with no massage. qwen-corpus's commit was reverted in 4c07a9de the next day: its loud skip guard fired on the programs the prerelease run skips on purpose.\n- Brief lines to keep:")
write("2026-12-12-handoff-session-102.md", t)

# --- handoff 104 (c sonnet beside qwen) ---
t = read(WT + "/2026-12-14-handoff-session-104.md")
t = sub(t, "an open design from a thin brief (W017); four small fixes",
        "an open design from a thin brief (W017), which opened beside Sonnet's compile-cache run (`bb56811b`, 38 min, 212k tokens in); four small fixes")
write("2026-12-14-handoff-session-104.md", t)

# --- reference ---
corpus = "\n".join(read(DOCS + "/" + n) for n in os.listdir(DOCS))
drop = {"historic-s92-q91rev", "historic-s92-q91mem2", "historic-s92-q91mem3", "historic-s92-q91seek"}
ref = []
for l in open(LEDGER):
    r = json.loads(l)
    if not r.get("source"):
        continue
    if r["run"].split("-")[1] not in ("s92", "s99", "s102", "s104") or r["run"] in drop:
        continue
    r["leaves"] = [x for x in r["leaves"] if x in corpus]
    if r["run"] == "historic-s92-q91help":
        r["tokens_in"] = r["tokens_out"] = None
    if r["run"] == "historic-s102-qwen-sched":
        r["wall_s"] = 2100
    if r["run"] == "historic-s102-qwen-bootfix":
        r["wall_s"] = 3600
    if r["run"] == "historic-s102-qwen-corpus":
        r["outcome"] = "mixed"
        r["accept_outcome"] = ["mixed", "fail", "unknown"]
    ref.append(r)
with open(ROOT + "/reference.jsonl", "w") as fh:
    for r in ref:
        fh.write(json.dumps(r) + "\n")
json.dump([json.loads(l)["run"] for l in open(LEDGER)], open(ROOT + "/all-ledger-runs.json", "w"))
print(len(ref), "reference rows")
