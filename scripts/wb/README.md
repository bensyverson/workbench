# scripts/wb: the `wb` command

Shows, checks and plays a workbench in a terminal, with no browser. A thin face over [kit/wb](../../kit/wb/README.md): this folder reads argv and files, loads modules and exits.

## Usage

```sh
node scripts/wb/wb.js                     # the primer
node scripts/wb/wb.js run --help          # flags, rows, exit codes
node scripts/wb/wb.js run <workbench>.js  # play 4 s; the file's packages are the folders beside it that it imports
node scripts/wb/wb.js show <target>       # parts, ports, wires, params, Controls and views, by address
node scripts/wb/wb.js check <target>      # load, build, examples, refusals, tests, then play
node scripts/wb/wb.js preview <target> <view>  # a panel view's boxes and problems; --png <file> a picture
node scripts/wb/wb.js help <CODE>         # what a diagnostic's code means; also a verb or a topic
```

An agent anywhere runs it by that path (`node <this repo>/scripts/wb/wb.js`); paths it prints are from the working directory. `package.json` also declares it as the `wb` bin, so `npm link` in this repo puts `wb` on `PATH`; no dependency is needed.

```
$ node scripts/wb/wb.js run duo.js
keys/keys.runtime.js:7: N002 seq at T=5/4: part 'seq': events.played: 2 records, and the runtime declares at most 1 per step (events: { out: { played: … } })
  fix: push at most 1 a step, or raise events.out.played in the runtime
stopped   seq    at T=5/4  N002
running   lead
not run   lead.view.face    custom element: only a browser runs it
not run   lead.view.patch   custom element: only a browser runs it
not run   seq.view.roll     custom element: only a browser runs it
played 4 s, seed 0, no inputs: 1 error, 3 views not run
```

`run` takes `--for <seconds>`, `--seed <n>`, `--json` and `--wall-guard <seconds>` (default 60), and, to send it what a person or another part would:

```
$ node scripts/wb/wb.js run <workbench>.js --input '<T>:<part>.in.<input>=<json>' --input '<T2>:page.out.<control>=<json>'
```

`--input` sends one record, in the seam `wb show` prints, at `<T>` (seconds, or `<n>/<d>`), to an Event input no wire feeds or to a page Control. A design change is sent the same way, its `<value>` the value itself as JSON:

```
$ node scripts/wb/wb.js run <workbench>.js --input '<T>:<part>.param.<name>=<value>' --input '<T2>:<part>.arg.<address>=<value>'
```

A param goes into the log as a slider's `param` input; an argument ([kit/API.md](../../kit/API.md), "Targets and Grips") as the `rebuild` a Grip's drag logs, the part built as if the file held the value. A Control with a `to` sets that target as its release does, after its input's record if it has one. No file is written. The flag may be given again; one stamp keeps the order written, and each is judged in stamp order, as the page would take it after the ones before it. All of it goes into the run's input log, so it replays. What cannot be sent (a malformed flag, no such part, input, param, argument or Control, a value input, an input or param a wire feeds, a value of the wrong type or out of range, an argument the page could not write back, an edit the part does not build or start with) is exit 2 with a remedy. The last row counts the flags. `check` takes no `--input`, and a package test has no param or edit.

To show what the run did:

```
$ node scripts/wb/wb.js run <workbench>.js --state[=<part>] --tap <part>.out.<output> --at <T>   # --state may be given again
…
read      at T=<T>: every instant at or before it
<part>.<field>  <value>
text      <part>
  | <the Dialect's text(state)>
tap       <part>.out.<output>: <count> records by T=<T>
<part>.out.<output>  T=<T2>  <record>
```

A `<target>` is a `<workbench>.js`, a package folder or `<package>/<example file>`; `run` takes only the first.

```
$ node scripts/wb/wb.js check <package>
<package>/<file>:<line>: <code> <part> at T=<T>: <message> [playing <package>/<example>]
  fix: <remedy>
package   <package>   <n> examples, <n2> refusals, <passed> of <declared> tests passed
played    <package>/<example>: 4 s, seed 0, no inputs
checked <package>: <count> error; no input was sent
```

`check` exits 1 for an error, a target that does not build included, and 0 where it found warnings alone; `show` exits 4 for one that does not build, after printing what loaded. A package with no runtime is built and not played (`no runtime: not played`); a workbench file with a part of one builds with a `LOAD` warning and is not played either (`not played <file>: package <package> has no runtime`; `run` exits 4), and one that only imports it plays. `check` takes `--for`, `--seed`, `--json` and `--wall-guard`; `show` takes `--json` and `--wall-guard`. `show` also lists each part's frames with their extents, the frame each view draws in, every edge, and where each stacked view lands in its box with its `hits`. `help workbench` points at the workbench file's reference. `preview` takes `--state <name>`, `--size <w>x<h>`, `--png <file>` (the only thing `wb` writes), `--json` and `--wall-guard`; it exits 1 while a state has a problem or a mistake. No other verb is built yet. Exit codes of `run`: 0 played with no error; 1 an error was found; 2 bad invocation, or a part or output there is not; 3 the wall guard fired; 4 the file cannot be read or does not build; 5 `wb` itself failed.

| File | Holds |
|---|---|
| `wb.js` | prints and exits; runs the play on a thread it can end |
| `args.js`, `help.js` | argv; the primer and each verb's help |
| `worker.js` | reads the target (a workbench file and its packages, or a package folder whole), calls kit/wb |
| `env.js` | Node's loader env: `data:` URL modules |
| `package-files.js` | a package folder read as the page fetches it: the manifest and the files it lists |

A listed file that is a link is read where [the dev server](../serve/README.md) would serve it: its file is in the kit's repository, for a workbench file in it, or else under that file's folder. A link that leaves that, like a file that is not there, is `LOAD could not fetch <package>/<path>` beside `K004`.

Tests: `test/listed-files.test.js` covers what is read; `test/wb.test.js` drives the binary on copies of a step sequencer playing a synth voice (`test/fixture.js`); `test/state.test.js` does the same for what a run did, also on a holder with a `to` family (`test/family-fixture.js`); `test/input.test.js` drives `--input` (the binary's side; `kit/wb/test/edits.test.js` params and edits, on `test/kiln-fixture.js`) on a notepad with no clock (`test/input-fixture.js`) and on [the playground](../../examples/gallery/playground); `test/check.test.js` drives `check`, `show` and `help`; `prerelease/preview.prerelease.js` drives `preview` on a panel planted in `examples/survey` (`test/panel-fixture.js`); `prerelease/hang.prerelease.js` covers a package that never returns.

## Traps

- **A wall guard that fires inside one step gives no report** → the play cuts itself only between frames; 2 s past the guard its thread is ended, and what was found is lost. (confirmed 2026-11-29)
