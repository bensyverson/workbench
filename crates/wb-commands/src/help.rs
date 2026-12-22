//! Primers and per-verb help: no preconditions, one worked example each.

pub(crate) const PRIMER: &str = "\
wb: the workbench command line.

Commands
  wb check      does a workbench file's composition fit? (read)
  wb play       run a workbench's parts on one time from a scripted log (read; --record writes)
  wb show       a composed workbench: parts, ports, wires and how each converts, params, edges (read)
  wb preview    lay out a panel or view of a `ui` block with no browser: what overflows, and a picture (read)
  wb gpu        a surface's GLSL and the interpreter's pixels, and whether a GPU readback agrees (read)
  wb bench      work with Bench programs (a small language that gives the same answer everywhere)
  wb bundle     write the single-file page: the core and your Bench files in one HTML file
  wb run        open a workbench with no browser and drive it with commands on stdin (a script, or typed)
  wb export     write a Program or workbench as a folder of C to build into your own tool
  wb package    work with packages: fill a manifest's file hashes
  wb help       the guide's pages, a recipe, a trap, what a finding's code means or a kit package's signatures: `wb help topics`

Start here
  wb bench check <file.bench>      does it check?
  wb check <workbench.bench>       does the workbench compose?
  wb preview <file.bench> [<view>]   does a panel fit its sample situations?
  wb help A056                     what a finding's code means, its usual cause and its fix
";

pub(crate) const WB_RUN_HELP: &str = "\
wb run <file> [--json] [--layouts] [--size <w>x<h>]... [--diagnostics] [--book] [--package <folder>]... [--deny <capability>]... [--now <instant>] [--store <file>] [--responses <file>] [--policy <file>] [--live <origin>|models|server:<name>]... [--live-most <n>] [--settings <file>] [--out <dir>] [--engine tree|c]

Opens a Program or workbench as the page opens it, with no browser, on a clock that moves only when a command says
so, and drives it with commands read from stdin, one a line. It prints the `names` of everything addressable first, then
each command's block: `> <command>`, its rows, and `ok`, `note:` or `error <code>: <message>` with a tip. The file is
checked first, as `wb bundle` checks it (findings print, an error stops: exit 1), and the packages it uses are found
as `wb bundle` finds them. Blank lines and `#` comments are skipped. A line is `[@<T>] <verb> <arg>=<value>...`
(`names` lists the targets; a wrong verb lists the verbs); `@<T>` runs the command at that time of the run.
Not a terminal (a script piped or redirected): every line is read, run by the batch rule, and the answer ends with
`<n> ok, <n> failed, <n> cascaded`. A failed assertion (`expect`, `diagnostics` with an error row; an `expect` refused for its arguments too: an
unknown subject, a bad comparator value, comparators that conflict) changes nothing, so the next lines run. A failed act (a gesture, `control`, `set`, a line that does not parse) leaves the run in a state the
script did not mean, so each later act and assertion is reported `cascaded: not run (line <n> failed)`.
A trap that stops the run fails the command that ran into it (its code, `N015`) and stays listed in `diagnostics`, which
runs even then.
A terminal: each line runs when typed and a failure does not end the session.
--json           one JSON object per command (its canonical line, its rows by kind, its status), then a summary
                 object `{\"ok\", \"failed\", \"cascaded\"}`; the same result the text prints
--engine c       play the hooks compiled: emitted C built by `cc`, `clang`, `gcc` or $WB_CC and run as a child process
                 (exit 5 with no compiler); `tree`, the default, is the page's walker. The state hashes are the same.
                 Built binaries are cached in WB_C_CACHE, else `$XDG_CACHE_HOME/wb/c`, else `~/.cache/wb/c`; when none
                 can be written a folder under the temporary one takes their place and stderr says so
--diagnostics    run `diagnostics` before stdin
--layouts        run `layouts` before stdin; with --size <w>x<h> (repeat for each), at those sizes. Findings are information
--book           run each page of `book/` beside the file on a fresh session, its `wb:` links in order, before stdin; a link refused or trapping fails the run (exit 1) naming page and line.
                 It does not end the run, which goes on reading commands from stdin: redirect `< /dev/null` when only the book is to play
--package <folder> a package the file uses: its manifest and every file it lists, as `wb bundle --package` takes it (repeat for each);
                 without it `packages/<name>/` is found beside the file or above it
--deny <capability>  the simulated host does not offer it (`host.file.pick`, `host.date`, `host.store`, `host.file.save`, `host.image`, `host.net.call`, `host.model`, `host.tool`; repeat for each):
                    a Program that uses it runs without it, and a call the place lacks would refuse the run (N026). `wb check` prints what a file uses
--now <instant>  the wall clock a `WallTime` reads at the start, `<yyyy>-<mm>-<dd>T<hh>:<mm>:<ss>` and a zone (`Z`, `+<hh>:<mm>`, `-<hh>:<mm>`);
                 it moves with the run's T. Without it, 2026-01-01T12:00:00Z; the `now` verb moves it later
--store <file>   what a Program's `persist` fields keep between runs: a JSON object by field, read at the start (a missing
                 file is empty; one that is not an object is refused) and written when a command changes one (a `store` row
                 says which). `expect store=<field>` reads it. Without it nothing is kept
--responses <file>  answers to `Fetch`, `Ask` and `Invoke` requests (simulated: a tool, the network and a model are reached only by `--live`): a JSON array of rows
                 {\"request\": \"fetch\", \"to\": \"<origin>\", \"method\": \"<method>\", \"path\": \"<path>\", \"tag\": \"<tag>\", \"outcome\": \"done\",
                 \"status\": <n>, \"headers\": {..}, \"body\": \"<file beside it>\"}, or
                 {\"request\": \"ask\", \"tier\": \"<tier>\", \"contains\": \"<words in system or a message>\", \"tag\": \"<tag>\", \"outcome\": \"done\",
                 \"text\": \"<answer>\", \"truncated\": <bool>, \"by\": \"<tier or preferred>\", \"model\": \"<name>\"}, or
                 {\"request\": \"invoke\", \"server\": \"<server>\", \"tool\": \"<name>\", \"contains\": \"<words in input>\", \"tag\": \"<tag>\", \"outcome\": \"done\",
                 \"result\": <JSON>} (or \"results\": an array, a text each, or \"body\": a file's text); for each kind, \"outcome\": \"refused\" or \"failed\" with \"why\".
                 `to`, `method`, `path` (the query is not matched), `tier`, `server`, `tool`, `contains` and `tag` are optional. Or a run record. A request takes the
                 first unused row of its kind that matches; one that none matches is refused `notOffered`, listed, and exits 1. A file
                 that does not read exits 4. `respond` comes first. With no answer a request is refused `notOffered`. A run calls only the
                 endpoints and tools and asks only the models of the file as it was opened, and answers what still waits when the script ends.
                 Past a `limit` on the `Endpoint`, `Model` or `Tool`, a request is `.refused(why: .limited)` whatever `respond` or a row
                 says; the windows follow the clock `now` sets
--policy <file>  the writes allowed, for a place with nobody to ask: `{\"allow\": [{\"request\": \"fetch\", \"to\": \"<origin>\", \"method\": \"<method>\",
                 \"path\": \"<path>\"}]}`, or `{\"request\": \"invoke\", \"server\": \"<server>\", \"tool\": \"<name>\"}` (both needed). `method` and `path` are
                 optional; the query, the headers, the body and the input are not matched. A write
                 (a fetch that is not `get` or `head`, a tool that does not say it `.reads`) no row allows is refused `declined`, whatever `--responses` or `respond` would
                 answer, and a note lists it; one a row allows is answered as without this flag. A file that does not read
                 exits 4. Without this flag, the responses answer for the person too
--live <origin>  the Program's fetches to <origin> are performed for real, by the system's `curl`; repeatable, and there is no word
                 for all. An origin the Program has no endpoint for exits 4; no `curl` exits 5. A queued `respond` still comes
                 first; a row of `--responses` answers only other origins. A write needs a `--policy` row (else it is
                 `.refused(why: .declined)` and a note gives the row). With `--store` the kept values are written before a write
                 leaves. The clock starts at the real time unless `--now`. No redirect is followed. What the opening asks
                 for waits for the script's first line (or its end), `--diagnostics` or `--layouts` before it or not
--live models    the Program's asks go for real to the models the settings name: the row its `prefer` names, else its tier's
                 (also after nothing was sent or a 404, with a note; never for `fallback: .refuse`). No `--responses` row
                 answers an ask. A `Model` with no usable row, or one that searches, exits 4. No policy is needed
--live server:<name>  the Program's calls to the tools of the server `<name>` are made for real, by the program or the
                 URL the settings name for it; repeatable. A server the Program has no `Tool` of, one with no row and a
                 tool it does not list exit 4; one that does not start or answer exits 5. A `.reads` the server does not
                 say only reads is a write, and needs a `--policy` row. `--deny host.tool` starts no server
--live-most <n>  the most requests one run sends for real, reads and writes, 1 or more; 100 without it. Past it a
                 request is `.refused(why: .limited)` and a note says so once. A model's request and a tool call count
                 too. Goes with `--live`
--settings <file>  where each secret may be sent and where its value is, where models are served and where servers of
                 tools are, for `--live`. It names programs that `wb` runs, so use only one you wrote or have read:
                 `{\"secrets\": {\"<name>\": {\"origin\": \"<origin>\", \"env\": \"<VARIABLE>\"}},
                  \"models\": {\"<tier or preferred name>\": {\"api\": \"<chat or messages>\", \"url\": \"<base>\", \"model\": \"<name>\", \"secret\": \"<name>\"}},
                  \"servers\": {\"<name>\": {\"command\": [\"<program>\", \"<argument>\"], \"env\": [\"<VARIABLE>\"]},
                               \"<other>\": {\"url\": \"<url>\", \"secret\": \"<name>\"}}}`. Without it, `$XDG_CONFIG_HOME/wb/settings.json`, else `~/.config/wb/settings.json`. A
                 secret with no entry for its origin, or a variable not set to 8 to 8192 visible ASCII characters, exits 4
--out <dir>      where a `Save` writes its files (the folder is made; the first save of a name replaces a file of that name from before the run, and a second save of one name within the run is numbered —
                 `report-2.csv`, then `report-3.csv`, skipping a number the run has used — so a run's own output is never lost), and where the files a command makes (`record file=`, `shot file=`) land. Without it a save
                 is listed (an `effect` row) and answered `done`, and nothing is written. `respond` answers otherwise;
                 `expect saved=<name>` reads what was saved
Each verb's arguments, units and windows (what `press` and `hold` hold, `within=`, which audio an `expect` reads): `wb help run-verbs`.
A file a command makes (`record file=`, `shot file=`) is written at the path as named, relative to this folder; with `--out <dir>` it lands inside that folder, its folders made.
Exit 0 every command ok (notes, warnings and layout findings are not failures); 1 a command failed, or the file does not
check or build; 2 usage, or a script line that does not parse (bad grammar, reported by its line number; wins over 1; an `expect` refused for its arguments is exit 1); 3 a budget ran
out; 4 the file or a package cannot be read, or a file a command makes cannot be written; 5 setup (no core to run).

example
  wb run counter.bench < session.txt
  # session.txt
  # the counter: print a view at 1 s, let time pass, assert its text, check the page
  @1 print pane=board
  wait for=0.5
  expect text=counter has=\"n = \"
  diagnostics
  # a link of the book, as its `wb:` line says
  wb:print?pane=board
";

/// `wb check --help`, with the kit's profiles listed.
pub(crate) fn wb_check_help() -> String {
    let profiles: Vec<&str> = bench_ir::profiles().iter().map(|p| p.name).collect();
    WB_CHECK_HELP.replace("@PROFILES@", &profiles.join(", "))
}

/// `wb bench check --help`, with the kit's profiles listed.
pub(crate) fn bench_check_help() -> String {
    let profiles: Vec<&str> = bench_ir::profiles().iter().map(|p| p.name).collect();
    CHECK_HELP.replace("@PROFILES@", &profiles.join(", "))
}

const WB_CHECK_HELP: &str = "\
wb check <file> [--workbench NAME] [--target PROFILE]... [--json]

Checks a workbench file: the file and every file it `use`s, then builds every part, then composes
each workbench (or the one named) and judges its wires, loops, queues, params, clock, edges and
frame conversions. Read verb: it changes nothing. A part's own problem stops its workbench's checks.
Prints one row per finding (`file:line:col CODE message`, then `  tip: ...`), then `N findings in <file>`;
or, when every workbench composes, one `checked <file>: workbench <name>: P parts, W wires, ...` row each.
Warnings print beside the rows and do not change the exit code.
Exit 0 when each composes, 1 when a finding is an error, the file does not check or build, or it holds
no workbench, 2 usage (`--workbench` names none of the file's), 4 when the file cannot be read.
--workbench NAME  check only that workbench (default: every workbench of the file)
--target PROFILE  also hold what each part's Program runs (its clock, init, step and text hooks and all they
                  call; not its views) to a target profile: a need the target lacks is an error (R001, R002,
                  R004, R006, R007, with the cause and the call chain), one it emulates a warning (R010). Give
                  it again for another profile. The profiles: @PROFILES@
                  A profile with limits (esp32-c3) also prints, per part, `target <profile>, part <part>: memory
                  at least <n> of <limit> bytes, stack about <s> of <stack> bytes at depth <d>`, and refuses a
                  part whose least memory is past a hard limit (R011).
                  A package whose manifest says \"targets\": [<profile>] is held to those the same way.
                  Every check prints a `needs:` line (what the Program asks of its target) beside `uses:`
                  After `uses:`, a line for each place that cannot perform all of it (a plain page, a
                  Claude artifact, `wb run --live`), and one naming the preferred models for which an
                  artifact's own model answers. `--json` has them as `places`, when there are any.
--json            {\"ok\", \"workbenches\", \"diagnostics\", \"problems\", \"uses\", \"needs\", \"limits\"}; a diagnostic has
                  wb-base's shape, a `file` and its `workbench` (none for a warning of the file itself); `problems`
                  are the build's warnings; `uses` and `needs` are lists by workbench (`needs` is `null` for a
                  workbench whose needs are unknown: a part's hooks did not lower); `limits` the `target` lines'
                  figures by workbench ({target, part, memory, memoryLimit, stack, stackLimit, depth})

example
  wb check camera.bench
  wb bench check logger.bench --target full
  wb bench check logger.bench --target esp32-c3
";

pub(crate) const PREVIEW_HELP: &str = "\
wb preview <target> [<view>] [--state <name>] [--size <w>x<h>] [--png <file>] [--markup] [--json]

Lays out a panel or view of a Bench file's `ui` block on its sample situations, with no browser; with no <view>, every
panel and view on every sample. Read verb: it changes nothing but the picture files you ask for. <target> is a Bench
file with a `ui` block (checked first; the packages it `use`s are found as `wb bench check` finds them); <view> is the
name of one of its panels or views. A sample is a `preview <sample>() -> (<State>, <B>) { return (<state>, <B>().<step>(...)) }`
entry of the same block: a state and a Program, with no view and no size; every one is used, or the one `--state` names.
A file with no previews cannot be previewed.
A panel prints, per sample, `<view> · state <name> · <w>x<h>`, its boxes as `<type> <x>,<y> <w>x<h>` with their text
and props, its mistakes (G codes, which fail the run) and its problems (overflow, clipped, empty, squeezed,
unmeasured: information, never a failing exit), each with its path and a fix that was tried on a copy and works. Text widths are the monospace bound, never narrower than a real
face, so a panel that fits here fits in the page. A view prints one summary row of its nodes (elements by tag, text
nodes, characters), its gestures as written in a view (`on: send(pick, {node: 2})`, `on: hold(keys, 60)`,
`drag: ...`, `over: ...`) and what the render check finds (W007, G008). A sample has no run, so no place is held.
--state <name>   only this sample
--size <w>x<h>   a panel's cell in whole pixels, 1 to 4000 a side (default: 360x240, the default cell of wb-panel)
--markup         print a view's nodes as indented markup too (it can be many KB; the default is the summary row)
--png <file>     write the picture of each panel sample: the cell as first seen, then each scrolling box that holds
                 more than it shows, problems outlined and numbered as the text numbers them (at most 32 pictures a
                 sample; the tabs past that are named). One picture is <file>; else <file> with -<view> (where
                 several views), -<state> (where several samples) and -tab<n> before .png. Files there are replaced.
                 It shows where things are, not how the page looks
--json           {\"ok\", \"target\", \"view\" (null for every view), \"states\": [{view, name, header, clean, lines, pictures}]}
Exit 0 no mistake or finding fails (layout problems are printed and do not fail), 1 a panel's mistake or a view's
render finding remains, 2 usage (the message lists the views or samples there are),
4 the target cannot be read, does not check, or a picture cannot be written, 5 wb itself failed.

example
  wb preview survey.bench tally --state tight --png tally.png
  wb preview survey.bench --size 170x110
";

#[cfg(feature = "gpu")]
pub(crate) const GPU_HELP: &str = "\
wb gpu <file.bench> --grid <n>|<w>x<h> [--program <name>] [--view <name>] [--surface <n>] [--set <p>=<v>,...]...
       [--passes <n>] [--readback <file>] [--no-reference] [--tolerance <x> --reason <text>] [--pixels] [--pixel <i>,<j>] [--json]

The GPU parity check's half that needs no GPU. For a surface of a Bench file's view (the first Program's first view's first
surface, unless named) drawn on a grid of pixels, prints the GLSL with its line map, the uniform table and the words a draw
sends, and the reference: the IR interpreter's color at each pixel's center (rows from the bottom, as GL reads them back).
With `--readback <file>` it compares instead: the file is the GPU's RGBA32F floats, little-endian, every set's grid in
order, and the answer is the worst difference with its param set, its pixel and component, the `return` its color came
from (in the Bench text and in the GLSL, through the line map), and whether every alpha read back exactly 1. Read verb:
it changes nothing. scripts/gpu-parity draws the shader in a browser and writes the readback.
The figure is the kit's 1e-3 per color component, alpha exactly 1. `--tolerance <x>` takes another only with `--reason`:
without one it is refused.
--grid <n>|<w>x<h>    the surface's size in whole pixels, 1 to 4096 a side (required)
--program <name>      the Program whose state the view is called on (default: the first)
--view <name>         the view (default: the first with a surface)
--surface <n>         which surface of the views, in document order from 0 (default 0)
--set <p>=<v>,...     one param set: each name is written as the literal of that param in the Program (`angle=2.4`, or
                      an address like `swirl.angle.value`), the way a slider writes it; repeat for more sets (default:
                      the file as written, one set). Every set must compile to the same shader
--passes <n>          for an `accumulate` surface: the reference is the f32 mean of the shader
                      over the passes 0 to n - 1, summed in pass order, then `show` (default: the surface's own `passes`;
                      a surface that does not accumulate refuses it). It runs n x pixels interpreter calls
--readback <file>     compare this readback with the reference; exit 1 when it is not within the figure
--tolerance <x>       another figure than the kit's, with --reason
--reason <text>       why this case cannot meet the kit's figure
--pixels              print every reference pixel, not five samples
--pixel <i>,<j>       the pixel debugger's CPU form: instead of the report, one pixel's steps on the IR interpreter (each
                      expression and statement of the surface's function and the author's helpers it calls, with its Bench
                      line and column, its value and the locals it touched) ending on the color. With `--readback` (a grid per
                      set, or one pixel's four floats per set) it adds the GPU's value of that pixel and holds it to the
                      figure (exit 1 outside); without one it says the GPU value was not read.
                      `node scripts/gpu-parity/cli.js pixel` draws and reads it in a browser (sleepy)
--json                the shader (glsl, lineMap, table as hex), the figure and each set's words and reference floats; with
                      --readback {ok, worst, alphaMisses, text}
--no-reference        with --json and no --readback: leave each set's reference out, and do not compute it (it can take
                      minutes; a later --readback computes it)
Exit 0 within the figure (or no readback to compare), 1 outside it or a surface the GPU refused, 2 usage, 4 the file or readback
cannot be read or the file does not check, 5 wb itself failed.

example
  wb gpu examples/fields-live/fields.bench --grid 150 --set angle=2.4,cx=75,cy=75 --set angle=-5.5,cx=40,cy=110 --json
";

pub(crate) const WB_SHOW_HELP: &str = "\
wb show <file> [--workbench NAME] [--json]

Shows a workbench as the composition plans it. Read verb: it changes nothing. Checks and composes
first; a workbench that does not compose prints its findings (as `wb check`) and exits 1.
Rows: `workbench <name>  clock <none|display>`; `part <name>  <package>  clock <demand|frame|tick ..>`
with its `in`/`out` ports (the address a log or a wire writes, the port's kind, its Bench type, `max`
or `last`, `names`, `required`) and its `frames`; `wire <from> -> <to>  <kind>` with `delay` and
`overflow` and, indented, its `types`, `rename`, `set`, `convert` and `queue`; `paramwire`;
`param <name>  <kind>  read by <parts>`; `edge <from> -> <to>  scale  offset`; `order` (the order
parts step in within an instant); a count line.
--workbench NAME  which workbench, when the file holds several
--json            the composed record, as `wb-workbench` keeps it (`\"format\": \"wb-composed\"`)
Exit 0 shown, 1 does not compose (or no workbench), 2 usage, 4 file unreadable.

example
  wb show survey.bench --json
";

pub(crate) const WB_PLAY_HELP: &str = r#"wb play <file> [<log.json>] [--workbench NAME] [--seed N] [--until T] [--last] [--record FILE] [--engine tree|ir|lir|wasm|c] [--hash-every step|checkpoints|end] [--json]
wb play <file> --replay <record.json> [--engine tree|ir|lir|wasm|c] [--bisect] [--json]

Runs a workbench's parts on one time (`wb-run`'s composed run) and prints what each part does. A read
verb, unless you pass --record. Checks and composes the file first (as `wb check`); one that does not
compose prints its findings and exits 1. Prints:
  init                                   each part's `init` hash, `text`, outputs
    <part>  hash <sha256>
      text / out <name> = <json> / emit <port> <json>
  @ <T>                                  one block per instant at which a part stepped, each part that
    <part>  hash <sha256>                stepped with its `text`, outputs and the event records it sent
  note <code> at <T>: ...                a delivery a part refused, noted with its wire (the run goes on)
  ran to <T>: N instants
No request is performed here: a `note:` says so. Every part steps once at 0, in wire order (a producer before its consumer). With `.clock(.none)` only
demand parts run; `.display` runs headless on the nominal grid. Time is exact seconds.

<log.json> is the log format a run keeps its inputs in, its "program" the workbench's name:
  {"format": "wb-run-log", "program": "<workbench>", "seed": 0, "inputs": [
    {"T": "1/2", "kind": "event", "name": "<part>.<event input, or a union port's case>", "value": {<the record's fields>}},
    {"T": "1/1", "kind": "value", "name": "<part>.<value input>", "value": <json>},
    {"T": "2/1", "kind": "param", "name": "<slider>", "value": <number>},
    {"T": "3/1", "kind": "target", "name": "<part>.<builder place>", "value": <json>} ]}
An input a wire feeds is refused (exit 1, N011, naming the wire), as is a slider a param wire feeds; a
port per declared name is addressed `<part>.<port>.<name>`. With no log, a file of one workbench plays
it; with several, pass --workbench <name> (and --seed N, default 0). The log holds both when there is one.

--until T       run every instant up to T seconds: `3/2`, `2` or `1.5`. Default: when no part is on a clock,
                until no instant is due; else the last input's stamp (0 with no inputs)
--last          print init and only the last instant
--record FILE   also write the run's record (log, init hashes, each instant's part hashes) to FILE
--replay FILE   run the record's log again on this source and compare every hash: exit 0 when the same,
                exit 1 (N005, with the instant) when not. A part that trapped in the run is named (and listed
                under "stopped" in --json), still exit 0. Takes no other run flags. The hashes are of the parts'
                state, so an edit of a text that leaves every state as it was (a `text` hook's wording) replays
                the same. A record carries each package file an edit in it rebuilt on (`wb run`'s `record`), and
                the replay rebuilds on those texts, not the folder's.
--hash-every H  how often the state is hashed: `step` (after every step, the default: a hash of a large state
                costs milliseconds), `checkpoints` (at each checkpoint, rebuild, stop and the end: what the page
                does) or `end` (rebuilds, a stop and the end). A step that kept no hash prints `hash -`; the record
                says `"hashEvery"`, and a replay recomputes exactly where the record has a hash
--bisect        with --replay: when a hash differs and the record kept none between it and the last that agreed,
                reruns that interval per step on the engine asked for and on a reference (`tree`, or `ir` when
                `tree` is asked for) and names the first step they differ at, or says they agree there (the
                record then comes from another build or edit). A record keeps no hash between its checkpoints, so
                one engine alone cannot name the step
--engine E      what runs each part's hooks: `tree` (bench-eval, the default), `ir`, `lir`, `wasm` or `c` (compiled, state resident; `c` builds it
                with `cc`, `clang`, `gcc` or $WB_CC and runs it as a child process; its binaries are cached in WB_C_CACHE, else
                `$XDG_CACHE_HOME/wb/c` or `~/.cache/wb/c`, and a folder under the temporary one when none can be written); the hashes are the same
                (a part that fell back says so: a `note:` row, and "fallbacks" in --json)
--json          one JSON line: {ok, workbench, seed, clock, engine, init, instants: [{T, parts: [{part, hash,
                text, outputs, emitted}]}], instantCount, T, notes, stopped, capped, recorded}, plus fallbacks; with --replay
                {ok, workbench, instants, diverged, fallbacks, stopped}
Exit 0 ran (or replayed the same); 1 a part trapped (its rows up to it print, the others go on), the file does
not compose, an input is refused, or a replay differs; 2 usage; 3 more than 100000 instants were due; 4 the
file, log or record cannot be read or is not a run log or record.

example
  wb play camera.bench log.json --record run.json && wb play camera.bench --replay run.json
"#;

pub(crate) const EXPORT_HELP: &str = "\
wb export c <file.bench> [--program <name> | --workbench <name>] [--out <dir>] [--budgets keep|strip] [--platform cli|esp32-c3|macos] [--build]

Writes a Program, or a composed workbench, as a folder of C that a C program of yours builds into a command-line tool.
The file is checked and built first as `wb bench build` does (a finding prints and the exit is 1). A file with one
Program, or one workbench and no Program, needs no name; with more, `--program <name>` or `--workbench <name>` picks one.
The folder holds, with `<name>` the Program's `let` (a workbench's part has a pair of its own):
  <name>.h, <name>.c    the API (read the header first: it says how to open, give, step and read) and the code
  wb.h, wb_cli.h        the status codes and host table every export shares; the CLI platform's functions
  platform_cli.*        the CLI platform: files, the clock, a store file as `wb run --store` keeps it, saves into a folder
  hash.*, json.*        the state hash and the JSON codec the platform and the record read with
  bench_math.*          only when the code calls sin, pow and the rest
  platform_pictures*.c, vendor/   only when a Program asks for `Decode` or `Encode` (PNG and JPEG: Wuffs and stb_image_write)
  README                what to include and the one `cc` line, which is also printed
You write `main.c`. The build, from inside the folder with no `-I`, is the printed line: `cc -std=c11 -O1 -ffp-contract=off
-o <name> main.c <name>.c ... -lm`. `-ffp-contract=off` is required: a compiler that fuses a multiply and an add changes
a float result and the state's hash. Any C11 compiler works.
--program <name>   the Program (a `pub let` of a language's root builder) to export
--workbench <name> the workbench (a `pub let` of a `Workbench` chain) to export: one `<name>_step` runs every part, in wire order.
                   Only `.demand` parts are served; a part with a `.tick` or `.frame` clock, a `WallTime` or a port per
                   declared name is refused, named
--out <dir>        the folder (made if absent); default `<name>-c` in the working folder. Files of the same names are replaced
--budgets keep|strip  `keep` (default) counts steps and cells as the interpreter does and traps past the budget; `strip` leaves
                   the counting out (a run goes on past where `wb run` would stop it; every other trap stays)
--platform cli|esp32-c3|macos  `cli` (default) is the folder above. `esp32-c3` and `macos` are below
--build            compile each source to an object in `<dir>/obj/` with the compiler `wb run --engine c` finds (`cc`, `clang`,
                   `gcc` or $WB_CC, after its conformance check); a compiler's warnings print
Refused, with the cause named: a finding in the file, a Program with a type or a port that has no C form, an import the C
build has no library for, a name that is one of the folder's own files (`hash`, `json`, `wb`, ...), a workbench part with a
clock or port above.
--platform esp32-c3: an ESP-IDF project for the ESP32-C3, one Program (default folder `<name>-esp32-c3`). The Program is first
held to the profile as `wb bench check <file> --target esp32-c3` holds it, and refused what that refuses (R011: more memory
than the chip has). The folder has `CMakeLists.txt`, `sdkconfig.defaults`, `run.sh`, a README and `main/` with the generated code and the
platform. You write `main/main.c` (turn an input line into gives: `main/wb_esp32.h`); the folder builds without it, and a
second export leaves it alone. `./run.sh input.txt` builds, runs under QEMU with the lines and leaves `out/console.log`,
`out/record.json` (`wb bench play <file> --replay out/record.json` checks it) and `out/saved/`. Needs ESP-IDF and
Espressif's QEMU. Exit of run.sh: 0 ran to `end`, 1 trapped, refused, out of memory or a failed build, 2 usage, 3 QEMU
timed out, 5 no ESP-IDF or QEMU. Not offered on the chip: a store, files in, pictures; a Program with `Decode` or `Encode`
is refused. `--build` is for `cli` only.
--platform macos: a Mac app, one Program (default folder `<name>-macos`): the folder above (its unit, header, CLI platform and picture
codecs) plus `platform_macos.m` (the window), `platform_macos_run.c` (the run on a thread of its own, paced at the Program's clock,
with the record and the saves), `wb_macos.h` (the seam) and `wb_app.h`. The build line prints with it (`cc ... -fobjc-arc ... -framework
Cocoa -framework QuartzCore`). You write `main.c`: `wb_macos_draw` to fill the picture from the state, `wb_macos_key` and
`wb_macos_pointer` to give input, `wb_macos_setup` for the title and size; each is optional and the folder builds and opens a window
without it, and a second export leaves it alone. The app takes `--frames <n>`, `--headless` (no window server), `--record <path>`
(`wb bench play <file> --replay <path>` replays it), `--shot <path>` (a PNG of the last picture), `--report`, `--memory`, `--saves`,
`--open`, `--do <step>:<action>` (plays a Control or a key with no window) and `--shown`; its README says them. A Program's File
inputs are offered from the File menu and by a drop. The window has a panel drawn from the Program's own Controls (a slider, a
toggle, a pop-up, a button or form for a record, held buttons) and the Controls' `keys:` are the keyboard, with the page's hold
rules; a `to:` Control is left out (an app has no source to write). No audio, Metal or signing yet. `--build` is for `cli` only.
Exit codes: 0 written (and built), 1 refused (a finding, a refused Program or part, or a build that failed), 2 usage,
4 the file cannot be read, 5 no usable C compiler for `--build` or the folder cannot be written.
";

/// `wb package`: the verb's page, with the kit's packages as the registry names them.
pub(crate) fn package_primer() -> String {
    PACKAGE_PRIMER.replace("@KIT@", &crate::help_package::kit_packages().join(", "))
}

const PACKAGE_PRIMER: &str = "\
wb package: work with a package folder (`packages/<name>/`, the folder `use <name>` finds).

Kit packages
  wb help package <name>  a kit package's exported signatures from its `///` docs (@KIT@)

Read verbs
  wb package notices <entry.bench or package folder>...  each package's license, origin, edits and license texts;
                                                         `wb bundle` puts the same report in its page

Write verbs
  wb package add <from> <to>  copy a package from elsewhere, recording its origin
  wb package hash <dir>       fill wb-package.json's \"files\" with each file's sha256; prints what changed
  wb package mine <dir>       drop the last origin record (the package is now yours)

Exit codes: 0 ok, 1 the answer is no (see each verb), 2 usage, 3 the destination is taken, 4 a folder, file or
manifest is not usable, 5 a write failed.
Run `wb package <verb> --help` for an example.
";

pub(crate) const PACKAGE_ADD_HELP: &str = "\
wb package add <from> <to> [--source <text>]

Write verb. Copies the package folder <from> to <to>, its files unchanged, and appends an \"origin\"
entry (source, name, version, license, file hashes) to the copy's wb-package.json, unless it already
matches its last one. It fetches nothing: download <from> first. <to> must not exist, or be an empty
folder; make it `packages/<name>/` so `use <name>` finds it. Links inside <from> are not copied, and one that hides a license text stops the copy.
--source is one line saying where the package is from (a URL, say), never a path of this machine; the
default is <from>'s folder name. A license never stops the copy; terms that bear on the use are warned.
Exit 0 copied, 2 usage, 3 <to> is taken, 4 <from> is unreadable or its manifest does not describe its
files (nothing written), 5 a write failed.

example
  wb package add <downloaded folder> packages/<name> --source <url>
";

pub(crate) const PACKAGE_MINE_HELP: &str = "\
wb package mine <dir>

Write verb. Removes the last \"origin\" entry of <dir>/wb-package.json, and only that: a person says the
package is now theirs. Earlier entries stay. Each run removes one more. It proves no authorship.
Exit 0 removed, 1 there is no origin, 2 usage, 4 the manifest cannot be read, 5 it cannot be written.

example
  wb package mine packages/<name>
";

pub(crate) const PACKAGE_NOTICES_HELP: &str = "\
wb package notices <entry.bench or package folder>... [--package <folder>]... [--json]

Read verb. For each package the Program uses (the kit's own aside), or for a package folder and what it
uses: name, version, license, origin, whether it was modified since it last arrived, terms that bear on
the use, warnings, and the license texts. It computes no license for the workbench and refuses none.
`wb bundle` puts the same report in its page. --package and --json are as named; redirect to keep it.
Exit 0 reported (warnings are part of the report), 2 usage, 4 a package or file cannot be read, and then
nothing is reported.

example
  wb package notices <entry.bench> > NOTICES.txt
";

pub(crate) const PACKAGE_HASH_HELP: &str = "\
wb package hash <dir>

Fills the \"files\" of <dir>/wb-package.json with the sha256 of every file in the folder but the
manifest and the dotfiles, so a package written by hand loads. Write verb: it writes the manifest
in place (a temp file and a rename); its other keys keep their order and values, and the layout is
two-space JSON. It prints one row per file it added, changed or dropped (`added <path> <hash>`,
`changed <path> <hash>`, `removed <path>`) and `hashed <manifest>: N files`, or `unchanged <manifest>`
when the hashes were already right. The manifest must already hold \"name\", \"version\" and \"modules\".
Then it checks the package; a package that is still not valid (the manifest is written) prints
the findings on stderr and exits 1.
Exit 0 written or unchanged, 1 written but the package is not valid, 2 usage, 4 the folder or the
manifest cannot be read, parsed as a JSON object or written.

example
  wb package hash packages/tiles
";

pub(crate) const BENCH_PRIMER: &str = "\
wb bench: check, build, run, trace, ir, lir, play, format and fix Bench programs, and say what is at a place.

Read verbs
  wb bench check <file> [--json] [--deny-warnings] [--target PROFILE]
                                                         the findings, or `ok`; --target holds the
                                                         file's Program's run to a profile; exit 1
                                                         when there are findings
  wb bench at <file> <place> [--json]                    what is at a place (<line>:<col> or a name): its type, range,
                                                         unit, doc, declaration, what fits there, the findings and their edits
  wb bench build <file> [--json]                         build time: run every top-level `let`, then each Program's `check`;
                                                         its problems, or `built`; exit 1 on an error problem or a trap
  wb bench run <file> <function> [<json args>] [--steps N] [--depth N] [--cells N] [--engine tree|ir|lir|wasm|c]
                                                         [--out <file>] [--json] [--stats]
                                                         call a function; the result is JSON on stdout, or with --out a
                                                         `String` or `Bytes` result's raw bytes are written to the file;
                                                         --json wraps the result with the counts, --stats prints them
  wb bench trace <file> <function> [<json args>] [--cap N]
                                                         step one call on the IR interpreter: a row per node that ran, with its
                                                         source, place and value (the debugger's rows)
  wb bench ir <file> <function> [--json]                 the function's IR (and what it reaches), with each function's local count
  wb bench lir <file> <function> [--json]                the same lowered to the memory LIR the compiler encodes
  wb bench play <file> <log.json> [--until T] [--record FILE] [--json]
                                                         run a Program from a scripted input log: per step its `text`, outputs and
                                                         state hash; `--replay <record>` checks a record still replays
                                                         (exit 1 when it does not)

Write verbs
  wb bench format <file> [--check]                       rewrite the file in the one canonical layout, comments kept;
                                                         --check changes nothing and exits 1 if the file would change
  wb bench fix <file> [--suggested] [--dry-run]          apply the checker's fixes to the file and the files it `use`s

Exit codes: 0 ok, 1 the answer is no (findings, a failure, a trap), 2 usage, 3 a budget ran out, 4 file not found.
Run `wb bench check --help`, `wb bench at --help`, `wb bench build --help`, `wb bench run --help`, `wb bench trace --help`, `wb bench ir --help`, `wb bench lir --help`, `wb bench play --help`, `wb bench format --help` or `wb bench fix --help` for an example.
";

pub(crate) const CHECK_HELP: &str = "\
wb bench check <file> [--json] [--deny-warnings] [--target PROFILE]

Checks a Bench file and every file it `use`s. Read verb: it changes nothing.
Prints one row per finding (`file:line:col CODE message`, then its tip), or `ok <file>`.
Errors have codes A and E; warnings (advice, code W) print beside them once the program has
no errors, and do not change the exit code unless you pass --deny-warnings.
Exit 0 when clean, 1 when there are errors (or warnings with --deny-warnings), 4 when the file
cannot be read.
--target PROFILE   holds the file's one Program's run (its clock, init, step and text hooks and all
                   they call; not its views) to a target profile, the check `wb export c --platform
                   esp32-c3` runs before it writes: a need the target lacks is an error (R001,
                   R002, R004, R006, R007), one it emulates a warning (R010), and a profile with
                   limits refuses a run whose least memory is past a hard limit (R011).
                   The profiles: @PROFILES@
--json prints {\"diagnostics\": [...], \"ok\": bool}; a diagnostic with a fix carries `edits`
(UTF-16 ranges and new text) and `applicability`: \"safe\" keeps the meaning, \"suggested\"
is a likely intent to confirm. `wb bench fix` applies them.

example
  wb bench check scripts/bench-lang-trial/legs/round7/optics-sonnet/optics.bench
  wb bench check logger.bench --target esp32-c3
";

pub(crate) const BUILD_HELP: &str = "\
wb bench build <file> [--json]

Builds a Bench file as the workbench page does at load: checks it, runs every top-level `let`
once, then each Program's `check` and `describe`. Read verb: it changes nothing. A Program is a
top-level `pub let` built by a `language`'s builder.
Prints one row per problem (`file:line:col level code message`, then `  tip: ...`) and a count,
or `built <file>: N Programs (names)`; warnings print before `built` and do not change the exit code.
A file that does not check prints the rows `wb bench check` prints. Budgets are the defaults of `run`.
Exit 0 when it builds, 1 when a problem is an error or a `let` traps (or a data file cannot be
used), 2 usage, 3 a budget ran out, 4 file not found.
--json prints {\"ok\": bool, \"programs\": [...], \"problems\": [{program, code, level, message,
tip, file, line, column}]}, plus a `trap` or `error` object when the build stopped there.

example
  wb bench build patches.bench
";

pub(crate) const RUN_HELP: &str = "\
wb bench run <file> <function> [<json args>] [--steps N] [--depth N] [--cells N] [--engine tree|ir|lir|wasm|c] [--out <file>] [--json] [--stats]

Checks the file, then calls one of its functions. <json args> is a JSON array of the
arguments, in order (omit it for a function that takes none). Records are objects, enums
are member names, union cases are {\"case\": \"name\", ...}, optionals are null or the value.
The result is JSON on stdout (exit 0). A function that fails prints {\"failed\": ...} (exit 1);
a trap prints its code and place on stderr, and for steps or cells how many were spent
(exit 1, or 3 when a budget ran out).
Budgets default to 10000000 steps, 372 calls deep and 10000000 list cells.
A view, panel or frame of the file's `ui` block is called as a host calls it:
`wb bench run <file> ui:<entry> <state function> <program> [<view function>]`, the state and
the `View` from zero-argument functions of the file and the Program a `pub let` of it; the
nodes are JSON; a frame is `ui:frame:<F>`.
--out <file>    write the raw bytes of the result — a `String` as its UTF-8 text, `Bytes` as itself — to the file,
                and do not print the result. Any other result type is a usage error, and so is `--out` on a
                `ui:` entry, which answers with a view's nodes; a failed call or a trap writes nothing.
--json prints one object on stdout: the result under \"result\"
       (a failed call under \"failed\"), and the steps and cells the call made as \"steps\" and
       \"cells\". A trap prints as it does without it. `--json` with `--out` is a usage error:
       the two disagree about what stdout holds.
--stats prints one line on stderr after a successful run: the steps and cells the call used,
       against the budgets in force, as `steps 31 of 10,000,000 · cells 10 of 10,000,000`.
       Every engine counts a step the same way, so the line is the same on each.
--engine picks the interpreter: tree (the default, the reference) or ir (lowers the function and runs
the IR on heap frames; same answers and counts; exit 5 for a form it does not lower yet), lir (the
memory-form interpreter; any host) or wasm (the compiled module run through a wasm host: the page's core
compiles it in the browser, the `wb` binary runs its own interpreter; a program a host cannot compile runs
on ir and stderr says why) or c (emitted C built by `cc`, `clang`, `gcc` or $WB_CC and run as a child
process; exit 5 with no compiler).
The C engine caches its built binaries in WB_C_CACHE, else `$XDG_CACHE_HOME/wb/c`, else `~/.cache/wb/c`;
when none of these can be written it uses a folder under the temporary one and says so on stderr.

example
  wb bench run crates/bench-eval/tests/ports/optics.bench sag '[50.0, 10.0]'
  (from the repo's root; prints 1.0102051443364388)
";

#[cfg(feature = "trace")]
pub(crate) const TRACE_HELP: &str = "\
wb bench trace <file> <function> [<json args>] [--cap N] [--steps N] [--depth N] [--cells N]

Steps one call: runs it on the IR interpreter and prints a row for each node that ran, in order. Read verb:
it changes nothing. <json args> is as for `wb bench run`. A row is the step's number, its kind (`expr` or
`stmt`, indented one level per call deep), the function, the `file:line:column` of its source, the source,
`= value` for what an expression computed or a `return` gave, and `[name = value]` for the locals it read or
wrote. A branch not taken has no rows. At most --cap rows are kept (default 20000); the header says the cap and,
when it cut, how many nodes ran in all, and the run still ends whole. The last line is `result <value>`
(exit 0) or `failed <value>` (exit 1); a trap prints its rows, then its code and place on stderr (exit 1, or 3
when a budget ran out). Exit 5 for a form the IR does not lower yet.

example
  wb bench trace optics.bench sag '[50.0, 10.0]'
";

pub(crate) const IR_HELP: &str = "\
wb bench ir <file> <function> [--json]

Prints the IR of one function and of every function it reaches (what `--engine ir` runs): the
printer's own text, so a golden or a verifier finding reads the same. Read verb: it changes nothing.
The whole reachable program is printed, not the one function: a callee's cost is part of its caller's,
and functions the entry never calls are left out. Rows `# f<N> <name>: L locals, P params` lead
(`L` counts the parameters), then a blank line, then the text; `f<N>` is the printer's own name for
the function.
--json prints one line {\"stage\": \"ir\", \"entry\", \"functions\": [{id, name, params, locals}], \"text\"}.
Exit 0; 1 when the file does not check; 2 usage (an unknown function lists the file's functions);
4 file not found; 5 when lowering does not cover a form (`wb bench run --engine tree` still runs it).

example
  wb bench ir optics.bench sag
";

pub(crate) const LIR_HELP: &str = "\
wb bench lir <file> <function> [--json]

Prints the memory LIR of one function and of everything it reaches (what the compiled engine
encodes to wasm): imports, the primitive table, call sites, heap types, the runtime prelude, then
each function, in the printer's own text. Read verb: it changes nothing. Rows
`# f<N> <name>: L locals, P params` lead; `L` counts the parameters and sets the compiled frame's
size (`64 + 8 * L` bytes), so the depth the engine holds. `f<N>` is the printer's name.
The runtime's own functions (`rt_alloc` and the rest) are printed too: they are in the module.
--json prints one line {\"stage\": \"lir\", \"entry\", \"functions\": [{id, name, params, locals}], \"text\"}.
Exit as `wb bench ir`: 0, 1 does not check, 2 usage, 4 file not found, 5 a form lowering does not cover.

example
  wb bench lir optics.bench sag
";

pub(crate) const PLAY_HELP: &str = r#"wb bench play <file> [<log.json>] [--program NAME] [--seed N] [--until T] [--last] [--record FILE] [--engine tree|ir|lir|wasm|c] [--hash-every step|checkpoints|end] [--json]
wb bench play <file> --replay <record.json> [--engine tree|ir|lir|wasm|c] [--bisect] [--json]

Runs one Program of a `language` that has `init` and `step` (the run the workbench page plays) and
prints what it does, so you can see your `init` and `step` work. A read verb, unless you pass --record.
Checks the file (its `use <name>` packages are found as `wb bench build` finds them), then prints:
  init  hash <sha256>                    the state `init` made; then, for it and for each step:
    text / out <name> = <json> / emit <port> <json>      the `text` hook; the `out` fields; event-output records sent
  @ <T>  hash <sha256>  inputs <log indexes>             one row per instant that stepped
  ran to <T>: N steps
The hash is the sha256 of the state after that step: the same run always gives the same hashes.
A `.tick(seconds:)` clock steps at every multiple of its period from 0, `.frame` at every 1/60 s,
`.demand` only when an input arrives (so with no log it prints init only; a Program that takes `Started`
steps once at 0). No request is performed here: a `note:` says so. Time is exact seconds.

<log.json> is one JSON object, the format a run keeps its inputs in:
  {"format": "wb-run-log", "program": "<Program name>", "seed": 0, "inputs": [
    {"T": "1/2", "kind": "event", "name": "<event input, or a union port's case>", "value": {<the record's fields>}},
    {"T": "1/1", "kind": "value", "name": "<value input>", "value": <json>},
    {"T": "2/1", "kind": "param", "name": "<top-level param>", "value": <number>},
    {"T": "3/1", "kind": "target", "name": "<builder place>", "value": <json>} ]}
A target sets one place of the Program's builder from T on (`<field>`, `<list>[<i>].<field>`, as a
Control's `to:` names it): a tick or frame run keeps its state, a demand run runs `init` again.
"T" is text, `"<n>/<d>"` or a whole number such as `"2"`, not a JSON number. A union case with no
fields takes `null`. An input is checked as it is logged: one the Program does not take, or whose value
does not read as its type, is exit 1 with the code and the inputs the Program takes.
With no log, pass --program <name> (and --seed N, default 0).

--until T       run every instant up to T seconds: `3/2`, `2` or `1.5`. Default: on a `.demand` clock,
                until no instant is due (records held past a `max` step 1 ms later, and show);
                on a tick or frame clock, the last input's stamp (0 with no inputs)
--last          print init and only the last step (otherwise one block per step)
--record FILE   also write the run's record (log, init hash, one hash per step) to FILE
--replay FILE   run the record's log again on this source and compare every hash: exit 0 when they
                are the same, exit 1 (N005, with the instant) when not. Takes no other run flags.
--hash-every H  how often the state is hashed: `step` (after every step, the default: a hash of a large state
                costs milliseconds), `checkpoints` (at each checkpoint, rebuild, stop and the end: what the page
                does) or `end` (rebuilds, a stop and the end). A step that kept no hash prints `hash -`; the record
                says `"hashEvery"`, and a replay recomputes exactly where the record has a hash
--bisect        with --replay: when a hash differs and the record kept none between it and the last that agreed,
                reruns that interval per step on the engine asked for and on a reference (`tree`, or `ir` when
                `tree` is asked for) and names the first step they differ at, or says they agree there (the
                record then comes from another build or edit). A record keeps no hash between its checkpoints, so
                one engine alone cannot name the step
--engine E      what runs the hooks: `tree` (bench-eval, the default), `ir` (the IR interpreter), `lir` or `wasm`
                (the hooks compiled, the state kept in a region and hashed there; `wasm` needs a host with a compiler) or `c`
                (the hooks as C, built by `cc`, `clang`, `gcc` or $WB_CC and run as a child process; exit 5 with no
                compiler; its binaries are cached in WB_C_CACHE, else `$XDG_CACHE_HOME/wb/c` or `~/.cache/wb/c`, and a
                folder under the temporary one when none can be written). A Program an engine cannot run falls back (lir, wasm or c, then ir, then bench-eval), with a note saying why. The hashes
                are the same on either, so a record made on one replays on the other
--json          one JSON line: {ok, program, seed, clock, engine: {requested, used, reason}, init,
                steps: [{T, inputs, hash, text, outputs, emitted}], stepCount, T, stopped, recorded};
                with --replay {ok, program, steps, diverged}
Exit 0 ran (or replayed the same); 1 a hook trapped (the rows up to it still print), the Program
cannot be played, an input is refused, the file does not check, or a replay differs; 2 usage; 4 the
file, log or record cannot be read or is not a run log or record.

example
  wb bench play patches.bench log.json --record run.json && wb bench play patches.bench --replay run.json
"#;

pub(crate) const FORMAT_HELP: &str = "\
wb bench format <file> [--check]

Rewrites a Bench file in the one canonical layout (indent, spacing, blank lines, how long
lists break); comments are kept, nothing is reordered, the program means the same. Line endings
become LF (a CRLF file is rewritten, and `--check` calls it a change). Write verb: it writes
<file> in place, through a temp file and a rename, and prints `formatted <file>` or `unchanged <file>`.
--check writes nothing and prints nothing: exit 0 when the file is already formatted, 1 when it would change.
A file that does not parse is refused with its findings (as `wb bench check` prints them) and left
untouched, with or without --check: exit 4, as for a file that cannot be read or written (which
`--check` cannot answer for), so a script can tell `would change` (1) from `cannot tell` (4).
2 for a malformed command.

example
  wb bench format optics.bench && wb bench format --check optics.bench
";

pub(crate) const AT_HELP: &str = "\
wb bench at <file> <place> [--json]

Says what is at a place of a Bench file, from the checker: the node and its type, the parameter, field or
builder step a value fills (with its declared type and default), its range and unit, its `///` doc, where it
is declared (a package's file, `kit:<package>.bench` for a kit package's Bench source built into wb, or `core`), the step of a builder chain it is
inside, the rule ids its findings cite, what fits there (an enum's members, the names of a kind, a record's
fields not given, a chain's steps still open) and each finding there with its machine-applicable edits.
Read verb: it changes nothing; `wb bench fix` applies the safe edits.
<place> is one of:
  <line>:<col>             in <file>, both from 1, columns in UTF-16 units as findings print them (a column just past a word is on it)
  <path>:<line>:<col>      in a file it uses, by the path a finding prints for it
  <name>, <name>.<member>  a top-level declaration, or its field, member, case or parameter
  <path>:<name>            a name in one file, when several declare it
Rows: `at <place>  <kind>  <source>`, then `type`, `slot`, `range`, `unit`, `doc`, `declared`, `step`, `rule`,
`fits <what> of <type>` with one indented row per item, `finding <CODE> <severity> <message>` with `  tip:` and
`  edit <line>:<col>-<line>:<col> \"<text>\"  safe|suggested`. A row with nothing to say is left out.
--json  one line: place, kind, text, type, slot, range, unit, doc, declared, step, rules, fits, findings
        (wb-base's diagnostic shape, as `wb bench check --json`)
Exit 0 something is there, 1 nothing is (blank, a comment) or no declaration has the name (the nearest are
named), 2 usage (a line past the end, a name several files declare), 4 the file cannot be read.

example
  wb bench at patch.bench 19:17
  wb bench at patch.bench Settings.gain --json
";

pub(crate) const FIX_HELP: &str = "\
wb bench fix <file> [--suggested] [--dry-run]

Applies the checker's fixes: checks the file and every file it `use`s, applies each fix marked
safe (it keeps the meaning, e.g. `xs.count()` to `xs.count`), checks again and repeats until
nothing is left to apply (at most 8 passes; past that it stops, keeps what it did and says so).
Writes the files it changed, including imported ones, and prints one row per fix:
`file:line CODE safe|suggested`, then what remains. A package is not a file and is never written.
--suggested  also apply suggested fixes: a likely intent the author should confirm
--dry-run    print the diff and write nothing
Exit 0 when no error remains (warnings left over do not count), 1 when one does, 2 usage,
4 when a file cannot be read or written. `wb bench check --json` carries the same fixes
(`edits`, `applicability`) for an editor to apply.

example
  wb bench fix optics.bench --dry-run
";

/// `wb --version`: the version (the core is built from the same workspace, so one number names both) and the core this
/// `wb` holds.
pub(crate) fn version(core: Option<crate::CoreWasm>) -> String {
    let core = match core {
        Some(c) => format!("{} ({} bytes)", c.build, c.bytes.len()),
        None => "none (built without it: `wb bundle` needs --wasm)".to_owned(),
    };
    format!("wb {}\ncore: {core}\n", env!("CARGO_PKG_VERSION"))
}

/// The candidate within two edits of `word`, if any.
pub(crate) fn near<'a>(word: &str, candidates: &[&'a str]) -> Option<&'a str> {
    candidates.iter().copied().find(|c| distance(word, c) <= 2)
}

fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let sub = prev[j] + usize::from(ca != cb);
            cur.push(sub.min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}
