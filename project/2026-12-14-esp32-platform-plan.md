# The ESP32 platform and its export: plan

*2026-12-14, leaf `GFDgRC` (stage 5, `3suVrF`; [the target profiles design](2026-12-10-target-profiles-design.md)). Inputs: [the C3 spike](2026-12-10-esp32-c3-spike-findings.md), [the C export design](2026-12-12-c-export-design.md) and [bench-export](../crates/bench-export/README.md). Imported 2026-12-14 under `3suVrF`; the tracker holds the current version.*

## Goal

`wb export c` writes an ESP-IDF project that builds, runs under Espressif's QEMU and hands back a record the host's `wb` replays. It serves the stage's dogfood: a sensor logger (not a game) and a small game, from one source checked against `full` and an ESP32 profile.

**The test for what gets built** (Ben): does it help an agent debug a runtime environment or check correctness? If not, it goes to [the backlog](backlog.md). Here that means serial in, serial out, a replayable record, a trap that says where, and measured memory, stack and step cost.

## Order

1. **QEMU first** (Ben, 2026-12-14: the CoreS3 Lite has not arrived). Everything that can be built and checked under QEMU is.
2. `saves` and then `app`: the record learns `Save`, then the project runs on the ESP32-C3, whose QEMU and toolchain are already installed. **The dogfood (`wLDLiN`) needs only these two.**
3. `s3`: the board's chip under QEMU.
4. `silicon`: the board. It waits on `arrived`. Nothing else does.

The board is an ESP32-S3 (Xtensa), so C3 results do not carry over to it: hence `s3`. Both `s3` and `silicon` are children of stage 5, so the stage stays open until the board has been run.

## Decisions that bind more than one leaf

Made here, for review:

- **A platform is named by its profile**: `--platform esp32-c3`, beside the existing `cli`. The export runs that profile's check and refuses what the check refuses ([foundations §11](2026-12-04-bench-language-foundations.md): an export is refused when the platform lacks something). Passed over: `--platform esp-idf --chip <chip>`, two names for one target; pick it if a second board on the same chip needs its own project.
- **A record with `Save` outcomes is built first** (leaf `saves`). The C run refuses to record a Program that saves (C export design, decision 4), and a logger's CSV is a `Save`. Passed over: the device logger writes its CSV through `text`; pick it if logging the outcome turns out large, but then one source no longer serves both targets.
- **A device export is one Program.** A composition takes no native record ([stage 4 dogfood](2026-12-12-stage-4-dogfood-findings.md), `I6h`), so it could not be checked.
- **QEMU tests are prerelease tests** that need `~/esp`; without it they say so and skip.

Ben's, as decision leaves: what the app does (`main.c`, a trap) and what the screen does.

## After import

- `job block add wLDLiN by <app's id>`: the dogfood is blocked only on `GFDgRC`, so closing this leaf would otherwise open it before the platform exists.
- Edit `wLDLiN` to say: each leg exports one Program, not a composition; "runs on the ESP32 path" means the C3 under QEMU; no board is needed.

## Ruled (2026-12-14)

> **Ben accepted, after asking why the device would differ from the C export: the export writes no `main.c`**, as for the CLI; the platform's setup (memory, task, clock, serial, saves, `app_main`) is a kit file the export regenerates, and `main.c` holds only the Program's inputs. **On a trap** the platform file prints kind, file, line, column and function, closes the run so the record is whole, and halts. This replaces the recommendation of a written-once starter in the tasks below; the screen decision stays open.

## Tasks

```yaml
tasks:
  - title: 'Decide the ESP32 app: who writes main.c, and what a trap does'
    ref: appchoice
    labels: [decision]
    desc: |
      Why: `wb export c` writes no `main.c` (C export design, D6: the person writes it), but an ESP-IDF project does not build without `app_main`, and on a device there is no shell to take a trap to. What waits: the ESP-IDF export leaf. Design: project/2026-12-14-esp32-platform-plan.md.

      Question 1, `main.c`. (a) The export writes a short starter `main.c` once and never overwrites it: it opens the run, steps it, prints `text`, records, and leaves a marked place for the Program's own inputs, which the person or agent writes against the header. (b) No `main.c`, as for the CLI: consistent, but the folder does not build until someone writes one. (c) A complete generated `main.c` with a serial command for every give and set: a script could drive any Program with no C written, at the price of a new by-name generator.

      Recommended: (a). Four stage 4 legs wrote a `main.c` from a header alone (project/2026-12-12-stage-4-dogfood-findings.md). Take (c) if the dogfood legs spend their effort on serial parsing.

      Question 2, a trap. (a) Print kind, file, line, column and function on serial, close the run so the record is whole, and halt. (b) Print and restart. (c) Leave it to `main.c`.

      Recommended: (a). A restart loop buries the first trap. Take (b) for an unattended device in the field.
    criteria:
      - Ben's two answers are recorded in the plan doc and the ESP-IDF export leaf is edited to match

  - title: "The C export's record logs Save outcomes"
    ref: saves
    desc: |
      Why: a record replayed by the interpreter is how an agent checks a native or device run. Today `<p>_open` answers `WB_BAD_CALL` with a record sink for any Program with `Save`, `Decode` or `Encode` (crates/bench-export/c/session.c, `bs_open`), because their outcomes are inputs the C run does not log. A sensor logger's CSV is a `Save`, so the stage's non-game workbench could not be checked on the ESP32.

      What: a Program whose only requests are `Save` records, and `wb bench play --replay` of that record reproduces its hashes, outcomes included (`.done` and each refusal). `Decode` and `Encode` stay refused a record.

      Already decided: every outcome is a logged input on a later instant than its request, carries the request, and the bytes are stored once by hash in `blobs` (bench/HOST.md `[host.outcome]`, `[host.effect-when]`; a replay performs no request). The outcome's JSON is wb-run's (`Effects::input`, crates/wb-run/src/effects.rs).

      Seams: crates/bench-export/c/{session.c,record.c}, wb.h's `record` comment, the generated header's prose, the README ("The record"), tests/it/record.rs (the oracle pattern to follow).

      Risk: the record holds inputs in the run's memory until `close`, and saved bytes may be large. Measure the memory a save costs a recorded run and state it in wb.h; on an ESP32 a run has about 150 KB.

      Out of scope: `Decode` and `Encode`, composition records, loading a record into the page.
    criteria:
      - A Program that saves, recorded by the C run, replays with `wb bench play --replay` on tree, wasm and c with equal hashes (a test)
      - The C record of a saving run matches wb-run's own record of the same inputs in the entries it logs (a test in tests/it/record.rs)
      - A save refused by the host (`save` NULL, or failing) replays as the same outcome (a test)
      - A Program with `Decode` or `Encode` is still refused a record, and the message says which request (a test)

  - title: 'Export an ESP-IDF project that runs on the ESP32-C3 under QEMU and replays on the host'
    ref: app
    blockedBy: [appchoice, saves]
    desc: |
      Why: the C export proves itself portable only when a folder a stranger gets builds and runs on a second architecture, and an agent can find out what it did there. The stage dogfood (`wLDLiN`, a sensor logger and a small game) is blocked on this.

      What: `wb export c <file> --program <name> --platform esp32-c3 --out <dir>` writes a folder that `idf.py build` accepts as it is. It first runs the `esp32-c3` profile check and refuses what that refuses. The folder has the exported unit, an ESP32 platform in C beside it, the starter `main.c` (see the decision leaf), and one script that builds, runs under QEMU with a file of input lines, and leaves three things on the host: the console log, the record, and each saved file. A README says how to run it.

      The platform: allocates the run's memory as one block and checks the allocation (an unchecked NULL `calloc` crashed the spike's chip); runs the run in its own task with a stack sized from the depth budget; steps a clocked Program on the period of its clock from `esp_timer_get_time`, and also on a `step` line, so a scripted run is deterministic; reads input lines from the serial console; prints `text`; serves `save` by writing the bytes to serial, framed so the script can cut them out; streams the record the same way; takes the wall clock, when the Program reads it, from a line giving the start time (the chip has none). After a run it reports the peak stack, the memory used and the slowest step, and it reports a step that outran its clock's period. A NULL host slot is a capability not offered (bench/HOST.md): no store, no files in, no pictures.

      Build facts from the spike (project/2026-12-10-esp32-c3-spike-findings.md, "What it changes"; the app to copy is scripts/esp32-spike/esp/): per-file flags `-std=c11 -ffp-contract=off`; `-O2`; a decision on the task watchdog (the spike turned it off; yours to make, say why); `bench_math.c` only when the unit calls it.

      Fix in the kit's C (bench-c's and bench-export's), not in the project's flags: gcc's `-Wmaybe-uninitialized` on `fq` in `__kernel_rem_pio2` (bench_math.c; initialize it), and bench-c's README claim of warning-free C, which holds for clang only. The spike built bench-c's unit and test host only, never bench-export's `session.c`, `record.c`, `hash.c` or `json.c`: expect more, since `uint32_t` is `unsigned long` on riscv32 gcc (session.c's `%u` of a `uint32_t` is one). The test host's `%u` and `i < 0u` (crates/bench-c/tests/it/harness.rs) need fixing only if a test here builds it.

      Environment: ESP-IDF v6.1.1 and QEMU under `~/esp`; scripts/esp32-spike/README.md has the install and its Traps (Python 3.12 first on PATH; QEMU without SDL3 hangs on a modal dialog, so run it under a timeout). `-icount shift=0` makes instruction counts repeat; they are not silicon time.

      Seams: crates/bench-export/src/{export,platform}.rs and c/; crates/wb-cli/src/export.rs (`--platform` accepts only `cli` today); the export help in wb-commands; guide/topics/native.md and bench-export's README, which the dogfood legs will read. Read project/agents/cli-design.md first. A second export into the same folder must not overwrite `main.c`.

      Open, yours to settle and report: the input lines' syntax (the starter `main.c` parses the person's own gives, so keep the helpers small); how the record and saves are framed among log lines. Check first that QEMU delivers serial input to the app: the spike never sent any.

      Risk: the record's inputs stay in the run's memory until `close` (about 100 bytes each), so a long logger run traps `memory`. Say in the README how long a recorded run lasts; streaming inputs out as they come is a change to record.c to propose, not to assume.

      Out of scope: the S3, the board, screen, touch, sensors, store, files in, `Decode`/`Encode`, compositions.
    criteria:
      - A folder exported for a sensor logger and for a small game builds with `idf.py build` with no warning from the kit's C (a prerelease test that says so and skips without ~/esp)
      - Under QEMU each, driven by a file of input lines, prints the same `text` and state hashes as `wb run` of the same actions, and its record replays with `wb bench play --replay` (the same test)
      - The logger's CSV `Save` arrives on the host as a file with the bytes `wb run --out` writes
      - A Program that traps reports kind, file, line and column on serial and leaves a whole record that replays to the same trap
      - A buffer the chip cannot give is reported on serial, not a crash (a test or a recorded run)
      - A Program the `esp32-c3` profile refuses is refused by the export with the same code (a wb-cli test)
      - The console reports peak stack, memory used and slowest step; wb help export, the native guide topic and bench-export's README document the platform

  - title: 'ESP32-S3 under QEMU: parity, a measured profile, and the export for it'
    ref: s3
    blockedBy: [app]
    desc: |
      Why: the board on order (M5Stack CoreS3 Lite) is an ESP32-S3: Xtensa, not the C3's RISC-V, with a single-precision float unit, 512 KB of SRAM and 8 MB of PSRAM. Everything that can be known before it arrives should be, so the board leaf finds only what silicon changes.

      What: `--platform esp32-s3` and `wb check --target esp32-s3` work, held to the interpreter under `qemu-system-xtensa` (the installed ESP-IDF lists an `esp32s3` machine in tools/idf_py_actions/qemu_ext.py). The profile supplies `f32` and emulates `f64`; its memory limit and stack figures are measured under QEMU, its per-operation costs are instruction counts and marked as such until the board confirms them.

      Start by checking the premise: install the Xtensa toolchain and QEMU under `~/esp` (a download of a few GB, outside the repository, like the C3's), and run the spike's corpus sample on the S3 (scripts/esp32-spike/, today C3 only). Whether this QEMU emulates the S3's float unit and PSRAM faithfully is not known; record what it does.

      Already decided: every number in a profile is measured (crates/bench-ir/src/esp32.rs). The profile is the chip's; its memory limit is internal SRAM. PSRAM is a board's, and waits for the board leaf.

      Seams: crates/bench-ir/src/{esp32,profile}.rs, help_codes.txt (R011 names esp32-c3), the export's platform from the ESP-IDF leaf.
    criteria:
      - The corpus sample runs on the S3 under QEMU with the interpreter's ends, values, counts and memory hash, or each difference is explained (a dated findings doc with commands)
      - On the S3 profile, `wb check --target esp32-s3` reports memory and stack and warns R010 for `f64` but not `f32` (tests)
      - The ESP-IDF export's prerelease test runs for both chips

  - title: 'The CoreS3 Lite has arrived and is plugged in'
    ref: arrived
    labels: [decision]
    desc: |
      Ben ordered an M5Stack CoreS3 Lite on 2026-12-10; on 2026-12-14 it had not arrived. Close this when it is on the desk and connected to the dev machine by USB. It exists so that only board work waits on the board.
    criteria:
      - Ben says the board is connected, or `ls /dev/cu.*` shows its port

  - title: 'Run the export on the CoreS3 Lite and correct what QEMU got wrong'
    ref: silicon
    blockedBy: [arrived, s3]
    desc: |
      Why: QEMU checks values, not the chip: its time is an instruction count, and its memory, peripherals and console are a model. A record from real silicon replayed on the host is the stage's strongest check.

      What: the logger and the game exported for `esp32-s3`, flashed to the board, driven from the host over USB by the same input lines, with records that replay and saves that match. The script flashes and monitors a port as it runs QEMU. The logger also takes one real reading, the chip's internal temperature, so a value the host did not choose goes through the record. Measure what only the board can: time per step and per float operation, the largest block, the stack peak, and correct the `esp32-s3` profile and the findings doc.

      Known difference to expect: the CoreS3's USB port is the chip's USB Serial/JTAG, not the UART that QEMU models (to be confirmed on the board), so the console setting and the input reading may need their own path.

      Open: whether the run's memory should move to PSRAM. Measure the step time both ways and report; a change to the profile's limit follows from that.

      Out of scope: screen and touch (the screen decision), other sensors, Wi-Fi.
    criteria:
      - Both Programs' records from the board replay with `wb bench play --replay`, and the logger's saved CSV matches (a findings doc with commands)
      - The findings doc compares the board's memory, stack and time per step with QEMU's, and the esp32-s3 profile cites it
      - The logger's record holds a temperature read from the chip and replays

  - title: "Decide what the CoreS3 Lite's screen and touch do"
    ref: screen
    labels: [decision]
    desc: |
      Why: stage 5's design named buttons and "if the chosen board has one, a display", and the board has a 320x240 touch screen. A Bench Program has no screen: its views are UI and are not exported; what reaches C is `text`, the state and output ports (project/2026-12-04-bench-language-foundations.md, section 11: a platform supplies a display model). QEMU does not model this board's screen or touch, so any of this is board work. Nothing waits on the answer.

      (a) Backlog both. Serial in and out already checks correctness, and an agent cannot see a screen. (b) The screen shows `text` in a fixed-width font; no new language or kit surface, and what it shows is what `wb run print text` shows. Touch stays out. (c) A display model the Program declares (a character grid or pixels) with touch zones as inputs: a real design, and the piece the Game Boy emitter will need.

      Recommended: (a) now. Take (b) if you want to watch or play the game on the board; take (c) with the Game Boy, so the display model is designed against two devices.
    criteria:
      - Ben's answer is recorded in the plan doc, with a backlog entry or a new leaf to match
```
