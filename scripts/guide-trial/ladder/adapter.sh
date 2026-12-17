#!/usr/bin/env bash
# The adapter (design section 6, item 2) of rung 1 (cad), rung A (motion) and rung 3 (lens3d): a fresh Sonnet is given only a leg's packages/
# and the probe spec, writes `probe.bench` against the leg's exported API, and the checker compares what that prints with
# the oracle (cad: brute-force membership; motion: membership at four times, motion-spec.js; lens3d: glass elements, probe-lens3d.js).
#   adapter.sh prepare <leg>    makes <leg>.run/adapter/: packages/ (a copy), parts.md (motion: motion.md), wb/ (the assembled guide, copied from the leg),
#                               probe-spec.md, PROMPT.md; prints the folder and the command that runs the adapter (it does not run it)
#   adapter.sh run <leg>        prepare, then the adapter itself (a fresh Sonnet under Claude Code's OS sandbox, confined to the adapter folder like a leg), then collect;
#                               ADAPTER_TIMEOUT seconds (default 1800); the transcript is adapter/transcript.jsonl
#   adapter.sh collect <leg>    plays every Program of probe.bench there (`wb bench play --program`), saves the text to probe.out, counts the probe's lines in lines.txt
# Then check.sh --recheck <leg> reads <leg>.run/adapter/probe.out (check-cad.js, checks 1.3 and 1.4).
set -eu
usage="usage: adapter.sh prepare|run|collect <leg folder>"
cmd="${1:?$usage}"
leg="$(cd "${2:?$usage}" && pwd)"
here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=../lib.sh
. "$here/../lib.sh"
run="$(run_dir "$leg")"
dir="$run/adapter"
rung="$(cat "$run/ladder.txt" 2>/dev/null || true)"
# The probe's spec, prompt and reader per rung (cad: probe-spec.js; motion: motion-spec.js; lens3d: probe-lens3d.js) and the given file.
given=parts.md
extract_js="$here/probe-spec.js"
case "$rung" in
  cad) probe_js="$here/probe-spec.js" ;;
  motion) given=motion.md; probe_js="$here/motion-spec.js" ;;
  lens3d) probe_js="$here/probe-lens3d.js"; extract_js="$probe_js" ;;
  *) echo "$leg is not a cad, motion or lens3d leg (no ladder.txt saying so)"; exit 2 ;;
esac
case "$cmd" in
  prepare)
    [ -d "$leg/packages" ] || { echo "$leg has no packages/: nothing for the adapter to import (a one-file leg needs a massage first, and its size recorded)"; exit 2; }
    [ ! -e "$dir" ] || { echo "$dir exists already: remove it to prepare again"; exit 2; }
    mkdir -p "$dir"
    cp -R "$leg/packages" "$dir/packages"
    if [ "$rung" = lens3d ]; then
      # The leg's own files too: what it built from the carried packages is what the probe asks about (not its REPORT.md).
      for f in "$leg"/*.bench "$leg/lenses.md" "$leg/glasses.csv"; do [ -f "$f" ] && cp "$f" "$dir/"; done
    else
      cp "$here/../tasks/$rung.files/$given" "$dir/$given"
    fi
    [ -f "$leg/README.md" ] && cp "$leg/README.md" "$dir/README.md"
    cp -R "$leg/wb" "$dir/wb"
    mkdir -p "$dir/bin" && cp "$leg/bin/"* "$dir/bin/"
    node "$probe_js" spec > "$dir/probe-spec.md"
    node "$probe_js" prompt > "$dir/PROMPT.md"
    echo "$dir"
    echo "run it (a fresh Sonnet, nothing else read): cd $dir && PATH=$dir/bin:\$PATH claude -p --model sonnet --permission-mode dontAsk --setting-sources project --strict-mcp-config --disable-slash-commands --disallowedTools WebFetch WebSearch -- \"\$(cat PROMPT.md)\""
    echo "then: adapter.sh collect $leg"
    ;;
  collect)
    [ -f "$dir/probe.bench" ] || { echo "no $dir/probe.bench: the adapter wrote none"; exit 2; }
    out="$dir/probe.out"
    : > "$out.raw"
    # Every Program of the probe (a `pub let <name> =`), played for its text: `wb bench play` needs no views.
    for prog in $(sed -n 's/^pub let \([A-Za-z_][A-Za-z0-9_]*\) *=.*/\1/p' "$dir/probe.bench"); do
      ( cd "$dir" && PATH="$dir/bin:$PATH" wb bench play probe.bench --program "$prog" >> "$out.raw" 2>&1 ) || echo "wb bench play --program $prog failed (see $out.raw)"
    done
    node "$extract_js" extract "$out.raw" > "$out"
    wc -l < "$dir/probe.bench" | tr -d ' ' > "$dir/lines.txt"
    if [ "$rung" = motion ]; then
      echo "$out: $(grep -c '^motion ' "$out") motion line(s); probe.bench is $(cat "$dir/lines.txt") lines"
    else
      echo "$out: $(grep -c '^points ' "$out") points line(s), $(grep -c '^rays \|^axial ' "$out") rays or axial line(s); probe.bench is $(cat "$dir/lines.txt") lines"
    fi
    ;;
  run)
    "$0" prepare "$leg" > /dev/null
    # The adapter's sandbox, whatever model the leg was (a Qwen leg has no settings.json): writes only in the adapter folder, no network, no web,
    # the person's home and the checkout unreadable, the same fence setup.sh gives a Claude leg.
    node -e '
      const [dir, repo] = process.argv.slice(1);
      const home = process.env.HOME;
      const settings = {
        sandbox: { enabled: true, autoAllowBashIfSandboxed: true, allowUnsandboxedCommands: false,
          filesystem: { allowWrite: [dir], denyRead: [home, repo], allowRead: [dir] }, network: { allowedDomains: [] } },
        permissions: { allow: ["Bash", ...["Read", "Write", "Edit", "Glob", "Grep"].map((t) => `${t}(/${dir}/**)`)],
          deny: ["WebFetch", "WebSearch", `Read(/${repo}/**)`, "Bash(open:*)", "Bash(xdg-open:*)"] },
      };
      process.stdout.write(JSON.stringify(settings, null, 2));
    ' "$dir" "$(cd "$here/../../.." && pwd)" > "$run/adapter-settings.json"
    status=0
    ( cd "$dir" && PATH="$dir/bin:$PATH" perl "$here/../with-timeout.pl" "${ADAPTER_TIMEOUT:-1800}" \
        claude -p --model sonnet --output-format stream-json --verbose --permission-mode dontAsk --settings "$run/adapter-settings.json" --add-dir "$dir" \
        --setting-sources project --strict-mcp-config --disable-slash-commands --disallowedTools WebFetch WebSearch -- "$(cat PROMPT.md)" \
        > transcript.jsonl 2> stderr.txt ) || status=$?
    echo "$status" > "$dir/exit.txt"
    [ -f "$dir/probe.bench" ] || { echo "the adapter exited $status and wrote no probe.bench (see $dir/stderr.txt)"; exit 1; }
    "$0" collect "$leg"
    ;;
  *) echo "$usage"; exit 2 ;;
esac
