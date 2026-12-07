# gpu-smoke: web/gpu.js in a real WebGL2

`web/test/gpu.test.mjs` holds `web/gpu.js` to a recording fake of the browser's context. This checks the same file against a real one: a fixture fragment program (`gl_FragCoord` divided by a size uniform, plus a float uniform) is compiled, drawn to a canvas and read back through the float framebuffer, and the page writes `SMOKE PASS` or `SMOKE FAIL` and the numbers into `#result`. A second program that cannot compile must come back as a failed answer with the browser's log.

```
node scripts/gpu-smoke/build.mjs "$TMPDIR/gpu-smoke.html"
sleepy query "file://$TMPDIR/gpu-smoke.html" --selector '#result'
```

`build.mjs` joins `web/abi.js` and `web/gpu.js` the way `wb bundle` does, so the page runs from `file://`. The query needs `sleepy` outside the sandbox (see `project/agents/harness.md`). A pass prints the 32 floats read back, equal to the expected `((x + 0.5) / 4, (y + 0.5) / 2, 0.5, 1)` for each pixel of a 4 by 2 draw, rows from the bottom.

## Traps

- **`sleepy eval` is refused in a worktree-isolated agent** (the harness will not run a string through eval) → read the result with `sleepy query ... --selector '#result'`, as above. (confirmed 2026-12-07)
