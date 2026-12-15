/* Drives notes-haiku's export: give the file and the query, step until the slices are done, print the hits with each
 * match bracketed. Output: "<matches> <notes with a match> <notes in the file>", then one line a matching note. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "first.h"
#include "wb_cli.h"

/* The bytes of the first `n` code points of the UTF-8 text `s`. */
static size_t bytes_of(const char *s, size_t len, int32_t n) {
  size_t i = 0;
  while (i < len && n > 0) {
    i++;
    while (i < len && ((unsigned char)s[i] & 0xc0) == 0x80) i++;
    n--;
  }
  return i;
}

int main(int argc, char **argv) {
  if (argc != 3) return 2;
  wb_cli *cli = wb_cli_new(NULL, NULL);
  wb_Blob blob;
  const char *name;
  if (wb_cli_file(cli, argv[1], &blob, &name) != 0) return 1;
  size_t size = (size_t)256 << 20;
  void *buffer = malloc(size);
  first_run *run;
  if (first_open(buffer, size, wb_cli_host(cli), NULL, &run) != WB_OK) return 1;
  if (first_give_notesFile(run, name, "text/plain", &blob) != WB_OK) return 1;
  if (first_give_typed(run, argv[2]) != WB_OK) return 1;
  first_State st;
  do {
    if (first_step(run) != WB_OK) {
      wb_trap trap = first_trap(run);
      printf("trap %d\n", (int)trap.kind);
      return 1;
    }
    st = first_state(run);
  } while ((uint32_t)st.cursor < first_list_String_count(run, st.notes));
  if (st.matches == 0) printf("no matches\n");
  else printf("%d %u %u\n", (int)st.matches, first_list_Hit_count(run, st.hits), first_list_String_count(run, st.notes));
  for (uint32_t h = 0; h < first_list_Hit_count(run, st.hits); h++) {
    first_Hit hit = first_list_Hit_at(run, st.hits, h);
    wb_text note = first_String_text(run, hit.note);
    size_t at = 0;
    for (uint32_t s = 0; s < first_list_Span_count(run, hit.spans); s++) {
      first_Span span = first_list_Span_at(run, hit.spans, s);
      size_t from = bytes_of(note.utf8, note.len, span.start), to = bytes_of(note.utf8, note.len, span.end);
      printf("%.*s[%.*s]", (int)(from - at), note.utf8 + at, (int)(to - from), note.utf8 + from);
      at = to;
    }
    printf("%.*s\n", (int)(note.len - at), note.utf8 + at);
  }
  first_close(run);
  free(buffer);
  wb_cli_free(cli);
  return 0;
}
