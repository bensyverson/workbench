# Findings: can the core run in a Web Worker?

*2026-12-04, session 45, leaf `2gNGoO` of the Rust core plan (`Osq4lu`). The check page is `spike/worker-check/` (index.html, worker.js, add.wasm), published privately at https://claude.ai/artifact/Qq3ZtWmFbL4iW2UtWZpvjw. Ben opened it in Safari 27.2 on macOS and pasted the page's result block.*

## The short answer

**Yes, in a published artifact: run the core in a Worker started from a blob URL, and send it the wasm bytes.** A Worker starts, wasm instantiates inside it, and a round trip costs about 0.03 to 0.05 ms. A transferred output frame costs the same at 4 KB and at 1 MB. The downloaded single file (`file://`) is not yet checked: see *Open*.

## What was tried (published artifact, Safari 27.2)

| Way | Result |
|---|---|
| Worker from the sibling `worker.js` | works |
| Worker from a blob URL of inline source | works |
| Worker from a `data:` URL | fails (a worker error event) |
| Wasm in the worker from bytes posted to it | works |
| Wasm in the worker, fetched from the sibling `add.wasm` (absolute URL) | works, served as `application/wasm` |

## Round trip cost

These figures are the mean over 200 round trips timed as one batch, because Safari rounds `performance.now()` to 1 ms here. A first run that timed each trip alone read 0 ms throughout.

| Message | ms per round trip |
|---|---|
| ping, no payload | 0.050 |
| 4 KB frame, copied / transferred | 0.045 / 0.030 |
| 64 KB frame, copied / transferred | 0.065 / 0.030 |
| 1 MB frame, copied / transferred | 0.295 / 0.030 |

**What this means for the design:** a round trip costs about as much as one tracer pixel. That is noise against a build or a check, and well under a frame at 60 Hz even with several trips per frame. Transfer the frame's buffer (`postMessage(msg, [buf])`) rather than copying it, so cost stays flat with size.

## Recommendation

- `boot.js` starts the core in a blob-URL Worker and posts it the wasm bytes. In a published artifact it may fetch the sibling `core.wasm` first. The single file decodes its inlined base64.
- The thin layer talks to the Worker with messages, and output frames come back as transferred buffers.
- No sliced, resumable core call is needed for artifacts. Whether `file://` needs one waits on the check below.

## Open

- **`file://` (the downloaded single file).** Not run yet. Ben downloads the page and opens it from disk. Only the blob and posted-bytes rows matter there, since the sibling files are absent. If the blob worker fails, the plan's "mixed" branch applies: a capability test in `boot.js`, plus a budgeted core call on the main thread.
- **Other browsers.** Only Safari was tried. Chrome and Firefox are expected to match on blob workers. Chrome refuses workers from `file://` origins with some flags; check when the slice lands.
