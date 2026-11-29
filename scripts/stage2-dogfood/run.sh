#!/bin/sh
# Runs one paper leg of the stage 2 dogfood: the shape dogfood's launcher, pointed at this packet.
# Usage: scripts/stage2-dogfood/run.sh <fresh absolute dir outside the repo> <bench | orbits | sheet> <sonnet | haiku>
HERE=$(cd "$(dirname "$0")" && pwd -P)
PACKET="$HERE" exec "$HERE/../shape-dogfood/run.sh" "$@"
