#!/bin/sh
# Runs one paper leg of the holder dogfood: the shape dogfood's launcher, pointed at this packet.
# Usage: scripts/holder-dogfood/run.sh <fresh absolute dir outside the repo> <orbits2 | sheet2 | bench2> <sonnet | haiku>
HERE=$(cd "$(dirname "$0")" && pwd -P)
PACKET="$HERE" exec "$HERE/../shape-dogfood/run.sh" "$@"
