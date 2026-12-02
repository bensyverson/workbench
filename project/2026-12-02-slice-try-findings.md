# The slice try: Ben's one request, and why it failed

*2026-12-02, session 35. Closes the record for job DbO0ak (closed with its criterion waived; this is the finding that came after).*

## What Ben asked

In the published survey artifact (v5 from 9b4327d), Ben asked the in-page agent: "make two rovers and make them both add to the tally." The agent could not. Everything else Ben tried (the survey, the gallery) ran as expected.

## What I found

A hand-written two-rover copy of `examples/survey/workbench.js` (a second `rover("scout2")`, its own drive wire and frame edge, and a second `.wire(scout2.out.at, ground.in.probe)`) fails `wb check` with one error:

```
S112 ground.in.probe is already wired (line 44); an input takes one wire
fix: remove one of the two wires
```

Reproduce: copy `examples/survey/`, add the second rover and wires as above, run `node scripts/wb/wb.js check <copy>/workbench.js`.

So the request is blocked by **composition glue**: an input takes one wire, and the workbench file has no way to merge two streams into one input. It is not blocked by a missing package feature. The agent had no wiring to fall back on, and the person's request is the most ordinary use of two instances of one part.

## What this does not say

Whether the agent in the artifact failed for this reason, or earlier (for example, it may have tried to edit the rover package), is not known: Ben's session was not recorded. Treat S112 as the reproducible cause, not the confirmed one.

## What it means for the next job

Job ZCmx1W ("Design and try package extension") should start from this request. Candidate shapes, to be tried on blind agents with a non-game leg:

1. **Fan-in on a wire:** an input may take several wires, with the stream's merge order declared (arrival order within a tick, then part order).
2. **A merge part in the workbench file:** `merge(a, b)` is a glue part with no package, so the one-wire rule stays.
3. **Extend the receiving component:** the package declares its input as many-to-one (a Dialect-level choice).

Whichever is picked must not change what a program legal today means. The competitor's freedom (arbitrary JS lambdas between parts) is the bar: a glue lambda is the escape hatch to weigh against.
