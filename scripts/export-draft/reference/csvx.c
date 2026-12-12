/* csvx <file> [--sort <column>] [--desc] [--page <n>]: the CSV explorer as a command-line tool, written against
 * csv.h and wb_cli.h alone (criterion 3 of the design leaf). Prints the Program's text, then the page's
 * rows from the state. Not for the paper dogfood's legs: a worked example colors what they write. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../csv.h"
#include "../wb_cli.h"

static void put(wb_text t) { fwrite(t.utf8, 1, t.len, stdout); }

/* Steps until the file is read and the filter has run; answers the last status. */
static wb_status settle(csv_run *run) {
  for (int i = 0; i < 1000000; i++) {
    wb_status s = csv_step(run);
    if (s != WB_OK) return s;
    csv_State st = csv_state(run);
    if (!st.loading && !st.filtering) return WB_OK;
  }
  return WB_OK;
}

static int failed(csv_run *run, wb_status s) {
  if (s == WB_TRAPPED) {
    wb_trap t = csv_trap(run);
    fprintf(stderr, "csvx: trapped (%s) in %s at %s:%u\n", t.name, t.function, t.file, t.line);
  } else {
    fprintf(stderr, "csvx: status %d\n", s);
  }
  csv_close(run);
  return 1;
}

static int column_of(csv_run *run, const char *name) {
  csv_State st = csv_state(run);
  uint32_t n = csv_list_String_count(run, st.header);
  for (uint32_t c = 0; c < n; c++) {
    wb_text h = csv_String_text(run, csv_list_String_at(run, st.header, c));
    if (h.len == strlen(name) && memcmp(h.utf8, name, h.len) == 0) return c;
  }
  return -1;
}

int main(int argc, char **argv) {
  const char *path = NULL;
  const char *sort = NULL;
  int page = 1;
  bool desc = false;
  for (int i = 1; i < argc; i++) {
    if (strcmp(argv[i], "--sort") == 0 && i + 1 < argc) sort = argv[++i];
    else if (strcmp(argv[i], "--desc") == 0) desc = true;
    else if (strcmp(argv[i], "--page") == 0 && i + 1 < argc) page = atoi(argv[++i]);
    else path = argv[i];
  }
  if (path == NULL || page < 1) {
    fprintf(stderr, "usage: csvx <file> [--sort <column>] [--desc] [--page <n>]\n");
    return 2;
  }

  wb_cli *cli = wb_cli_new(NULL, NULL);
  wb_Blob blob;
  const char *name = NULL;
  if (cli == NULL || wb_cli_file(cli, path, &blob, &name) != 0) {
    fprintf(stderr, "csvx: cannot read %s\n", path);
    return 1;
  }
  size_t size = CSV_MEMORY_FILE_MAX;
  void *buffer = malloc(size);
  csv_run *run = NULL;
  wb_status s = csv_open(buffer, size, wb_cli_host(cli), NULL, &run);
  if (s != WB_OK) return run == NULL ? 1 : failed(run, s);

  if ((s = csv_give_source(run, name, NULL, &blob)) != WB_OK) return failed(run, s);
  if ((s = settle(run)) != WB_OK) return failed(run, s);

  if (sort != NULL) {
    int col = column_of(run, sort);
    if (col < 0) {
      fprintf(stderr, "csvx: no column %s\n", sort);
      csv_close(run);
      return 1;
    }
    /* A sort button cycles ascending, descending, file order: press until the state reads as asked. */
    for (int press = 0; press < 3; press++) {
      csv_State now = csv_state(run);
      if (now.sortCol == col && now.descending == desc) break;
      if ((s = csv_give_act(run, csv_Do_sort, col)) != WB_OK) return failed(run, s);
      if ((s = settle(run)) != WB_OK) return failed(run, s);
    }
  }
  for (int p = 1; p < page; p++) {
    int before = csv_state(run).page;
    if ((s = csv_give_act(run, csv_Do_next, 0)) != WB_OK) return failed(run, s);
    if ((s = settle(run)) != WB_OK) return failed(run, s);
    if (csv_state(run).page == before) break; /* the last page */
  }

  wb_text text;
  if ((s = csv_text(run, &text)) != WB_OK) return failed(run, s);
  put(text);
  putchar('\n');

  csv_State st = csv_state(run);
  uint32_t shown = csv_list_int_count(run, st.shown);
  uint32_t per = csv_builder(run).perPage;
  uint32_t from = st.page * per;
  for (uint32_t i = from; i < shown && i < from + per; i++) {
    csv_list_String row = csv_list_list_String_at(run, st.rows, csv_list_int_at(run, st.shown, i));
    uint32_t cells = csv_list_String_count(run, row);
    for (uint32_t c = 0; c < cells; c++) {
      wb_text cell = csv_String_text(run, csv_list_String_at(run, row, c));
      if (c > 0) putchar('\t');
      put(cell);
    }
    printf("\n");
  }

  csv_close(run);
  free(buffer);
  wb_cli_free(cli);
  return 0;
}
