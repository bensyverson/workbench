# scripts/host-conformance: the browser hosts against the core's contract

The shared driver of the host-conformance suite (parent leaf `tPzlDR`, survey [2026-12-12-host-conformance-survey.md](../../project/2026-12-12-host-conformance-survey.md)). It loads one self-contained page in real WebKit (`sleepy`) or a real Chromium-family browser (Brave here, which counts as Chrome) and hands back what the page computed and what it logged. Each capability (text, GPU on Chrome, audio, hit testing, boot and wasm) keeps its own page, its headless side and its prerelease file in `scripts/host-conformance/<capability>/` and imports this folder. A check earns its place only if it helps an agent debug a runtime environment or confirm correctness.

## The convention: the page writes `#result` and marks it done

The page does all its work at load. When it has an answer it puts one string in `#result` and sets `data-done` on it; the driver reads that, so a slow page is never read half-written. `pageHtml` writes the plumbing:

```js
import { pageHtml } from "./page.js";
import { forEachEngine } from "./testing.js";

await forEachEngine("two and two", async (t, engine) => {
  const got = await engine.run({ html: pageHtml({ modules: ["abi.js"], script: "done(JSON.stringify(2 + 2));" }) });
  assert.equal(got.text, "4");
});
```

- `script` is the body of an async function: `await` works, `done(text)` ends the page. A throw, an unhandled rejection or an uncaught error is logged with `console.error` and ends the run at once with `failed: true` (and the error as `text`), so a broken page is a fast failure, not a timeout.
- `modules` names files under `web/`, joined as plain script (one-line `import ... from "...";` dropped, `export ` stripped, as `wb bundle` and `scripts/gpu-parity/lib.js` do). `plain` throws on a form it cannot flatten (multi-line import, `export {}`, `export default`) rather than ship a page that fails at load.
- Put structured answers in JSON; numbers cross as text. A floats array goes as base64 (see `gpu-parity`'s `base64`).

## The interface

- `runPage(engine, page, options) -> Promise<PageRun>` (`engines.js`): `engine` is `"sleepy"` or `"chromium"`; `page` is `{ html }` or `{ url }`; the result is `{ engine, text, failed, console }` where `console` is `{ level: "error" | "warning", text }[]` in order (logs and info are dropped).
- `options` (`RunOptions` in `types.d.ts`): `selector` (default `#result`, one compound selector), `timeoutMs` (30000), `binary` (sleepy's path, or a Chromium-family binary; else `WB_CHROME`, else Brave, Chrome, Chromium in `/Applications`), `flags` (chromium only: replaces `DEFAULT_FLAGS = ["--headless", "--disable-gpu"]`; `GPU_FLAGS = ["--headless"]` is the GPU-on set), `size` (`<w>x<h>`).
- `forEachEngine(name, fn, { engines, run })` (`testing.js`, top-level `await`): probes each engine once, registers `name [engine]` per engine, and skips with `host conformance on <engine> skipped: <what is missing>` where the binary is absent or will not start. `fn(t, engine)` gets `engine.run(page, options)` with `run` baked in. An absent browser skips, never fails. `probeEngine` and `skipFor` are the pieces.
- `page.js`: `pageHtml({ script, modules, id })`, `webModule(name)`, `plain(text)`. `types.d.ts`: every shared type; import them, never a twin.
- Differences between the engines the driver does not hide: `sleepy` loads the page twice (`query` for the result, `console` for the log), so a page must be repeatable; the Chromium engine loads it once. Console text can differ in wording between them.
- Prerelease files go in `scripts/host-conformance/<capability>/prerelease/*.prerelease.js`; the prerelease runner finds them with no registration. The driver's own check is `prerelease/engines.prerelease.js`; its fast tests (fakes for the process, the DevTools socket and sleepy) run in `npm test`.

What `chromium.js` reuses from `scripts/canvas-limit/chrome.mjs`: the launch (`--remote-debugging-port` plus a fresh `--user-data-dir`), finding the page target at `/json`, node's own `fetch` and `WebSocket`, and polling `Runtime.evaluate`. What it adds: console capture (`Runtime.consoleAPICalled`, `Runtime.exceptionThrown`, `Log.entryAdded`), the `data-done` flag, flags as a parameter, a port the browser picks itself (`--remote-debugging-port=0`, read from the `DevToolsActivePort` file in the profile, so parallel runs cannot meet on one port), a retry of a launch that dies, and cleanup (the process is killed and the profile removed in `finally`).

## WebGL2 in headless Brave: hardware, with float readback, unless `--disable-gpu`

Measured 2026-12-12, M5 Pro, Brave 159.1.101.63, with `chromium.js` loading a page that makes a `webgl2` context, reads `WEBGL_debug_renderer_info`, asks for `EXT_color_buffer_float`, renders into an `RGBA32F` texture (`clearColor(0.123456789, 1.5, -2.25, 1)`) and `readPixels` as `FLOAT`:

| Flags | Result |
|---|---|
| `--headless --disable-gpu` (the canvas-limit probe's, and `DEFAULT_FLAGS`) | **no WebGL2 context at all** (`getContext("webgl2")` is null) |
| `--headless`, `--headless=new`, either with `--use-angle=metal`, or `--use-angle=metal --use-gl=angle` | `ANGLE (Apple, ANGLE Metal Renderer: Apple M5 Pro)`, vendor `Google Inc. (Apple)`, `EXT_color_buffer_float` present, the float framebuffer complete, and the pixel read back `[0.12345679104328156, 1.5, -2.25, 1]` (exact f32 round trip) |

So the GPU leaf passes `flags: GPU_FLAGS` (just `--headless`, no `--disable-gpu`); that is Apple's GPU through Metal, the same silicon `sleepy` uses, not a software rasterizer. Not measured: another machine (Ben's M1 Air) or a machine without a GPU, where the same flags may fall back to SwiftShader or no context; a GPU test must still check `renderer` and `EXT_color_buffer_float` and skip with the reason where they are missing, as `gpu-parity`'s `probe` does. Command (scratch script, sandbox off):

```
perl scripts/guide-trial/with-timeout.pl 200 node <script that calls runChromium({ html }, { flags: ["--headless"] })>
```

## Traps

- **`sleepy` fails with "operation not permitted" or the binary is unreadable** → run the call with the Bash sandbox off; the same for headless Brave (it launches through macOS services and binds a port). (confirmed 2026-12-12)
- **`sleepy eval` is refused in a worktree-isolated agent** → the driver never uses it: the page writes `#result`, the driver reads it with `sleepy query --selector`. (confirmed 2026-12-07)
- **Headless Brave with `--dump-dom` never exits** → the driver goes over DevTools; do not shell out to `--dump-dom`. (confirmed 2026-12-11)
- **`getContext("webgl2")` is null in Chromium** → the flags include `--disable-gpu` (the default); pass `flags: GPU_FLAGS`. (confirmed 2026-12-12)
- **A page that never calls `done` times out** → in Chromium the error lists the console errors seen, which is usually the reason; in sleepy the budget message has no console, so run the page by hand with `sleepy console <url>`. (confirmed 2026-12-12)
- **A Chromium test leaves `Brave Browser` processes behind** → it was killed from outside (`SIGKILL` of node, a `with-timeout.pl` expiry mid-run); the driver kills its own child in `finally`, so look for stray `host-conformance-` profile folders in the temp directory and for browsers launched with them (`pgrep -fl host-conformance-`), and kill those by pid. (confirmed 2026-12-12)
- **Error `text` in WebKit has no message** → `pageHtml` already prefixes `Name: message` to the stack; a page's own `catch` that logs `err.stack` alone loses it in sleepy. (confirmed 2026-12-12)
