# scripts/slice-trial: the in-page agent, tried blind from a terminal

[The thin slice](../../project/2026-12-01-thin-slice-plan.md)'s page agent is [kit/agent](../../kit/agent/README.md): one prompt and one `eval` tool. These two commands give a blind agent both, with no browser.

## Usage

```sh
node scripts/slice-trial/build.js <workbench file> "<request>" --out <prompt>.md   # writes the prompt, prints its size in bytes
node scripts/slice-trial/build.js <workbench file> "<request>"                     # the prompt on stdout, its size on stderr
node scripts/slice-trial/eval.js <workbench file> <session folder> <code file>     # one eval call: prints what the tool returns
```

The workbench file's packages are the folders beside it, as for [`wb`](../wb/README.md); for example `examples/survey/workbench.js` or `examples/views/workbench.js`.

`<code file>` holds what the agent would pass as `code`. The session folder, made on first use, holds the text in force between calls (`workbench.js`) and one line of JSON per call (`steps.jsonl`: `onStep`'s). The workbench file given is never written. Give each leg its own folder. Exit 0 whatever the code did; 2 for a bad invocation or an unreadable file.

A blind leg's dispatch says: here is the prompt; to call `eval`, write the code to a file and run `eval.js` on it.

## What differs from the page

- Each call opens the session's text anew: the undo history does not cross calls, and the person's run stands at its start.
- Nothing stops a synchronous loop, as in the page; kill the process.
- The code runs in Node with its privileges, not a page's. Run only what you would run yourself.

| File | Holds |
|---|---|
| `session.js` | the Core a page would hold for a workbench file on disk |
| `build.js`, `eval.js` | argv, files and printing; every decision is kit/agent's |

The legs of [2026-12-01](../../project/2026-12-01-slice-prompt-legs-findings.md) tried an earlier prompt with an `apply` tool; its commands run at commit `f83a419` and before.

## Traps

- **`guideFrom` takes README sections by title** → a renamed `##` heading in kit/workbench/README.md fails the build by name; update `GUIDE_SECTIONS` (kit/agent/prompt.js). (confirmed 2026-12-01)
