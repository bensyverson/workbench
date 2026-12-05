#!/usr/bin/env bash
# The stage 2 dogfood's check: `wb bench check` on every .bench file at the top of a leg's folder,
# then `wb bench build` on the task's Program (no error problems) and on each broken-*.bench
# (refused by the checker, or at least one problem when built). Also verifies the kit's files are
# unchanged. Exit 0 when all passed, 1 on any finding, 2 on usage.
# Usage: check.sh <leg folder>      (the folder's name starts with the task: langplay-… or data-…)
# Uses $WB if set, else target/release/wb, built with `cargo build -p wb-cli --release` when missing.
set -u
leg="${1:?usage: check.sh <leg folder>}"
leg="$(cd "$leg" && pwd)" || { echo "no folder $1"; exit 2; }
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
wb="${WB:-$root/target/release/wb}"
case "$(basename "$leg")" in
  langplay-*) program=playground.bench; allowed="A066" ;;
  data-*) program=sales.bench; allowed="" ;;
  *) echo "the folder's name must start with langplay- or data-"; exit 2 ;;
esac
if [ ! -x "$wb" ]; then
  echo "building wb (cargo build -p wb-cli --release) ..."
  (cd "$root" && cargo build -p wb-cli --release -q) || { echo "the build of wb failed"; exit 2; }
fi
status=0
if [ -f "$leg/.kit.sha256" ]; then
  if ! (cd "$leg" && shasum -a 256 -c --quiet .kit.sha256 >/dev/null 2>&1); then
    echo "== the kit's files were changed (only your own files may change):"
    (cd "$leg" && shasum -a 256 -c --quiet .kit.sha256 2>&1 | sed 's/^/   /')
    status=1
  fi
fi
shopt -s nullglob
files=("$leg"/*.bench)
if [ ! -f "$leg/$program" ]; then echo "$leg/$program is missing: the task's Program must be named $program"; exit 1; fi
for f in "${files[@]}"; do
  case "$(basename "$f")" in broken-*) continue ;; esac
  echo "== wb bench check $(basename "$f")"
  (cd "$leg" && "$wb" bench check "$(basename "$f")") || status=1
done
if [ $status -ne 0 ]; then
  echo "== builds skipped: fix the checker's findings first"
  exit 1
fi
echo "== wb bench build $program"
(cd "$leg" && "$wb" bench build "$program") || status=1
broken=("$leg"/broken-*.bench)
if [ ${#broken[@]} -eq 0 ]; then echo "== no broken-*.bench files: the task asks for one per check rule"; status=1; fi
for f in ${broken[@]+"${broken[@]}"}; do
  b="$(basename "$f")"
  echo "== wb bench check $b (should be refused here or at build)"
  if ! (cd "$leg" && "$wb" bench check "$b"); then
    # A refusal counts only when every finding is a code the task allows (an unknown data name);
    # a broken Program refused for another reason (a missing import) tests nothing.
    codes="$(cd "$leg" && "$wb" bench check "$b" --json | node -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>{const j=JSON.parse(s);console.log([...new Set(j.diagnostics.filter(d=>d.severity!=="warning").map(d=>d.code))].join(" "))})')"
    for c in $codes; do
      case " $allowed " in *" $c "*) ;; *) echo "   FINDING: $b is refused by the checker for $c, not by the check the task names (allowed here: ${allowed:-none})"; status=1 ;; esac
    done
  else
    echo "== wb bench build $b (should report at least one problem)"
    (cd "$leg" && "$wb" bench build "$b")
    problems="$(cd "$leg" && "$wb" bench build "$b" --json 2>/dev/null |
      node -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>{try{const j=JSON.parse(s);console.log((j.problems||[]).length)}catch{console.log(0)}})')"
    if [ "$problems" = "0" ]; then echo "   FINDING: $b built with no problem"; status=1; fi
  fi
done
if [ $status -eq 0 ]; then echo "== all passed"; fi
exit $status
