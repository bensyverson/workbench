# The other draft: sequential syntax

**Not built and not chosen; `check.sh` does not accept it.** Read it after your Program is done.

In this draft a Program may write a workflow that reads top to bottom, and the checker rewrites it into the state machine you wrote by hand. Nothing else changes: the same requests, outcomes, approval and record.

```
task <name>(st: inout <State>, p: <B>) {
  let <a> = await <request>            // the outcome union of that request
  match <a> {
    .done(request, response) => { … }
    .refused(request, why) => { return }
    .failed(request, why) => { await Wake(after: <seconds>, tag: "<purpose>") }
  }
  for <x> in <list> {
    let <b> = await <request>
    …
  }
  let <c> = await <input>              // the next record of an event input, such as a person's click
}
```

- `await` stands only in a `task`. Locals live across it.
- A `task` is started from `step` by `start <name>()`; one of each name runs at a time.
- How a task survives closing the page, how two run at once and what an edit to the code does to a waiting task are not designed. Say what you would expect.

**What to do with it.** Write the same workflow as your Program in this syntax, in `sequential.txt` (it is checked by nothing; invent what it lacks and mark it `// INVENTED:`). Then compare the two in your report.
