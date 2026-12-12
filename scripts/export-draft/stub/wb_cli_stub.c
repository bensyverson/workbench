/* A stub of wb_cli.h: fixed answers in the right shapes, so a main written against the draft links and
 * runs. It reads no file and keeps nothing. */
#include <stdlib.h>

#include "../wb_cli.h"
#include "stub.h"

struct wb_cli {
  wb_host host;
};

wb_cli *wb_cli_new(const char *store, const char *out) {
  (void)store;
  (void)out;
  wb_cli *cli = calloc(1, sizeof *cli);
  if (cli != NULL) cli->host.ctx = cli;
  return cli;
}

const wb_host *wb_cli_host(wb_cli *cli) { return &cli->host; }

int wb_cli_file(wb_cli *cli, const char *path, wb_Blob *blob, const char **name) {
  if (cli == NULL || path == NULL || blob == NULL || name == NULL) return 1;
  const char *slash = strrchr(path, '/');
  *name = slash == NULL ? path : slash + 1;
  *blob = stub_blob();
  return 0;
}

wb_WallTime wb_cli_now(void) {
  wb_WallTime now = {1796817600000, 0};
  return now;
}

int wb_cli_time(const char *text, wb_WallTime *time) {
  if (text == NULL || time == NULL) return 1;
  *time = wb_cli_now();
  return 0;
}

int wb_cli_date(const char *text, wb_WallTime *time) {
  if (text == NULL || time == NULL || strlen(text) != 10 || text[4] != '-' || text[7] != '-') return 1;
  *time = wb_cli_now();
  return 0;
}

void wb_cli_free(wb_cli *cli) { free(cli); }
