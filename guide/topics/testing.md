# Testing: proof that it works

Bench has no test blocks. You prove a workbench works with five tools, all in a shell (`guide/places/shell.md`).

## 1. Run a function: `wb bench run`

`wb bench run <file>.bench <function> '<json args>'` calls one function and prints its result as JSON. Use it on the helpers your hooks call. `pub` functions of the file are callable:

```bench
bench 1

pub fn mean(xs: [f64]) -> f64 {
  if xs.count == 0 {
    return 0.0
  }
  var sum = 0.0
  for x in xs {
    sum += x
  }
  return sum / f64(xs.count)
}
```

`wb bench run <file>.bench mean '[[1.0, 2.0, 6.0]]'` prints `3`. The args are a JSON list, one entry per parameter.

## 2. Play a Program from a log: `wb bench play`

A log is the inputs a person would send, stamped in seconds. The skeleton's `log.json`:

```bench-shape
{"format": "wb-run-log", "program": "<program>", "seed": 0, "inputs": [
  {"T": "1", "kind": "event", "name": "<event input>", "value": {<the record's fields>}},
  {"T": "2", "kind": "value", "name": "<value input>", "value": <json>},
  {"T": "3", "kind": "param", "name": "<top-level param>", "value": <number>}
]}
```

- `"T"` is seconds as text, a whole number or a fraction: `"1"`, `"1/4"`, `"1/10"`, never `"0.1"` or a number. A value is JSON as its type reads: an enum case a string (`"preview"`), a `vec2` a pair (`[1.0, -1.0]`), a record with no fields `{}`, a union case with no fields `null`.
- The log's `"program"` names the Program. With a log, `--program` is refused; with no log, `--program <name>` picks it. To press a view's own elements instead of writing log rows, use `wb run` (below).
- `wb bench play <program>.bench <log>.json` prints `init`, then each step's `text` and `out` values. Read them: does the state move as the task says? Make your `text` hook say what matters.
- **A workbench driven only by `to:` sliders has no log entry to play**: a log cannot edit the Program. Drive it with `wb run` (`guide/places/shell.md`): `set path=<program>.<key path> value=<literal>`, then `expect`.
- An input the Program does not take, or a value that is not its type, exits 1 naming what it takes.
- `--record <run>.json` writes the hashes; later, `wb bench play <program>.bench --replay <run>.json` exits 1 at the first step that changed. Keep a record to catch a change you did not mean.

For a workbench file, `wb play <workbench>.bench <log>.json`, with input names `<part>.<input>` (`wb play --help`).

## 3. Your own `check` hook: `wb bench build`

A language's `check` hook finds mistakes in a Program beyond types; `describe` words each one (`reference/MODULES.md` `[check.list]`, `[check.describe]`):

```bench-shape
union <Problem> { <case>(at: Site), <case2> }

pub language <B> {
  fn check(p: <B>) -> [<Problem>] { … found.push(.<case>(at: site(p.<list>[<i>]))) … }
  fn describe(e: <Problem>) -> Report {
    return match e {
      .<case>(at) => Report(message: "<what is wrong>", tip: "<what to write>", at: at)
      .<case2> => Report(level: .warning, message: "<…>")
    }
  }
}
```

`wb bench build <program>.bench` runs it and prints `built` or each problem at its place. The page shows the same in the editor. Return every problem, not the first. The skeleton has one.

## 4. Samples: `wb preview`

Each `preview` entry is a state and a Program. `wb preview <program>.bench` draws every view and panel on each, and fails on a trap, a misplaced attribute or a panel that overflows. Write one for an empty Program and one for a full one.

For a workbench file, `wb check` shows what the page shows only in a pane: a view that traps when it renders (W001), a render-check finding (W007), a panel mistake (G003) and a GPU surface the page refuses (R-codes, also `wb gpu`), each with a nonzero exit; `wb play` does not render views.

## 5. Presets and refusals in the manifest

A package's `wb-package.json` may list Programs that must check clean and Programs that must be refused, with the code:

```bench-shape
"examples": ["examples/<preset>.bench"],
"refusals": [{ "module": "refusals/<bad>.bench", "code": "<a check case, or a code like A009>" }]
```

The page lists the examples as presets a person can open, and runs both lists as the package's tests. In a shell, `wb bench check` each example (`ok`) and each refusal (its code, or `wb bench build` for a `check` case). Every listed file is hashed like a module.

## In a `wb run` script: floats and pictures

- `expect out=<output> value=<number>` is exact: a float that reads `135` is not `135.2`. Add `within=<tolerance>`, an absolute difference in the output's own units, or bound it with `above=<n> below=<n>`.
- `expect state=<path> value=<v>` reads any state field, not only an `out` one: `<path>` is `<field>`, `<record>.<field>` or `<list>[<i>]` (a workbench's: `<part>.<path>`), read as Bench text, with the same comparators.
- A `.record` Control has no form to play: `control name=<control> <field>=<value> …` sends its record's fields, a field left out taking the record's default, and a bare `control name=<control>` plays one with no fields (a field named `value`, `press`, `index` or `hold` is the record's own) (`wb help run-verbs`).
- `shot file=<name>.png` writes each pane as it is at that instant, `<name>-<pane>.<ext>`, into a folder that must exist: a panel is a PNG, a view is its markup — `.svg` when its root is an SVG element, `.html` otherwise (the controls are `.html`; open it in a browser, or read its markup) — and each `image` node of a view is written as a PNG of its own, beside the markup. It is the only way to see a picture from a shell; `wb preview` prints text.

## Before you call it done

- `wb bench check --deny-warnings` is `ok` for the Program and each example.
- A log plays the task's story, and its `text` shows the result.
- `wb preview` exits 0.
