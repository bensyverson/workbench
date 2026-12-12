/* check.sh builds a native leg a second time with `-include <this file>` (@P@ replaced by the Program's
 * prefix) so the leg's own main.c records its run: the leg never mentions a record. When $NATIVE_RECORD
 * names a file, open hands the run a wb_options with a record sink, in a buffer of its own that is bigger
 * than the leg's (a record takes memory), and the file is whole once the run is closed (at exit if the leg
 * never closes it). Without $NATIVE_RECORD every call passes through. */
#include <stdio.h>
#include <stdlib.h>
#include "@P@.h"

static FILE *nr_file;
static @P@_run *nr_run;

static int nr_sink(void *ctx, const char *text, size_t len) {
  (void)ctx;
  return fwrite(text, 1, len, nr_file) == len ? 0 : 1;
}

static void nr_finish(void) {
  if (nr_run) @P@_close(nr_run);
  nr_run = NULL;
  if (nr_file) fclose(nr_file);
  nr_file = NULL;
}

static wb_status nr_open(void *buffer, size_t size, const wb_host *host, const wb_options *options, @P@_run **run) {
  const char *path = getenv("NATIVE_RECORD");
  wb_options o = {0};
  size_t big = size + ((size_t)64 << 20);
  void *mine;
  wb_status st;
  if (!path) return @P@_open(buffer, size, host, options, run);
  if (options) o = *options;
  nr_file = fopen(path, "wb");
  mine = malloc(big);
  if (!nr_file || !mine) return WB_TOO_SMALL;
  o.record = nr_sink;
  st = @P@_open(mine, big, host, &o, run);
  nr_run = *run;
  atexit(nr_finish);
  return st;
}

static wb_status nr_close(@P@_run *run) {
  wb_status st = @P@_close(run);
  if (run == nr_run) nr_run = NULL;
  if (nr_file) fclose(nr_file);
  nr_file = NULL;
  return st;
}

#define @P@_open nr_open
#define @P@_close nr_close
