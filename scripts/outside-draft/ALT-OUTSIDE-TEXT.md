# The other draft: a type for outside text

**Not chosen, and `check.sh` does not accept it.** Read it after your Program is done. Say what it would change for you.

In this draft, text that comes back from a fetch, a tool or a model is not a `String`. It is `Outside`, and it becomes a `String` only through a named call that `wb check` lists:

```
export record Outside { … }                  // opaque: no field, no interpolation, no `+`
export fn trust(t: Outside, why: String) -> String
```

- `answer.text`, a tool's `result` and `asText` of a response body are `Outside`.
- A parser takes it as it is (`json`'s `parse` accepts `Outside`), and every string it yields is `Outside` too.
- A view may show `Outside` with a node that draws it as plain text.
- Anything else (a path, a prompt, a request body, a tool's input, a comparison with a `String`, a `persist` field of `String`) needs `trust(<text>, "<why it is safe here>")`.
- `wb check` prints each `trust` call with its reason, so a reviewer reads the list.
