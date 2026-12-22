# Model providers outside Claude: slice 7 of stage 8a, settled (2026-12-22)

Leaf `r6A3zO`. It applies Ben's ruling of 2026-12-22 (one Program text runs everywhere; a tier is the portable form; a Program may prefer an exact model and fall back; a fallback is never silent; `wb check` says what is refused where) to the code at `f35e8262`. Decided by the main thread, session 118; the last section says when Ben would pick otherwise. Readers it must serve: a local model with no key and no network, a hosted one with a key, a Claude artifact, and a watcher that asks a model only when something changed (no person there).

What the providers do is from their docs, read 2026-12-22, and from Ben's LLM library's live measurements (its `project/2026-12-18-modernization-findings.md`). No provider was called for this doc. What still needs a live call is listed under Tests.

## What a Program says

```
export enum Fallback { tier, refuse }
export record Model { tier: Tier = .balanced, search: bool = false, prefer: String? = none, fallback: Fallback = .tier, limit: Limit = Limit() }
export enum AnsweredBy { tier, preferred }
export record Answer { …, by: AnsweredBy = .tier }
```

- **`prefer` is a model's name and nothing else.** The person's settings say where a model of that name is served, with which key and in which format. No origin, key or protocol is in a Program's text, so the text runs unchanged where the same model is reached another way, and no Program chooses where a person's words are sent.
- **`fallback: .tier`, the default:** where the preferred model cannot be reached, the place's own model for `tier` answers, and `answer.by` is `.tier`. `answer.model` names the model where the place says it.
- **`fallback: .refuse`:** nobody else is asked. This is for a Program that prefers a local model because what it sends is private: without it, a stopped local server would send that text to a hosted model.
- `prefer` is 1 to 200 visible ASCII characters (N022 otherwise). `prefer` and `fallback` are part of the destination: an edit that changes either is held on the card (WB009). `fallback: .refuse` with no `prefer` is N022.
- The card and `wb check`: `host.model balanced, preferring <name>`, or `host.model <name> only`. `--json` has `prefer` and `fallback`.
- `answer.tier` is the tier asked for where the preferred model answered.

## What the person's settings say

The file of [the live fetch](2026-12-22-live-fetch-slice-design.md), with one more key:

```
{
  "secrets": {"<name>": {"origin": "https://<origin>", "env": "<VARIABLE>"}},
  "models": {
    "<tier, or a name a Program prefers>": {"api": "<chat or messages>", "url": "<base>", "model": "<the provider's name for it>", "secret": "<name>"}
  }
}
```

- A key of `models` is `fast`, `balanced`, `best`, or a name as `prefer` holds it. So a tier word is no name a Program may prefer (N022).
- `api` is `chat` (Chat Completions, which most services and local servers speak) or `messages` (Anthropic's own).
- `url` is the base with its version, such as `https://<host>/v1`; the kit adds `/chat/completions` or `/messages`. Its origin follows `[host.endpoint]`: `http` for this machine alone.
- `model` may be left out where the key is the provider's name too. A tier's row needs it.
- `secret` is left out for a server that wants no key. Its binding must give the secret to `url`'s origin.

## The command

`wb run <file> --live models` asks for real, beside any `--live <origin>`.

- It names no origin, since the settings name them and the Program cannot.
- **Refused before anything runs** (exit 4): a `Model` none of whose rows exists, with the row to add; settings that do not read; a secret that does not bind. A `prefer` with no row and `fallback: .tier` starts, with a note.
- **What answers an ask, in order:** a queued `respond`; the preferred model; the tier's; with `--live models` no row of `--responses` is reached. `--deny host.model` wins.
- An ask is a read and needs no policy. Each request sent counts toward `--live-most`, a fallback's second one too. A `Model`'s `limit` counts the ask once.
- What the live fetch has ruled holds: nothing is sent after a script line fails, the opening waits for the script's first line, no redirect is followed, the echo search covers the whole reply, a replay asks nobody.
- **600 s for an answer**, not a fetch's 120. The time limit moves into the transport's request.

## When it falls back

Only where the preferred model is known not to have answered: it has no row, nothing was sent (no host, no connection), or the provider says it has no such model (404). Every other failure is the ask's own outcome. A wrong key must be seen, not papered over by another model, and a time limit may already have cost the person.

## The two formats

Pure code in `wb-host`: an `Ask` and a settings row in, the transport's request out; a response in, an outcome out.

| | `chat` | `messages` |
|---|---|---|
| Key | `Authorization: Bearer` | `Authorization: Bearer`, and `anthropic-version: 2026-10-21` |
| `system` | a first turn with the role `system` (Mistral has no `developer`; Ollama keeps only `system` when it drops turns) | the `system` member |
| Output limit | none sent: the member's name differs (OpenAI refuses `max_tokens`, Mistral's schema has no other) | `max_tokens`, required: 16,000. It covers the model's thinking too |
| Never sent | `temperature`, `response_format`, reasoning settings, `stream` | `temperature`, `thinking`, `stream` |
| The text | `choices[0].message.content`: a string, or the `text` parts of a list | every `text` block, in order |
| Not the answer | `reasoning`, `reasoning_content`, `thinking` parts, and a leading `<think>…</think>` in the text | every other block |
| Cut short | `length`, `model_length` | `max_tokens`, `model_context_window_exceeded` |
| The model would not | `content_filter`, or a `refusal` | `refusal` |
| Tokens in | `usage.prompt_tokens` | the sum of `input_tokens` and the two cache counts |

- **`.json` is asked for in the words, as in the artifact.** Neither format has a mode for any JSON value: `json_object` is objects only, LM Studio is reported to refuse it, and Anthropic takes a schema alone. `json_reply` already reads a value out of a chatty reply.
- **Turns are made to alternate**: neighbors from one speaker are joined by a blank line, and a list that starts from `.assistant` is led by the artifact's line. Anthropic's docs are silent on a first assistant turn, and some local servers' templates refuse turns that do not alternate.
- **An ask that searches is `.refused(why: .notOffered)`** in both, and refused up front when every row it could use is such. Chat Completions has no portable search, and Anthropic's needs a loop of its own.
- **Ollama silently drops the oldest turns past its context window** (4,096 tokens on a small machine), and `/v1` cannot set it. HOST.md says so; the kit cannot see it.

| What happened | Outcome |
|---|---|
| a reply that reads | `.done`, cut short or not |
| the model would not answer | `.failed(why: "the model declined to answer")` |
| 400 whose code says the context is exceeded, 413 | `.refused(why: .tooLarge)` |
| 429 | `.refused(why: .limited)` |
| 401, 403 | `.failed`: the provider refused the key, naming the row |
| 404, once no fallback is left | `.failed`: the provider has no such model |
| any other status, an `error` inside a 200, a redirect | `.failed` with the status, and the provider's code where it is a short word |
| nothing sent, a time limit, a reply that does not read | `.failed`, in the transport's words |

The provider's own sentence is never repeated: it is outside text, and may hold part of a key.

> **Changed after review (2026-12-22).** Reasoning left between tags is cut under `messages` too, since local servers
> speak that format. Where a server gives the reasoning apart, by a field or a block, only a whole leading block is
> cut from the text: any other tag is the answer's. A `<think>` within a line opens nothing. A 404 is told as no such model *or a wrong `url`*. A
> row's `secret` that names no entry is not repeated, as it may be a pasted key. `--live-most` counts what is handed to
> `curl`, a server that is down included: else a Program that asks again with every failure would never end.

> **Ruled again after the next review (2026-12-22).** Losing part of a real answer is as bad as showing reasoning.
> `messages` cuts only a leading block that closes: the lone-close cut is `chat`'s alone, as a provider of that format
> with no thinking asked for gives no block, and its tags are the answer's. In both, a leading `<think>` that never
> closes is kept where the reply ended of itself, and cut where it was cut short.

## The seam

- **The page.** `wb_host::asker` is to asks what `wb_host::caller` is to tools: a trait with the call as text and the reply read, and one function from a `Place` to who that is. The artifact's `sample` is its first implementation. `session_run` names neither `sample` nor `Place::Artifact`.
- **Headless.** The live host is given a `models` value: the rows, the secrets and the transport. The two formats sit behind one trait, so a third is one file and one word of the settings.
- `Stopped` moves out of `sample` to a module that names no provider.

## What `wb check` says of places

After `uses:`, one line for each place that cannot perform all of it, and nothing where every place can:

```
refused on a plain page: host.model
refused in a Claude artifact: host.net.call
refused by `wb run --live`: host.tool
in a Claude artifact its own model answers for <name>
```

A `Model` with `fallback: .refuse` is refused in an artifact, and one that searches by `wb run --live`. The lines come from the table of capabilities (`DEFS`), which gains what `--live` performs. `wb bundle` prints the page's two. `--json` has `places`.

## What must never happen

- A person's words go to a model neither the settings nor the place names for that `Model`, or to a fallback of a `.refuse`.
- An answer from the tier's model that says, or lets the reader think, the preferred one gave it.
- A key in the record, the store, a bundle, a row, a note, an error, `ps`, or sent to an origin its binding does not name.
- A model's reasoning handed to the Program as its answer.
- An ask sent twice for one push, but for the one fallback above.
- A provider's text shown as the kit's words.
- A replay, a deny or a run with no `--live models` that asks anybody.
- A Program that runs in an artifact today and answers otherwise after this.

## Tests

A loopback server in the test, as the live fetch has. The canary run gains an ask, a fallback and an echo. Each row of the tables above is a red test. **Live, with Ben**, since no key and no local server is on this machine's environment today: one Program unchanged, answered by an artifact and by a local server; Anthropic with a key; the first-turn-from-assistant rule.

## Two halves

| Half | Owns | When |
|---|---|---|
| **What a Program says** | the types, N022, the scopes and card, `by` on every engine and in `respond` and the rows, the page's seam, `wb check` and `wb bundle` on places, HOST.md | first |
| **Who answers** | the settings' `models`, the two formats, the transport's time limit; then, once the first half lands, `--live models`, the fallback and the canary | its pure parts beside the first |

`respond` and an ask row gain `by=<tier or preferred>` and `model=<name>`; left out, a `Model` with a `prefer` is answered by it.

## Passed over, and when to pick it

| Decision | Instead, if |
|---|---|
| `prefer` is a name and the settings hold the address | a Program must reach an exact model on a machine whose owner sets nothing up: then a `Model` that names an `Endpoint` |
| Falling back is the default | people are surprised by who answered, though `by` says it |
| `--live models`, one word | a person wants a run that may ask one row and not another: then `--live models:<key>` |
| Three rows for three tiers, even for one local model | people copy the same row three times: then a key for "any tier" |
| No search outside an artifact | slice 5's legs need it: Anthropic's search first, with its `pause_turn` loop |
| `messages` asks for at most 16,000 tokens | answers come back cut short: a `most` in the row |
| Nothing is retried | a watcher loses runs to one 503 |
| `http` for this machine alone | a model server on the home network, which has no certificate |
| No OpenAI Responses format | the Program's tools are ever offered to a model, which current OpenAI models take only there |
