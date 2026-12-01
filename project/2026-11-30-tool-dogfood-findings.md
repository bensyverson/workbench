# Blind legs on the built tool package: both wrote it; neither could know what `reveal` takes

*2026-11-30, session 29, task `rB2mvJ`. Packet and records: [scripts/tool-dogfood](../scripts/tool-dogfood/README.md). One task (`bench`: a studio that is not a game, with three warnings), a Sonnet and a Haiku leg, each given the kit's pages, the task, the rules and a check. Run with `scripts/tool-dogfood/run.sh <dir> bench <sonnet | haiku>`; the figures are each run's `metrics.json` and `observed.json`.*

| | Sonnet | Haiku |
|---|---|---|
| Difficulty (own score, 1 to 5) | 2 | 2 |
| Turns, check runs, cost | 14, 3, $0.55 | 40, 5, $0.20 |
| Import written | named | named |
| Declared | `reads: diagnostics`, `acts: reveal` | the same |
| Previews | 6 | 5 |
| Passed the check; given lines kept; massage | yes; yes; none | yes; yes; none |

**What was in question holds.** Neither leg was told the import form, the manifest keys or the preview rule, and both got all three from `kit/API.md`. The unhelpful message for a default import of a tool (found while building the packet) was met by neither.

## What misled them

1. **Which diagnostics can be revealed (both).** `reveal` shows a line of the workbench file only; another file is refused (H019). A diagnostic does not say whether its `file` is that one, so a tool following API.md offers a press that can do nothing. Both made any entry with a file and a line pressable. Filed. The integrator's recommendation, not built: the fact carries `reveal: { file, line }` only on an entry the editor can show, and a tool passes it back as it is.
2. **`text`, and the list's order (both or one).** API.md named `text` and no order. Fixed in the page.
3. **Real facts cannot be previewed (both).** `wb preview` shows a tool's own samples, and nothing runs its view on what the workbench lists, so both typed copies of `wb check`'s output. Filed.
4. **Smaller (Haiku):** no page says what to write for the manifest's `kit`; `wb preview` reports an overflow that the page would scroll, and it did not know which of the two to believe.

**Not covered:** no error was in the studio's own list, and no leg or check pressed anything in a browser.
