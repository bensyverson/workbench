# kit/agent: the in-page agent's one tool and its prompt

A person asks for a change to a running workbench and an agent in the page makes it, with one tool, `eval`, over `wb` ([ruled](../../project/2026-11-29-lab-api-and-cli-draft.md), section 6). This is the library: no DOM, no `claude` object, no Node built-ins; `sample` is handed in. The page's box is [kit/page/host](../page/host/README.md#asking-claude). First cut: every write applies and can be undone; there is no `send`, so no Ask or Read-only mode. Terminal trials: [scripts/slice-trial](../../scripts/slice-trial/README.md); the artifact that holds it: [scripts/slice-artifact](../../scripts/slice-artifact/README.md).

## A request, start to end

```js
import { createRequests } from "./kit/agent/index.js";

// sample: what claude.use("sample") resolved, only where its limits() reports tools
const requests = createRequests({ core, env, sample, readme, onChange });   // readme: async, kit/workbench/README.md's text
requests.ask("<what the person wants>");                                   // resolves when the request has ended
const { shown, gone, canAsk, request } = requests.state;                   // what a page draws, after each onChange
requests.stop();
await requests.undo();
```

| `state` | |
|---|---|
| `shown` | a workbench file is open (not a preset), and either no error has hidden the feature or the request in front changed the text |
| `gone` | an error hid the feature, for good: a page offers no box and no Ask |
| `canAsk` | shown, nothing loading, and no request or undo running |
| `request` | the latest one, or null: `{ id, words, phase, steps, answer, truncated, notice, applied, canUndo, undoing, undone, undoWhy }`; `phase` is `running`, `done`, `stopped` or `failed`, `steps` are the eval tool's |

One request at a time, each on its own: no history is sent, and the next one replaces what is shown, its undo with it. Opening another workbench (or the same again) aborts the request and drops it. `sample` is passed the prompt, the one tool, a signal and `onText`: no `cache`, no tier (the default). `dispose()` aborts and stops listening.

**Errors** (`SAMPLE_FAILURES`, `failureOf`; every `SampleErrorCode`, and an unknown one as `upstream_error`). The answer left on screen is the error's `text`, and none for `refused`.

| The page | Codes |
|---|---|
| hides the feature for the view | `not_granted`, `sampling_disabled`, `not_declared`, `capability_disabled`, `capability_removed`, `tools_unavailable` |
| tells the person and keeps the control | `rate_limited` (a usage limit said as one), `session_expired`, `image_rejected`, `refused`, `empty_completion`, `invalid_json`, `upstream_error` |
| says nothing (`stopped`) | `cancelled` |
| says it is the page's bug, and logs the message | `invalid_request`, `prompt_too_large`, `transform_error`, `queue_overflow`, `images_unavailable` |

## The tool and the prompt

```js
import { createEvalTool, requestPrompt } from "./kit/agent/index.js";

// core: kit/core's, with a workbench file open; env: the Core's own LoadEnv
const prompt = requestPrompt(core, { readme, request });        // readme: kit/workbench/README.md's text
const { tool, undoRequest } = createEvalTool({ core, env, signal, onStep });
await sample(prompt, { tools: [tool], signal });
```

Make one tool for each request. `createEvalTool` throws when no workbench file is open (a preset is not one).

| | |
|---|---|
| `tool` | `{ name: "eval", description, inputSchema: { code }, execute(input, context?) }`; `execute` answers with a string and does not reject for anything the code does |
| `onStep(step)` | after each call: `{ code, result, error, changed, applied }`; `applied` is the undo steps the call added |
| `signal` | the request's; `context.signal` (`sample`'s) counts too |
| `timeoutMs` | per call, `EVAL_TIMEOUT_MS` (30 s) |
| `undoRequest()` | undoes the history steps the request's calls made: `{ ok: true }`, or `{ ok: false, why }` when another step is in force since, or came between them, a write of the person's still waiting included. A step that has left the history (undone, then written over) is not asked for. Steps are told apart by identity (kit/core's `step`), so the person's undo and redo of a request's step leaves it the request's, and an equal text applied anew is theirs |
| `requestPrompt(core, { readme, request })` | the prompt for the workbench as it is now; throws over `MAX_PROMPT_BYTES` (256 KiB) |
| `buildPrompt`, `guideFrom`, `byteLength`, `promptPackages` | its parts; `prompt.js` imports nothing |

## `wb`

| | |
|---|---|
| `wb.source()` | the text in force |
| `wb.report()` | `{ file, status, diagnostics, run: { seconds, paused, halted, parts } \| null }`, the person's page as plain data |
| `await wb.show()`, `await wb.check()` | [kit/wb](../wb/README.md)'s, of the file in force |
| `await wb.run({ seconds, state, taps, at, text })` | kit/wb's `play` of a fresh headless copy, of the file in force or of `text`; the person's run is untouched |
| `wb.text(result)` | the rows `wb` prints; of `report`, `apply` and `edit`, rows of this module's |
| `await wb.apply(text)`, `await wb.edit(find, replace)` | `{ ok, diagnostics }`; `find` must occur exactly once |
| `await wb.edit([[find, replace], …])` | the pairs in order as one write and one undo step, each `find` once at its turn; all or none, the error naming the pair |

**Notices.** Some of what the page lists reports what it did, not a fault: today only Core's "a new run was started on the edited text". `report`, `apply`, `edit` and the prompt give it `notice: true` and a `text` that starts `notice, not a fault:` ([notice.js](notice.js)); the person's list is not changed. It is told by `source: "editor"`, `code: "LOAD"`, `severity: "warning"`, never by its words: Core gives it no code of its own.

`run` builds its text with kit/core's `reloadText` on the packages already loaded, as Apply does, not with kit/wb's `open`, which imports each package again: what plays is what `apply` would put in force. Its play is cut at 80% of the call's time (`played.cut: "wall_guard"`). kit/wb's refusals name command flags; `run` says its options instead.

The prompt says what each function does; `test/prompt.test.js` holds it to naming every one and no other.

## Invariants

- A text that does not build changes nothing: no text, no history, no run, and nothing added to the person's diagnostics (the agent gets them, with lines). So `apply` builds first, then calls Core's `apply`, which builds again. A text that builds and cannot be taken (no run can be made of it, or a part cannot start by it) changes nothing either, but Core lists that refusal for the person too.
- Writes run one at a time. A write is refused when the text moved while it built, the person's own waiting Apply included. One the person's move along the timeline dropped (a scrub, whether or not the text differs) says that the timeline moved, and so does an undo step dropped that way. A write counts from the call that asked for it, so one still in this folder's own build, or queued behind another, is dropped too and listed under `editor`.
- Nothing is written once the call is over (returned, timed out), the request aborted, or another workbench opened or being opened. Core asks again once its own build is done (`apply`'s `may`). A write the code did not await is done before the call returns.
- A text whose build never ends does not outlast its call: a stop or the timeout answers, and later writes do not wait for it.
- A request ends only once its eval calls have: its signal is aborted, so nothing more is written, and a write still being made is counted, so Undo covers it.
- A code that hides the feature drops a request that changed nothing. One that had changed the text (`not_granted` can arrive between rounds) stays, with its Undo and a `notice` that Claude is no longer available here and the text was changed, until another workbench is opened; nothing more can be asked.
- A result is at most `MAX_RESULT_BYTES` (16 KiB as a JSON string); a longer one is cut, with advice.

## Running the code

`tool.js` compiles the code with `new Function` (strict, an async body). In an artifact that needs `'unsafe-eval'`, which [the M0 probe](../../project/2026-11-23-m0-platform-probe.md) found allowed (`new Function` and indirect `eval` work; one WebKit viewer). Line numbers come from the stack's `wb-eval.js` frame, offset measured at run time; a syntax error has no line.

**The code has the page's own privileges.** `wb` is what it is handed, not a boundary: it can reach `window`, and with it `claude.use("db")` and `sample`. Package sources are in the prompt, so third-party or forked packages can try to steer the agent. Revisit before those.

A timeout and an abort give up on the code but cannot stop it. They end its writes; a synchronous loop never yields, so it blocks the page.

## Diagnostic codes

None of its own. A misuse (`edit` text not found, a bad `run` option, a write after the call) is a thrown error, which the tool returns with its line.

## Traps

- **A second `editor` `LOAD` warning in Core would be marked "not a fault"** → give it, or the new-run notice, a code of its own and change `notice.js`. (confirmed 2026-12-01)
