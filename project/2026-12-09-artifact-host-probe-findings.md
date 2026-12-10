# Artifact host probe for stage 2: findings (2026-12-09, session 85)

Leaf `GEXjGl`. The page is `scripts/claude-ai-probe/stage2-probe.html` (its README says how to run it), published from Claude Code's artifacts server as https://claude.ai/artifact/UJZxsykmY1qxDTtjQNc7Sc (runtime contract 0.2.109), declaring `db`, `user`, `downloads` and `desktop`. Ben ran it on a Mac mini in Safari 27.2 and Brave (Chromium 159) inside the artifact, then both again on `http://localhost:8766/stage2-probe.html` (no frame) to tell the frame's limits from the browser's and the machine's. The artifact runs are in its `results` collection (`db_list`, documents `safari-1796868807039` and `chrome-1796869134225`; the page labels Brave "chrome"); the localhost runs were pasted into the session.

## Headline

**File in, file out and per-person `db` all work in both browsers; MIDI and the microphone do not, and an artifact cannot ask for them.** A `persist` value fits in `db` only if small (a document is refused somewhere between 137 KB and 956 KB of JSON) and costs about 300 ms a round trip, so the host writes it when the state settles, never per step, and a `Blob` never goes there. A `persist` value follows the person across browsers: Brave read the marker the Safari run left.

## Results

| Check | Safari 27.2, artifact | Brave (Chromium 159), artifact | Without the frame (localhost) |
|---|---|---|---|
| `<input type=file>` | 22.4 MB read in 14 ms, SHA-256 in 11 ms | 22.4 MB in 13 ms, SHA-256 in 14 ms | not rerun |
| Drop | a 192 KB JPEG, 1 ms | the same | not rerun |
| `db` per person, 1 KB value (1.5 KB JSON), 10 trips | set 152 ms, get 121 ms, round trip median 270 ms, max 334 | set 167, get 127, median 299, max 353 | n/a |
| `db`, 100 KB value (137 KB JSON) | set 219, get 128, median 337, max 416 | median 338, max 433 | n/a |
| `db`, 700 KB value (956 KB JSON) | refused: "This is too large. Make it smaller and try again." | the same | n/a |
| `db` `onSnapshot` sees own write | 9 ms | 3 ms | n/a |
| `db` value across browsers (`previousVisit`) | none (first visit) | read Safari's marker | n/a |
| Web MIDI | no API (`requestMIDIAccess` absent) | refused: "Midi has been disabled in this document by permissions policy" | Safari: no API; Brave: granted after its prompt (2.8 s), 0 devices |
| Microphone (`getUserMedia` audio) | `NotAllowedError` in 3 ms, no prompt | `NotFoundError` | Safari: `OverconstrainedError`; Brave: `NotFoundError` (the Mac mini has no microphone) |
| Permissions policy read-out | Safari has no API for it | `midi`, `microphone`, `camera` all false | Brave: all true |
| `downloads` capability (file out) | saved, 2.7 s including the confirmation | saved, 2.3 s | n/a |
| `desktop` capability in a browser | namespace holds only `install`; state `unavailable` | the same | n/a |
| Storage | OPFS, IndexedDB, localStorage all work; quota 8.2 GB | the same; quota 2.1 GB | |
| `SharedArrayBuffer` | absent (not cross-origin isolated) | absent | absent |
| File System Access (`showOpenFilePicker`) | absent | absent in the frame | |

## What it settles

- **File in is an ordinary file input and drop in both browsers**, fast at 22 MB. Nothing artifact-specific is needed. The `.file` Control and `drop` gesture map straight onto them.
- **File out is the `downloads` capability**, which asks the person each time (2 to 3 s with a click). An effect's `.refused` outcome covers a declined save.
- **`persist` maps to `db` at `data/users/<id>/`, with a size cap and a write cadence.** Each persist value needs a size limit the checker can state, well under the document cap (the cap lies between 137 KB and 956 KB of JSON; not bisected). A value past it is refused at the place, not truncated. At about 300 ms a round trip, the host writes the live end's value after the state settles, coalescing; a scrub writes nothing (converge row 7). Values are shared across the person's browsers and devices, which `localStorage` would not give.
- **MIDI and the microphone are refused in an artifact.** Chromium's frame policy disables `midi`, `microphone` and `camera`; Safari has no Web MIDI anywhere and refuses the microphone in the frame before looking for a device (`NotAllowedError` there against a device error outside it). No declarable capability grants them: the list has `dictation` (speech as text) but no camera or microphone. So in an artifact these capabilities are refused up front (a card, *Run anyway*), and their simulators are the only way to test them there.
- **Desktop files: the API is now known, not probed.** `desktop.d.ts` (`describe_capabilities desktop types=true`) gives `fs.readFile`, `writeFile`, `readdir`, `stat` and the rest behind the `full-access` permission, only inside the installed app's window, and only for an artifact of the person's own organization that no outsider has written in. In a browser, `claude.use("desktop")` holds only `install`, whose state read `unavailable` in Safari and Brave (the docs say it reads `available` only inside the Claude desktop app). The installed app also grants `camera`, `microphone` and `geolocation` if the capability list names them; it does not today. **Not run:** the probe inside the installed app (Ben can install it from the Claude desktop app and press Check desktop; that run lands in `results`).

## Still open

**Ben ruled (2026-12-09): the installed artifact app is not a place to design for.** People will not install a workbench as a desktop app, so its run is not wanted and the `desktop` column of the place matrices is not a target; reading files by path belongs to the native export.


- The exact `db` document cap (between 137 KB and 956 KB of JSON).
- Stock Chrome, as against Brave; both are Chromium 159, so a difference is unlikely.
- The microphone on a Mac with one, to confirm Chromium's policy refusal message (the policy read-out already says it is off).
