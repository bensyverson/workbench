#!/bin/sh
# check.sh <panel file> [--state <name>] [--size <w>x<h>]: prints the preview; non-zero on errors or problems.
exec node "$(dirname "$0")/preview.js" "$@"
