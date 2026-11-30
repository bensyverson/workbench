// What wb says about itself. It lists only what is built.

import { PLAY_SECONDS, WALL_GUARD_SECONDS, MAX_WALL_GUARD_SECONDS } from "../../kit/wb/limits.js";

export const PRIMER = `wb: find out what is wrong with a workbench, and why, without a browser.

Run it as: node <kit>/scripts/wb/wb.js <verb> <target> [--flags]

Help (reads nothing)
  wb                        this page
  wb <verb> --help          a verb's flags, rows and exit codes
  wb help <topic or CODE>   what a code means; \`wb help\` lists the topics

Read (loads the target and prints; writes no file)
  wb show <target>          parts, ports with their seams, wires, params, Controls, frames, edges and views, by
                            the addresses --state, --tap and a composing file take, and where stacked views land
  wb check <target>         everything: load, compose, render views, examples, refusals, tests, then play

Act (loads the target and plays it; writes no file)
  wb run <glue>.js          play ${PLAY_SECONDS} s as the page plays it, and print every diagnostic,
                            each part running or stopped, and each view not run
  wb run <glue>.js --state[=<part>] --tap <part>.out.<output> [--at <T>]
                            also print what the run did: states, and what an output pushed

A <target> is a <glue>.js, a <package> folder or <package>/<example file>.

Start with: wb check <target>
`;

export const RUN_HELP = `wb run <glue>.js [--for <seconds>] [--seed <n>] [--state[=<part>]] [--tap <part>.out.<output>] [--at <T>]
                 [--json] [--wall-guard <seconds>]

Act verb. Loads the glue and the package folders beside it that it imports, as the page does, and plays it in the
page's own session with no browser: render views are run, custom elements are not. It sends no input.

  --for <seconds>          workbench time to play (default ${PLAY_SECONDS}); a workbench with clock "none" has no seconds,
                           and plays its instant at 0
  --seed <n>               the run's seed, a whole number (default 0)
  --state[=<part>]         every part's state, or one's: a row per field, as <part>.<field> (the path a package test
                           reads), then the part's text view
  --tap <part>.out.<output>
                           an Event output: each record it pushed, with the instant its part pushed it. A value output:
                           its value. A family member is <part>.out.<family>.<member>. May be given again
  --at <T>                 the instant --state and --tap read, after every instant at or before it: seconds, or <n>/<d>
                           as rows print T (default: where the play ends). The play and its diagnostics are the whole
                           --for; an <T> past ${PLAY_SECONDS} is played to when --for is not given
  --json                   one line: {"ok":true,"result":<report>,"warnings":[]}, or
                           {"ok":false,"error":{code,exit,message,remedy},"result":<report>,"warnings":[]}
  --wall-guard <seconds>   give up after this much real time (default ${WALL_GUARD_SECONDS}, at most ${MAX_WALL_GUARD_SECONDS})

Rows, in order: each diagnostic (<file>:<line>: first where it has a place; its fix under it); each stopped part with its instant and code, then each running
part; each view not run, and why; what --state and --tap read; and last, what was played. What a package prints goes
to stderr. Long reads are cut in the rows, which say so; --json has all of them.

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
  2  bad invocation, or a part or output there is not (the message lists those there are)
  3  the wall guard fired: the report so far, when there is one
  4  the target cannot be read, or does not build
  5  wb itself failed
`;

export const CHECK_HELP = `wb check <target> [--for <seconds>] [--seed <n>] [--json] [--wall-guard <seconds>]

Read verb. <target> is a <glue>.js, a <package> folder or <package>/<example file>. Loads it as the page does (a
package folder is read whole, so a file its manifest does not list is found), then for each package builds its
examples and refusals and runs its tests, and plays: the glue, and each example of each package (only the one asked
for, for <package>/<example file>). A package with no runtime is built and not played. It sends no input, and custom
element views are not run: the last row says what was not run.

  --for <seconds>          workbench time each play lasts (default ${PLAY_SECONDS})
  --seed <n>               each play's seed (default 0)
  --json                   one line: {"ok":true,"result":<report>,"warnings":[]}
  --wall-guard <seconds>   give up after this much real time (default ${WALL_GUARD_SECONDS}, at most ${MAX_WALL_GUARD_SECONDS})

Rows, in order: each diagnostic, its fix under it ([playing <package>/<example>] after one an example's play said);
each package's examples, refusals and tests; each play, and its stopped parts; each view not run; what was checked.

Exit codes
  0  no error (warnings and views not run do not fail it)
  1  an error, a target that does not build included
  2  bad invocation
  3  the wall guard fired
  4  the target cannot be read
  5  wb itself failed
`;

export const SHOW_HELP = `wb show <target> [--json] [--wall-guard <seconds>]

Read verb. <target> is a <glue>.js, a <package> folder or <package>/<example file>. Prints what there is, each by the
address other verbs and a composing file take. It plays nothing. What a workbench file may say is \`wb help workbench\`.

For a <glue>.js or an example, rows:
  part      <part>   <package> <version>
    out     <part>.out.<output>     <seam>
    in      <part>.in.<input>       <seam> (required)
    param   <part>.param.<param>    <value> (<min> to <max>)
    frame   <part>.frame.<frame>    <n>-D, [<min>] to [<max>] | no extent
    view    <part>.view.<view>      render | custom element, draws in <part>.frame.<frame>
  control   page.out.<control>      <kind>, <part>'s <control>
  wire      <part>.out.<output> → <part2>.in.<input>  and its conversions
  edge      <part>.frame.<frame> → <part2>.frame.<frame2> { scale, offset }, from a Dialect's edges or .edge
  stacked   <part>.view.<view>      the box: its frame and extent | over <view>, at [<min>] to [<max>] of the box; hits
A member of a port family is <part>.out.<family>.<member>.

For a <package> folder: its reference (ports, with their seams), Controls, views, examples and tests. A composing file
that does not build prints why, then that for each package it loaded.

Exit codes: 0 shown; 2 bad invocation; 3 the wall guard fired; 4 the target cannot be read, or does not build (what
loaded is still shown); 5 wb itself failed.
`;

export const HELP_HELP = `wb help <topic or CODE>

Help verb, which reads nothing: what a diagnostic's code means, a verb's help, or a topic.
`;
