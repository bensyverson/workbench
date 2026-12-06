//! Primers and per-verb help: no preconditions, one worked example each.

pub(crate) const PRIMER: &str = "\
wb: the workbench command line.

Commands
  wb bench      work with Bench programs (a small language that gives the same answer everywhere)
  wb bundle     write the single-file page: the core and your Bench files in one HTML file
  wb package    work with packages: fill a manifest's file hashes

Start here
  wb bench check <file.bench>      does it check?
";

pub(crate) const PACKAGE_PRIMER: &str = "\
wb package: work with a package folder (`packages/<name>/`, the folder `use \"<name>\"` finds).

Write verbs
  wb package hash <dir>     fill wb-package.json's \"files\" with each file's sha256; prints what changed

Exit codes: 0 ok, 1 written but the package is still not valid, 2 usage, 4 folder or manifest not usable.
Run `wb package hash --help` for an example.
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
wb bench: check, build, run, play, format and fix Bench programs.

Read verbs
  wb bench check <file> [--json] [--deny-warnings]       the findings, or `ok`; exit 1 when there are findings
  wb bench build <file> [--json]                         build time: run every top-level `let`, then each Program's `check`;
                                                         its problems, or `built`; exit 1 on an error problem or a trap
  wb bench run <file> <function> [<json args>] [--steps N] [--depth N] [--cells N] [--engine tree|ir|lir|wasm]
                                                         call a function; the result is JSON on stdout
  wb bench play <file> <log.json> [--until T] [--record FILE] [--json]
                                                         run a Program from a scripted input log: per step its `text`, outputs and
                                                         state hash; `--replay <record>` checks a record still replays
                                                         (exit 1 when it does not)

Write verbs
  wb bench format <file> [--check]                       rewrite the file in the one canonical layout, comments kept;
                                                         --check changes nothing and exits 1 if the file would change
  wb bench fix <file> [--suggested] [--dry-run]          apply the checker's fixes to the file and the files it `use`s

Exit codes: 0 ok, 1 the answer is no (findings, a failure, a trap), 2 usage, 3 a budget ran out, 4 file not found.
Run `wb bench check --help`, `wb bench build --help`, `wb bench run --help`, `wb bench play --help`, `wb bench format --help` or `wb bench fix --help` for an example.
";

pub(crate) const CHECK_HELP: &str = "\
wb bench check <file> [--json] [--deny-warnings]

Checks a Bench file and every file it `use`s. Read verb: it changes nothing.
Prints one row per finding (`file:line:col CODE message`, then its tip), or `ok <file>`.
Errors have codes A and E; warnings (advice, code W) print beside them once the program has
no errors, and do not change the exit code unless you pass --deny-warnings.
Exit 0 when clean, 1 when there are errors (or warnings with --deny-warnings), 4 when the file
cannot be read.
--json prints {\"diagnostics\": [...], \"ok\": bool}; a diagnostic with a fix carries `edits`
(UTF-16 ranges and new text) and `applicability`: \"safe\" keeps the meaning, \"suggested\"
is a likely intent to confirm. `wb bench fix` applies them.

example
  wb bench check scripts/bench-lang-trial/legs/round7/optics-sonnet/optics.bench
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
wb bench run <file> <function> [<json args>] [--steps N] [--depth N] [--cells N] [--engine tree|ir|lir|wasm]

Checks the file, then calls one of its functions. <json args> is a JSON array of the
arguments, in order (omit it for a function that takes none). Records are objects, enums
are member names, union cases are {\"case\": \"name\", ...}, optionals are null or the value.
The result is JSON on stdout (exit 0). A function that fails prints {\"failed\": ...} (exit 1);
a trap prints its code and place on stderr (exit 1, or 3 when a budget ran out).
Budgets default to 10000000 steps, 372 calls deep and 10000000 list cells.
--engine picks the interpreter: tree (the default, the reference) or ir (lowers the function and runs
the IR on heap frames; same answers and counts; exit 5 for a form it does not lower yet), lir (the
memory-form interpreter; any host) or wasm (the compiled module, only where the host can instantiate
wasm: the page's core; a program it cannot compile runs on ir and stderr says why).

example
  wb bench run optics.bench sag '[50.0, 10.0]'
";

pub(crate) const PLAY_HELP: &str = r#"wb bench play <file> [<log.json>] [--program NAME] [--seed N] [--until T] [--last] [--record FILE] [--engine tree|ir] [--json]
wb bench play <file> --replay <record.json> [--engine tree|ir] [--json]

Runs one Program of a `language` that has `init` and `step` (the run the workbench page plays) and
prints what it does, so you can see your `init` and `step` work. A read verb, unless you pass --record.
Checks the file (its `use "<name>"` packages are found as `wb bench build` finds them), then prints:
  init  hash <sha256>                    the state `init` made; then, for it and for each step:
    text / out <name> = <json> / emit <port> <json>      the `text` hook; the `out` fields; event-output records sent
  @ <T>  hash <sha256>  inputs <log indexes>             one row per instant that stepped
  ran to <T>: N steps
The hash is the sha256 of the state after that step: the same run always gives the same hashes.
A `.tick(seconds:)` clock steps at every multiple of its period from 0, `.frame` at every 1/60 s,
`.demand` only when an input arrives (so with no log it prints init only). Time is exact seconds.

<log.json> is one JSON object, the format a run keeps its inputs in:
  {"format": "wb-run-log", "program": "<Program name>", "seed": 0, "inputs": [
    {"T": "1/2", "kind": "event", "name": "<event input, or a union port's case>", "value": {<the record's fields>}},
    {"T": "1/1", "kind": "value", "name": "<value input>", "value": <json>},
    {"T": "2/1", "kind": "param", "name": "<top-level param>", "value": <number>} ]}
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
--engine E      what runs the hooks: `tree` (bench-eval, the default) or `ir` (the IR interpreter). A
                Program the IR does not lower runs on bench-eval, with a note saying why. The hashes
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
