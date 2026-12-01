# problems

The studio's worst problem, and how many errors and warnings there are. `import { problems } from "problems"`.

A tool: no part, no Program, no run. Place its view as `problems.view.worst`.

| Fact read | Is |
|---|---|
| `diagnostics` | the workbench's check, in the order the kit lists it |

| Action | With | Does |
|---|---|---|
| `reveal` | `{ file, line }` | the editor shows that line |

| View | |
|---|---|
| `worst` ("Problems") | the counts, then the worst problem in full: the first error the kit lists, else the first warning. With a file and a line, the location is a button that reveals it; without, nothing is pressable. With no problems, it says "Nothing is wrong." |
