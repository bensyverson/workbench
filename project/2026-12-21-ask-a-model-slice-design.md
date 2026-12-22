# Ask a model: slice 2 of stage 8a, settled (2026-12-21)

Leaf `RlpcJ2`. It applies [the stage 8 design](2026-12-18-network-and-agent-workflows-design.md) (sections 3 to 5) and [the paper dogfood's changes](2026-12-21-stage-8a-paper-dogfood-findings.md) to what the artifact's `sample` really offers, read from its type definitions (`describe_capabilities sample types=true`, runtime contract 0.2.111, 2026-12-21). Decided by the main thread, session 114; the last section says when Ben would pick otherwise. Readers it must serve: a triage assistant, a document classifier, and later a provider outside an artifact, which has names, tokens and no tiers of its own.

## The types, in `host`

```
export enum Tier { fast, balanced, best }
export record Model { tier: Tier = .balanced, search: bool = false }      // build time only (A070)
export enum Speaker { user, assistant }
export record Message { from: Speaker, text: String }
export enum Format { text, json }
export record Ask { to: Model, system: String = "", messages: [Message max 32], format: Format = .text, tag: String = "" }
export record Source { title: String, url: String }
export record Answer {
  text: String, truncated: bool, tier: Tier, model: String = "",
  tokensIn: int? = none, tokensOut: int? = none, sources: [Source max 16] = [],
}
export union Answered { done(request: Ask, answer: Answer), refused(request: Ask, why: Refusal), failed(request: Ask, why: String) }
```

- `tier` in an `Answer` is the tier that answered, which a place may lower. `model` is the model's name where the place says it, else empty. An artifact reports a tier alone, and no tokens.
- There is no `ask(…)` helper (no leg used it) and no `limit:` (slice 3).
- `format: .json`: the core tells the model to reply with one JSON value, and `answer.text` is that value's text when the reply holds one (whole, or in one code fence, or from the first `{` or `[` to the last `}` or `]`). Otherwise it is the reply as it came, so the Program's own parse fails as a value.

> **Corrected 2026-12-21, after review:** the order is the whole reply, then the outer `{`…`}` or `[`…`]` span, then the one code fence (first only when it encloses that span). A fence tried first could be one inside a string of the object. HOST.md `[host.ask]` states the rule as built.
- `sources` is what a searching model read, for the Program to show. It is outside text.

## Rules

1. **A `Model` is a destination**, as an `Endpoint` is: made at build time, listed by `wb check` (`host.model <tier>`, then ` with search`), and the run is locked to the models it opened with. An edit that names another, a higher tier or `search: true` included, is held on the card (WB009).
2. **An ask is a read.** It waits for no store and asks for no approval. It goes again when an edit restarts the run.
3. **After a lost worker an unanswered ask is `.failed(why: "interrupted")`**, not asked again (`OnLoss::Interrupted`).
4. **A model never calls a tool.** The page passes `sample` no `tools`.
5. **An ask no place may perform is `.failed` with words:** no messages, a last message not from `.user`, an empty message, or a `to` that is not on the run's list. More than 256 KiB of text in all is `.refused(why: .tooLarge)`.
6. **The core decides and the page's JavaScript carries.** The core makes the turns (`system` and the JSON instruction as leading user turns, as `sample` has no system role), the tier, the search flag and the cache option, and reads the result or the error's code. JavaScript calls `sample` and hands back what it said. `sample` refuses turns that do not start from the user, and a chat that drops its oldest message can start from the assistant: where no `system` or JSON instruction leads, the core leads such a list with a user turn saying that earlier messages were left out.
7. **Error codes to outcomes, in the core:** `not_granted` is `.refused(why: .declined)`; `sampling_disabled`, `not_declared`, `capability_disabled`, `capability_removed` or a `use("sample")` that gives `null` is `.refused(why: .notOffered)`; `prompt_too_large` is `.refused(why: .tooLarge)`; `rate_limited` is `.failed` with that word until slice 3 adds `.limited`; anything else is `.failed` with its code. Partial text is not kept (slice 8). The host never retries.
8. **An edit does not spend the viewer's usage twice.** `sample` can store an answer per viewer. A new ask is sent with `{gcTime: 3600000, refresh: true}` (it always asks, and stores). An ask equal to one an earlier run of the file made this session, in a run an edit restarted, is sent with `{gcTime: 3600000}`, so the stored answer comes back. A person pressing *Regenerate* in one run always gets a new answer.
   > **Changed after review, 2026-12-21:** a searching ask is always sent with `cache: false`, since `sample`'s types do not say that the search flag is part of its cache key. "A run an edit restarted" includes one whose state an edit started over in place. The first press after an edit takes the stored answer, the next asks afresh.

9. **A search must be possible:** where `limits()` offers no `webSearch`, a `search: true` ask is `.refused(why: .notOffered)`. `sample` would otherwise ignore the option and answer from memory, and the Program would take that for searched.
10. **A workbench file may ask too.** Its run is not recovered after a loss, which is why its fetches are refused; an ask repeats nothing in the world, so it goes, held to the approved list kept outside the worker (leaf `7sW4n5`).
11. **A plain page offers no model** and refuses `.notOffered`.

## The artifact's declaration

Every bundled page already declares `sample`, for the Ask pane, so the leaf's criterion ("without it for one that does not") cannot be met and is reworded: the declaration is `"sample": {"webSearch": true}` when a `Model` constant searches, and `"sample": {}` otherwise.

## Headless

- `respond to=<port> outcome=done text="<answer>"`, with `truncated=true` optional.
- A row: `{"request": "ask", "tier": "<tier>", "contains": "<words>", "tag": "<purpose>", "outcome": "done", "text": "<answer>", "truncated": <bool>}`. `tier`, `contains` (in `system` or any message) and `tag` match, each optional. A canned answer's tier is the one asked for. Refused and failed rows are as a fetch's. A run record is a response file for asks too.
- With neither, `.refused(why: .notOffered)`.

## Two halves

1. **Headless:** the types, the effect row, the capability, scopes, the checks, `respond` and `--responses`, the record on every engine, the docs. The page still refuses.
2. **The page:** the performer over `sample`, the card, the cache rule, workbench files, the declaration. It follows leaf `7sW4n5` and renames the run's `endpoints` list to `destinations`, as it now holds both kinds.

## Passed over, and when to pick it

| Decision | Instead, if |
|---|---|
| Tiers `fast`, `balanced`, `best` (the draft's; a leg used them unprompted) | Ben prefers the artifact's own words (`quick`, `default`, `complex`) |
| Naming a specific model is not offered (`sample` takes one, and falls back silently) | a workbench must have one model; then the outcome must say when another answered |
| The answer cache on an edit (rule 8) | a stale answer after an edit ever confuses someone |
| `.json` gives text, not a parsed value | the `json` package's friction shows in slice 5's legs |
