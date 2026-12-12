#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "csv.h"
#include "wb_cli.h"

static void settle(csv_run *r) {
  for (int i = 0; i < 100000; i++) {
    csv_step(r);
    csv_State s = csv_state(r);
    if (!s.loading && !s.filtering) return;
  }
}

static int col(csv_run *r, const char *name) {
  csv_State s = csv_state(r);
  uint32_t n = csv_list_String_count(r, s.header);
  for (uint32_t i = 0; i < n; i++) {
    wb_text t = csv_String_text(r, csv_list_String_at(r, s.header, i));
    if (strlen(name) == t.len && memcmp(name, t.utf8, t.len) == 0) return (int)i;
  }
  return -1;
}

int main(int argc, char **argv) {
  if (argc < 2) return 2;
  const char *sortc = NULL, *filc = NULL, *filt = NULL;
  int desc = 0, page = 1;
  for (int i = 2; i < argc; i++) {
    if (!strcmp(argv[i], "--sort") && i + 1 < argc) sortc = argv[++i];
    else if (!strcmp(argv[i], "--desc")) desc = 1;
    else if (!strcmp(argv[i], "--filter") && i + 2 < argc) { filc = argv[i + 1]; filt = argv[i + 2]; i += 2; }
    else if (!strcmp(argv[i], "--page") && i + 1 < argc) page = atoi(argv[++i]);
  }
  wb_cli *cli = wb_cli_new(NULL, NULL);
  wb_Blob blob;
  const char *name;
  if (wb_cli_file(cli, argv[1], &blob, &name)) { fprintf(stderr, "cannot read %s\n", argv[1]); return 2; }
  size_t size = 64u << 20;
  void *buf = malloc(size);
  csv_run *r;
  if (csv_open(buf, size, wb_cli_host(cli), NULL, &r) != WB_OK) return 3;
  csv_give_source(r, name, "text/csv", &blob);
  settle(r);
  if (filc) {
    csv_give_act(r, csv_Do_column, col(r, filc));
    csv_give_query(r, filt);
    settle(r);
  }
  if (sortc) {
    int c = col(r, sortc);
    csv_give_act(r, csv_Do_sort, c);
    settle(r);
    if (desc) { csv_give_act(r, csv_Do_sort, c); settle(r); }
  }
  for (int p = 1; p < page; p++) { csv_give_act(r, csv_Do_next, 0); settle(r); }
  wb_text t;
  csv_text(r, &t);
  fwrite(t.utf8, 1, t.len, stdout);
  fputc('\n', stdout);
  int bad = csv_String_text(r, csv_state(r).problem).len > 0;
  csv_close(r);
  wb_cli_free(cli);
  free(buf);
  return bad ? 1 : 0;
}
