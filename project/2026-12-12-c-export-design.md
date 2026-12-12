# The C export's interface: what a person writes main.c against (2026-12-12)

Leaf `Sp3dpQ` (`design` in [the stage 4 leaves](2026-12-11-stage-4-leaves.md)), written by opus-design. Settles the interface `wb export c` writes, so the paper dogfood (`05G0Bk`) can put it in front of blind legs before anything is built. Inputs: [the converge](2026-12-08-chapter-2-converge.md) (row 8, stage 4), opus 4.3 to 4.6 and fable's six checks ([opus](2026-12-09-chapter-2-design-opus.md), [fable](2026-12-09-chapter-2-design-fable.md)), [HOST.md](../bench/HOST.md), [bench-lir's README](../crates/bench-lir/README.md) (layout, run block, footprint, resident sessions), [bench-c's README](../crates/bench-c/README.md), [bench-export's README](../crates/bench-export/README.md) and wb-run's README ("How a run goes", requests, `persist`).

**The drafts** are in [`scripts/export-draft/`](../scripts/export-draft/README.md): `wb.h` (shared by every export), one header per Program (`csv.h`, `habits.h`, `photo.h`, and three checks beyond the leaf's list: `town.h` for epidemic, `stage.h` for lens-bench's scene, `b.h` for bench-export's every-kind test source), `wb_cli.h` (the CLI platform's helpers), a stub library and a main per header, and `reference/csvx.c`, a hand-written CSV tool. `scripts/export-draft/check.sh` checks them all (clang, `-std=c11 -Wall -Wextra -Werror -pedantic`): each header compiles, is included twice, builds with its stub, runs, and every function it declares is called and printed; `csvx.c` compiles with no cast and no handle member.

Decided before this leaf and not reopened: D1 to D6 of the leaves doc (a host table the caller owns; hashes in the record; `.none`/`.demand` compositions; the frame ceiling kept under stripped budgets; the store file is `wb run --store`'s JSON; no generated `main`), no globals, C11 warning-free, no Rust in the C, budgets strippable and traps kept, `Decode`/`Encode` refused (but see "The photo filter" below).

> **Corrected 2026-12-12 (session 99).** The claim that `Decode`/`Encode` are refused by the export was never Ben's ruling: it came from this plan's reading of converge row 13 (which is about unported bridged primitives). Ben ruled the opposite on 2026-12-10 ([host pictures plan](2026-12-10-host-pictures-plan.md), "Ruled"): the C export decodes with Wuffs and encodes with `stb_image_write`, behind a picture platform function; the headless `wb` has pure-Rust codecs. So photo-filter is an export target, the header emits the picture calls, and a leaf for the picture platform functions (vendored Wuffs and stb) is owed beside the CLI platform. Each mention below of Decode/Encode being refused is wrong.

## The shape in one screen

```c
wb_status <p>_open(void *buffer, size_t size, const wb_host *host, const wb_options *options, <p>_run **run);
wb_status <p>_step(<p>_run *run [, wb_WallTime now]);       /* only if the Program has a step */
wb_status <p>_text(<p>_run *run, wb_text *text);             /* only if it has a text hook */
<p>_State <p>_state(const <p>_run *run);
<p>_<Builder> <p>_builder(const <p>_run *run);               /* only if the builder has fields */
wb_trap   <p>_trap(const <p>_run *run);
wb_status <p>_close(<p>_run *run);

wb_status <p>_give_<port>(<p>_run *run, <field>, ...);       /* an event input: one record */
wb_status <p>_set_<port>(<p>_run *run, <field>, ...);        /* a value input: holds from the next step */
uint32_t  <p>_<port>_count(const <p>_run *run);              /* an event output: what the last step pushed */
<p>_<T>   <p>_<port>_at(const <p>_run *run, uint32_t i);

wb_text   <p>_String_text(const <p>_run *run, <p>_String s);
uint32_t  <p>_list_<T>_count(...);   <T> <p>_list_<T>_at(..., uint32_t i);
uint32_t  <p>_Bytes_count(...);      const uint8_t *<p>_Bytes_data(...);
uint32_t  <p>_map_<K>_<V>_count(...); <K> ..._key(..., i); <V> ..._value(..., i); bool ..._get(..., key, &value);
uint32_t  <p>_set_<T>_count(...);    <T> ..._at(..., i); bool ..._has(..., member);
<T>       <p>_ref_<T>_get(...);      /* a recursive type's box */
```

`<p>` is the Program's `let` name. Records, enums, unions, optionals, tuples and vectors are plain C types the caller holds by value; strings, lists, `Bytes`, maps, sets and boxes are handles read through the functions above.

## The decisions

Each says what was chosen, the options passed over, and when Ben would pick another.

### 1. The run object and its lifetime

**Chosen:** an opaque `<p>_run`, placed by `open` inside the caller's buffer (aligned to 16 there), holding bench-c's `Cx`, the homes of `p` and the state, the event queues, the value inputs, the time and the record writer. It lives from `open` until `close`; `close` frees nothing (the buffer is the caller's) and finishes the record. After `WB_TRAPPED` the run is discarded as `Resident` discards a session (`CallError::Discarded`): only `trap` and `close` answer; every other call is `WB_BAD_CALL`. Two runs in two buffers share nothing, so two runs (of one Program or two) live in one process.

*Passed over:* (a) `<p>_new` returning a `malloc`ed run (fable's `_new`/`_free`): a hidden allocation, wrong for ESP32 and for a caller with an arena; (b) a caller-declared `struct <p>_run` of known size: puts the run's private fields in the header, which then changes whenever the session does. *Ben would pick (a)* if a desktop-only export wanted the shortest main; a two-line wrapper gives it.

### 2. open, init, step, text, close

**Chosen:** `open` begins the run (`bench_begin`), writes `p`'s home from the constant bytes embedded at export, reads the clock hint, runs `init`, then restores the `persist` fields from `host->store_read` (logging `host.store` as HOST.md says). There is no separate `init` call. `step` runs one instant. `text` runs the text hook and returns a view. `state` copies the state's own fields out. `close` ends. A Program with no `step` (epidemic) has no `<p>_step`; one with no `text` hook has no `<p>_text`.

*Passed over:* a separate `<p>_init`, the word list of the converge and fable. It would tell "the buffer is too small" from "init trapped", which the status already tells (`WB_TOO_SMALL`, `WB_TRAPPED`), and it adds a call a blind leg can forget (then every step is `WB_BAD_CALL`). *Ben would pick it* if a caller must do something between laying out memory and running Bench code; nothing in stage 4 does (params are constants, the store is read by the run). **The `core` leaf's text says "init runs init": it should read "open runs init".**

All calls answer a `wb_status` and return values through out-parameters, except the pure reads (`state`, `trap`, accessors), which return by value and cannot fail.

> Revised 2026-12-12 ([paper dogfood](2026-12-12-stage-4-paper-dogfood-findings.md), F3, F8, F10): `csv.h`'s top comment and its `csv_state`/`csv_step`/`csv_text` comments now say how a file is opened and when the Program has settled (`state.loading` and `state.filtering` both false; a step reads one 131,072-byte slice; gives other than a new file are lost while loading), because both csv legs guessed "step until `loading` is false" and neither waited for `filtering`; `habits.h` says that `rows` and `today` are empty until the first step, because habits-sonnet guessed it needed a priming step and the header was silent. `open` sets `*run` to NULL on `WB_TOO_SMALL` (`wb.h`), because habits-haiku could not tell whether `*run` was set on failure.

### 3. How the person gives time

**`Time` comes from the run's clock; the person never gives it.** Each `step` is the Program's next instant: a `.tick(<s>)` Program's next multiple of `<s>`, a `.frame` Program's next 1/60 s, a `.demand` Program's instant 1 ms after its last, made only when something was given or set (else `WB_IDLE`, no step). Time is exact (integer numerator and denominator, opus 4.3's counters), so a record's stamps and wb-run's grid agree, and a native record replays in the page. The run stamps each given input at the instant that takes it, which is a stamp wb-run's schedule applies at the same step. The header's doc comment on `step` says the clock in words ("a tick of 1/30 s, so each call is the next tick").

**`WallTime` is an argument of `step`, present only when the Program's `step` takes one** (`habits_step(run, now)`). The run applies HOST.md's `[host.date-log]` rule to the readings it is given (logged at the first step and again on drift or a new zone), so a record replays the same `WallTime`. `wb_cli_now()` reads the system clock and `wb_cli_time("<iso>")` reads `wb run --now`'s form.

> Revised 2026-12-12 (paper dogfood, F6): a date has no name in `WallTime`, so both habits legs built `"<date>T12:00:00<zone>"` and fed it to `wb_cli_time`, whose text is `--now`'s form. `wb_cli.h` gains `wb_cli_date("<yyyy>-<mm>-<dd>", &time)` (that day's noon in zone UTC, so any machine zone reads that date); `wb.h` states the day formula (`floor((epochMs + offsetMinutes * 60000) / 86400000)`, 2026-12-12 is day 20799) and `habits.h` says that `state.today` and `habits_give_check`'s `day` count it. A day number of an arbitrary date is left to the caller (`today` after a step with that date, then minus the offset in days); `wb_cli` has no `day_of` helper (not asked for).

*Passed over for Time:* (a) `step(run, t)`, the caller's instant, refused off the clock's grid: a CLI author has no time to give and would have to compute `k/30`; (b) `advance(run, t)`, every due instant up to `t`: a CSV load is "step until loaded", which (b) can only express by guessing a `t`. *Ben would pick (b)* for a real-time host (a window, audio): it is stage 6's call, added beside `step`, not instead of it. *Passed over for WallTime:* a `now` slot in the host table (the leaves' `host` leaf wording): it hides an input the header could show, and a test then has to fill a callback to pin a date. **The `host` leaf's text ("read from `host->now`") should change to the argument.**

### 4. How an event, a value and a file go in

**Chosen:** one function per input port. An event input is `<p>_give_<port>`, a value input `<p>_set_<port>`; a union-typed event input is one `give` per case (`<p>_give_<port>_<case>`, the ports leaf's "a port per declared name"). **The port's record is given as its fields, one argument each, in declaration order, named as in Bench**: a number or enum as its C type, a `String` as `const char *` (UTF-8, NUL-terminated), a `Blob` as `const wb_Blob *`, a nested record of inline fields as its C struct by value. A record with no fields takes none (`habits_give_add(run)`). The run checks the value as wb-run's codec does: out of range, not UTF-8, or a file the host does not hold is `WB_REFUSED` with nothing changed (N011/N012/N021's cases). Past a port's `max`, records wait for later steps as MODULES.md says; past `last <n>`, the latest win. The header's comment on each says its limit, its ranges and the Control's `///` label.

**A file** is a `File` record: `<p>_give_<port>(run, name, media, blob)`. The blob is one the host already holds (`host->blob_size` knows its hash); `wb_cli_file(cli, path, &blob, &name)` reads a file into the CLI host and fills both. The run applies `[host.file-control]`'s `accept` rule (a generated check per port) and the 128 MiB cap.

*Passed over:* (a) a struct per port record: named fields with designated initializers, but a record holding text needs a second C form (`const char *` where the memory form has a handle), so two types per record; (b) the caller making handles (`<p>_make_String`) and filling the read-side struct: one type, but a leaked handle when a give is skipped and two calls per string. *Ben would pick (a)* if the paper legs misorder positional arguments (watch `stage_set_lens`, four doubles). **Refused at export, by port name:** a port record holding a list, map, set, `Bytes` or a union with heap fields. No Program of the corpus I checked has one; un-park with (b) when one does.

> Revised 2026-12-12 (paper dogfood, F2, F7, F8): "the header's comment on each says its limit, its ranges and the Control's `///` label" was not enough: the label (`Table button`, `Add`, `Keep`) says nothing of what the record does. Each give's comment now also says what the Program does with it, read from the Program (not guessed): `csv_Do`'s members say what `at` means (a column from 0 for `sort` and `column`, ignored by the rest; `sort` cycles ascending, descending, file order); `habits_give_add` says it adds the name of the latest draft (csv-sonnet and csv-haiku guessed `at` from "0 to 199" alone; both habits legs guessed that `add` carries or lacks a name); `habits_give_check` toggles a day; `habits_give_keep` cancels a removal and saves nothing (habits-sonnet never called it, unsure whether the step persists on its own). A rule of the Program (a duplicate name, a file past 20,000,000 bytes) is not a `WB_REFUSED`: the Program answers in its state (`said`, `problem`); `wb.h` says so (habits-sonnet asked whether a duplicate name traps or is refused). The header leaf can only write these comments if the Program says them: see the findings doc's decision D3 (Program doc comments).
>
> `csv_give_source` also said "at most 128 MiB" only, which is the host's cap; the Program's is 20,000,000 bytes (`MAX_BYTES`), answered as `problem`. Both are now said.

### 5. How outputs and event outs come back

- **The state and its `out` fields:** `<p>_state(run)` returns the state record by value, `out` fields included (a derived `out <port> = <path>` field holds its path's value, as the JSON codec writes it). Heap fields are handles.
- **The builder (`p`):** `<p>_builder(run)` returns the builder record the Program was exported with (`csv_builder(run).perPage`), because a caller needs what the Program was built with (the page size) and `p` is fixed at export. Not drawn in `stage.h` and `b.h` (their builders hold lists and maps); the header leaf generates it for every non-empty builder.
- **Event outputs:** after a step, `<p>_<port>_count(run)` and `<p>_<port>_at(run, i)`: the records that step pushed (none after `WB_IDLE`), valid until the next step (`stage_focusRequest_*`).
- **Requests** (`Save`, and any later request type): performed by the host table after the instant commits (`host->save(...)`), in push order; the outcome is fed back by the run as the paired input a millisecond later, so the next step sees it (`[host.effect-when]`, `[host.outcome]`). A NULL slot answers `.refused(why: .notOffered)`. The caller writes no code for a request unless it fills the slot itself. This is the leaves' "surfaced to the caller as a typed request": the typed request is the slot's arguments.
- **`text`:** a `wb_text` view into the run, not NUL-terminated, valid until the next call that runs the Program.

> Revised 2026-12-12 (paper dogfood, F1, F5): **the rule for a State's fields: the exported state type has every field of the Program's `State`, in declaration order, and its comment says which are the Program's own working storage ("internal"); no field is hidden.** Why: hiding needs a marker in Bench the language does not have (the Program cannot say which fields are private), the state hash and the record cover the whole state anyway, and a hidden field would make `<p>_state` a different type from the state a debugger sees. The cost, seen in the paper: csv-sonnet and csv-haiku read a 24-field `csv_State` and had to guess which to use (`pending`, `quotes`, `scanned` are parser internals; `shown` is every matching row, not a page, and both legs printed all of it instead of the page: wrong output the stub's two rows could not show). Applied to `csv.h` (`source`, `line`, `pending`, `pendingLine`, `quotes`, `blankLine`, `scanned` marked internal; `offset`/`size` named as progress) and to `habits.h` (`Habit.first`, `words`, `carried` internal; read the days from `rows`). The generator can write such comments only from the Program's own: a field's `///` doc comment, else the `//` comment above it; the explorer has `//` comments for its parser group and none elsewhere, so most of the comments in the drafts are written by hand from reading the Program, which the header leaf cannot do. See the findings doc, D3.

*Passed over for requests:* the caller reads pending requests after each step and answers each (`<p>_saves_count`, `<p>_answer_saves`): a blind leg that forgets to answer stalls the Program forever, and the CLI platform would duplicate the loop in every main. *Ben would pick it* for a host whose answers come asynchronously (a GUI's save dialog, stage 6): the slot then gains a "pending" answer, which this draft does not design.

### 6. The status enum and the trap struct

`wb_status` (in `wb.h`): `WB_OK`, `WB_IDLE` (a demand step with nothing due), `WB_TRAPPED`, `WB_REFUSED` (an input that does not fit), `WB_NOT_KEPT` (the step ran but the kept values were not written: the store refused, or the document passes 64 KiB, `[host.persist-size]`), `WB_TOO_SMALL` (open), `WB_BAD_CALL` (a null pointer, or a call after a trap). `wb_trap` is `{kind, name, file, line, column, function}`: `kind` a `wb_trap_kind` in bench-rt's order (`run_block.rs`'s `KINDS`, so `RB_TRAP_KIND` maps by `+0`), `name` the language's word (`"index"`), `file`/`line`/`column`/`function` from the trap site table, every string static. Out of memory is `WB_TRAPPED` with `WB_TRAP_MEMORY`, as LANGUAGE.md `[decide.trap-names]` has it. An internal error (bench-c's `x->why`, a kit bug) is `WB_TRAPPED` with `WB_TRAP_INTERNAL` (after the language's twelve, so the mapping stays `+0`) and `name` holding bench-c's reason.

> Revised 2026-12-12 (paper dogfood, F9): the enum said what each status means but not which function answers it. `wb.h` now says: `WB_BAD_CALL` by any function; `WB_IDLE` and `WB_NOT_KEPT` by `<p>_step` alone, and `WB_IDLE` only on a demand clock (never `csv_step` or `habits_step`, which say "never WB_IDLE: a tick clock always runs"); `WB_TOO_SMALL` by `open` alone; `WB_REFUSED` by gives and sets alone, for a value outside its port's type. A give answering `WB_OK` says only that the record is queued. Because habits-sonnet could not find which function answers `WB_IDLE` or `WB_BAD_CALL`, csv-haiku treated `WB_IDLE` and `WB_NOT_KEPT` as non-failures of a csv step that cannot answer them, and habits-haiku reported `WB_NOT_KEPT` from a guess.

*Passed over:* (a) a `why` text for refusals (`<p>_why(run)`): one more function, and a C caller's refusal is mostly a range its own arguments broke, which the header's comment states; (b) a per-call error struct out-parameter: heavier on every call. *Ben would pick (a)* if paper legs cannot tell why a give was refused.

### 7. Accessors

Handles are one-member structs (`typedef struct { uint32_t at_; } csv_String;`), so a `csv_list_String` cannot be passed where a `csv_list_int` goes; the member is the run's address and means nothing to the caller (the header says so, and `check.sh` refuses `at_` in `csvx.c`). Every accessor takes the run, returns by value, and answers a zero value past the end (no undefined behavior for an off-by-one). Lists: `_count`, `_at`. Strings: `_text` (a view). `Bytes`: `_count`, `_data` (a pointer into the run: zero copy for pixels). Maps: `_count`, `_key(i)`, `_value(i)` in insertion order, `_get(key, &value)` answering whether found, the key as `const char *` for a `String` key. Sets: `_count`, `_at`, `_has`. A recursive type's box: `<p>_ref_<T>_get`. Optionals are `{bool has; T value;}`; unions are `{<T>_case is; union { <case> fields }; }` with C11 anonymous unions, so `t.is == b_Tree_node` then `t.node.l`; a name's value (`[name.read]`) is a union of five kinds (`b_Key_value`). Names (`name Voice`) read as their text, a `<p>_String`. A `Param<int>` field reads as its value. `Char` is `uint32_t`; Bench `int` `int32_t`; `i64`/`u64` `int64_t`/`uint64_t`; `f32` `float`. Vectors are `{x, y[, z[, w]]}` structs of `double` or `float`.

> Revised 2026-12-12 (paper dogfood, F10): the lifetime of what is read from a run was said in `wb.h`'s `wb_text`, in each Program header's top comment and in decision 5, in three wordings (habits-sonnet named it as a guess). It is now stated once, at the top of `wb.h` ("THE LIFETIME RULE"): every `wb_text` and every handle stays valid until the next `<p>_step`, `<p>_text` or `<p>_close`; gives, sets, `<p>_state`, `<p>_trap` and the accessors leave reads intact; a copied `<p>_State` is plain C but its handles are the run's. The Program headers point to it. `<p>_text`'s lines are separated by `"\n"` with none at the end (csv-haiku guessed it).

*Passed over:* (a) `static inline` accessors over the layout in the header (fable's check 6 taken literally): the header would carry heap-block offsets (`items_at`, the list header words) and the run's memory base; (b) one generic accessor set over untyped handles (`wb_list_count(run, h)`): fewer functions, no type checking. *Ben would pick (a)* if the call overhead showed in a hot loop of a native tool; the header leaf can make any accessor `static inline` later without changing a call site.

### 8. Does the header leak the LIR layout?

**It hides it, at the cost of one shallow copy per read.** The header's structs are C-native: fields in Bench order with C types (`bool`, C enums, real unions), and no offset, size, alignment or block format appears in the header. The generated `.c` copies a record's own fields from memory into the struct (`<p>_state`, `_at`, an event output) and writes given arguments into memory, field by field, as the Rust codec does. The heap is never copied: strings, lists and `Bytes` are read in place through handles.

What it costs: one copy of a record's own bytes per read (`csv_State` is 24 fields, about 130 bytes; a record cannot be large without holding a list, whose items stay in place) and one per give. The step itself dwarfs both. What it buys: a layout change (bench-lir's) never changes a header or a caller; no struct has to match the LIR's alignment, so there is no `_Static_assert` wall and no endianness clause; and reading memory as a C struct would break C's aliasing rules on a `char` buffer, which the copy avoids. *Passed over:* the struct in the layout's memory form, read in place through a pointer (opus 4.5's "in the layout function's memory form"): zero copy, but it ties the header to the layout, needs the caller's buffer aligned and little-endian, and is undefined behavior by the letter of C11. *Ben would pick it* only for a state read every frame by a hot native loop, which stage 6 can measure.

### 9. Naming

Bench names are kept after a prefix: the Program's `let` name (`csv_State`, `csv_Do_sort`, `habits_give_check`, `photo_Phase_saving`), so two exports link into one program. Generated composite names join their parts' C names (`list_list_String`, `map_Mode_list_String`, `opt_Blob`, `tuple_int_String`, `ref_Tree`). The shared header uses `wb_`/`WB_`. **One rename rule:** a name that is a C keyword or reserved identifier (`short`, `int`, `default`, a leading `_` and capital) gets a trailing `_` (`b_State.short_`, the name-value union's `int_`, `float_`, `bool_`, `char_`); a name that collides with a generated one after prefixing gets `_2`, `_3` in declaration order; the header leaf tests both. C is case-sensitive, so names that differ only in case need no rule. The body keeps bench-c's `f<id>_<name>` functions and adds **`#line <n> "<file>.bench"`** before each statement with a span, so lldb and gdb step through Bench lines.

Fable's six checks, against the drafts: (1) one header per exported Program, named structs, C enums, `///` carried as comments: yes (the Controls' labels and the record and field doc comments are in the drafts); (2) entry points take the run, no globals: yes; (3) the host is a table the embedder owns, defaults as source: yes (`wb_host`, `wb_cli.h`); (4) clean under `-std=c11 -Wall -Wextra` with no flag but the float one: the drafts are (`-pedantic` too); the body is bench-c's, already tested; (5) `#line` and Bench names: the body's, above; (6) state read through generated accessors, never hand-computed offsets: yes, as extern functions rather than `static inline` (decision 7).

### 10. Memory

**Chosen: one caller-supplied buffer, nothing else.** `open(buffer, size, ...)` places the run object and then the linear memory inside it (bench-c's `Cx.mem` and `mem_limit`); chunks are bumped from it and never move; a run that needs more traps `WB_TRAP_MEMORY` at the operation that needed it. Any alignment is taken (the run aligns inside); at most 4 GiB is used (the memory is 32-bit). bench-c clears only what the last run used, so a large `malloc`ed buffer costs nothing until touched. The header's `<P>_MEMORY_MIN` is bench-lir's `footprint` plus the run object: the least that opens; what the Program builds afterward (a file's rows, a picture) is the Program's, and the caller sizes for it.

| Program | footprint (bytes) | draft `MEMORY_MIN` |
|---|---|---|
| csv (explorer) | 10,096 | 14,192 |
| habits | 8,752 | 12,848 |
| photo | 9,280 | 13,376 |
| town (epidemic) | 8,544 | 12,640 |
| stage (lens-bench scene) | 8,512 | 12,608 |
| b (every kind) | not measured | 16,384 (a placeholder) |

Footprints from `wb check <wrapper>.bench --target esp32-c3` (its "memory at least" line; the one-Program workbench wrappers were temporary files, `use workbench { Workbench }`, `pub let <name> = <Builder>()`, `.part(<name>)`, `.show(.tabs(items: [<name>.view.<view>]))`; lens-bench's own file for `stage`), 2026-12-12. The 4,096 for the run object is an estimate: the core leaf measures it (queues are sized from port types, so it varies). The same check reports a stack of about 6,240 bytes at the default depth 372; under stripped budgets the frame ceiling (`MAX_FRAMES`, D4) is the bound and a deep recursion may need a larger thread stack than a default main thread's 8 MiB, which the guide topic must say.

> Revised 2026-12-12 (paper dogfood, F4): `MEMORY_MIN` alone left a stranger no way to size a file: both csv legs, told "a 5 MB file", guessed 64 MiB with no ground (one wrote the guess down). `csv.h` now says what the Program takes (`CSV_FILE_MAX_BYTES` 20,000,000 bytes, 1,500,000 cells, 200 columns: `MAX_BYTES`, `MAX_CELLS`, `MAX_COLS` in `explorer.bench`) and gives `CSV_MEMORY_FOR(bytes, cells)` = `MEMORY_MIN + 2 * bytes + 64 * cells + 4 MiB` and `CSV_MEMORY_FILE_MAX` = 160 MiB (the formula at the Program's own limits is about 140 MB). **These are derived, not measured**: from bench-lir's heap layout (a string block is 12 header bytes plus its UTF-8, a list block 12 plus 4 bytes an item; blocks come in power-of-two classes from 16 bytes, so a cell costs up to twice its size, a one-character cell 16 bytes and a handle) with doubling lists kept alongside the old block. **The `core` leaf must measure** the CSV explorer's peak memory on files of 1, 10 and 20 MB, with one-character cells and with long ones, and replace the formula; until then the macros are an upper estimate and `CSV_MEMORY_FILE_MAX` is what a main should take (a large `malloc` costs nothing until touched). A Program whose state its types bound (habits: at most 20 habits of 120 words) has no such macro; whether `HABITS_MEMORY_MIN` covers a full set of 20 habits is not known either, and the same measure answers it.

*Passed over:* (a) a callback allocator that grows the memory (`realloc` of the whole region; addresses are relative, so it could move): un-park when a desktop caller cannot size a buffer up front, by adding a `grow` slot to `wb_options`; (b) `malloc` inside the run: a hidden allocation and a second way to fail. *Ben would pick (a)* for an interactive app whose data size is unbounded.

### 11. The host table

`wb_host` (D1), one table for any number of Programs, owned by the caller, outliving the runs: `ctx`; `blob_size`, `blob_read` (bench-c's `bench_blob_size`/`bench_blob_copy` become these calls through the run, so the platform functions are no longer link-time globals); `store_read`, `store_write` (one JSON object per Program name, `wb run --store`'s form, D5); `save` (synchronous, answering a `wb_outcome`). A NULL slot is a capability the place does not offer, with HOST.md's behavior for that (no file can be given; nothing kept; saves refused `.notOffered`); a NULL `host` offers nothing. **When a store is written:** after any step that changed a kept field, the run calls `store_write` with the whole document (under 64 KiB, else `WB_NOT_KEPT` and nothing written); coalescing is the host's choice, since the host owns the disk (the CLI default writes at once, temp file and rename). The wall clock is not in the table (decision 3); the record is not either (it is a per-run option, `wb_options.record`, a sink the run streams to, whole once `close` returns).

*Passed over:* a `now` slot (decision 3); a `record` slot (a record is a run's, not a place's); per-capability tables (`wb_store_host`, `wb_blob_host`): more types for a caller to fill. *Ben would pick per-capability tables* if ESP32 wants to link only what it uses; the table's NULLs already let it.

**The record** streams: the run writes the record's opening, then each input as it is applied, the checkpoint hashes (D2), and at `close` the end hash and the blobs (read back through `blob_read`, base64). This assumes `wb-run-record`'s readers do not depend on key order, which the record leaf checks; if they do, the record is buffered in the run's memory instead and the option stays the same.

### 12. A composed export, beside a single Program's

Not designed beyond its placement (D3; the schedule is the `compose` leaf's). A workbench `<w>` exports one header `<w>.h` that includes nothing per part: its types and accessors are prefixed `<w>_<part>_` (so a part's `State` is `<w>_<part>_State`), its run is `<w>_run` with the same `open`/`step`/`close`, `step` running the workbench's next instant (every part due, in wire order), its gives are the unwired inputs (`<w>_give_<part>_<port>`), and a part that traps stops alone, so `<w>_step` answers `WB_OK` and `<w>_<part>_trap` says which part stopped. `wb.h`, the host table and `wb_cli.h` are the same.

## The photo filter

`examples/photo-filter` pushes `Decode` and `Encode`, so under the decision `wb export c` refuses it by name and `photo.h` would never be written. It is drawn anyway, because the leaf asks for its `Bytes`, `Blob` and `Save` surfaces, under one reading: the export takes the Program and answers its picture requests `.refused(why: .notOffered)`, which is HOST.md's own rule for an effect a place does not offer (`[host.refuse-up-front]`: "a missing input or effect does not" refuse the run; the Program handles `.refused`). The header is identical under either reading except its top comment: no function in it mentions decoding, because requests go to the host. **Open question 1.**

## Serving more than the founding examples

The three drawn Programs are non-game; three more were drawn to check the design against what they do not have.

- **Epidemic (`town.h`)**, numeric, non-text, no step: the header has no `step` and no input; `open` runs `init`, which computes everything; the reader is `town_state` plus `town_list_f64_*`. What differs: the person cannot change `people` or `spread` (the builder is fixed at export), so a `town --spread 0.4` tool is impossible. The C side has the JSON codec and the builder's type, so `open` could read the builder from JSON (`wb_options.builder_json`); **open question 2**.
- **Lens-bench's scene (`stage.h`)**, a demand-clock part of a composition, exported alone: the only draft with a value input (`stage_set_lens`, four positional doubles), an event output (`stage_focusRequest_*`) and `WB_IDLE`. What differs: the composition's wires (lens to scene) are the `compose` leaf's; alone, the person sets the lens by hand.
- **bench-export's every-kind source (`b.h`)**: maps (string, enum and name keys), a set, a recursive union through a box, an optional, a tuple, vectors, a name's value union, `Char`, every integer width, a `Param<int>`, a derived `out`. It is where the accessor forms and the keyword rule (`short_`, `int_`) are exercised. Not a Program anyone uses; its header is for the header leaf.

## For the leaves after this one

- **paper** (`05G0Bk`, done 2026-12-12: [findings](2026-12-12-stage-4-paper-dogfood-findings.md); the revisions are the block quotes above): give legs `wb.h`, `wb_cli.h` and one Program header (`csv.h` or `habits.h`), never `reference/` or the stubs. Watch: the non-NUL-terminated `wb_text`; whether `step` until `!loading` is found from the header alone; positional arguments; `WB_NOT_KEPT`; sizing the buffer from `MEMORY_MIN`; a leg wanting the queue's length (there is no accessor: csvx.c steps until the state settles).
- **header**: decisions 7 to 9 are its rules; the six drafts are its golden targets in shape, not text.
- **core**: decisions 1 to 3 and 6 (open runs init; the step-once clock; the trap mapping).
- **ports**: decisions 4 and 5. **host** and **platform**: decision 11 and `wb_cli.h`. **record**: the streaming note in 11.
- Leaf texts that this design changes, for the main thread: core ("init runs init" becomes "open runs init"), host ("`WallTime` read from `host->now`" becomes a `step` argument), record ("`<name>_record_*` entry points" becomes `wb_options.record`).

## Open questions for Ben

1. **Decode and Encode.** Keep "refused by name" (photo-filter cannot be exported at all), or read it as "no image provider in the export": the Program exports and its picture requests answer `.refused(.notOffered)` as `--deny host.image` does, and a caller who has a codec can later fill a slot. The second matches HOST.md's rule for a missing effect and costs nothing now. Recommended: the second.
2. **A builder from the command line.** Epidemic's builder values are baked in. Should `open` accept builder values as JSON (json.c can lay them out by the builder's type; the catch is a Program whose `let`s or constants were computed from the builder at build time, which the export has already folded) or is "re-export with other values" enough for stage 4? Recommended: re-export for now; file the option in the backlog.
