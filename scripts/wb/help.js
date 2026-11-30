// What wb says about itself. It lists only what is built.

import { PLAY_SECONDS, WALL_GUARD_SECONDS, MAX_WALL_GUARD_SECONDS } from "../../kit/wb/limits.js";

export const PRIMER = `wb: find out what is wrong with a workbench, and why, without a browser.

Run it as: node <kit>/scripts/wb/wb.js <verb> <target> [--flags]

Help (reads nothing)
  wb                        this page
  wb run --help             run's flags, rows and exit codes

Act (loads the target and plays it; writes no file)
  wb run <glue>.js          play ${PLAY_SECONDS} s as the page plays it, and print every diagnostic,
                            each part running or stopped, and each view not run

Start with: wb run <glue>.js
`;

export const RUN_HELP = `wb run <glue>.js [--for <seconds>] [--seed <n>] [--json] [--wall-guard <seconds>]

Act verb. Loads the glue and the package folders beside it that it imports, as the page does, and plays it in the
page's own session with no browser: render views are run, custom elements are not. It sends no input.

  --for <seconds>          workbench time to play (default ${PLAY_SECONDS}); a workbench with clock "none" has no seconds,
                           and plays its instant at 0
  --seed <n>               the run's seed, a whole number (default 0)
  --json                   one line: {"ok":true,"result":<report>,"warnings":[]}, or
                           {"ok":false,"error":{code,exit,message,remedy},"result":<report>,"warnings":[]}
  --wall-guard <seconds>   give up after this much real time (default ${WALL_GUARD_SECONDS}, at most ${MAX_WALL_GUARD_SECONDS})

Rows, in order: each diagnostic (<file>:<line>: first where it has a place; its fix under it); each stopped part with its instant and code, then each running
part; each view not run, and why; and last, what was played. What a package prints goes to stderr.

Example:
  $ wb run duo.js
  keys/keys.runtime.js:7: N002 seq at T=5/4: part 'seq': events.played: 2 records, and the runtime declares at most 1 per step (…)
    fix: push at most 1 a step, or raise events.out.played in the runtime
  stopped   seq    at T=5/4  N002
  running   lead
  not run   lead.view.face   custom element: only a browser runs it
  played 4 s, seed 0, no inputs: 1 error, 1 view not run

Exit codes
  0  played, and no error (warnings and views not run do not fail it)
  1  played, and an error was found
  2  bad invocation
  3  the wall guard fired: the report so far, when there is one
  4  the target cannot be read, or does not build
  5  wb itself failed
`;
