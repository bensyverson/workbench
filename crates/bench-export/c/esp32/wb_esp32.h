/* wb_esp32.h: the seam between platform_esp32.c and your main.c. The platform owns the run, the clock, the
 * serial console, the record and the saves; main.c only turns a line of input into gives and sets.
 *
 * Define one function, in main.c:
 *
 *   int wb_main_line(wb_app_run *run, const char *word, wb_line *line);
 *
 * `run` is the open run (its type is the Program's, `<program>_run`), `word` the line's first word, and `line`
 * what follows it, read with the helpers below. Answer the status of the give or set you made (`WB_OK`,
 * `WB_REFUSED`, `WB_TRAPPED`), WB_LINE_UNKNOWN for a word you do not know, or WB_LINE_BAD when its
 * arguments are wrong. Without a main.c, no line is known.
 *
 * The words `manual`, `auto`, `seed`, `memory`, `start`, `step`, `text` and `end` are the platform's and never
 * reach wb_main_line: `wb export c --platform esp32-c3` refuses a Program with an input port of one of
 * these names, so rename the port before exporting. */
#ifndef WB_ESP32_H
#define WB_ESP32_H

#include <errno.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "wb_app.h"

#define WB_LINE_UNKNOWN (-1)
#define WB_LINE_BAD (-2)

/* What is left of an input line. */
typedef struct wb_line {
  const char *at;
} wb_line;

static inline void wb_line_skip(wb_line *l) {
  while (*l->at == ' ' || *l->at == '\t') l->at++;
}

/* Whether nothing but spaces is left: check it after the last argument. */
static inline bool wb_line_end(wb_line *l) {
  wb_line_skip(l);
  return *l->at == 0;
}

/* The rest of the line, spaces before it skipped: for text with spaces in it. */
static inline const char *wb_line_rest(wb_line *l) {
  wb_line_skip(l);
  return l->at;
}

/* The next word into `out` (at most `cap` bytes with its NUL). False when there is none or it does not fit. */
static inline bool wb_line_word(wb_line *l, char *out, size_t cap) {
  size_t n = 0;
  wb_line_skip(l);
  while (l->at[n] && l->at[n] != ' ' && l->at[n] != '\t') n++;
  if (n == 0 || n >= cap) return false;
  memcpy(out, l->at, n);
  out[n] = 0;
  l->at += n;
  return true;
}

/* The next word as a whole number. False when it is not one. */
static inline bool wb_line_int(wb_line *l, long long *out) {
  char word[32], *end;
  if (!wb_line_word(l, word, sizeof word)) return false;
  errno = 0;
  *out = strtoll(word, &end, 10);
  return errno == 0 && *end == 0;
}

/* The next word as a number. False when it is not one. */
static inline bool wb_line_float(wb_line *l, double *out) {
  char word[64], *end;
  if (!wb_line_word(l, word, sizeof word)) return false;
  *out = strtod(word, &end);
  return *end == 0;
}

int wb_main_line(wb_app_run *run, const char *word, wb_line *line);

#endif
