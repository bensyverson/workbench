#!/usr/bin/env bash
# The CAD adapter (design section 6, item 2): a fresh Sonnet is given only a leg's packages/ and the probe spec, writes
# `probe.bench` against the leg's exported API, and the checker compares what that prints with the brute-force oracle.
#   adapter.sh prepare <leg>    makes <leg>.run/adapter/: packages/ (a copy), parts.md, wb/ (the assembled guide, copied from the leg),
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
[ "$(cat "$run/ladder.txt" 2>/dev/null)" = cad ] || { echo "$leg is not a cad leg (no ladder.txt saying cad)"; exit 2; }
case "$cmd" in
  prepare)
    [ -d "$leg/packages" ] || { echo "$leg has no packages/: nothing for the adapter to import (a one-file leg needs a massage first, and its size recorded)"; exit 2; }
    [ ! -e "$dir" ] || { echo "$dir exists already: remove it to prepare again"; exit 2; }
    mkdir -p "$dir"
    cp -R "$leg/packages" "$dir/packages"
    cp "$here/../tasks/cad.files/parts.md" "$dir/parts.md"
    [ -f "$leg/README.md" ] && cp "$leg/README.md" "$dir/README.md"
    cp -R "$leg/wb" "$dir/wb"
    mkdir -p "$dir/bin" && cp "$leg/bin/"* "$dir/bin/"
    node "$here/probe-spec.js" spec > "$dir/probe-spec.md"
    node "$here/probe-spec.js" prompt > "$dir/PROMPT.md"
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
    node "$here/probe-spec.js" extract "$out.raw" > "$out"
    wc -l < "$dir/probe.bench" | tr -d ' ' > "$dir/lines.txt"
    echo "$out: $(grep -c '^points ' "$out") points line(s), $(grep -c '^rays ' "$out") rays line(s); probe.bench is $(cat "$dir/lines.txt") lines"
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
