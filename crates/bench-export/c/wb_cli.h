/* wb_cli.h: a host for a command-line tool (macOS and Linux): files, the clock, a store file and a
 * folder for saves. Shipped as C source beside every export; read it, change it, or fill a wb_host of
 * your own instead.
 *
 * Shipped as C source beside every export (crates/bench-export/c/wb_cli.h); its definitions are the platform
 * leaf's. */
#ifndef WB_CLI_H
#define WB_CLI_H

#include "wb.h"

typedef struct wb_cli wb_cli;

/* A new host. `store` is the store file (the JSON object `wb run --store` reads and writes; a missing
 * file is an empty store), or NULL to keep nothing. `out` is the folder saves are written into (a second
 * save of a name in one run is numbered, as `wb run --out` does), or NULL to refuse every save. Answers
 * NULL when out of memory. */
wb_cli *wb_cli_new(const char *store, const char *out);

/* The table to pass to <program>_open. It lives as long as `cli`. */
const wb_host *wb_cli_host(wb_cli *cli);

/* Reads the file at `path` into the host, so a run can be given it: sets *blob, and *name to the file's
 * name without its folder (a pointer into `path`). Answers 0, or nonzero when the file cannot be read or
 * passes 128 MiB, and then has printed its own one-line reason to stderr (`cannot read '<path>': <why>`,
 * or `N028 ...` past 128 MiB): print nothing more unless you add to it. A file refused here never reaches
 * the Program, so a size limit of the Program's own (its `problem` sentence) is only met by a smaller one. */
int wb_cli_file(wb_cli *cli, const char *path, wb_Blob *blob, const char **name);

/* The system's wall clock and zone now. */
wb_WallTime wb_cli_now(void);

/* Reads an instant written as `wb run --now` takes it (<yyyy>-<mm>-<dd>T<hh>:<mm>:<ss> then Z or
 * +<hh>:<mm> or -<hh>:<mm>) into *time. Answers 0, or nonzero when the text is not one. */
int wb_cli_time(const char *text, wb_WallTime *time);

/* Reads a date written <yyyy>-<mm>-<dd> into *time as that day's noon in zone UTC (offsetMinutes 0), so
 * a Program that reads the calendar day reads that date, whatever the machine's zone. Answers 0, or
 * nonzero when the text is not a real date. For a `--date` option; give the result to a step. */
int wb_cli_date(const char *text, wb_WallTime *time);

/* Frees the host. Close every run that uses it first. */
void wb_cli_free(wb_cli *cli);

#endif
