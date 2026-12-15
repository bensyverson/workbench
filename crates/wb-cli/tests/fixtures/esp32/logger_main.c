/* The logger's own lines: `reading <celsius>` and `dump`. */
#include <string.h>

#include "wb_esp32.h"

int wb_main_line(wb_app_run *run, const char *word, wb_line *line) {
  if (strcmp(word, "reading") == 0) {
    double v;
    if (!wb_line_float(line, &v) || !wb_line_end(line)) return WB_LINE_BAD;
    return logger_give_reading(run, v);
  }
  if (strcmp(word, "dump") == 0) return wb_line_end(line) ? (int)logger_give_dump(run) : WB_LINE_BAD;
  return WB_LINE_UNKNOWN;
}
