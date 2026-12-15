/* Drives notes-sonnet's export: give the file and the query (none when empty), step until the slices are done, and
 * print the Program's text, which lists the status and every shown note with its matches bracketed. */
#include <stdio.h>
#include <stdlib.h>

#include "notes.h"
#include "wb_cli.h"

int main(int argc, char **argv) {
  if (argc != 3) return 2;
  wb_cli *cli = wb_cli_new(NULL, NULL);
  wb_Blob blob;
  const char *name;
  if (wb_cli_file(cli, argv[1], &blob, &name) != 0) return 1;
  size_t size = (size_t)512 << 20;
  void *buffer = malloc(size);
  notes_run *run;
  if (notes_open(buffer, size, wb_cli_host(cli), NULL, &run) != WB_OK) return 1;
  if (notes_give_source(run, name, "text/plain", &blob) != WB_OK) return 1;
  if (argv[2][0] && notes_give_query(run, argv[2]) != WB_OK) return 1;
  notes_State st;
  do {
    if (notes_step(run) != WB_OK) {
      printf("trap %d\n", (int)notes_trap(run).kind);
      return 1;
    }
    st = notes_state(run);
  } while ((uint32_t)st.next < notes_list_String_count(run, st.lines));
  wb_text text;
  if (notes_text(run, &text) != WB_OK) return 1;
  printf("%.*s\n", (int)text.len, text.utf8);
  notes_close(run);
  free(buffer);
  wb_cli_free(cli);
  return 0;
}
