# Plan: Bench stage 1, the core language's parser, checker and interpreter

*2026-12-04, session 45, for leaf `5bzbgD`.*

> **Superseded the same day by [the Rust core plan](2026-12-04-rust-core-migration-plan.md):** Ben ruled that everything moves to one Rust core (see *One Rust core* in the [delivery decisions](2026-11-23-delivery-decisions.md)). The checker, interpreter, ports, blind leg and math library below are rebuilt in Rust under `Osq4lu`. Their JS leaves are canceled, each naming its successor, and the JS parser stays only as the parity oracle. Read this doc for the stage's criteria and corpus rules, which carry over.

> **Corrected the same session by [the lowering spike](2026-12-04-bench-lowering-spike.md):** kit/ir cannot take Bench with small changes, because its nodes mean JavaScript (`index` gives `undefined`, lists are references, `==` on records is identity, sized stores wrap). The spike recommends Bench's own core IR below the checked tree, with kit/ir retiring alongside the JavaScript path. That is stage 1b, a design pass with Ben first (`decision` leaf under `8DjqPl`). Stage 1 as planned here is unchanged.

*Stage 1 of [the native-definitions design](2026-12-04-bench-native-definitions-design.md), section 6. The language is the core draft the trials converged on, [round 9](../scripts/bench-lang-trial/drafts/round9/bench.md); modules (builders, names, `language`, ports, files, `Param`) are stage 2 and not in this plan.*

## The goal

Bench has been a paper language for nine rounds: blind legs wrote it, and nothing read it but people. Stage 1 makes it a real language for plain computation. A `.bench` file is parsed, checked and run by the kit, in the page and in Node. The checker gives the same coded, tipped diagnostics as the rest of the kit. Stage 1 is done when three ports from the trials run and give the JavaScript originals' answers: Lens Bench's tracer (bit for bit), the PEG runner and the calculator. Then a blind leg writes Bench against the real checker, not a grep script.

What it unblocks: stage 2 (modules) builds on this checker and interpreter. Build time, when every top-level `let` and every `check` runs, *is* this interpreter. It also ends the dry trials: from here, a draft change is a spec change with tests.

**Served beyond the founding examples:** Lens Bench's optics (non-game, numeric) and the PEG runner (langplay, non-game, string-heavy). The data workbench is founding, so it can't be the "other" case. Each leaf's review checks the change against optics and PEG, not only the brief.

## Architecture

- **A new folder, `kit/bench/`**: the lexer, parser, checker and interpreter for Bench source. No dependencies, no Node built-ins: it runs in the page. Its syntax tree is its own, typed in a `.d.ts`, with spans (offsets) and lines on every node, as kit/parse's ESTree subset has. It does not reuse kit/parse, which reads JavaScript.
- **The spec is a document in the kit, `kit/bench/LANGUAGE.md`**, promoted from round 9 with whatever the modules7 rerun changes in the core. Each rule gets a stable section anchor that tests cite. From then on the trial drafts stop: a language change edits LANGUAGE.md and its tests together.
- **The checker produces a checked tree:** every expression typed, every name resolved to its declaration, every call resolved to one function (a call on a value, `<a>.<f>(…)`, resolved to its `<f>`), and every generic call to its type arguments. The interpreter and any later lowering read the checked tree, never the raw one.
- **The reference interpreter walks the checked tree.** It is small and slow on purpose ("obviously correct beats fast", as kit/interp), and it is the oracle the later backends are compared against. Values are copied on assignment (copy-on-write is an optimization it may skip). Traps are kit/ir's `trapError` shape with a span, and budgets for steps and call depth match kit/interp's.
- **Diagnostics** use the kit's `{ code, severity, message, tip, loc, range, edits? }` shape (kit/parse's). Free letters for new codes as of this plan: A, E, I, M, O, Q, X, Y, Z. The builder picks one per phase, and every code goes in `kit/bench/README.md`'s table. Every fix the spec names ("its fix shows the test above", `if let`, `throw`, `<s>.length`, `<m>[<k>] += <v>`) is a diagnostic whose tip shows it, with `edits` where the rewrite is mechanical.
- **Library + thin executable:** `kit/bench` is the library. `wb bench check <file>` and `wb bench run <file> [<fn> <args>]` are the thin face, so a blind leg's `check.sh` can call the real checker.

## Order, and why

1. **Spec, then parser.** The parser is checked against a corpus that already exists: every `.bench` file the core legs wrote (`scripts/bench-lang-trial/legs/round3` to `round7`). A file may fail to parse where the leg marked a GUESS, or where it was written to an older round whose syntax has since changed; the test lists each such failure with its reason. Module files (`legs/modules*`) parse only their core parts until stage 2.
2. **Checker in two leaves.** Declarations and types first, then flow (narrowing, definite assignment, all-paths returns, `inout` overlap, failure). The second needs the first's typed tree, and each is a full context's work.
3. **Interpreter**, then the **three ports** as the stage's eval.
4. **In parallel from the start: a spike on lowering.** The kit's IR has no integer value types (a sized integer is a store rule there), no maps or sets, no failure values and no growable lists outside the CPU tier's needs. The spike answers what the IR must gain to take checked Bench, or whether Bench gets its own lowering. That decides stage 1b, which this plan does not schedule.
5. **Last, a blind leg against the real checker** (the dogfood ruling): the optics task again, Sonnet and Haiku, with `check.sh` calling `wb bench check`. Where the checker's messages misled them is the finding.

## Decisions this plan makes (passed over, and when the other would be right)

| Call | Passed over | When the other would be right |
|---|---|---|
| A tree-walking interpreter over the checked tree is the first runtime | lowering to kit/ir first and running kit/interp | if the lowering spike finds the IR takes Bench with small changes |
| Bench's own syntax tree and parser in `kit/bench/` | extending kit/parse (acorn-based, JavaScript) | never: the syntaxes share too little |
| The spec moves into the kit as LANGUAGE.md | keep the drafts in `scripts/bench-lang-trial` | if the language is still moving round by round |
| Stage 1's math functions call the host's (`Math.sin`) and are marked as a known gap | write Bench's own bit-exact library first | when a second backend (C, wasm, GPU) needs the same bits; it is a leaf below, not blocking |
| Ports are checked against the JavaScript originals' outputs | hand-written expected values | for code with no JavaScript original |

## The leaves

Imported 2026-12-04 under parent `q7rHHO` as container `8DjqPl`; after import the tracker is the plan.

```yaml
tasks:
  - title: 'Bench stage 1: the core language parsed, checked and run in the kit'
    desc: |
      Stage 1 of project/2026-12-04-bench-native-definitions-design.md (section 6), planned in project/2026-12-04-bench-stage1-plan.md. Bench, the language nine dry trial rounds converged on, becomes real for plain computation: a .bench file is parsed, checked and run by kit/bench, in the page and in Node. Modules (builders, names, language, ports, files, Param) are stage 2, not here. Done when the three ports run and match their JavaScript originals, and a blind leg has written Bench against the real checker.
    children:
      - title: 'Bench stage 1: promote the core draft into kit/bench/LANGUAGE.md'
        ref: spec
        desc: |
          Why: the parser, checker and interpreter need one spec that tests cite, and the dry drafts in scripts/bench-lang-trial/drafts/ must stop moving once code exists. Every later stage 1 leaf reads this file.

          What: kit/bench/LANGUAGE.md, made from scripts/bench-lang-trial/drafts/round9/bench.md plus any core change the modules7 rerun recorded (project/2026-12-04-bench-round6-and-modules-probe-round3-findings.md, its last section). Give each rule a stable anchor (a heading or a short id) so tests and diagnostics can cite it. Keep the draft's voice and its placeholder convention (<name>), which the blind legs were taught with. Add kit/bench/README.md (what the folder is, its API as it grows, a codes table, a Traps section) and a row for kit/bench in no index (AGENTS.md's table stays as it is). Mark the trial's README: drafts after round 9 are edits to LANGUAGE.md.

          Already decided: the core is a prelude that your declarations and imports shadow, and core.<name> reaches it; if let stays out (Ben, session 44, top of the design doc). Optionals open by narrowing (map reads included) and unwrap.

          Out of scope: the modules reference (scripts/bench-lang-trial/drafts/modules7/modules.md) stays a draft until stage 2.

          Open, the builder's call: where the draft is ambiguous to someone implementing it (not to someone writing it), list each spot in the report rather than resolving it silently; settle the small ones in the text and flag the rest for the main thread.
        criteria:
          - kit/bench/LANGUAGE.md exists, holds every rule of round 9's bench.md (diffed by hand against it), and each rule has an anchor
          - The report lists every spot that was ambiguous to an implementer, each settled in the text or flagged
      - title: 'Bench stage 1: lexer and parser, with the trial legs as a corpus'
        ref: parser
        blockedBy: [spec]
        desc: |
          Why: everything later reads the syntax tree. The trials left a corpus of real Bench written by blind agents, so the parser can be tested against code nobody wrote for it.

          What: kit/bench's lexer and parser for the whole of LANGUAGE.md: edition line, use (with braces, without, as), declarations (fn with type parameters, record, enum, union, type alias, top-level let, pub), statements and expressions (precedence as the spec gives it, ..< looser than arithmetic, ?? needing parentheses with arithmetic, the newline rule and leading-dot continuation, trailing commas, string interpolation with format specs, Char literals, hex, exponents), patterns, lambdas, & at a call for inout. Never throws on bad input; returns { ok, tree, diagnostics }. Every node has a span and a line and column. The tree's types live in kit/bench/tree.d.ts.

          Tests: one per grammar rule, red first (AGENTS.md TDD). A corpus test over scripts/bench-lang-trial/legs/round3 to round7 (*.bench): each file parses, or each failure is listed as expected, by file and line, with its reason: a line the leg marked GUESS, or a form that changed after the round the file was written to (round 7's optics files are nearest the spec). Module syntax (builder, language, name, file, ranges) is stage 2: refuse it with a code that says so.

          Already decided: own parser, no dependency, no Node built-ins (kit/ rule). Diagnostics shape as kit/parse's. Free code letters: A, E, I, M, O, Q, X, Y, Z (pick one for syntax; name it in the README).

          Seams: kit/bench only. Do not touch kit/parse.
        criteria:
          - Every grammar rule in LANGUAGE.md has a parser test, and npm test passes
          - The corpus test parses every core leg file, with each expected failure listed with its reason (a GUESS line or a form changed since that round)
      - title: 'Bench stage 1: the checker, declarations and types'
        ref: check-types
        blockedBy: [parser]
        desc: |
          Why: the checker is what makes Bench Bench: "if the checker accepts a program, it runs". This leaf builds the half that needs no flow analysis, and produces the checked tree the interpreter reads.

          What: name resolution across a file and its use'd files (the prelude rule: own declarations and imports shadow the core's names, core.<name> reaches them, a clash between two sources is refused until qualified or renamed with as); declarations in any order and mutually recursive; types: the number types and literals taking their place's type (LANGUAGE.md Numbers: list items, return, argument, record field, declared if/match arms), no mixing, widening conversions exact, others trapping; strings, Char, lists (with max), maps, sets, tuples, vectors, optionals, function types (with fails), records (defaults, .( ) where the type is known, with), enums, unions (recursive), type aliases; a call on a value resolved to one function by its first parameter; generic functions: type arguments inferred from arguments and the place, a call they don't settle refused, a T only moved and compared with ==; match exhaustiveness on enums and unions and the .ok/.failed pair; the core library's signatures (the tables in LANGUAGE.md) as a prelude declared in Bench where it can be, or as typed built-ins. Output: the checked tree, every expression typed and every call resolved.

          Diagnostics: coded and tipped, each fix the spec names shown in the tip.

          Out of scope: narrowing, definite assignment, returns on every path, inout overlap and the failure rules (the next leaf); running anything.

          Seams: kit/bench; reads the parser's tree.d.ts, writes a checked-tree type beside it.
        criteria:
          - Each typing rule in LANGUAGE.md has a passing test and a refusing test with its code
          - The corpus files that parse also check, or each refusal is listed with the rule the leg broke
      - title: 'Bench stage 1: the checker, flow'
        ref: check-flow
        blockedBy: [check-types]
        desc: |
          Why: the rest of the guarantee. Narrowing is how Bench opens optionals (there is no if let, by Ben's ruling), and the inout and failure rules are what make a value language safe without references.

          What: narrowing of locals, parameters, field paths and map reads (map and key being names, paths or constants) by != none and == none, through &&, else, and early return/break/continue/fail, ended by the next assignment to that path; a block counts as returning when every path ends in return, break, continue, fail or a never-returning call; definite assignment for let/var with no value; return required on every path of a function with a result (a match whose arms all return ends the function); inout: marked at both ends, the caller's place a var or inout, the overlap rule (one place, one name per call; two different fields fine), no inout through a call on a value except the core's changing functions; failure: a failing call is try'd or matched, try only in a function failing with the same type, fail as an expression of any type, a failure of another type not passed up; lambdas read but never assign outer variables; a function may be kept in a local let but not stored, returned or put in a list (builder values are stage 2).

          Seams: kit/bench's checker.
        criteria:
          - Each flow rule in LANGUAGE.md has a passing and a refusing test
          - The corpus's refusals after this leaf are each listed with the rule broken, and none is a checker bug
      - title: 'Bench stage 1: the reference interpreter'
        ref: interp
        blockedBy: [check-flow]
        desc: |
          Why: the oracle every later backend is compared against, and the build-time evaluator stage 2 needs (every top-level let and check runs in it).

          What: kit/bench's interpreter over the checked tree: value semantics (assignment copies; copy-on-write is optional), int and sized integers trapping on overflow, wrapping (+% -% *%) and saturating (+| -|) operators, / truncating, % with the dividend's sign, f32 rounding on every result, conversions trapping when not whole or in range; strings in code points, units and utf8 as the spec gives them; printing a float as JavaScript's String does and {x:.n} as toFixed (ties away from zero, -0.00 kept), {n:,}; the list, map, set, string and vector functions of LANGUAGE.md, with vector operations in the stated order; failure values; traps with a span (kit/ir's trapError shape) and budgets for steps and call depth as kit/interp has them (maxSteps, maxDepth). Top-level lets computed once, before anything runs.

          Already decided: the math functions (sin, exp, pow, …) call the host's Math in stage 1, and the README says so as a known gap against the spec's "same bits on every backend"; a later leaf brings Bench's own.

          Also: wb bench check <file> and wb bench run <file> <fn> [args as JSON], as a thin face in kit/wb and scripts/wb (read project/agents/cli-design.md before building it).
        criteria:
          - Each run-time rule in LANGUAGE.md (number semantics, printing, each library function, each trap) has a test
          - wb bench check and wb bench run work on a corpus file, shown by a test
      - title: 'Bench stage 1 eval: three ports run and match their JavaScript originals'
        ref: eval
        blockedBy: [interp]
        desc: |
          Why: the stage's definition of done. The trials ported real kit code to Bench on paper; this runs those ports.

          What: take the best leg's port of each task (scripts/bench-lang-trial/task-optics.md, Lens Bench's tracer, from legs/round7/optics-sonnet; task-peg.md, the PEG runner, from legs/round5; the calculator from task-calc.md, from legs/round3 or round4), fix each to LANGUAGE.md (the size of the fix is a finding: record it), and run them in the interpreter on the inputs their JavaScript originals use. Compare: the optics port bit for bit against the JavaScript tracer on a grid of rays; the PEG runner's parse trees and failures on a set of grammars and inputs; the calculator's results. Keep the ports and the comparison as a prerelease test if slow. Write the findings as a dated doc in project/.

          Serves Lens Bench and langplay, the non-founding workbenches.
        criteria:
          - The optics port matches the JavaScript tracer bit for bit on a grid of at least 1,000 rays, shown by a test
          - The PEG and calculator ports match their originals on their task files' cases, shown by tests
          - A findings doc lists every change each port needed and why
      - title: 'Bench stage 1: a blind leg against the real checker'
        ref: blind
        blockedBy: [eval]
        desc: |
          Why: the dogfood ruling (AGENTS.md): before stage 2 builds on this, fresh agents use it. Until now the legs' check.sh was a grep script; now it can be the checker, and its messages are the thing under test.

          What: rerun task-optics.md with a fresh Sonnet and a Haiku leg (never Opus), given kit/bench/LANGUAGE.md, the task, and a check.sh that runs wb bench check, told to iterate until it passes. Read their output by hand. Findings: which diagnostics misled them, which fixes were missing, how many runs they needed. Then fix the messages (TDD) and record it in a dated doc.
        criteria:
          - Both legs' files pass wb bench check, or the findings say why not
          - A findings doc names each diagnostic that misled a leg and its fix
      - title: 'Bench stage 1 spike: what the kit IR needs to take checked Bench'
        ref: spike
        blockedBy: [spec]
        desc: |
          Why: the design says stage 1 lowers to the kit's IR, but the IR has no integer value types (a sized integer is a store rule there), no maps or sets, no failure values, and growable lists only as a CPU-tier need. Before anyone writes a lowering, find out whether the IR grows to take Bench, or Bench lowers to something of its own (a new stage between the checked tree and kit/lir, say).

          What: an investigation, answered in a dated doc in project/. Read kit/ir/README.md, ir.d.ts, kit/lir/README.md and kit/emit's backends; list each Bench construct (LANGUAGE.md) with how it would lower to today's IR, what the IR would need, and what each backend (JS, GLSL, a future C or wasm) would then need. Recommend one path with the options passed over. Effort: about one agent session; no code.

          What each answer changes: a small IR extension makes lowering stage 1b's next leaf; a large one makes it a design pass with Ben first.
        criteria:
          - A dated doc in project/ maps every Bench construct to the IR and recommends a path
        labels: [decision]
      - title: 'Bench: its own math library, the same bits on every backend'
        ref: math
        blockedBy: [interp]
        desc: |
          Why: LANGUAGE.md promises sin, exp, pow and the rest give the same bits on every backend because Bench brings its own. Stage 1's interpreter calls the host's Math instead, which is a known gap. It matters when a second backend runs Bench.

          What: correctly specified implementations (an fdlibm-style port, in Bench where the language allows, else in the interpreter's JavaScript with the same algorithm), tests against the host on a wide sample with every difference listed, and the interpreter switched to them. Not urgent: start it when the spike's path puts a second backend in view.
        criteria:
          - Every math function in LANGUAGE.md has its own implementation and a test over a sample of inputs
```
