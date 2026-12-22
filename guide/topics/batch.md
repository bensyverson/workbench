# Batch work

A result you compute with no page, such as a sweep, an offline render or a long computation, is plain `pub fn`s run by `wb bench run`, and the result goes to a file. Write no `language`, builder or `ui`: none of them is needed, and a page is not asked for.

    First:  write the `pub fn` that returns the whole result as a `String` or `Bytes`
    Learn:  this page; `reference/LANGUAGE.md` `[decide.bytes-accessors]` to build a binary file
    Help:   `wb bench run --help`

## Run it, and get a file

```bench-shape
wb bench run <file>.bench <fn> '[<json arg>, <json arg>]' --out <result>.<ext>
wb bench run <file>.bench <fn> '[<json arg>]' --engine c --steps <n> --cells <n> --out <result>.<ext>
```

- **Without `--out`** the result is JSON on stdout: a `String` arrives quoted and escaped, so do not redirect it into a file.
- **`--out <file>`** writes a `String` as its UTF-8 text and `Bytes` as itself, then prints `wrote <file>`. Any other result type, and a `ui:` entry, is a usage error (exit 2) and writes nothing: build the text (CSV, JSON) or the bytes (a WAV header with `setU32le`) inside the function. One call writes one file; for several, call once per file.
- **A trap or a failed call** writes no file: exit 1, or 3 when a budget ran out.
- **The input is the command line**: the JSON arguments, with the environment, must fit the operating system's argument limit (1,048,576 bytes here; a call of about 1,045,000 bytes was the largest that ran, measured 2026-12-12; one argument may be 128 KB on Linux), and `wb bench run` reads no file or stdin. Past it the shell says `Argument list too long`. Do not chunk a file into arguments. A tool that reads a person's file path is not batch: build it with `wb export c` (`guide/topics/native.md`).

## Make it fast: `--engine c`

The default engine is `tree`, a reference interpreter. `--engine c` emits C, builds it with `cc`, `clang`, `gcc` or `$WB_CC`, and runs it: every engine gives the same answer, and `c` was the fastest on every long loop tried. A loop over millions of steps wants it. The first run of a source pays a compile; the binary is cached. No compiler is exit 5.

- **The cache** is `$WB_C_CACHE`, else `$XDG_CACHE_HOME/wb/c`, else `~/.cache/wb/c`. When none can be written (a sandbox's home), the engine uses a private folder under the temporary one and says so on stderr: a note, not a failure. A `WB_C_CACHE` you set that cannot be written is an error, named: set it to a folder you can write.
- **Budgets** default to 10,000,000 steps and 10,000,000 cells, and a run over one stops with exit 3 and a `trap steps` or `trap cells` line naming where and how many it spent. `--stats` prints what a successful run used, against the budgets in force; run a small input first, then raise `--steps` and `--cells` past the number it prints by about 10 times. A `--engine c` call is also killed after 60 s: set `WB_C_TIMEOUT=<seconds>`, 0 for no limit.

Done when the file exists, you ran it from the command you give the person, and a small input's output was checked by hand.
