/* wb_macos.h: the seam between platform_macos.m and your main.c. The platform owns `main`, the window, the run
 * (on a thread of its own), the clock, the record, files and saves; main.c only says what to draw and turns a key
 * or a pointer into gives. Every seam below is optional: define the ones you want, in main.c, and leave the rest.
 * The folder builds and opens a window with no main.c at all.
 *
 * THE RULE OF THREADS. The platform calls every seam on the run's thread, between steps, never while a step
 * runs, so `run` is yours to read and to give to inside them and nowhere else. A seam must not block for long (a
 * step waits for it) and must not keep `run` or anything read from it past its return (wb.h's lifetime rule).
 *
 * THE CLOCK. A Program on a tick or frame clock steps at the clock's own rate (60 a second for a frame), every
 * instant whose time has passed on the wall clock, at most 1/15 s behind: past that the app runs slow and does
 * not skip. A demand Program steps when something was given. The record's time is the clock's grid, never the
 * wall's, so a run replays on any machine.
 *
 *   void wb_macos_setup(wb_macos_config *config);
 *   void wb_macos_draw(wb_app_run *run, wb_canvas *canvas);
 *   wb_status wb_macos_key(wb_app_run *run, const wb_key *key);
 *   wb_status wb_macos_pointer(wb_app_run *run, const wb_pointer *pointer);
 *
 * `wb_app_run` is your Program's `<p>_run` (wb_app.h): pass `run` to the functions of the Program's header as it
 * is, with no cast. A seam may call `<p>_adjust_*` and `<p>_builder`, and never `<p>_step`: the platform runs
 * the instants.
 */
#ifndef WB_MACOS_H
#define WB_MACOS_H

#include <stdbool.h>
#include <stdint.h>

#include "wb_app.h"

/* ---- the setup ---- */

typedef enum wb_scale {
  WB_SCALE_NEAREST = 0, /* hard pixels: an emulator's screen, a dish of cells */
  WB_SCALE_LINEAR       /* smooth: a photograph */
} wb_scale;

/* What the window starts as, filled before it opens: the defaults are already in, change what you want. */
typedef struct wb_macos_config {
  const char *title; /* the window's title; default: the Program's name */
  uint32_t width;    /* the canvas's first size, in pixels; default 256 by 256 (draw may change it) */
  uint32_t height;
  wb_scale scale;    /* how the canvas is scaled to the window; default nearest */
} wb_macos_config;

/* Called once, on the main thread, before the window opens. */
void wb_macos_setup(wb_macos_config *config);

/* ---- the picture ---- */

/* The picture the window shows: `width` by `height` pixels, four bytes each (red, green, blue, alpha; alpha is
 * ignored by the window and kept by --shot), the top row first. It starts opaque black. The canvas keeps what
 * draw left in it, so a draw may change only what moved. */
typedef struct wb_canvas {
  uint32_t width, height;
  uint8_t *rgba; /* width * height * 4 bytes; valid until the next wb_canvas_resize */
} wb_canvas;

/* Changes the canvas's size (a decoded photograph is not 256 pixels square): it is cleared to opaque black and
 * `rgba` is a new block. False, and nothing changed, when a side is 0 or past 16384, or the picture would pass
 * 1 GiB. The window keeps its size and fits the canvas to it. */
bool wb_canvas_resize(wb_canvas *canvas, uint32_t width, uint32_t height);

/* Called after the steps of each wake that ran any, and once when the run opens: fill `canvas` from the run's
 * state through the header's accessors. The default leaves the canvas black. */
void wb_macos_draw(wb_app_run *run, wb_canvas *canvas);

/* ---- the keyboard ---- */

enum { WB_MOD_SHIFT = 1, WB_MOD_CONTROL = 2, WB_MOD_OPTION = 4, WB_MOD_COMMAND = 8 };

typedef struct wb_key {
  uint16_t code;      /* the key's place on the keyboard (a kVK_ code of Carbon's Events.h: 0 is A, 18 is 1): the
                         same key whatever the layout */
  uint32_t character; /* what the key types without a modifier, as one lowercased Unicode scalar; 0 for a key
                         with none (an arrow, escape) */
  bool down;          /* down, or up */
  bool repeat;        /* a down the keyboard repeated: ignore it to treat a held key as held */
  uint32_t modifiers; /* WB_MOD_ bits held */
} wb_key;

/* A key the window took (Command's keys are the menu's and never arrive). Every down has exactly one up: a key
 * still held when the window loses the keyboard is released. Answer the status of the give you made, or WB_OK. */
wb_status wb_macos_key(wb_app_run *run, const wb_key *key);

/* ---- the pointer ---- */

typedef enum wb_pointer_kind {
  WB_POINTER_MOVE, /* moved with no button down */
  WB_POINTER_DOWN,
  WB_POINTER_DRAG, /* moved with a button down */
  WB_POINTER_UP
} wb_pointer_kind;

typedef struct wb_pointer {
  wb_pointer_kind kind;
  int button;         /* 0 left, 1 right, 2 another; for MOVE, -1 */
  double x, y;        /* in canvas pixels, top left 0,0: past the canvas (negative, or at or past its size) while a
                         button is down and the pointer is outside it */
  bool inside;        /* x and y are on the canvas */
  uint32_t modifiers; /* WB_MOD_ bits held */
} wb_pointer;

/* A pointer event over the window's canvas. Moves arrive at most once a step (the newest); a down and an up
 * never are dropped. Answer the status of the give you made, or WB_OK. */
wb_status wb_macos_pointer(wb_app_run *run, const wb_pointer *pointer);

#endif
