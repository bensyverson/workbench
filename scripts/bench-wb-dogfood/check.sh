#!/usr/bin/env bash
# The stage 4 dogfood's check. The kit checks a workbench file as it does any Bench file, so this runs
# the checker and reports every finding:
#   1. the kit's files (fixture packages, kit-check.bench) are unchanged;
#   2. every other .bench file at the top of the leg's folder (not the workbench file) checks clean, which
#      includes kit-check.bench, so the fixture packages load;
#   3. the workbench file <task>.bench exists, PARSES (a checker finding with an E code is a parse error;
#      K codes are a package that did not load), and holds a `pub let <name> = Workbench()` chain;
#   4. the checker's other findings on the workbench file (A, B and S codes: a misspelled port, field or
#      frame with the nearest name, a wrong type, a part no workbench takes) FAIL the run, each with its tip.
#      What the kit does not judge yet is the composition: whether two wires fit, a loop has a delay,
#      an edge connects two frames, an overflow policy fits (WORKBENCH.md "What does not check yet").
# Exit 0 when nothing in 1 to 4 is wrong, 1 on any finding, 2 on usage.
# Usage: check.sh <leg folder>      (the folder's name starts with the task: camera-, survey- or typeset-)
# Uses $WB if set, else target/release/wb, built with `cargo build -p wb-cli --release` when missing.
set -u
leg="${1:?usage: check.sh <leg folder>}"
leg="$(cd "$leg" && pwd)" || { echo "no folder $1"; exit 2; }
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
wb="${WB:-$root/target/release/wb}"
case "$(basename "$leg")" in
  camera-*) file=camera.bench ;;
  survey-*) file=survey.bench ;;
  typeset-*) file=typeset.bench ;;
  *) echo "the folder's name must start with camera-, survey- or typeset-"; exit 2 ;;
esac
if [ ! -x "$wb" ]; then
  echo "building wb (cargo build -p wb-cli --release) ..."
  (cd "$root" && cargo build -p wb-cli --release -q) || { echo "the build of wb failed"; exit 2; }
fi
status=0

echo "== the kit's files are unchanged"
if [ -f "$leg/.kit.sha256" ]; then
  if ! (cd "$leg" && shasum -a 256 -c --quiet .kit.sha256 >/dev/null 2>&1); then
    echo "   FINDING: the kit's files were changed (only your own files may change):"
    (cd "$leg" && shasum -a 256 -c --quiet .kit.sha256 2>&1 | sed 's/^/   /')
    status=1
  fi
else
  echo "   FINDING: no .kit.sha256 in the folder: it was not made by setup.sh"
  status=1
fi

shopt -s nullglob
for f in "$leg"/*.bench; do
  b="$(basename "$f")"
  if [ "$b" = "$file" ]; then continue; fi
  echo "== wb bench check $b"
  (cd "$leg" && "$wb" bench check "$b") || status=1
done

echo "== the workbench file $file"
if [ ! -f "$leg/$file" ]; then
  echo "   FINDING: $leg/$file is missing: the task's workbench file must be named $file"
  exit 1
fi
json="$(cd "$leg" && "$wb" bench check "$file" --json 2>&1)"
# One line per class: "E <n>" parse errors, "K <n>" package load errors, "A <n>" checker findings, "W <n>" warnings.
counts="$(printf '%s' "$json" | node -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>{let j;try{j=JSON.parse(s)}catch{console.log("X 1");return}const c={};for(const d of j.diagnostics){const k=d.code[0];c[k]=(c[k]||0)+1}for(const k of Object.keys(c).sort())console.log(k+" "+c[k])})')"
count_of() { printf '%s\n' "$counts" | awk -v k="$1" '$1 == k { print $2 }'; }
# Prints each finding that is not a parse (E) or package (K) error: code, place, message and tip.
findings='
let s = ""; process.stdin.on("data", d => s += d).on("end", () => {
  const out = [];
  for (const d of JSON.parse(s).diagnostics) {
    if (d.code[0] === "E" || d.code[0] === "K") continue;
    out.push(`  ${d.file}:${d.loc.start.line}:${d.loc.start.column + 1} ${d.code} ${d.message}` +
      (d.tip ? `\n    tip: ${d.tip}` : "") + (d.edits && d.edits.length ? "\n    (the checker offers an edit: `wb bench fix --suggested --dry-run <file>` shows it)" : ""));
  }
  if (out.length) { console.log(`FINDINGS (${out.length}): the kit checked your file; read and fix these:`); console.log(out.join("\n")); }
});'
if [ -n "$(count_of X)" ]; then
  echo "   FINDING: the checker printed no JSON for $file:"
  printf '%s\n' "$json" | sed 's/^/   /'
  exit 1
fi
if [ -n "$(count_of E)" ]; then
  echo "   FINDING: $file does not parse ($(count_of E) parse error(s), code E...):"
  (cd "$leg" && "$wb" bench check "$file") | sed 's/^/   /'
  status=1
elif [ -n "$(count_of K)" ]; then
  echo "   FINDING: a package $file uses did not load ($(count_of K) finding(s), code K...):"
  (cd "$leg" && "$wb" bench check "$file") | sed 's/^/   /'
  status=1
else
  echo "   $file parses"
  if ! grep -Eq '^[[:space:]]*pub[[:space:]]+let[[:space:]]+[A-Za-z_][A-Za-z0-9_]*[[:space:]]*(:[^=]*)?=[[:space:]]*Workbench\(\)' "$leg/$file"; then
    echo "   FINDING: no 'pub let <name> = Workbench()' in $file: the workbench is not written"
    status=1
  fi
  other="$(printf '%s' "$json" | node -e "$findings")"
  if [ -n "$other" ]; then
    printf '%s\n' "$other" | sed 's/^/   /'
    status=1
  fi
fi

if [ $status -eq 0 ]; then echo "== all passed (the kit checked your file; the composition of your wires and edges is not judged yet: your report is the data)"; fi
exit $status
