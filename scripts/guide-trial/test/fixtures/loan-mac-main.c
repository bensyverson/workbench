/* main.c of the loan explorer as a Mac app: the canvas is the payoff curve, the balance after every month of the term
 * (left to right) from the amount borrowed (top) to nothing (bottom). The panel's Controls change the loan; draw only
 * reads the state, which is worked out again after each change. */
#include <math.h>

#include "wb_macos.h"

#define PAD_L 24
#define PAD_R 12
#define PAD_T 12
#define PAD_B 20

static void put(wb_canvas *c, int x, int y, uint8_t r, uint8_t g, uint8_t b) {
  if (x < 0 || y < 0 || x >= (int)c->width || y >= (int)c->height) return;
  uint8_t *p = c->rgba + ((size_t)y * c->width + (size_t)x) * 4;
  p[0] = r;
  p[1] = g;
  p[2] = b;
  p[3] = 255;
}

void wb_macos_setup(wb_macos_config *config) {
  config->title = "Loan payoff";
  config->width = 480;
  config->height = 300;
  config->scale = WB_SCALE_LINEAR;
}

void wb_macos_draw(wb_app_run *run, wb_canvas *canvas) {
  first_State state = first_state(run);
  first_Loan loan = first_builder(run);
  int w = (int)canvas->width, h = (int)canvas->height;
  int x0 = PAD_L, x1 = w - PAD_R, y0 = PAD_T, y1 = h - PAD_B;
  uint32_t n = first_list_f64_count(run, state.balance);
  double term = loan.years * 12.0;
  int x, y;
  for (y = 0; y < h; y++)
    for (x = 0; x < w; x++) put(canvas, x, y, 18, 24, 38);
  for (y = y0; y <= y1; y++) put(canvas, x0 - 1, y, 120, 130, 150);
  for (x = x0 - 1; x <= x1; x++) put(canvas, x, y1 + 1, 120, 130, 150);
  if (n < 2 || loan.principal <= 0.0) return;
  int prev = -1;
  for (x = x0; x <= x1; x++) {
    double month = (x - x0) * term / (x1 - x0);
    uint32_t i = (uint32_t)month;
    if (i >= n) i = n - 1;
    double a = first_list_f64_at(run, state.balance, i);
    double b = first_list_f64_at(run, state.balance, i + 1 < n ? i + 1 : i);
    double bal = a + (b - a) * (month - i);
    if (bal < 0.0) bal = 0.0;
    int y_at = y1 - (int)lround(bal / loan.principal * (y1 - y0));
    int from = prev < 0 ? y_at : prev, lo = from < y_at ? from : y_at, hi = from < y_at ? y_at : from;
    for (y = lo; y <= hi; y++) {
      put(canvas, x, y, 255, 196, 64);
      put(canvas, x, y + 1, 255, 196, 64);
    }
    prev = y_at;
  }
}
