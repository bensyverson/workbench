# A second way to write it (not built)

`wb/guide/topics/outside.md` opens with a Program that asks for an amount when it is due, keeps it and shows its age. There, `step` is a state machine: it pushes a request, returns, and meets the outcome in a later step. This draft writes the same Program to be read from top to bottom, and the checker would turn it into that state machine. `wb` does not accept it.

```
task refresh(st: inout State, p: Watch) {
  loop {
    match await source.get("/v1/amount") {
      .done(response) => {
        let amount = amountIn(response.body.asText() ?? "")
        if response.status != 200 { st.trouble = "the service answered {response.status}" }
        else if amount == none { st.trouble = "the answer had no amount" }
        else {
          st.last = Reading(amount: amount, atMs: await now())
          st.trouble = ""
        }
      }
      .refused(why) => { st.trouble = refusal(why) }
      .failed(why) => { st.trouble = why }
    }
    await pause(if st.trouble == "" { p.everyMinutes * 60 } else { 60 })
  }
}
```

- `await` stands only in a `task`: for a request's outcome, a pause, or the next record of an input, such as a click. Locals live across it.
- `step` starts a task by its name. Several may run at a time.
- What a task does when the page is closed in the middle of it, or when its own text is edited, is not designed.
