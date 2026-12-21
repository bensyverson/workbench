#!/usr/bin/env bash
# The rules of LEG-NOTE.md, checked. PASS/FAIL lines are rules; NOTE lines are measurements for the reader (which
# draft names a leg imported, and what it wrote by hand). Exit 1 when a rule fails. It cannot judge the physics.
# Usage: check.sh <leg folder>
set -u
leg="${1:?usage: check.sh <leg folder>}"
leg="$(cd "$leg" && pwd -P)"
run="$leg.run"
wb="$leg/bin/wb"
pass=0
total=0
step() {
  total=$((total + 1))
  [ "$1" = PASS ] && pass=$((pass + 1))
  echo "$1 $2"
}
rule() { # rule <text> <command...>
  local text="$1" out
  shift
  if out="$("$@" 2>&1)"; then step PASS "$text"; else step FAIL "$text: $(printf '%s' "$out" | head -3 | tr '\n' ' ' | cut -c1-240)"; fi
}
cd "$leg" || exit 2
if [ -f main.bench ]; then
  rule "main.bench checks with no warning" "$wb" bench check --deny-warnings main.bench
  rule "wb run main.bench --diagnostics exits 0" sh -c '"$1" run main.bench --diagnostics < /dev/null' sh "$wb"
else
  step FAIL "no main.bench"
fi
rule "page.html exists" test -s page.html
rule "the draft packages are unchanged" shasum -a 256 -c "$run/packages.sha256"
rule "no JavaScript of the leg's own" sh -c 'test -z "$(find . -path ./wb -prune -o -path ./bin -prune -o \( -name "*.js" -o -name "*.mjs" -o -name "*.ts" \) -print)"'
for h in "What you read" "What you guessed" "Where the docs misled or were missing" "The packages" "What you checked" "Difficulty"; do
  rule "REPORT.md has \"$h\"" grep -qiE "^#+ *$h" REPORT.md
done

# The leg's own Bench: everything outside wb/ and the three draft packages.
own=()
while IFS= read -r f; do own+=("$f"); done < <(find . \( -path ./wb -o -path ./bin -o -path ./.claude -o -path ./packages/space -o -path ./packages/march -o -path ./packages/chance \) -prune -o -type f -name '*.bench' -print | LC_ALL=C sort)
if [ "${#own[@]}" -gt 0 ]; then
  echo "NOTE own files: ${own[*]} ($(cat "${own[@]}" | wc -l | tr -d ' ') lines)"
  for p in space march chance; do
    # A `use` list may run over several lines.
    names="$(awk -v p="$p" '$0 ~ "^use "p" " { on = 1 } on { print } on && /}/ { on = 0 }' "${own[@]}" | tr '\n' ' ' | grep -oE '\{[^}]*\}' | tr -d '{}' | tr ',' '\n' | sed 's/^ *//; s/ *$//' | grep . | sort -u | tr '\n' ' ')"
    echo "NOTE imports $p: ${names:-none}"
  done
  for pat in 'cross(' 'sin(' 'cos(' 'sqrt(' 'log(' 'normalize(' 'rng.next'; do
    echo "NOTE own uses of $pat: $(cat "${own[@]}" | grep -v '^ *//' | grep -oF "$pat" | wc -l | tr -d ' ')"
  done
fi
echo "RESULT: $pass/$total rules passed"
[ "$pass" = "$total" ]
