Leg chip8-haiku (task chip8) report. File: /Users/ben/git/workbench/scripts/host-dogfood/legs/chip8-haiku/chip8.bench (607 lines). Note: the leg's brief said to read only the listed files, and I did; I did not open the crates, other legs, or the reference, stub, or project/ folders.

1. Runs
- Run 1: errored. A010 "No function `asBytes` takes `Blob` as its first argument" at the `f.blob.asBytes()` call. Next: I added `asBytes` to the `use host { ... }` list, since the call is a UFCS call and needs the name in scope.
- Run 2: ok ("uses: host.file.pick", "wb bench check: ok", "all passed"). Next: I added doc and marker comments (GUESS and STRAIN lines), no code change.
- Run 3: ok, same output, after the comment edits. Final file.
Counts: errored 1, ok 2.

2. How hard it was: 3 of 5. The check passed after one fix. The hard part was choosing how to model the machine in Bench (no hex format for numbers, no per-key rising edge for `.buttons`, and deciding what the sixteen-key record holds), and writing 35 opcodes without a way to test them.

3. Per component
- HOST.md: `.file` Control, the by-use derivation (uses line), and `refuse-up-front` were clear. Misled on `<blob>.asBytes()`: it reads as a plain method, but it needs `use host { asBytes }` in the file, which the page does not say. Nothing on the clock was needed (the machine runs on its own clock).
- host.bench: helpful. The doc comments named each function and its purpose; the `// host` stub bodies did not mislead me.
- RUN-VERBS.md: clear for pick, drop, now, deny. Not enough for the test script (see 8).
- Kit pages (LANGUAGE, MODULES, VIEWS, bench/README): mostly clear. Missing: a hex format for numbers in strings (only `:.n` and `:,`); a `setU8` or byte write on `Bytes` (I used `<b>[<i>] = <v>`, which the checker accepted, but the pages list only the `setU16...` family); the `image` node's attribute types (the attr table has no `image` row, so I guessed `width` and `height` as f64).
- Checker messages: A010 was clear and named the blob. It did not suggest the import, which would have been the fix.

Rule ids relied on:
- host.file-control: clear
- host.gestures (pick): clear
- host.blob-read: misled (the import, see 7)
- host.by-use: clear
- host.refuse-up-front: unsure (I did not know what the `.file` Control looks like when the place refuses it, so I did not rely on it)
- host.headless: unsure (not needed for the file)
- gesture.hold (`hold(pad, k)` on a `.buttons` Control): clear
- control.kinds (`.buttons`, `.toggle`, `.number`, `.file`): clear, except the gamepad default (see 4)
- port.last / port.events: clear
- render.receives: clear
- node.el / text (view's `text` node): clear, but its name clashes with the language's `text` hook (see 5)
- image (host.image-node): missing (no attr table row)
- int-in-range, u8/u16 conversions: clear

4. Guesses (each GUESS line in the file)
- GUESS: the blob reads come by `use` too, for `.asBytes()` to find them. Settled by: HOST.md [host.blob-read] stating the import, or the UFCS rule noting host functions.
- GUESS: a builder with no steps is a valid chain (`pub builder Chip8 {}`). Settled by: MODULES.md saying an empty builder is allowed.
- GUESS: no max on the `.file` Control; the Program refuses a file past 3584 bytes itself, with a message. The place's max would refuse it silently. Settled by: what the page shows for a refused pick (not in the pages).
- GUESS: N and M are free keys. A design choice, not spec.
- GUESS: no gamepad list on `.buttons`. Settled by: whether `gamepad:` may be left out (VIEWS.md control.kinds does not say).
- GUESS: FX55 and FX65 leave I unchanged (a CHIP-8 reading choice).
- GUESS: a 60 Hz clock (`.tick(seconds: 1.0 / 60.0)`) with the speed as a share of each step. A design choice.

5. Strains (each STRAIN line in the file)
- STRAIN: the view's `text` node is renamed `shown`, since the language's `text` hook takes the name `text`. Wanted: `text(...)`. The pages do not say whether a hook and an imported node may share a name.
- STRAIN: the registers readout is in decimal, since the string format has no hex. Wanted: hex, as CHIP-8 is written in hex.
Also noted, not marked: the `.file` Control's refusal of a too-big file is silent to the Program, so the Program has to carry its own size check.

6. What I reached for first
- `{x:X}` or any hex format in a string: nearly wrote it. The codes list E012 for a bad format, so it would have been refused. The register readout is decimal instead (STRAIN).
- `.length` on a `Bytes`: nearly wrote it. LANGUAGE.md says `.length` is refused (`[str.views]`), so I used `.count`.
- `setU8`: wrote `m.mem[...] = ...` instead (accepted).
- `if let`: not written; the page refuses it, and `if x != none` plus narrowing was the shape I used.
- No JavaScript, no async, no `localStorage`, no file API.

7. How the Program reaches the host
- A file: the `.file` Control in the `ui` block plays `rom: [File last 1]`. Found in HOST.md [host.file-control]. The checker's `uses: host.file.pick` confirmed the Program used the pick capability (by the `.file` Control, the `File` type in `step`, and `pick(rom)` in the view). On a refused place (no pick), the Program's prompt still shows the button; I could not say from the pages what it shows then. Empty and too-large files come in as records and are handled in `load` (a fault, shown as a message). The blob's bytes come through `asBytes()` (the import, see 4).
- The clock: not used. The machine runs on the run's own tick (the task says the clock is the run's time, not a person's). No WallTime.
- Kept values, save, decode, encode: not used (the task does not ask for them).
- What I could not say: what the page does with a refused or failed host read (no outcome union in this Program), and what `Run anyway` shows for the file.

8. The test script (on paper, not run)
```
# chip8.wbrun: a ROM runs, the pad and speed work, a bad ROM and a bad opcode stop with a message
pick input=rom path=/fixtures/beep.ch8 media=application/octet-stream
wait for=1
expect text=chip8 has="Running beep.ch8"
expect text=chip8 lacks="Halted"
control name=running value=false
expect text=chip8 has="Paused at address"
control name=ops stepOne=true
expect text=chip8 has="Paused at address"
control name=running value=true
control name=speed value=1200
wait for=1
press label="1"
expect text=chip8 has="Running"
pick input=rom path=/fixtures/empty.ch8
expect text=chip8 has="The file is empty"
pick input=rom path=/fixtures/big.ch8
expect text=chip8 has="a CHIP-8 program has at most 3584"
pick input=rom path=/fixtures/badop.ch8
wait for=1
expect text=chip8 has="Unknown instruction 65535 at address 512"
control name=ops restart=true
expect text=chip8 has="Running beep.ch8"
```
Where the verbs could not say what I needed:
- No expect subject for a state field's value. I could not assert a register (V0 to VF), I, the program counter or the timers except through the readout view's text, and the readout is decimal.
- `control name=… stepOne=true` and `control name=pad …` (a `.buttons` record with one key on): no grammar for a record's fields in RUN-VERBS.md; I wrote it by analogy with `value=`.
- `press label="1"` cannot say press-and-hold versus press-and-release; a held key needs a `release` verb or a `hold` form.
- `text=<part>` with a single Program: unclear what the part's name is; I used `chip8` (the `let`).
- Timing: `wait for=<seconds>` counts time, not instructions; the test cannot check an instruction count.

9. The alternative (ALT-HOST-BLOCK.md)
- Judged from reading only; I did not write against it. For this task the by-use design costs less: only the `.file` Control is needed, which the block would not change (the file's Control needs no entry). The block would add one entry per capability, and this Program uses one.
- The block would have made the asBytes import visible: the entry for `.file` would have named the file reads, not a bare `use`.
- The by-use design hid one thing: which functions a capability brings (`asBytes`), since nothing in the Program says so until the checker refuses the call.
- The one thing I would take from the block: an up-front list of what the Program reaches (its `uses:` line, plus the functions it needs). The check's `uses:` line already gives most of this.

10. What I would change (most important first)
- HOST.md [host.blob-read] and host.bench: say that `asBytes`, `window` and `asText` must be imported (`use host { asBytes }`), or that they are in scope by default. The current text reads as a method on every `Blob`.
- Kit pages (LANGUAGE.md or the strings section): a hex format for integers in strings, e.g. `{x:X}` or `{x:x}`, or a stated way to format hex. Machine code is hex.
- VIEWS.md attr table: add the `image` node's attributes (width and height as f64, and the rgba `Bytes` form).
- RUN-VERBS.md: an `expect` subject for a state field (`state=<field>`), and a grammar for a Control's record fields (`control name=<c> <field>=<value>`), plus a press-and-release pair.
- HOST.md: whether `gamepad:` may be left out of `.buttons`, and what the page shows when a place refuses `pick` or drop.
- Kit pages (MODULES.md or VIEWS.md): whether a hook (`text`) and an imported view node (`text`) may share a name.
- Bytes: the pages list `setU16le`-style writers but not a byte write; say that `<b>[<i>] = <v>` is the byte write (it is, per the checker).

11. Where the pages leaned on files I was not to read
- VIEWS.md's "What does not check yet" points to VIEW-CODES.md for the W, G, H and N codes. I did not open it.
- MODULES.md's "A port per declared name" and [port.each-kind] point to WORKBENCH.md. I did not open it.
- VIEWS.md's "Not in this spec" section names WORKBENCH.md and the page's chrome. Not needed for the Program.
- Contradiction, checker against the page: HOST.md presents `<blob>.asBytes()` as a call with no import. The checker refused it (A010) until `asBytes` was imported. That is the one passage where the page and the checker disagree.

12. Counts
- Lines in chip8.bench: 607.
- GUESS lines: 7. STRAIN lines: 2.
- Left out of the task: nothing from the machine's required behavior. Every opcode is in (including the wait-for-key, BCD, and register load and store, which I wrote out). I did not use a WallTime clock or any kept values (the task does not ask for them). The gamepad list is omitted (see GUESS). No hex display (see STRAIN).
