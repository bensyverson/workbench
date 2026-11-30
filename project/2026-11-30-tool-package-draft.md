# Draft: a package that is a tool

> **Revised 2026-11-30** after three blind paper legs ("What the legs found", at the end). The change they have not tried: a tool is imported by name, not by default import.

*2026-11-30, session 28 (main thread), task `CwSnJN`. **A draft: nothing here is built.** It spells what [the core design](2026-11-30-core-design.md), "Tools", left open: how a package with no Grammar is declared and how `.show` places it. Every spelling is the integrator's and open to the legs.*

> **Built in part, 2026-11-30, session 28 (leaf `CwSnJN`).** Built: `defineTool` (kit/define; U024), `entry.tool` (kit/package), the import by name and `<tool>.view.<view>` in `.show` (kit/workbench; S405), the `act` send and `checkTool` over previews (kit/panel, kit/view), the Core's `facts`, `act`, `selection` (H018, H019), and the page's tool views (kit/page/host/tool-views.js). **Built after (same leaf):** the editor marks the selection, the load checks every loaded tool's previews (for any text that builds, run or not), `wb preview`, `check` and `show` handle a tool, and `examples/survey/diagnostics` is placed in the survey; its view is `diagnostics.view.problems`. **Seen on the page:** a diagnostic has a line to reveal only when the workbench is running and it is the build's own with a place (a composition warning, say). A text that does not build shows no tool (no layout), and a failed Apply lists its errors with no file or line, since the textarea goes back to the text in force. Differences from the draft: a tool named as a part of the workbench is refused (S405); a part's panel with `act` is W005; a preview must hold exactly the facts the tool reads (W011); `KIT_VERSION` stays `"0.5"`, since no package that loaded before loads differently.

## The draft API

A **tool** is a package that shows facts about the workbench itself and acts on it. It has no Dialect, no Grammar, no Program and no run. Words in angle brackets are yours to choose.

### The package

```
<name>/
  wb-package.json
  <name>.tool.js      the declaration
  <view-file>.js      a panel (kit/panel): export function layout, export const previews
```

The manifest is a package's, with one entry key, `tool`, in place of `dialect`, `grammar`, `ui` and `runtime`:

```json
{
  "name": "<name>",
  "version": "<semver>",
  "kit": "0.5",
  "entry": { "tool": "<name>.tool.js" },
  "modules": ["<view-file>.js"],
  "files": { "<path>": "sha256-<base64>" }
}
```

`<name>` is as any package's (`^[a-z][a-z0-9]*$`). `description` and `lib` are as any package's, and `modules` is exactly the panel files the declaration names. A tool has no `examples`, `refusals`, `tests`, `foreign` or data files: its panels' `previews` are what is checked, so **every view of a tool must have at least one preview**.

### The declaration

The tool file imports `kit/define` and exports one `defineTool` value:

```js
import { defineTool } from "kit/define";

export const <name> = defineTool("<name>", {
  reads: ["<fact>"],
  acts: ["<action>"],
  views: { <view>: { panel: "./<view-file>.js", label: "<label>" } },
});
```

The name given to `defineTool` is the manifest's `name`; the export's name is free, found by value as a Dialect's is. A view of a tool is always a panel. `reads` names the facts its views are handed; `acts` names what they may do. Either may be left out.

### Facts

| Fact | Is |
|---|---|
| `diagnostics` | a list of `{ source, code, severity, message, fix?, file?, line?, text }`; `severity` is `"error"` or `"warning"` |

| Field | Is |
|---|---|
| `source` | what listed it, as a label to group by: `composition`, `package <name>`, `tests`, `page`, `run`, `editor` and others. Not a part's name, and not a closed set |
| `file` | absent, or the workbench file's name, or `<package>/<path>` |
| `line` | absent, or counted from 1 in `file` |
| `text` | the whole diagnostic as the kit prints it, with its code and fix |

The list is live: the view is drawn again when it changes. A clean workbench gives `[]`.

A panel's `layout(snapshot, ui)` gets the declared facts as the snapshot's keys: `layout({ diagnostics }, ui)`. A preview's `snapshot` holds sample facts.

### Actions

| Action | `with` | Does |
|---|---|---|
| `reveal` | `{ file, line }`, both required | the editor shows that line |

Only a diagnostic with both `file` and `line` can be revealed, so give no other a `send`. The editor holds the workbench file: revealing another file is reported as a diagnostic that says so. A tool gets nothing back.

A node acts with `send: { act: "<action>", with: <data> }`. This is the only `send` a tool's view may use, and a part's view may not use it: it has no part, so `control`, `param` and `edit` are refused. A view need not send anything.

A snapshot key that is not a declared fact is not there. An `act` that is not declared, an unknown fact or action, or a `with` of the wrong shape is a diagnostic with a code and a fix, found at load over the previews.

### Placing it

A workbench file imports a tool's export by name, as it does a builder, and places its view in `.show`:

```js
import { <tool> } from "<package>";
// …
  .show({ dir: "row", items: [
    { share: <n>, cell: <part>.view.<view> },
    { share: <n>, cell: <tool>.view.<view> },
  ] });
```

A tool is not a part. It is not called (it is no builder), not handed to `.part`, has no ports, and nothing is wired to or from it. A view is placed once, as any view, in a split or in tabs. A tool cannot be in a stack, and a bare `<tool>` is no cell.

`wb preview <tool folder> <view>` prints each preview, as for a package's panel.

The generated view `"diagnostics"` stays: it is the kit's own, and needs no import.

## Passed over

| Option | When it would be right |
|---|---|
| `import <name> from "<package>"`, which the core design recommended: a second form, to set a tool apart | if legs call a named import like a builder |
| The declaration as data in the manifest, with no tool file | if nothing in a declaration ever needs a function |
| `defineUI(null, …)` instead of `defineTool` | if tools came to have Controls, grips or actions |
| New reserved `.show` strings | never for a package: it cannot add one |

## What the legs found

Three paper legs on the draft's first form, each given START.md, API.md, the workbench, panel and package READMEs, the draft API, the survey workbench file and a task; nothing ran their files. Leg A (Sonnet): a diagnostics list added to the survey page, difficulty 2. Leg B (Haiku): a teaching page with an errors-only list, 3. Leg C (Haiku): counts and groups by source, in a tab, 3.

No leg called the tool, handed it to `.part`, or reached for a Grammar, a `reads` lambda or a `control` send. All three wrote the declaration, the manifest and the placement as drafted.

| Found | Legs | Done |
|---|---|---|
| A named export in the tool file, imported by default: a contradiction | A, C | imported by name |
| `panel.md` says a tool's `act` send is refused | A, B, C | the draft says whose view takes which send; `panel.md` changes with the build |
| What `source`, `file`, `line` and `text` hold | A, B, C | said |
| A diagnostic with no `file` or `line` | A, B, C | said: no `send` |
| Must a tool have previews | A, B | yes |
| Do the declared name and the manifest's match; which export | B, C | said |
| `lib`, data files, `description`, `modules`, a bare cell, `wb preview` | A, B, C | said |
| API.md's list of `kit/define` exports lacks `defineUI` | C | to fix in API.md; `defineTool` joins it with the build |
| A tab's name is the view's label, with no other way to name it | C | left |

The integrator's calls, open to overruling: imported by name; a `reveal` of a file the editor does not hold is a diagnostic, not silence. Not decided: whether the new `entry.tool` key moves `KIT_VERSION` (the builder's call, by the rule the package format already follows).
