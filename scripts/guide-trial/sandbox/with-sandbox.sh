#!/usr/bin/env bash
# Runs a command under a sandbox-exec profile for a Qwen (pi) run, cwd as the caller left it.
# Usage: with-sandbox.sh [--profile blind-strict|blind|light] <leg dir> -- <command...>
#   blind-strict  (default) blind rungs 1 and 2: the main checkout unreadable, writes only in the leg and scratch, loopback network
#   blind         later blind rungs: as blind-strict, but the main checkout's examples/ readable
#   light         opt-in for a build run: only the person's folders, screencapture/osascript/open and the window server
# Env:   SANDBOX_PROFILE names the profile when no flag does; SANDBOX_NET=open lifts the loopback-only rule (arm e installs
#        the release from the internet); WB_MAIN names the main checkout (default: git's common dir).
# macOS only. The command's exit code passes through.
set -eu
usage="usage: with-sandbox.sh [--profile blind-strict|blind|light] <leg dir> -- <command...>"
profile="${SANDBOX_PROFILE:-blind-strict}"
if [ "${1:-}" = "--profile" ]; then
  profile="${2:?$usage}"
  shift 2
fi
leg="${1:?$usage}"
shift
[ "${1:-}" = "--" ] || { echo "$usage" >&2; exit 2; }
shift
[ $# -gt 0 ] || { echo "$usage" >&2; exit 2; }
[ -d "$leg" ] || { echo "no leg folder $leg" >&2; exit 2; }
[ "$(uname)" = Darwin ] || { echo "with-sandbox.sh needs macOS (sandbox-exec)" >&2; exit 2; }

here="$(cd "$(dirname "$0")" && pwd)"
case "$profile" in
  blind-strict | blind | light) ;;
  *) echo "unknown profile $profile: blind-strict, blind or light" >&2; exit 2 ;;
esac

if [ -n "${WB_MAIN:-}" ]; then
  main="$WB_MAIN"
else
  common="$(git -C "$here" rev-parse --path-format=absolute --git-common-dir 2>/dev/null || true)"
  if [ -n "$common" ]; then main="$(dirname "$common")"; else main="$(cd "$here/../../.." && pwd)"; fi
fi
main="$(cd "$main" && pwd -P)"
leg="$(cd "$leg" && pwd -P)"
home="$(cd "$HOME" && pwd -P)"
# getconf names .../<id>/T; the profile appends T and C to this parent.
scratch="$(cd "$(getconf DARWIN_USER_TEMP_DIR)/.." && pwd -P)/"
net=closed
[ "${SANDBOX_NET:-}" = open ] && net=open

# The profile is its parts, joined; sandbox-exec takes it as a string, so there is nothing to clean up and the command is exec'd.
prof="$(cat "$here/common.sb")"
case "$profile" in blind-strict | blind) prof="$prof
$(cat "$here/blind-base.sb")" ;; esac
prof="$prof
$(cat "$here/pi-$profile.sb")"

exec sandbox-exec -p "$prof" -D "HOME=$home" -D "LEG=$leg" -D "SCRATCH=$scratch" -D "MAIN=$main" -D "NET=$net" "$@"
