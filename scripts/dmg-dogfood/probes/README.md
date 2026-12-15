# dmg-dogfood probes: typed state

Code behind [the typed-state probe](../../../project/2026-12-14-dmg-typed-state-probe.md). Not part of the dogfood: no leg reads it, and `../packages/dmg` is unchanged by it.

| Path | What |
|---|---|
| `packages/dmgkit/` | `dmg` as a library: buttons, random numbers, pixels (`font.bench` is a copy of the draft's) |
| `snake.bench`, `mole.bench`, `board.bench` | the three games, each with its own state and hooks; each passes `../tasks/<task>.wbrun` |
| `snake.wbrun` | `expect state=` over the typed record, and the bot |
| `refused/` | what the checker refuses; each file says what it tries |
| `optional-fn-lowering.bench` | kit bug repro: the Program checks but is not compiled |
| `count.mjs` | the line counts |
| `step-time.mjs` | time per 60th of a second on the page's core, compiled hooks |

```
cd scripts/dmg-dogfood/probes
wb run snake.bench < ../tasks/snake.wbrun          # and with --engine c
wb run snake.bench < snake.wbrun
wb bench play snake.bench --program game --until 0.05 --last --engine wasm --json   # engine.used
for f in refused/*.bench; do wb bench check $f; done
node count.mjs
cargo build -p wb-wasm --target wasm32-unknown-unknown --profile wasm-dev
node step-time.mjs --wasm ../../../target/wasm32-unknown-unknown/wasm-dev/wb_wasm.wasm \
  ../reference/snake.bench:../packages/dmg snake.bench:packages/dmgkit
```

## Traps

- **`liveframe` answers 0, not a frame, when nothing changed** → test `instanceof ArrayBuffer` before `readFrame`, which else reports `frame version undefined`. (confirmed 2026-12-14)
