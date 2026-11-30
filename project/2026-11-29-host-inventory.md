# Findings: what the host decides

*2026-11-29, session 15, leaf `W2kMis` (container `IE76tR`), for [the direction note](2026-11-29-workbench-in-workbench-direction.md)'s stage 4 and [the workbench language plan](2026-11-29-workbench-language-plan.md). Main as of `76e2d6a`. Inputs: every file in `kit/page/host/` read whole except `widgets.js` and `view-fuzz.js` past its header (outlined by `grep -nE '^(export )?(async )?(function|const|let|class) '`), the READMEs of kit/page, kit/page/host, kit/compose and kit/run, `kit/page/page.js` and `kit/run/scheduler.js` where a row cites them, and [the design probe's findings](2026-11-29-workbench-design-probe-findings.md). This is an inventory, not a design, in the manner of [the view inventory](2026-11-29-view-inventory.md). Nothing was changed.*

**How to read the marks.** **R** means verified by reading the cited file and lines (a hypothesis about behavior, per evidence.md, but the code says it). **P** means verified by a probe or a command I ran (named). **I** means inference: not checked. A row's lines are the function's range in the file as of `76e2d6a`.

**The four places.** The last column of each table says where the decision would live if the host only wired. **record**: the composed record, written by a workbench Program (the default environment is one such Program). **package**: a package's own declarations or code. **tool**: a tool that is itself a part (its pixels a web view in a package, its state its own). **beneath**: under any language, in one of four layers: the *run*, the *scheduler* of tools (what a tool is handed, and when), the *loader*, or the *shell* (the floor that draws a layout and always loads). The shell is my addition to the brief's three; the direction note asks for it ("a minimal shell that always loads"). The column proposes; it does not decide.

## The answer

1. **The host is not thin.** Its README opens "Every decision is the kit's" and `main.js` opens "Thin: every decision is the kit's". I count 70 decisions in it that are in neither the composed record nor a package (`grep -cE '^\| D[0-9]+ ' project/2026-11-29-host-inventory.md`). The host is 3,857 lines of JavaScript (`cat kit/page/host/*.js | wc -l`), not about 4,300 as the direction note and this leaf's brief say; with `index.html` and `host.css` it is 4,056 (`wc -l kit/page/host/index.html kit/page/host/host.css` gives 199).
2. **Most of it is a core that is not yet named.** By file (the totals table): 952 lines are the run seen from inside (`session.js`, `element-events.js`, `view-feed.js`), 634 are a loader and its checks, 308 are a shell that draws a layout, 1,149 are tools (the editor, the controls, params, readouts, traces, the stage and its navigation, the devices, the status line), 301 are a test tool, 80 are dead on the page, and `main.js` (433) is the only file that is mostly wiring. So about half of the host (1,894 lines: the first three groups) belongs beneath any language, and about a third is tools.
3. **Fifty of the 70 decisions would go beneath any language, 13 into tools, 5 into the record, and 2 are a package's**, a row with two places counted by the first it names (``awk -F'|' '/^\| D[0-9]+ /{ if (match($6, /\*\*[a-z]+\*\*/)) print substr($6, RSTART+2, RLENGTH-4) }' project/2026-11-29-host-inventory.md | sort | uniq -c``). The tool rows are coarse, one or two a tool, so the count understates the tools' share of the code and not their share of the rules: the rules a person would trip over (what a rewind does to the text, what makes a new run, what a view is handed and when) are nearly all beneath.
4. **A tool-as-a-part can already read its own part and act on its own part, and nothing else.** A view gets a frozen snapshot of one part (state, params, outputs, reads, Grips, T, paused, live) and can send four events for that part (`wb-control`, `wb-param`, `wb-edit`, `wb-grip`). Of the 21 facts listed below, 4 reach a view today, 13 exist only as host or library calls, and 4 do not exist. Of the 18 actions, 5 reach a view, 9 are host calls only, and 4 do not exist (``awk -F'|' '/^\| [FA][0-9]+ /{ if (match($4, /\*\*[A-Za-z ]+\*\*/)) print substr($2,2,1), substr($4, RSTART+2, RLENGTH-4) }' project/2026-11-29-host-inventory.md | sort | uniq -c``).
5. **The two things the direction note asks to test both hold, with one qualification each.** *Tools sit outside workbench time*: every piece of tool state in the host is already outside the run (the editor's text and history, a draft, the zoom and pan, the selected tab, the scrubber's top, sweeps, test results), and the `page` part's pattern fits every action that acts on a part: the tool is not stepped and what it sends is a logged input. It does not fit the transport: a pause, a step or a scrub cannot be an input in the log it moves. So there are two classes of action, and only one has a precedent. *A broken environment must not lock its author out*: today's floor is `index.html`. The editor and the diagnostics list are static elements that a layout only borrows and gives back; a starting text that does not build still shows both, and Apply of a good text then starts a run (P for the load path, R for the DOM path).
6. **One bug, found by asking what "the same composition" means to the host** (D40): a text that changes only a glue `.frame` edge or a wire's options is installed as if nothing changed. Apply succeeds, the text and the history take it, and the run keeps the old edge or wire (P; reproduction under "Found on the way").

## (a) The inventory

### Loading (`sources.js`, `load.js`, `view-check.js`, and `main.js`'s loading)

| # | What it decides | Where | Mark | Would live |
|---|---|---|---|---|
| D1 | Where a workbench comes from: the query's four keys (`workbench`, `packages`, `profile`, `preset`), paths resolved against the page's URL | `sources.js` `parseQuery` :35-39; `main.js` the URL block :414-432 | R | **beneath** (loader): a host hands the loader sources; which sources it offers is wiring |
| D2 | With no `packages` in the query, a glue's packages are the folders beside it named by its imports | `sources.js` `importedPackages` :46-50; `main.js` :422 | R | **beneath** (loader) |
| D3 | Every package and glue fetch skips the browser cache | `main.js` `fresh` :32 | R | **beneath** (loader), as an option the host sets |
| D4 | Only a manifest's listed paths that `isPackagePath` accepts are fetched; a file that cannot be had is a `LOAD` diagnostic and the package is still handed on | `sources.js` `fetchPackage` :61-83 | R | **beneath** (loader) |
| D5 | An uploaded folder: every folder with a manifest is a package; the glue is the one loose `.js`, or `workbench.js` among several; dot paths are skipped; several glues and no `workbench.js` is a problem | `sources.js` `groupUpload` :103-119; `main.js` :394 | R | **beneath** (loader) |
| D6 | A package's label is its folder's last segment, a bundle's its manifest's name; uploads add to the packages already held | `sources.js` `labelOf` :53, `packageFromBundle` :126-132; `main.js` :392, :400 | R | **beneath** (loader) |
| D7 | One workbench at a time: a new load stops the old session, its devices and its views, resets the zoom, and clears the test results (unless a test is being opened) | `main.js` `run` :66-84 | R | **beneath** (loader): the lifetime of a run and of what hangs on it |
| D8 | Which renderer profile the composition is checked against: the page's menu or the query, never the glue | `main.js` :371, :416; `index.html` :14-15; passed on in `load.js` `finish` :277 | R | **record**: the record already carries `profile` (kit/compose README, "The composed record"), but only a host can set it. The menu offers `canvas` and `gameboy`: a founding example's set |
| D9 | An example's module gets the module scope epilogue; other modules do not | `load.js` `loadOnePackage` :60-63 | R | **beneath** (loader) |
| D10 | A package with any diagnostic is not loaded, and one such package stops the glue from being built at all | `load.js` `loadOnePackage` :73, `loadPackages` :108, `loadWorkbench` :193 | R | **beneath** (loader) |
| D11 | The order of composition: check, stop at an error, plan, build, then drop build diagnostics the check already gave | `load.js` `checkAndBuild` :115-128 | R | **beneath** (loader). The plan lines are kept (`Loaded.plan`) and shown nowhere (P: `grep -n '\.plan\b' kit/page/host/*.js` finds only :121) |
| D12 | A package with no runtime is a `LOAD` error, and compose is then given no runtimes, so its queue and clock checks (S116, S123) do not run | `load.js` `finish` :273-279 | R | **beneath** (loader) |
| D13 | Which UI problems are listed at load: only a UI with views is compiled, and only diagnostics under `views.`; a tile's or an annotation's are left for the panel | `load.js` `uiDiagnostics` :142-159 | R | **beneath** (loader), or kit/compose's check |
| D14 | The render check runs at load when nothing is an error, on the run's first 4 frames, and not again when an edited text is built | `load.js` `withRenderCheck` :169-175; `view-check.js` `LOAD_FRAMES` :83, `renderDiagnostics` :91-122 | R | **beneath** (loader) |
| D15 | How a glue part is built again for a preview: the glue's function is called again with the argument overridden, the whole composition is built, and one part's record is taken; `params` is not read | `load.js` `glueRebuild` :229-235, set at `glueFrom` :220 | R | **beneath** (loader): the `build` a run is given |
| D16 | A preset wires the page's Controls unless it is a test being opened | `load.js` `loadPreset` :287-297; `main.js` `openTest` :127 | R | **beneath** (loader) |
| D17 | A new text is built on the packages already loaded, with the profile of the load before it | `load.js` `reloadText` :328-341 | R | **beneath** (loader): the first half of "write back an edit" |
| D18 | Every diagnostic becomes one shape (`source`, `code`, `severity`, `message`, `fix?`, `file?`, `line?`, `text`); a severity that is not `"warning"` is an error; the host's own code is `LOAD` | `load.js` `hostDiagnostic` :36-40, `loadError` :43 | R | **beneath**: the one diagnostics seam (F5) needs one shape, and this is the only one there is |

### The run seen from inside (`session.js`, `element-events.js`, `view-feed.js`)

| # | What it decides | Where | Mark | Would live |
|---|---|---|---|---|
| D19 | Which parts are a person's: not the page, not a layer. Only these have a text, a panel, a view or events | `session.js` `userParts` :60, `snapshot` :120, `viewEvent` :411 | R | **beneath** (run), read from the record: the `layer` field and the `page` name already say it; a tool part would be a third kind |
| D20 | Every user part's Program text is the one source file | `session.js` `texts` :62 | R | **beneath** (loader): which text a part came from |
| D21 | Everything the host puts in force goes through `inputNow`: a param edit, a preview, a rebuild | `session.js` `setParam` :160, `logRebuild` :212, `putInForce` :229-233 | R | **beneath** (run): kit/run offers both `input` and `inputNow`, and the choice is the host's |
| D22 | **The text is the source of truth and a rewind does not rewind it.** After a scrub or a seek, each part whose record in force did not come from the text gets the text's record again; a failure is said once (H012) and not retried for the same record and params | `session.js` `ofText` :73, `built` :75-79, `restoreText` :242-260 | R | **beneath** (run). The integrator's ruling of 2026-11-27, held only here. The design probe's "whether a text rewinds with the run" |
| D23 | Putting a record in force also logs a param input for each param whose declared value the new record changes | `session.js` `putInForce` :227-236 | R | **beneath** (run) |
| D24 | The furthest time reached (`head`) is the scrubber's top; a scrub is clamped to it; `live` is false below it | `session.js` :90, :118, :148, `scrub` :459, `viewSnapshot` :390 | R | **beneath** (run). The run cannot say it: a rewind drops the inputs after its target (F3) |
| D25 | A scrub and a seek pause the run | `session.js` `seek` :450, `scrub` :458 | R | **tool** (the transport), or **beneath** (run) if it is a rule |
| D26 | What a panel is handed for each part: its state, the run's params, its evaluated tiles, its traces | `session.js` `snapshot` :116-135 | R | **beneath** (scheduler): one feed for views and panels alike |
| D27 | What a view is handed: `T`, `state`, `params`, value outputs only, its own `reads`, the Grips in its frame, its frame's extent, `status: { paused, live }`, frozen | `session.js` `viewSnapshot` :359-391 | R | **beneath** (scheduler): the view contract's snapshot |
| D28 | The frame a Grip's points are in: its own, else the one frame the UI's views draw in | `session.js` `gripFrame` :281-285 | R | **package**: a rule about a UI's declarations, which kit/define could resolve |
| D29 | What counts as a change worth a new snapshot: the state and record by identity, the params, the time, paused, live | `session.js` `viewInstant` :397-401; `view-feed.js` `flush` :81-83 | R | **beneath** (scheduler) |
| D30 | A view is set at most once a display frame; a view that throws is listed once (H015) and shows its part's text until the part is next rebuilt | `view-feed.js` `fail` :53-61, `flush` :67-90; `main.js` :146, :148 | R | **beneath** (scheduler) |
| D31 | A panel that throws is one problem while it repeats, and the frames go on | `session.js` `notify` :145-153 | R | **beneath** (scheduler) |
| D32 | A part's UI is compiled once per record in force | `session.js` `compiledOf` :106-110 | R | **beneath** (scheduler) |
| D33 | What a param input would be refused for, asked without logging it: the run's rule read beside the run (N008, N010) | `session.js` `paramProblem` :187-194 | R | **beneath** (run): the code says so ("the one place the judge reads a rule beside the run") |
| D34 | A view's `wb-grip`: its detail's shape (N012), index 0 by default, commit by default, a commit alone is a whole drag from the Grip's own point, a missing or disabled Grip is H011, one held drag per part, Grip and index | `session.js` `viewGrip` :311-345 | R | **beneath** (scheduler): the action protocol, beside kit/page's `grab` |
| D35 | A stage's event is the shown part's; a view's is its own part's | `element-events.js` `handle` :196; `session.js` `shown` :198 | R | **beneath** (scheduler) |
| D36 | A phase is `preview` or `commit`, and none is a commit; H011 is a warning and every other refusal an error | `element-events.js` `phaseOf` :54, `isPhase` :56, `no` :50; `session.js` `no` :300; `editor.js` `WARNING_CODES` :12 | R | **beneath** (scheduler). The severity rule is written three times |
| D37 | An argument's previews are built at most once a frame, the latest of each target; a failing one is said once | `element-events.js` `handle` :209, `flush` :249-257 | R | **beneath** (scheduler) |
| D38 | A thrown error's code is read from its text: a message that starts `H011 ` or `H012 ` is that code, anything else N012 | `element-events.js` `thrown` :112-117 | R | **beneath** (run or kit/page): the thrower should carry its code |
| D39 | After the record's `viewControls` says which Control a view plays, the page must also have that Control | `element-events.js` `controlEvent` :179 | R | **beneath**: a second gate over a record's answer, kept on purpose (host README, "The four events") |
| D40 | **What makes a new text a new run:** the parts' names, Dialects and layers, each wire's `from` and `to`, `show`, `layout` and `clock`. Anything else is installed as rebuilds of the parts | `session.js` `shapeOf` :23, `install` :576-593 | P | **beneath** (run): whether a run can take a record is the run's to say. The list is incomplete (the bug below) |
| D41 | A stopped session is final and aborts its sweeps | `session.js` `stop` :443, `start` :441 | R | **beneath** (run) |
| D42 | Every held drag is dropped on a scrub, a seek and a new text | `session.js` `dropDrags` :298, :452, :461, :579 | R | **beneath** (kit/page already drops by record identity; this is the host's belt) |

### The shell (`view-stage.js`, `view-layout.js`, and `main.js`'s mounting)

| # | What it decides | Where | Mark | Would live |
|---|---|---|---|---|
| D43 | How a layout becomes a page: tabs open on the first item, the selected tab is page state; a split's cells share by fraction; a stack is one box with each upper view placed by percent and mirrored by the edge | `view-stage.js` `render` :111-131; `view-layout.js` `stackStyle` :14-17, `splitCellStyle` :66-69, `flipVars` :25 | R | **beneath** (shell). The tree is already the record's (`layout`) |
| D44 | The host sizes a framed view: its frame's shape, as large as fits its cell, or the cell's width when it declares `fit: "width"` | `view-layout.js` `frameSlotStyle` :54-59; `view-stage.js` `size` :58-66 | R | **beneath** (shell) |
| D45 | How a view is mounted: its module from its package, its element by tag, a `render` view in the kit's `<wb-view>`; a module that fails is H015 and the part's text | `view-stage.js` `viewSlot` :73-100; `main.js` `moduleUrl` :212-216 | R | **beneath** (shell) |
| D46 | A stack is placed again when a record under it changed | `view-stage.js` `placeStacks` :136-158 | R | **beneath** (shell) |
| D47 | **Which generated views a layout can place:** `controls`, `diagnostics`, `editor` and `text`. `params`, `readouts`, `traces` and `state` show a note | `main.js` `GENERATED` :186, `generated` :217-220; `view-stage.js` `generatedSlot` :103-108 | R | **record**, once each is a tool part: the names are kit/define's (`GENERATED_VIEWS`, `kit/define/ui/layout.js`:10), but which of them are real is the host's |
| D48 | **The default environment:** with no layout, three fixed columns (stage, transport, controls, presets, Why; the parts; diagnostics and the editor). With one, the layout takes the window and the three panes stack in one column | `index.html` :19-56; `main.js` `mountViews` :197-206; `host.css` :101 | R | **record**: this is the default environment Program the direction note describes |
| D49 | What the stage shows when nothing draws: the canvas when the page has a size; else the UI's custom element when its module loads; else the Dialect's text; nothing for a layer, or under a layout with no such element | `main.js` `textStage` :311-348 | R | **record** (what is shown is the layout's to say), with the fallback **beneath** (shell) |
| D50 | A custom element stage is handed `state`, `params` and `text` as properties, every 100 ms, and has three events | `main.js` `textStage` :331-345 | R | **beneath** (scheduler): a second, older feed beside the view's snapshot |
| D51 | Events from an earlier load's session, element or editor reach nothing | `main.js` :143, :146, :210, :335; `editor-panel.js` :38, :97 | R | **beneath** (run): a guard written five times because nothing owns a tool's lifetime |

### Tools (`editor*.js`, `views.js`, `widgets.js`, `ui-eval.js`, `viewport.js`, `stage-*.js`, `input-devices.js`, `pick-data.js`, `status-time.js`, and `main.js`'s panels)

| # | What it decides | Where | Mark | Would live |
|---|---|---|---|---|
| D52 | **Editor:** a release, an action's edits and an Apply are each one step; the unchanged text is no step; writes run one at a time; a text that does not build keeps nothing (H012) and the text before it stays in force; an undo that no longer builds steps back | `editor.js` `keep` :50-59, `inTurn` :37-42, `apply` :85-95, `move` :106-115 | R | **tool** (the editor's history is its own state), over one action **beneath** (A8). The design probe's "what runs while a text has problems" is answered here and nowhere else |
| D53 | **Editor:** a text that builds is installed in the run when the run can take it, else the page starts a new run on it and keeps the editor and its history | `editor.js` `rebuildWith` :150-162; `editor-panel.js` `remount` :61-67 | R | **beneath** (loader). The editor survives a new run only because it is outside the session |
| D54 | **Editor:** a draft held while a write lands is rebased when the two changes are one span each and do not meet; else the draft is kept and the panel says the text changed under it | `editor.js` `rebaseDraft` :134-141; `editor-panel.js` `show` :36-47 | R | **tool** |
| D55 | **Editor:** a load with no Program text shows it read-only with line numbers | `editor-panel.js` `build` :53; `views.js` `codeView` :91-94 | R | **tool** |
| D56 | **Diagnostics:** six lists are merged in a fixed order (the host's problems, the tests', the load's, a halt, the page's, the run's), each printed its own way, redrawn only when the text changes; grouped by source, errors first; the count is tagged bad when any is an error | `main.js` `showDiagnostics` :351-365; `views.js` `diagnosticsView` :12-20 | R | the merge **beneath** (F5); the grouping and order a **tool** |
| D57 | **Diagnostics:** an uncaught error and an unhandled rejection are `LOAD` entries | `main.js` :61-62 | R | **beneath** (shell) |
| D58 | **Transport:** the Pause button resumes a halted page by starting it again; Step pauses first; the scrubber runs from 0 to `head` and is not moved while it has focus | `main.js` :368-370, `panels` :275-278 | R | **tool** |
| D59 | **Status line:** the time, `(paused)`, the shown part's op count. Under clock `"none"` the time is printed as a count of inputs (`seconds × 1000`), not seconds | `main.js` `panels` :274; `status-time.js` `timeLabel` :10-14 | R | **tool**; what T means under each clock is **beneath** (run): the run knows its clock and gives no unit |
| D60 | **Panels refresh at 10 Hz**, or on every notify while paused; views are set per change | `main.js` `PANEL_MS` :21, `onFrame` :148 | R | **beneath** (scheduler): two feed rates for two kinds of tool |
| D61 | **Per part:** its tiles, then Params (open), Traces (closed), State (closed, drawn only while open, as JSON) | `main.js` `buildParts` :225-238, `panels` :287-294 | R | **record** (which tools, in what order) and **tool** (each one) |
| D62 | **Params:** a slider beside a number for a bounded number, in 200 steps; a menu for options; a checkbox; a text box. The editors are rebuilt from the run's values after a refusal and after a scrub | `views.js` `paramEditor` :71-88; `main.js` `refused` :54, `refreshParams` :248-256, :370 | R | **tool** |
| D63 | **Readouts:** which tile components are drawn (`stat`, `check`, `table`, `plot`, `runs`, `text`, `row`, `col`), a number to three places, a chart 220 by 44 pixels | `views.js` `componentView` :43-63, `chart` :23-35; `ui-eval.js` `cell` :29, `shown` :36-47 | R | **tool** |
| D64 | **Traces:** every finite number in a state outside a list is a series; a series drops its points past a rewind | `ui-eval.js` `numberPaths` :77-81, `SeriesStore.add` :61-67; `session.js` `snapshot` :127-131 | R | **tool**. Its history is tool state that follows the run's time by its own rule |
| D65 | **Sweeps:** one per part and component; a rerun cancels the one before and keeps its last result | `session.js` `sweep` :498-514, `sweepKey` :102 | R | **tool**, over a core action (A14) |
| D66 | **Controls:** one form per Control in the page's order, by kind; with `to`, a move previews and a change commits; a target that cannot be written disables every input and says why; a text field's length is capped at 256 by default; an unknown kind is a JSON text box | `views.js` `controlForm` :114-118, `formOf` :135-187, `drawnDisabled` :123-132; `widgets.js`; `main.js` `buildControls` :259-265; `session.js` `forms` :484-490 | R | **tool** |
| D67 | **Pick:** the CSV grammar, what a table is, a row's record, and which package's file a form means (the form's part's Dialect first, then any package that declares the name) | `pick-data.js` `parseCsv` :8-28, `pickTable` :37-51, `pickRecord` :60-72, `dataFileOf` :81-91 | R | **package** (its data and what a row is), read by a **tool** through a seam (F16) |
| D68 | **Stage:** the canvas is backed at its CSS size times the device pixel ratio, or one unit a pixel under a profile with `pixels`; Grips are DOM handles over it; which canvas events are navigation (Ctrl or ⌘ with the wheel, Space with a drag, two touches), the zoom's bounds (0.25 to 16) and its speed | `stage-scale.js` `stageBacking` :16-22; `main.js` `fit` :158-169; `stage-wiring.js` `showGrips` :33-50, `gripHandle` :53-70; `viewport.js` :12-14, `pointer` :63-106 | R | **tool** (a canvas stage is one view among others; its zoom and pan are its own state, not logged) |
| D69 | **Keys and the lock:** a key typed in an input, a menu or a text area is not the page's; else the page's Controls; else Space pans. A window blur lets go of everything. One click unlocks and focuses the stage; a Grip's first press unlocks too | `main.js` `onKey` :373-378, :382, :384; `stage-wiring.js` :61 | R | **beneath** (shell): who gets a key is decided before any tool sees it |
| D70 | **Devices:** the first connected gamepad only; no device plays a keyed Control or a locked page; a device on a Control with `to` commits once it has been idle 300 ms; MIDI is asked for at the unlock | `input-devices.js` `poll` :83-92, `plays` :33, `GESTURE_IDLE_MS` :17, `settle` :62-68; `main.js` :178-181 | R | **tool** (a device adapter is a tool with no pixels: outside time, and what it sends is logged) |

**Presets and tests** are two more tools with no decision of their own beyond what they list: every example of every package is a button (`main.js` `fillPresets` :90-94), a package with manifest tests gets a row, and a failed test opens as its example with the test's log, paused where it failed (`fillTests` :97-121, `openTest` :123-128, `mount` :151, :176). They need F15 and A11 to A13.

### Not on the page

| What | Where | Note |
|---|---|---|
| The generated fuzzer | `view-fuzz.js` (301 lines) | A test tool, not a page's decision. It is in the host because a session is the only way to drive a workbench as a view would (it runs on `view-check.js`'s `headless`) |
| `layoutOf` | `layout.js` (80 lines) | Unused by the page (P: `grep -rl layoutOf kit scripts --include='*.js'` lists `layout.js` and its test only); the view contract retires what it places |
| `editor.writeAll` | `editor.js` :75-79 | No caller (P: `grep -rn 'writeAll(' kit/page` outside tests finds none). It is the write an action's edits would use, and the host runs no action: `runAction` is called by nothing outside kit/page and its test (P: `grep -rl runAction kit`) |
| `Loaded.plan` | `load.js` :121 | Computed at every load, shown nowhere (P, D11) |

### Totals

Whole files, so the sums are exact; `wc -l kit/page/host/*.js` gives each file and 3,857 in all.

| Group | Files | Lines |
|---|---|---|
| The run seen from inside | `session.js` 595, `element-events.js` 259, `view-feed.js` 98 | 952 |
| The loader and its checks | `load.js` 380, `sources.js` 132, `view-check.js` 122 | 634 |
| The shell | `view-stage.js` 195, `view-layout.js` 79, `dom.js` 34 | 308 |
| Tools | `views.js` 187, `editor.js` 162, `input-devices.js` 140, `widgets.js` 124, `viewport.js` 119, `editor-panel.js` 102, `stage-wiring.js` 101, `pick-data.js` 91, `ui-eval.js` 81, `stage-scale.js` 28, `status-time.js` 14 | 1,149 |
| A test tool | `view-fuzz.js` | 301 |
| Dead on the page | `layout.js` | 80 |
| The page's wiring | `main.js` | 433 |

`main.js` by line range (read, not measured by a tool): setup and the problem lists :1-62 (62), loading :63-87 (25), presets and tests :88-130 (43), `mount` :131-183 (53), `mountViews` :184-222 (39), the part panels, controls and lock :223-267 (45), `panels` :268-304 (37), `textStage` :305-348 (44), `showDiagnostics` :349-365 (17), the transport, keys and lock :366-384 (19), uploads :385-411 (27), the URL :412-433 (22). About 170 of its lines are the tools of the table above and about 75 are the loader's; the rest is the wiring a thin host would keep.

The host's tests are 3,783 lines in 30 files (`cat kit/page/host/test/*.js | wc -l`, `ls kit/page/host/test | wc -l`, two of the 30 being fixtures).

### Beneath the host: kit/page is not headless either

Out of the brief's scope, and it bears on the question. `createSession` stands on `createPage` (`session.js` :80), and `createPage` throws without a frame source (`page.js` :47; P: the probe's `createPage`) and always makes a display run (`frames: "display"`, `page.js` :54). So every fact in (b) that the session computes needs a page behind it. The render check and the fuzzer get one by faking it: a frame source ticked by hand and a canvas context that is a Proxy answering every call with nothing (`view-check.js` `headless` :55-68). kit/page also holds decisions that are in neither the record nor a package: when a page is locked (`page.js` :75), which key a Control takes, where a device time lands on T, that a throwing frame stops the loop. I did not inventory them.

## (b) What a tool-as-a-part needs

**Reaches a view** means a view's element gets it in its snapshot or can send it as an event today. **Host only** means it exists as a call a host or a library makes, and no part can reach it. **Missing** means nothing computes it.

### Facts about a run

| # | Fact | Today | Evidence |
|---|---|---|---|
| F1 | The time | **Reaches a view**, as seconds (`snapshot.T`). The exact T and the clock source are host only | `session.js` :387; `kit/run/scheduler.js` :548-552 (`T`, `seconds`, `clock`); `kit/page/page.js` `status` :471 |
| F2 | Paused, and whether the shown instant is the latest | **Reaches a view** (`status.paused`, `status.live`). Halted and locked are host only | `session.js` :390; `page.js` `status` :471 (P: its keys are `T, clock, diagnostics, halted, locked, page, paused, seconds, size, view`; kit/page's README omits `locked`) |
| F3 | The recorded span: how far the run has been, and what lay ahead after a scrub back | **Missing** in the run. The host keeps the furthest time (`head`); the run forgets what came after a rewind's target, so a scrub forward is a new run of the earlier inputs, not a replay of what was recorded | `session.js` :90, :148; `scheduler.js` `rewind` :713. P: the probe ran ten frames, set `board.$.tilt` to 25, ran ten more to 0.304 s (`tilt` 25, one param input in the log), scrubbed to 0.05 and back to 0.304: `tilt` is 0 and the log holds no param input |
| F4 | A part's state, params, value outputs, reads, Grips and frame | **Reaches a view**, for the view's own part only | `session.js` `viewSnapshot` :359-391 |
| F5 | The diagnostics | **Host only**, as six lists in three shapes merged in `main.js`. No snapshot carries one. The run's list is rewound with the run; the page's and the host's are not | `main.js` `showDiagnostics` :351-365; `scheduler.js` :571, :704 (`diagnostics.length = cp.lens.diagnostics`); `page.js` :406; `load.js` :81 |
| F6 | A Program's text | **Host only**. A custom element stage's `text` is the Dialect's `text(state)`, not the Program | `session.js` `texts` :62, :440; `editor.js` :63; `main.js` :342 |
| F7 | The text's sites: where a param, an argument or a diagnostic is in the text | **Host only**, as library calls: a target's call site, and a diagnostic's `file` and `line`. No list of a text's sites exists | `kit/define/sites.js` `siteOf` :125; `load.js` :37; `kit/page/writeback.js` `targetProblem` :188 |
| F8 | Whether a target can be written, and why not | **Reaches a view** in part: a Grip's `disabled` flag, without the reason. The reason is host only | `session.js` :385; `page.js` `writeProblem` :459 |
| F9 | Whether the text in force is the text shown | **Host only** | `session.js` `textInForce` :466 |
| F10 | The input log | **Host only**, and the host shows it nowhere | `scheduler.js` `log` :578, `record` :580. P: `grep -n 'run\.log\|stats()\|\.hashes' kit/page/host/*.js` finds nothing |
| F11 | Why a part was rebuilt | **Host only** (the Why pane) | `scheduler.js` `why` :586; `main.js` :299 |
| F12 | Drops, overflow and slowdowns | **Host only**, shown nowhere | `scheduler.js` `stats` :688 (P: the grep of F10) |
| F13 | The composition: its parts, wires, layout, clock, and what each view may play | **Host only**: the composed record in force | `scheduler.js` `composed` :576; `session.js` `layout` :350 |
| F14 | A package's declarations before a run: its params with their defaults, Controls, views, seams | **Host only**, as loaded objects the host reads directly. A Program of another language cannot read them (the probe's largest gap) | `load.js` `Loaded` :79-90; `main.js` :229-230; `ui-eval.js` `paramValues` :24 |
| F15 | A package's examples and tests, and a test run's results | **Host only** | `main.js` :92, :47; `load.js` `packagesWithTests` :354 |
| F16 | A part's data files | **Host only**; a step gets them as `ctx.files`, a view does not | `pick-data.js` `dataFileOf` :81-91; kit/run README, "What a step is handed" |
| F17 | The page's Controls, each with its form's facts and whether it is disabled | **Host only** (`page.controls()`); a view knows only what its own UI declares | `page.js` :424-426; `session.js` `forms` :484-490 |
| F18 | What an action would be refused for, without doing it | **Host only**: for a Control, a param, an edit. Not for a Grip | `session.js` `viewJudge` :424-427; `page.js` `controlProblem` :428 |
| F19 | A notice of change | **Missing** in kit/run and kit/page. The host has one `onFrame` callback and the feed compares what it last handed over, every frame | P: `grep -rn 'subscribe\|addListener\|onChange\|onInstant\|EventTarget' kit/run/*.js kit/page/*.js kit/compose/*.js` finds nothing; `session.js` :30, :145-153; `view-feed.js` :81-83 |
| F20 | A unit for T | **Missing**: under clock `"none"` T counts inputs, and only the host's status line knows | `status-time.js` :10-14 |
| F21 | Another tool's state: the editor's draft, the selected tab, the zoom | **Missing**: each is a closure's variable | `editor-panel.js` :28; `view-stage.js` :122; `session.js` :113 |

### Actions

| # | Action | Today | Evidence |
|---|---|---|---|
| A1 | Play a Control | **Reaches a view** (`wb-control`), for the Controls the record lets it play | `element-events.js` `handle` :197-202; `kit/compose/view-controls.js` `reachOf` :50 |
| A2 | Set a param | **Reaches a view** (`wb-param`), for its own part | `element-events.js` `param` :120-132 |
| A3 | Write a literal back into the text | **Reaches a view** (`wb-edit`, and any commit): one argument or param of its own part | `element-events.js` :204-215; `editor.js` `write` :69-73 |
| A4 | Drag a Grip | **Reaches a view** (`wb-grip`) | `session.js` `viewGrip` :311-345 |
| A5 | Preview without committing | **Reaches a view** (`phase: "preview"` on each of A1 to A4) | `element-events.js` :54 |
| A6 | Pause, resume, step | **Host only** | `kit/run/driver.js` :50-58; `session.js` :444-447. A view has four events and none is a transport's (`view-feed.js` `VIEW_EVENTS` :11) |
| A7 | Scrub and seek | **Host only** | `session.js` `seek` :449-455, `scrub` :457-464; `scheduler.js` `rewind` :693, `runUntil` :605 |
| A8 | Replace the whole text (Apply) | **Host only** | `editor.js` `apply` :85-95 |
| A9 | Undo and redo an edit | **Host only** | `editor.js` :97-99 |
| A10 | Act on another part | **Missing** for a view by design (`viewEvent` takes the view's own part). A transport, a params tool or a diagnostics tool is not any one part's | `session.js` `viewEvent` :410-413; `view-stage.js` :93 |
| A11 | Load a workbench, a preset, or a test's log as a run | **Host only** | `main.js` `run` :66-84, `openTest` :123-128 |
| A12 | Run the package tests, and cancel | **Host only** | `load.js` `runLoadedTests` :364-380 |
| A13 | Restart the run from the start | **Missing** as an action: a reload builds everything again, and a scrub to 0 drops the log (I: no call is named for it) | `main.js` `loadGlue` :85-87 |
| A14 | Run a sweep, and cancel | **Host only** | `session.js` `sweep` :498-514 |
| A15 | Run a declared action (a file, or edits) | **Host only** in kit/page, and no host calls it | `kit/page/actions.js` `runAction` :29 (P: the grep under "Not on the page") |
| A16 | Set several knobs in one step | **Missing**: `inputNow` takes one entry and stamps each on its own; the host's own put-in-force is a rebuild and then one input per param | `scheduler.js` `inputNow` :640-647; `session.js` `putInForce` :229-233 |
| A17 | Move forward in what was recorded (a redo of the run) | **Missing** (F3) | `scheduler.js` :713 |
| A18 | Unlock the page, take the keys, zoom and pan | **Host only** | `page.js` `unlock` :364, `focus`, `setView` :461 |

### Against the design probe's list

The twelve designers' merged list ("What the core must offer"), item by item:

| Their item | Today's kit |
|---|---|
| Wiring between programs as a thing the core does | **Has**: kit/compose's wires, kit/run's delivery |
| A package's declarations readable before a run | **Has** for a host (F14); **lacks** for a Program of another language and for a part |
| Each knob's default | **Has**: a param's declared `value` in the record, a Control's in its UI (F14) |
| Several knobs set in one step | **Lacks** (A16) |
| The recorded span and moving forward in it | **Lacks** (F3, A17): the host keeps the span's end, and forward is not a replay |
| What runs while a text has problems | **Decided, in the host** (D52, D7): the text before it stays in force; at a load, nothing runs |
| Whether a text rewinds with the run | **Decided, in the host** (D22): it does not |
| Whether a bad starting text counts as broken | **Decided, in the host**: nothing runs, the editor shows the text and Apply can start a run (P: a glue with a wire to an input that does not exist loads with `composed: null` and S111; `createSession` on it throws "the workbench did not build, so there is nothing to run"; `reloadText` of the good text on the same load builds) |
| A notice of change | **Lacks** (F19) |

Of their nine, the kit has three, has decided three more only in the host, and lacks three. Their list misses what the host's code shows a tool also needs: the diagnostics as one list (F5), a text's sites (F7), acting on a part that is not the tool's own (A10), and a place for a tool's own state (F21).

## Found on the way

> **Fixed 2026-11-29 (leaf `43varg`):** `install` now compares the whole composed record but each part's `record`, a wire's `convert`, and a glue edge's `edge` and `line`, so both edits below are a new run (`{ ok: false, reload: true }`, the reason naming "frame edges" or "wires"); `kit/page/host/test/session-record-contracts.test.js` holds the two reproductions. The paragraph below is as found.

**A text that changes only a `.frame` edge or a wire's options is installed and not run (D40).** `session.install` compares two compositions by `shapeOf` (`session.js` :23): part names, Dialects and layers, each wire's `from` and `to`, `show`, `layout`, `clock`. A glue edit outside that list is taken for a change of records only: each part's record is put in force, `install` returns `{ ok: true }`, the editor keeps the text as a step, and the run keeps the composed record it was created with for everything but the parts' records. Reproduction (P), on `examples/render`:

1. Load the glue, start a session on a hand-ticked frame source, run four frames.
2. Change `.frame(plate.frame.c, board.frame.u, { scale: [-6, 6], offset: [195, 62] })` to `offset: [100, 62]`, build it with `reloadText`, and call `session.install(next)`: `{ ok: true }`.
3. `session.stack(<the stack node>)` still places the plate at `left: 0.675`; a fresh load of the edited text places it at `left: 0.2`. `run.composed.frames` holds the old edge and `next.composed.frames` the new.
4. The same with `.wire(board.out.gain, plate.in.n, { delay: true })`: `install` is `{ ok: true }`, the run's wire has `delay: false`, the text's `delay: true`.

On the page this is: edit a frame's offset in the editor, press Apply, and nothing moves until the page is reloaded (I: I did not open the page). I did not file or fix it.

**Two readings of the host's size.** The view inventory counted `kit/page/host` at 2,546 lines of JavaScript at `6699622`; it is 3,857 now, and the direction note's "about 4,300" matches neither count.

## Judgments

*Mine, not measured.*

**The three cheapest decisions to move out first.**

> **Corrected 2026-11-29** (leaf `XEmBZJ`): the first of the three is void. The renderer profile retired with Draw instead of moving (`932a60a` in kit/compose, `aaa2f8e` in the host: the menu, the query key and the parameter), so there is nothing to move into the record. Rows elsewhere in this inventory that speak of the profile or the canvas stage describe the host before that day.

1. **The renderer profile (D8), into the record, by a glue verb.** The record already has the field, kit/page already reads it from the record, and `.clock` is the same move made the same day: a host's choice that became a fact of the composition. It deletes a menu, a query key and a parameter that six functions of `load.js` pass along (`loadWorkbench`, `glueFrom`, `finish`, `loadPreset`, `presetFrom`, `reloadText`).
2. **The param judge (D33), into kit/run.** Eight lines that restate the run's rule beside the run, with a comment saying so and a test that holds the two together (`test/view-judge.test.js`). `controlInputProblem` (`kit/run/control-input.js` :87) is the precedent: a check with no run and no log, exported for a judge.
3. **The diagnostics merge (D18, D56), into one list the session gives.** Seventeen lines and one shape. It is the first seam the first tool needs (the direction note's stage 5 moves the diagnostics view out first), and it needs no reflective part to build: `session.diagnostics()` returning what `showDiagnostics` assembles is a move, not a design.

D40 is as cheap and more urgent, since it is wrong today, but it is a fix before it is a move: someone has to say which changes a run can take.

**The hardest single obstacle.** Nothing in the kit outlives a run. A session is one composed record and one run: `createSession` throws when the text did not build (P), and a text that changes the composition's shape ends the session and starts another (D53). Everything a person would call "the workbench" across those moments lives in `main.js`'s closures and in static HTML: the text and its history, the draft, the diagnostics of a load that failed, the packages, the test results, the editor and the diagnostics elements that are there before any layout (D48, D51). A headless core has to be that object: the thing that holds a text, its packages and its diagnostics when no run exists, and hands a run to the tools when one does. The environment-as-a-Program then meets it at once, because the editor would be placed by the Program it edits: the core must keep the editor's state through the death of the composition that placed the editor, and must have somewhere to put the editor when no composition exists. The reflective seams in (b) are a list of work; this is the part with no precedent in the code. Tools being outside workbench time is the easier half: the `page` part already shows how. Being outside the *run's lifetime* is the harder one, and today only `index.html` does it.

## What I could not verify

- Every **R** is a reading of the code, not a run of it. I did not open the page in a browser; every statement about what a person sees (the floor, the bug's effect on the page) is from the DOM code read.
- The two probes were written in the session's scratchpad, since this leaf may write one file; the integrator kept them under `local/host-inventory-probes/` (gitignored, so they do not travel with the repository): `W2kMis-host.probe.mjs` (the scrub, the members of the run, the page and the session, the broken starting text, `createPage` with no frame source) and `W2kMis-install.probe.mjs` (the bug), each run as `node <probe> <worktree>`. Each loads `examples/render` through `kit/page/host/load.js` as `test/view-judge.test.js` does, makes a session over `view-check.js`'s `headless()`, and prints what the rows quote. The steps under "Found on the way" are enough to write the second again.
- `widgets.js` and the body of `view-fuzz.js` were outlined, not read; a decision in either is not in the table.
- The count of decisions depends on where one row ends and the next begins. I split by what would move together; another reader could make 60 rows or 90 of the same code.
- "Would live" is a proposal for each row. Rows marked with two places are ones where I could not choose.
- That no notice of change exists (F19) rests on one grep of three folders for five names; a mechanism under another name would overturn it.
- That A13 is missing is an inference from finding no call named for it.
