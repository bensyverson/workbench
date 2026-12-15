# A command-line tool: `wb export c`

A person who asks for "a command-line tool" or "a native program" wants a program that runs without `wb` or a browser. `wb export c` turns a Program (or a composed workbench) into a folder of C; you write the one `main.c` that drives it and build with the one `cc` line it prints. Write the Program first, check it, then export.

    First:  `wb export c <file>.bench [--program <name>] --out <dir>`, then read `<dir>/<name>.h`
    Learn:  this page; `wb help export` for the flags and exit codes
    Help:   `<dir>/README`, `<dir>/wb.h` (status codes, the host table, how long a read stays valid), `<dir>/wb_cli.h`

## The header is the API

`<name>.h` (`<name>` is the Program's `let`) is generated from your Program, and its comments are your `///` comments: write the Program's doc comments for a stranger holding only that header. It declares, in the order you use them:

```bench-shape
<name>_open(buffer, size, host, options, &run)   /* a Program is "opened", not started */
<name>_give_<port>(run, <fields>)                /* an event input; <name>_set_<port> for a value input */
<name>_step(run, now)                            /* the next instant of the Program's clock */
<name>_text(run, &text)  <name>_state(run)       /* its text; its State, read through accessors */
<name>_close(run)
```

- **The run lives in a buffer you own**, at least `<NAME>_MEMORY_MIN` bytes. That number counts the Program, its ports and its first step, not your data: the header's comment names what to add for each picture and each kept value. `malloc` a multiple of it. Too small is `WB_TOO_SMALL` at open, or a `memory` trap at a step.
- **Every call answers a `wb_status`**: check it. `WB_IDLE` means a demand clock had nothing due. A give outside its port's type answers `WB_REFUSED`.
- **A handle** in a State (a string, a list, a map) is read with the header's accessors, never by its member: `<name>_<Type>_count`, `_at`, `_text`. A `wb_text` has `utf8` and `len` and no trailing NUL: print it with `"%.*s"`.
- **`<name>_step(run, now)` takes `now` only when the Program has a `WallTime` parameter** (else `<name>_step(run)`). Pass `wb_cli_now()`, or `wb_cli_time("<yyyy>-<mm>-<dd>T<hh>:<mm>:<ss>Z", &now)` (the text `wb run --now` takes) or `wb_cli_date("<yyyy>-<mm>-<dd>", &now)`.

## Build

The printed line, run from inside the folder with no `-I`: `cc -std=c11 -O1 -ffp-contract=off -o <name> main.c <sources> -lm`. Keep `-ffp-contract=off`: without it a float result and the state's hash change. `--budgets strip` drops the step and cell counting (a run goes on where `wb run` would stop). **A tool that reads a file needs it:** a step has 10,000,000 cells and parsing a few MB spends them (a 3-column CSV passed at 4 MB and trapped `cells` at 5 MB without the flag).

## What the host calls become

`main.c` includes `wb_cli.h`, makes `wb_cli_new(<store file or NULL>, <saves folder or NULL>)` and passes `wb_cli_host(cli)` to open. NULL for the host offers the Program nothing.

    WallTime           the `now` argument of step
    persist, keep      the store file (the JSON `wb run --store` keeps); read at open, written after a step
    File, Blob         `wb_cli_file(cli, <path>, &blob, &name)`, then give the blob to the port
    Save               a file in the saves folder; its outcome reaches the next step
    Decode, Encode     PNG and JPEG; their files are in the folder only when the Program asks

## A tool that reads a file

A Program that takes a file has a `File` input port and a `.demand` clock: a step runs only when something was given since the last, so a Program that reads in slices (`csv` `next`) needs a give before each step. The shape, with the names your header shows:

```bench-shape
wb_cli *cli = wb_cli_new(NULL, NULL);   wb_Blob blob;  const char *name;
if (wb_cli_file(cli, argv[1], &blob, &name) != 0) return 1;
size_t size = <NAME>_MEMORY_MIN + (size_t)blob.size * <rate> + <slack>;   void *buffer = malloc(size);
<name>_run *run;  <name>_open(buffer, size, wb_cli_host(cli), NULL, &run);
for (;;) {
  <name>_give_<port>(run, name, "<media type>", &blob);   /* the same blob each time */
  wb_status s = <name>_step(run);                         /* WB_TRAPPED: stop */
  if (<name>_state(run).<done field>) break;
}
wb_text out;  <name>_text(run, &out);  printf("%.*s", (int)out.len, out.utf8);
<name>_close(run);  free(buffer);  wb_cli_free(cli);
```

The Program says when it is done (a State field) and why it could not read the file (another). The report is the Program's `text`; `main.c` reads, loops, prints, and turns a trap or that text into stderr and a nonzero exit.

The buffer holds the file's parse, several times the file (a 3-column numeric CSV trapped `memory` at 4 bytes per file byte and read at 8), and resident memory follows it. Take the rate from the header's comment, else start well over and double on `WB_TRAP_MEMORY`.

## A native run is recorded

Set `wb_options.record` to a sink (`int (*)(void *ctx, const char *text, size_t len)`, 0 to go on); once `close` returns, what it received is a record that `wb bench play <file>.bench --replay <record>` checks against the Program: the same state hashes, or it says where they differ. Give the buffer room for it.

## On an ESP32-C3

`wb bench check <file>.bench --target esp32-c3`, then `wb export c <file>.bench --platform esp32-c3 --out <dir>`: an ESP-IDF project. Write only `<dir>/main/main.c` (input lines to gives); `<dir>/README` says how, `./run.sh input.txt` runs it under QEMU, and `wb bench play <file>.bench --replay <dir>/out/record.json` checks the record.

## As a Mac app

`wb export c <file>.bench --platform macos --out <dir>`: the folder above plus a window, for one Program. Write only `<dir>/main.c`, every seam optional (the folder builds and opens a window without it): `wb_macos_draw(run, canvas)` fills the RGBA picture from the state, `wb_macos_pointer` gives the pointer, `wb_macos_setup` names the window; `wb_macos.h` says each, and they run between steps on the run's thread. The panel beside the picture is generated from the Program's `ui` Controls and their `keys:` are the keyboard, so main.c needs no input code for them (`wb_macos_key` takes the rest); a `to:` Control is left out. An agent runs `./<name> --headless --frames <n> --record rec.json --shot last.png --do 5:brightness=40 --do 9:+KeyA --shown` (no window server; `--do <steps run>:<action>` plays a Control or a key), then `wb bench play <file>.bench --replay rec.json`; a trap's place is on stderr, exit 1. `<dir>/README` has the flags and the keys.

## Refused, so write the Program without

- an audio output; a `.tick` or `.frame` part in a composed workbench (only `.demand` parts run); a `WallTime` in a part, or a port per declared name;
- a port record holding a list, a map, a set, `Bytes` or a recursive type; a `Blob` or `File` in a port record;
- a Program named `hash`, `json`, `wb`, `main` or another file of the folder;
- an input port named with a platform line word.

The message names the cause. A Program that needs a real-time clock or sound is a page.

Done when you built the folder with the printed line, ran the tool from the command you give the person, and a small input's output was checked by hand.
