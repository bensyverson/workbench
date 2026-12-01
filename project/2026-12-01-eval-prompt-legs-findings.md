# The `eval` tool and its prompt, tried blind

*2026-12-01, session 30. For `TRGPN9`, after [the library](../kit/agent/README.md) was built.*

**Sonnet and Haiku both drive `eval` from the prompt alone: six of six legs did what was asked.** One Haiku call failed (a search text that did not match) and the next one fixed it. No leg wrote a file that did not build.

## Method

`node scripts/slice-trial/build.js <workbench file> "<request>" --out <prompt>.md`; each leg read that file alone and called the tool through `node scripts/slice-trial/eval.js <workbench file> <session folder> <code file>`. The integrator diffed each session's `workbench.js` against the example.

| Request | Workbench | Sonnet | Haiku |
|---|---|---|---|
| Eight samples worth 3 in a ring, a faster rover | `examples/survey` | right, 1 call | right, 2 calls |
| A third, big dot in the lower middle; badge to the top left | `examples/views` (not a game) | right, 1 call | right, 2 calls (1 failed) |
| Problem list under the pictures; keep the rover in the middle | `examples/survey` | right, 1 call; said one sample was now out of reach | right, 2 calls |

The second part of the third request has no direct setting. Both legs shrank the rover's field and offset its edge. Haiku's inset (10 m) is a weak reading of "the middle".

## What they met

| Met | Legs | Doing |
|---|---|---|
| Nothing says whether a frame's y grows up or down | both on `views` | fix now |
| Related edits cannot be made at once; one leg was left half edited | Sonnet ring, Haiku views | fix now: `wb.edit` takes a list, all or none |
| The "runs again as a new run" notice reads as a fault | three | fix now |
| `wb.run` plays no input, so behavior cannot be checked | four | later, with `Wluweo` |
| No way to see where views land, or a picture | three | later |
| `state: true` prints every field twice over, unrounded; Haiku never read `read` | two | watch |

> **Later, 2026-12-01:** the three "fix now" rows are fixed in [kit/agent](../kit/agent/README.md) and the package reference, not yet tried blind. No frame declaration records a direction; what the prompt and reference now say is kit/API.md's frame rule (`extent.min` at a view's top left).
