# wb-agent: the in-page agent's decisions

A person asks for a change to a running workbench and an agent in the page makes it, with one tool, over the `wb` commands. This is the library: the prompt, the request's state, the tool's input, undo by request and the error table. It is pure: no page, no `claude` object, no history of its own, no Node built-ins. [wb-core](../wb-core/README.md) holds the session the verbs act on and the history the writes land in (`session/agent*.rs`); [wb-wasm](../wb-wasm/README.md) exports it; `web/agent.js` calls `claude.use("sample")` and forwards. Reference: the retired JS agent module, which this replaces. Builds for `wasm32-unknown-unknown`.

**The tool is ruled** ([delivery decisions](../../project/2026-11-23-delivery-decisions.md), 2026-12-04, Ben): one tool, `wb`, whose input `{ code }` is a Bench snippet calling the `wb` verbs as functions; the core checks and runs it with no page privileges. A bare command line is accepted as shorthand. There is no JavaScript to evaluate and no `new Function`.

```rust,ignore
use wb_agent::{Requests, Done, Step, build_prompt, tool_json, run_input};

let mut requests = Requests::default();       // one per session
requests.set_enabled(true);                   // claude.use("sample") resolved and takes tools
requests.set_file_open(true);                 // a workbench file is open, not a preset
let id = requests.begin("<what the person wants>").unwrap();
let prompt = build_prompt(&input)?;           // the page then calls sample(prompt, { tools: [tool_json()] })
let call = run_input(code, &mut world);       // each tool call: `world` is the workbench (trait `World`)
requests.step(id, Step { code, result: call.result, error: call.error, applied: 1 });
requests.finish(id, Done::Answered { text, truncated: false });
let state = requests.state();                 // what a page draws after each change
```

| `State` | |
|---|---|
| `shown` | sample is available, a workbench file is open (not a preset), and either no error has hidden the feature or the request in front changed the text |
| `gone` | an error hid the feature, for good: the view offers no box and no Ask |
| `can_ask` | shown, nothing loading, and no request or undo running |
| `request` | the latest one, or `None`: `id`, `words`, `phase` (`Running`, `Done`, `Stopped`, `Failed`), `steps` (the tool's calls), `answer`, `truncated`, `notice`, `applied`, `undoing`, `undone`, `undo_why`, `can_undo` |

One request at a time, each on its own: no history is sent, and the next one replaces what is shown, its undo with it. Opening another workbench (`Requests::opened`) drops the request and gives the id whose `sample` call the page aborts.

**Errors** (`SAMPLE_FAILURES`, `failure_of`; every `SampleErrorCode`, and an unknown one as `upstream_error`). The answer left on screen is the error's `text`, and none for `refused`.

| The page | Codes |
|---|---|
| hides the feature for the view | `not_granted`, `sampling_disabled`, `not_declared`, `capability_disabled`, `capability_removed`, `tools_unavailable` |
| tells the person and keeps the control | `rate_limited` (a usage limit said as one), `session_expired`, `image_rejected`, `refused`, `empty_completion`, `invalid_json`, `upstream_error` |
| says nothing (`Stopped`) | `cancelled` |
| says it is the page's bug | `invalid_request`, `prompt_too_large`, `transform_error`, `queue_overflow`, `images_unavailable` |

A request whose prompt cannot be made (`Done::Unsent`) fails with "The request could not be sent: ...".

## The tool and the prompt

| | |
|---|---|
| `tool_json()` | `{ name: "wb", description, inputSchema: { code } }`, what the page passes to `sample` |
| `build_prompt(&PromptInput { guide, packages, text, diagnostics, request })` | the one prompt, a pure function of strings; `Err` over `MAX_PROMPT_BYTES` (256 KiB) or for an empty request. The packages come as data (`PackageText`): the prompt names none. wb-core's `guide` is `bench/LANGUAGE.md` and `WORKBENCH.md` |
| `run_input(input, &mut dyn World) -> Call { result, error }` | one tool call: the snippet is the body of `fn main() -> String`, checked by bench-check with the verbs as core signatures (`check_with_core`) and run by bench-eval (`Program::set_host`), whose call of a verb asks the `World`. A bare command line (`command_to_snippet`) is the one-line snippet that calls the same verb. A finding or a trap comes back with its line in the code; a call is stopped by bench-eval's budget (steps, depth, cells), so no timer is needed |
| `cut(text)`, `MAX_RESULT_BYTES` | a result is at most 16 KiB as a JSON string; a longer one is cut, with advice |

The verbs (`VERBS`; each answers a `String`; the prompt names every one and no other, and `host_decls` is what the checker sees, held together by `tests/it/prompt.rs`): `source()`, `report()`, `check()`, `show()`, `build()`, `at(place)`, `play(until)`, `run(lines)`, `apply(text)`, `edit(find, replace)`, `editAll([[find, replace], ...])`, `fix()`. Reading verbs run the same `wb` commands as the command line (`wb check`, `show`, `play`, `bench build`) on the file in force, through `World::cli`; `play` prints the last instant only and presses nothing; `run(lines)` is `World::run`: the lines of a `wb run` script on a fresh headless page of the open document (wb-core's `session/agent_world.rs`, `headless::Page::run_script`), answered as `wb run` prints them, ending `<n> ok, <n> failed, <n> cascaded`, so a demand-clock Program or a composed workbench is pressed through its own views, as a person does (the answer is cut like any verb's).

**What the verbs mean depends on the file** (`FileKind`, from `World::kind`; the prompt says which is open): a *workbench file* (or one that does not build) keeps the `wb` workbench commands. A file that builds and holds Programs and no workbench (a *single-Program file*, the lens) answers `check()` with `wb bench check` then `wb bench build`, `play(until)` with `wb bench play --program <name> --last` for each Program, and `show()` with its Programs, their views and the page's status. A file of neither (a *library*) answers `play()` by calling its parameterless functions (`wb bench run`). `wb-core`'s `session/agent_kind.rs` decides the kind.

**The snippet sees the open document** (`World::document`): when the file builds, the snippet is checked and run as one more function appended to it, so its records, constants and functions are in scope and the agent calls them with Bench values (`firstOrder(buildSystem(lens))`); `run(function, json)` is retired for that. When the file does not build the snippet runs alone and a finding says so. The snippet cannot change the document (Bench has no assignment to a constant or a record; a Program's hooks run only under `play`); only `apply`, `edit` and `editAll` write. A finding or a trap names its line in the snippet.

**`apply` is refused when the text moved** (`World::moved`; wb-core's `Writes::read`): the editor is not locked while a request runs, so the text `apply` would replace may hold what the person typed since the agent read it (the prompt, or `source()`; its own write counts as read). The answer says to call `source()` again or use `edit`, which re-reads.

**`at(place)`** is `wb bench at <file> <place>` on the file in force: a model reads a field's type, range, doc and what fits instead of guessing a name. **`fix()`** applies the checker's safe fixes (`Applicability::Safe`: they keep what the file means) with `bench_check::fix`, the engine `wb bench fix` runs, on `World::document`'s text and sources, and writes the open file's fixed text as one write; it answers `fixed <n> in <file>: <CODE> line <l>, ...` and the write's own answer, or `nothing to fix: ...`, and counts the suggested fixes it left and the fixes in other files it cannot write.

**A write** (`apply`, `edit`, `editAll`, `fix`) builds first (`World::try_text`, `wb bench build`): a text that does not build changes nothing and the answer lists the findings; then `World::write`, which refuses when the request is over. `edit` needs its `find` to occur exactly once; `editAll` applies the pairs in order as one write, all or none, the answer naming the pair. A text that builds but does not compose is taken, and `check()` says so (the person's page shows the same findings).

**Undo by request** (`Ledger`). Each write's history step id is noted; `plan_undo(history ids, newest first)` says how many steps to undo, or why not: another step is in force since, or came between. A step that left the history (undone, then written over) is not asked for. Steps are told apart by identity, so the person's undo and redo of a request's step leaves it the request's, and an equal text applied anew is theirs. wb-core folds the writes of one request into one history step (`History::amend_top`), so the person's Cmd+Z takes the whole request back.

## The retired JS agent module's invariants here

| the retired JS agent module invariant | Here |
|---|---|
| A text that does not build changes nothing: no text, no history, no run | kept: `apply` builds first; `tests/it/snippet.rs` (`apply_builds_first...`), wb-core `tests/it/agent.rs` (`a_text_that_does_not_build_changes_nothing`: no step, no edit) |
| It built and cannot be taken (a part cannot start by it): nothing changes, and Core lists the refusal | changed: there is no in-place take to refuse in the editor core; the settle's own check lists a text that composes badly (`WB001`), and `check()` gives the findings to the agent (no gate on composition: decision below) |
| Writes run one at a time; refused when the text moved while it built | kept by construction: a call is one synchronous wasm call, so the text cannot move inside it and two writes cannot overlap; the person's typing between calls is a step of its own and is not folded into (`tests/it/agent.rs`, `a_request_is_undone_by_request_and_only_while_it_is_the_newest`) |
| A write the timeline dropped says so (H012) | not here: the timeline's moves reach the editor core as `at_step`, which already lists H012 for a write in flight; an agent write is never in flight |
| Nothing is written once the call is over, the request aborted, or another workbench opened | kept: `Requests::accepts_calls` is false once stopped, finished or dropped, and `World::write` checks it; `tests/it/requests.rs`, wb-core `nothing_is_written_once_the_request_is_stopped_or_over`, `opening_another_workbench_aborts_and_drops_the_request` |
| A text whose build never ends does not outlast its call; a timeout answers | changed: bench-eval's budget stops any build or run; there is no timer and no code that cannot be stopped (`a_snippet_that_never_ends_is_stopped_by_the_budget`) |
| A request ends only once its calls have | kept by construction: the calls are synchronous, and `finish` after a stop ends the request with every write counted in `applied` and the ledger |
| A code that hides the feature drops a request that changed nothing; one that changed the text stays with its Undo and a notice | kept: `tests/it/requests.rs` (`a_hiding_error_...`), wb-core `an_error_that_hides_the_feature_keeps_a_request_that_changed_the_text` |
| A result is at most `MAX_RESULT_BYTES`; a longer one is cut, with advice | kept: `tests/it/tool.rs` |
| One request at a time, each on its own; opening another workbench drops it | kept: `tests/it/requests.rs` |
| Undo takes back the request's steps when they are the newest; refused when another step is in force since or between | kept, and the steps are one (`Ledger`; `tests/it/ledger.rs`; wb-core `a_requests_edits_are_one_undo_step_and_the_box_is_told`) |
| `notice`: Core's "a new run was started" is marked "not a fault" | dropped: that warning does not exist here; a rebuild the run takes in place or restarts lists `WB003` under the run worker's own slot, which `report()` shows by source |
| The code has the page's own privileges (`wb` is not a boundary) | dropped, by the ruling: the snippet has the verbs and nothing else (`a_snippet_has_only_the_verbs_no_page_privileges`) |
| The prompt names no package; each package's reference and sources go in | kept without the generated reference (the JS kit's `packageReference` is retired): sources and manifests only; `tests/it/prompt.rs` |
| `sample` is passed the prompt, the one tool, a signal and `onText`: no cache, no tier | kept: `web/agent.js`, `web/test/agent.test.mjs` |

## Decisions

- **Verbs by file kind, the document in the snippet's scope, `run()` retired** (2026-12-07, ask65; Ben's lens request). A single-Program file answered every reading verb with "no workbench in ...", and the agent hand-wrote JSON for `run`, where a `{` opened an interpolation. Passed over: `run()` taking Bench literal syntax (a second way to write values), and appending only the document's types and functions rather than the whole text (the whole text is what the checker already takes, with its imports). Several Programs: `show()` lists no views (a `ui` block cannot be mapped to a Program by name here).
- **`run(lines)` replaces `play`'s input rows** (2026-12-08, Y8GmX9; supersedes DyX5m2's `play(until, inputs)` and the CLI's `--input`). A raw log row tests nothing a person does: it skips the view, its element and the gesture that builds the event. `run` takes the lines `wb run` takes, on a headless page opened from the session's texts (`Texts::open_doc`), a fresh copy each call (like `play`, the person's run is untouched). One command set for the agent and the shell, and a smaller API: `--input` left `wb play` and `wb bench play` (a usage error naming `wb run`). Passed over: keeping `inputs` beside `run` (two ways to press), and one persistent page across calls (state the person cannot see, and a stale page after an edit). Cost: a page open per call (the run is asked for and settled each time). Un-park a persistent page if blind legs resend long scripts.
- **The Ask reply is markdown** (2026-12-07, ask65): `wb-core`'s `markdown.rs` reads paragraphs, `#` headings, lists, tables, fenced blocks, `code`, bold and italic into the view's `DomNode` tree; model text only ever enters as a text node, no links and no raw HTML. An unclosed mark stays as typed while the reply streams.

- **Verbs as host functions of the Bench interpreter** (2026-12-07, KaGZWY). Bench has no way for a program to call its host, so the ruling's snippet needed one: `bench_check::check_with_core` adds signatures to the core file, `bench_rt::HostCalls` (`handles`, `call`) answers them, `bench_eval::Program::set_host` gives a program its host. Only the tree walker takes a host; a program that sets none sees no new name. Passed over: running the snippet again for each verb with its earlier answers as data (needs a call counter threaded by hand), and a subset interpreter in this crate (a second semantics).
- **A write is gated on `wb bench build`, not on composition** (2026-12-07). Bench has files that are not workbenches, so the gate is the one every file has; the answer to `apply` and `edit` says to `check()`, and the settle lists a composition that fails. Passed over: gating on `wb check` (a file with no workbench would never be taken). Un-park if blind legs apply texts that compose badly.
- **One history step for a request** (2026-12-07). The brief asked for one undo step per request, so a write that follows the request's own step, still newest, folds into it; the person's typing between writes ends the fold (the next write is a step of its own, and the request's undo is then refused until their step is undone).
- **The Ask view is its own dock pane** (2026-12-07, Ben): `page::PANE_ASK` with host `page::ASK_HOST`, in the pane list only while the page has `sample`, a tab beside Run in the default layouts; it was first a section of the Run pane (`page::RUN_ASK`, retired) to avoid the pane lists other leaves were editing. One view: `session/agent_view.rs`.
- **The guide is `bench`'s `LANGUAGE.md` and `WORKBENCH.md`** (`include_str!`, about 107 KB of the wasm before compression), which stay while the language is specified there; a prompt of the camera workbench is about 120 KB of the 256 KB cap (estimated from the file sizes, not measured by a tool).

- **`fix()` runs the checker's fix engine, not the edits of `wb bench check --json`** (2026-12-08, leaf `PnQ1lk`; [design](../../project/2026-12-08-position-query-design.md)). Reading the command's JSON back would mean parsing text the core wrote and telling the open file's path from an imported one's; `bench_check::fix` is the one engine and passes to a fixed point. Passed over: `fix(place)` for one finding's fix (the page's button, later), and applying suggested fixes (a person or the model judges those; `check()` lists them).

## Traps

- **A snippet's first error says `E014` for `0..3`** → a range is `0 ..< 3` in Bench. (confirmed 2026-12-07)
- **A snippet ends with "the code did not run" and a missing return** → the snippet is the body of a function that returns a `String`: end with `return <a String>`. (confirmed 2026-12-07)
