# q-newwb design notes — loan explorer

## What this is
A small non-game Bench workbench: **loan-explorer**, a loan/mortgage payoff explorer.
No existing example covers money math (checked examples/: chip8, csv-explorer,
data-desk, designed-camera, dmg, epidemic, fields-live, fm-synth, gallery,
grotesk, habit-tracker, lens-bench(+live), metronome, page-layout, photo-filter,
playground, reaction-diffusion, sequencer-studio, slow, survey, virtual-camera,
workbench-page).

## The Program a person would type
    pub let mine = Loan()
      .principal(350000)
      .rate(6.5)
      .years(30)
      .extra(150)

## What the person sees (one page)
- Left: a control panel — sliders for principal ($1k–$1.5M), rate (0–15%),
  years (1–40), extra monthly payment ($0–$2,000); a Biweekly-pay toggle
  (button); a Reset button back to defaults.
- Right top: a line chart of remaining balance over time (months), with the
  scheduled-payoff point marked; the curve visibly shortens when extra/biweekly.
- Right middle: headline numbers as text outputs: monthly payment, total
  interest, months to payoff, payoff date (year).
- Right bottom: a per-year amortization table (Year, Paid, Interest,
  Principal, Balance) that updates live as sliders move.

## The language (builder + State + hooks)
- Builder fields: principal: f64, rate: f64 (percent), years: int,
  extra: f64, biweekly: bool. All clamped where they enter State.
- clock: .demand (sliders move the run; nothing ticks).
- init: compute payment + month-by-month schedule from the Program.
- step: recompute on any input change (last-1 of each rec).
- text hook: one sentence summary ("$1,472/mo, paid off in 24y 3mo,
  $208,914 interest").
- Outputs: payment, totalInterest, monthsToPayoff, balancePath, yearlyRows.

## Views
- plot view: balance curve (x = month, y = balance) with axes + legend.
- table view: yearly amortization rows from State.
- Controls: sliders bound to builder fields, toggle button, reset.
- preview samples for each view; a wb run script with gestures + expects.

## Done gate (per guide/places/shell.md)
check --deny-warnings ok; one wb run script (gesture, expect, diagnostics)
exits 0; wb preview exits 0; book offered + Quick Start written.

## FRICTION (verbatim errors, guesses, misleading guide lines)

1. **`payment: f64? = none` refused, and the tip points the wrong way.**
   Error: `A007 Expected f64, found none. tip: Only an optional (<T>?) can be none.`
   The field *was* declared optional. The real rule (bench/MODULES.md [builder.optional]) is
   that `<f>: <T>?` and `<f>: <T> = <default>` do not combine — "at most once". The guide's
   views-and-controls.md ("An optional field (f64?) gets an "auto" box") and the view package's
   own record (`x: f64? = none` in bench/packages/view/view.bench:65) both suggest `= none` is
   legal; the error reads as if `none` were the problem, not the `?` + `=` combination.
   Guess made: drop `= none`, keep `f64?` — that checks. A fresh agent could just as easily
   drop the `?`.

2. **`wb bench run` on a package file to test helpers: A054 on every `export`.**
   Error: `A054 export shares YearRow beyond its package, and this file is not part of one.`
   shell.md warns "Check the Program file: a package file alone makes every export A054",
   but testing.md section 1 says "Use it on the helpers your hooks call. pub functions of the
   file are callable" — without saying the file must be a Program file, so the two pages read
   as contradictory. Consequence: group3, money, scheduledPayment could not be unit-run
   directly. Worked around: tested through `wb bench play` outputs and the page's own text;
   the "350,00" money bug then surfaced in `wb preview --markup` (finding 4).

3. **`for m in xStep ..< n` iterates every integer, not by `xStep`.** I expected a stride
   (Swift's `stride`). Nothing in start.md or traps.md says `..<` has no step; the plots
   recipe hints at it by iterating `k` and computing `x = n * f64(k) / 4.0`. My chart drew
   300 tick labels (all "5y") instead of 5 before I saw it in `--markup`. Guess made:
   `for k in 1 ..< ticks { let m = xStep * k }`.

4. **`money()` printed "350,00" for 350000** — my own bug (pad3 branch order), but found
   only through `wb preview --markup`: no gate checks a helper's output. The text hook showed
   "446,405" (correct by luck: its last group is ≥ 100). Nothing in the guide's done list
   would have caught it — `check`, `play` and `preview` all passed with it.

5. **`wb preview` exits 0 even when every panel reports problems.** shell.md's done gate says
   "`wb preview` exits 0"; drawing.md and shell.md also describe `problems: none` as a
   panel's clean signal. Whether "problems: none" is required is ambiguous. I fixed them all
   anyway; a fresh agent reading only "exits 0" would ship a table with 0-width columns.

6. **A `.fill(weight:)` table column silently gets 0px when the fixed columns overflow.**
   Preview finding: `empty col/col[1]/grid[0]/gridRow[0]/text[3] and 30 more like it  0x15
   fix: no one change tried here fixes this without a new problem`. Nothing names the cause
   (56+92+92+92 + gaps > available width). I had to do the width arithmetic by hand.

7. **`heading(title, note)`'s note overflows with no way to wrap or shrink it.** The preview
   fix hint says "give col/row[0]/text[1] width: fill ... maxLines: 1" — but `heading`
   takes no props, so the only lever is shorter text. (Shortened the note instead.)

8. **Optional builder field + `to:` Control: the auto box is unverified.** The control checks
   and `names` lists it (`control control name=payment  # number step 50, writes
   first.payment` — no mention of "auto"), and [control.auto] promises an "auto" checkbox
   in the generated form, but the form cannot be seen from a shell. Guessed: it works as
   documented; a browser check would confirm.

9. Small: the A035 errors (left of `??` must be optional, found `f64`) were consequences of
   finding 1 and clear once understood. No friction there.

10. **`wb run`'s `action` verb presses the button but its `.edits` never land.**
    `action name=reset` reports ok, yet the next `expect out=payment` reads the old value
    (`error WB026: out=payment reads "2691.197192545168", not value=2212.24 within 0.01`),
    even after `wait for=1` (one `@ 1` step, no re-init). The commit path exists in the kit
    (`crates/wb-core/src/session_run/action_run.rs`: `Gives::Edits(e) => target.commit(&e)`)
    but the headless verb (`crates/wb-core/src/headless/book_verbs.rs:219`) only sends an
    ACTIVATE event; the headless gesture layer has no action handling. So a reset (or any
    edits action) cannot be proven from a shell. Worked around: the action stays (it checks
    and builds, and the page draws its button in the Run pane) but run.txt only presses it,
    with no expect after. Unverified end-to-end; a browser click would confirm.

## RESULT (final state)

Built: examples/loan-explorer/ — a loan payoff explorer.

    examples/loan-explorer/loan-explorer.bench   the Program file: first (standard 350k), payoff (paid hard)
    examples/loan-explorer/packages/loan/loan.bench   the package: builder, State, hooks, chart, table, reset action
    examples/loan-explorer/packages/loan/wb-package.json
    examples/loan-explorer/book/quick-start.md   five steps, five live links, all played by wb run --book
    examples/loan-explorer/run.txt               the proof script: 11 ok, 0 failed
    q-newwb-notes.md                             this file

Gates, all run from examples/loan-explorer with the repo's prebuilt wb (same commit):

    wb bench check loan-explorer.bench --deny-warnings   ok
    wb bench build loan-explorer.bench                   built (2 Programs)
    wb bench play --program first / payoff               init text correct (2,212/mo, 30y; 7y 1m hard)
    wb preview loan-explorer.bench                       exit 0, problems: none on all 3 samples x 2 views
    wb run loan-explorer.bench < run.txt                 11 ok, 0 failed, 0 cascaded
    wb run loan-explorer.bench --book < /dev/null        0 failed
    wb bundle loan-explorer.bench --out /tmp/loan-explorer.html   wrote (5.3 MB)

Design changes from above, with reasons:
- The table dropped the "paid" column (it is interest + principal; five columns do not fit
  the preview's 360px cell — friction 6). Columns: year, interest, principal, balance.
- Reset stayed, as an action with .edits (one Undo step), but run.txt cannot prove it:
  headless actions never land (friction 10).
- The payment field is optional (f64?): "auto" means the scheduled payment; a fixed payment
  below the interest makes the balance grow, the table say "never pays off", and the check
  hook file a warning (verified with a scratch file: warning noCover at its place).
