# scripts/wb: the `wb` command

Plays a composing file in a terminal and prints every diagnostic, with no browser. A thin face over [kit/wb](../../kit/wb/README.md): this folder reads argv and files, loads modules and exits.

## Usage

```sh
node scripts/wb/wb.js                     # the primer
node scripts/wb/wb.js run --help          # flags, rows, exit codes
node scripts/wb/wb.js run <glue>.js       # play 4 s; the glue's packages are the folders beside it that it imports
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

`run` takes `--for <seconds>`, `--seed <n>`, `--json` and `--wall-guard <seconds>` (default 60). No other verb is built yet. Exit codes: 0 played with no error; 1 an error was found; 2 bad invocation; 3 the wall guard fired; 4 the glue cannot be read or does not build; 5 `wb` itself failed.

| File | Holds |
|---|---|
| `wb.js` | prints and exits; runs the play on a thread it can end |
| `args.js`, `help.js` | argv; the primer and `run`'s help |
| `worker.js` | reads the glue and its packages, calls kit/wb |
| `env.js` | Node's loader env: `data:` URL modules |
| `package-files.js` | a package folder read as the page fetches it: the manifest and the files it lists |

A listed file that is a link is read where [the dev server](../serve/README.md) would serve it: its file is in the kit's repository, for a glue in it, or else under the glue's folder. A link that leaves that, like a file that is not there, is `LOAD could not fetch <package>/<path>` beside `K004`.

Tests: `test/listed-files.test.js` covers what is read; `test/wb.test.js` drives the binary on copies of a step sequencer playing a synth voice (`test/fixture.js`); `prerelease/hang.prerelease.js` covers a package that never returns.

## Traps

- **A wall guard that fires inside one step gives no report** → the play cuts itself only between frames; 2 s past the guard its thread is ended, and what was found is lost. (confirmed 2026-11-29)
