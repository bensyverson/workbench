# Handoff, session 118 (2026-12-22)

Everything is on `main` and pushed. Prerelease passed whole on `abc1ae6f` (`npm run test:prerelease`: js 397 s, rust 271 s, doc 28 s). Nothing is in flight.

## Start here

1. **The dual review of the model providers** (`r6A3zO`, its last note has the brief): two Sonnet seats on `4e3d63f5`, `2534504d` and `abc1ae6f`. This code has had only the integrator's read. Then one fixer, then a fresh verifier.
2. **With Ben, the live run of tool calls** (`R58u7u`, its last criterion). The page is ready: [Mail desk](https://claude.ai/artifact/RcfkZv7idz2XnKVXDPNRj3), private to him, from `examples/mail-desk`. One search, one mail to himself. Record which dialogs came, in what order, and whether the search was held as an unvouched read.
3. **With Ben, the live run of a model** (`r6A3zO`, its last criterion). It needs a local model server and one hosted key: neither was on this machine today. The settings file is in [the design](2026-12-22-model-providers-slice-design.md), "What the person's settings say".
4. Then `MoXT4z` (an MCP client for `wb`), `dy7Hf0` (the plain page's fetch) and `CuJ2Jn` (the first dogfood of stage 8a), which `r6A3zO` blocks. The assistant language's first question is as session 117 left it: can Bench hold steps of different types in one list?
5. `pQVZNO`, `ApoLVo`, `yCjs5e`, `9H3fyr`, `UJIVsO`, as before.

## Landed

| Commit | What |
|---|---|
| `f35e8262` | the mail desk: the first example that calls tools |
| `21a4f1b8` | [the design](2026-12-22-model-providers-slice-design.md) for asking a model outside Claude |
| `4e3d63f5` | the settings' `models`; Chat Completions and Anthropic's Messages as pure code; a request's own time limit |
| `2534504d` | `prefer`, `fallback` and `answer.by`; the page's asks behind a seam that names no provider; `wb check` and `wb bundle` say which places refuse what |
| `abc1ae6f` | `wb run --live models`, the fallback, the canary extended to asks |

## Decisions I made, and when to pick the other

| Decision | Instead, if |
|---|---|
| A Program prefers a model by name alone; the settings say where it is served, in which format and with which key | a Program must reach an exact model on a machine whose owner sets nothing up |
| Falling back is the default, as Ben ruled, and `answer.by` says who answered | people are surprised by who answered |
| **`fallback: .refuse` exists**, which Ben did not ask for: a stopped local server would otherwise send private text to a hosted model | it is never used |
| It falls back only where the preferred model is known not to have answered: no row, nothing sent, or a 404. A wrong key or a time limit is shown | a watcher loses runs to a provider that is down |
| No search outside an artifact | slice 5's legs need it |
| `.json` is asked for in words, in both formats | answers come back unreadable: a schema, for Anthropic |
| 16,000 output tokens under `messages`, the model's thinking included | answers are cut short |
| The mail desk is an example in the repo, not a throwaway page | |

The design's last table has the rest.

## Worth knowing

- **The Gmail tools' inputs are from Google's reference**, for the server Claude's connector uses. Gmail is not signed in for Claude Code, so the live listing was not read.
- **The provider facts were read from docs on 2026-12-22**, not measured, save what Ben's LLM library had measured. No request has gone to a real provider.
- **Ollama silently drops the oldest turns** past its context window (4,096 tokens on a small machine). HOST.md says so; the kit cannot see it.
- **An ask's `to` now logs `prefer` and `fallback`** in every record. Older records still replay.
- **`wb check` prints new `refused …` lines** for a workbench that some place cannot perform in full.
- The guide does not mention `prefer`, `--live`, tools or the dialog, and `guide/topics/host.md` shows the old `Model`: slice 5's topic page is the place.
- The hook's context reminder says "after this commit" while a background commit still runs its tests. Trust `git log`, not the reminder.
- The disk is at 95%, 23 GB free; the main `target/` is 24 GB. Qwen is still on hold. The `guideline` worktree is still there, untouched.
