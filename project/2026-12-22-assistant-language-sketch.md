# An assistant as a Bench language: a paper sketch (2026-12-22)

For Ben to react to (leaf `CuJ2Jn`, session 117). **Nothing here is built, checked or promised.** The words are invented, and so are the package and its names. It shows one whole assistant above `Ask` and `Invoke`, so that we can judge the idea before any of it is made. The job is the one from session 116: find the mail threads where someone waits on you or you wait on them, and draft the reply or the nudge.

Today the same assistant is a hand-written state machine: which answer belongs to which thread, what to do when one is refused, how many are out, how to read the model's JSON. `examples/triage/triage.bench` is 183 lines for one message and one ask, with no tool.

> **Ben, 2026-12-22 (session 117):** "I think the sketch looks good. Fixed steps is fine, but for bonus points, we could write the DSL such that the sequence could be deterministic or driven by the model. That way the app author can choose." So A it is, with the order as the author's choice: see "Who picks the next step".

## The sketch

```
bench 1
use assistant { Assistant }

/// Who is waiting on whom
pub let waiting = Assistant()

  // what it may reach. A tool that does not say it reads is held for your yes
  .tool(find, server: "<your mail connector>", name: "<its search tool>", effect: .reads)
  .tool(send, server: "<your mail connector>", name: "<its send tool>")
  .model(quick, tier: .fast, perDay: 300)
  .model(careful, tier: .best, perDay: 30)

  // what it does, in order
  .gather(threads, with: find, asking: "newer_than:21d -category:promotions", max: 60)
  .sort(who, each: threads, by: quick,
    into: [me, them, nobody],
    asking: "Who has to write next? me: they asked something I have not answered. them: I asked and heard nothing.")
  .draft(reply, each: who.me, by: careful,
    asking: "A short answer in my voice. Leave a gap in [brackets] for anything you do not know.")
  .draft(nudge, each: who.them, by: careful, when: older(days: 5),
    asking: "One friendly line that repeats my question.")

  // what may leave, and how
  .offer(reply, with: send, edited: .always)
  .offer(nudge, with: send, edited: .allowed)

  .run(.button)
```

What the page would be, with no view written: the threads in three groups, each with one line saying why it was sorted there; a draft beside each one that you can edit; *Send*, which opens the host's dialog with exactly what goes out; and the count of what was asked today.

What the language would take care of, so that no author writes it: matching answers to threads, trying again, the limits, reading the model's choice as one of `me`, `them` or `nobody` (anything else is shown as "could not tell", never guessed), not asking twice about a thread that has not changed, and remembering what you dismissed.

What the author could not do in it, by construction: send without a yes; let a mail's text add a tool, an address or a step, since the steps are fixed before any mail is read.

## The same words for another job

If it only fits mail, it is the wrong language. A watcher with no model and no mail:

```
pub let prices = Assistant()
  .site(shop, origin: "https://<a shop>")
  .gather(page, with: shop, asking: "/<a product>")
  .pick(price, each: page, between: "<text before>", and: "<text after>")
  .tell(cheaper, when: price.fell(percent: 10))
  .run(.every(hours: 6))
```

`gather`, `run` and the page carry over. `sort` and `draft` do not appear. `pick` and `tell` are new, which is a warning: each new job may want one more word.

## Three ways to go

| | What the author writes | Good at | Weak at |
|---|---|---|---|
| **A. Steps** (the sketch) | a fixed list: gather, sort, draft, offer | you can read what it will do before it runs; cheap; hard to trick with a hostile mail | a job that needs a choice in the middle |
| **B. A goal** | a goal, some tools and a budget, and the model picks each next call | jobs nobody can list in advance | you cannot say beforehand what it will read; costs more; a hostile mail can steer it, up to the dialog |
| **C. Parts** | ordinary Bench, with a small package for what is tedious: a queue of asks, a typed choice, a draft you can edit | anything; no new language to learn | the author still writes the loop and the views |

**My recommendation: C first, then A on top of it.** C's parts are what A needs inside, they serve jobs A has no word for, and slice 5's blind legs will show which of them agents write by hand again and again. A is then a thin language over parts that already work. B can be one more step in A later (`.explore(<name>, goal:, with: [<tools that read>], calls: <n>)`), kept to tools that read.

## Who picks the next step

After Ben's answer. The steps are declared once, and one line says who orders them:

```
  .order(.asWritten)                                    // the default: top to bottom
  .order(.chosen(by: careful, calls: 20,                // the model picks the next step, or stops
    goal: "Clear what waits on me. Read more of a thread when its last mail is not enough."))
```

A stretch of steps can be handed to the model with the rest left fixed, which is likely the common case: gather in order, let it dig, then draft in order.

```
  .explore(background, each: who.me, by: careful, calls: 5, with: [find, open],
    goal: "Find what I need to answer this.")
```

What keeps that safe is the same in both, and none of it depends on the model behaving:

- **The model picks from the author's steps and nothing else.** Its answer is read as one of their names. Any other answer is a turn spent, and is shown.
- **A step can run only when what it needs is there**, which its `each:` and `with:` already say. So the fixed order is one path through the steps, and the model takes another over the same ones.
- **`offer` is held for a yes whoever picked it.** The model can propose a send; it cannot send.
- **The author says which inputs the model may write:** `asking: "<text>"` is fixed, `asking: .open("<what goes here>")` is the model's. An open input to a tool that reaches outside can carry private text out, even where the tool only reads, so `wb check` would list each one.
- **It ends:** `calls:` is required, beside the model's own limits.
- **It replays.** A choice is an `Ask`, so the record holds it, and a response file can play one in a test.

**What this asks of the parts, which come first.** A step must be a value with a name, what it needs and what it gives, and running one must be apart from choosing one. Then "as written" and "chosen" are two small choosers over one runner. If the parts are built as a fixed loop, the second chooser means building them again. Not checked: whether Bench can hold steps of different types in one list, as its records are not generic (the same doubt as in leaf `r6A3zO`'s first note). That is the first thing to try on paper.

> **Tried, 2026-12-22 (session 119): yes, with one limit.** Steps of different kinds are cases of one `union`, held in
> one list, each with its name, what it needs and what it gives. A function over that list says which steps are ready,
> and it was run (`wb bench run`): with nothing done `threads`, then `who`, then `reply`. So "as written" and "chosen"
> can be two choosers over it. A step may also carry the author's own function and give a result with a type
> (`[case.type-var]`, `[builder.lambda]` in bench/MODULES.md), but only in a `language`'s builder: a plain record or
> list may hold no function (A032). **The limit:** a result's type is one of a list the package writes
> (`[decide.case-type-var]`), so an author's own record cannot be one, by the rule as read; that part was not run.
> Results as text, a choice among names, numbers and lists of those fit; a job with records of its own passes them as
> JSON, or the language needs a new rule. Try that on the first real job.

## Still open

Is mail the right first job? It is the plan unless Ben names another.
