/* The game's own lines: `left` and `right`. */
#include <string.h>

#include "wb_esp32.h"

int wb_main_line(wb_app_run *run, const char *word, wb_line *line) {
  (void)line;
  if (strcmp(word, "left") == 0) return game_give_move(run, game_Dir_left);
  if (strcmp(word, "right") == 0) return game_give_move(run, game_Dir_right);
  return WB_LINE_UNKNOWN;
}
