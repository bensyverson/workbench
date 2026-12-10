/* Replays bench-math's goldens (crates/bench-math/tests/golden/<fn>.txt: hex u64 words, the arguments
 * then the result) through bmath.c and counts the bit differences; every NaN equals every NaN.
 *   goldens <golden-dir> */
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

double bm_sin(double), bm_cos(double), bm_exp(double), bm_sign(double), bm_hypot3(double, double, double);

static double dbl(uint64_t b) { double d; memcpy(&d, &b, 8); return d; }

static int same(double a, double b) {
  if (isnan(a) && isnan(b)) return 1;
  uint64_t x, y;
  memcpy(&x, &a, 8);
  memcpy(&y, &b, 8);
  return x == y;
}

static int run(const char *dir, const char *name, int nargs) {
  char path[1024];
  snprintf(path, sizeof path, "%s/%s.txt", dir, name);
  FILE *f = fopen(path, "r");
  if (!f) { fprintf(stderr, "%s: cannot open\n", path); return -1; }
  unsigned long long w[4];
  int cases = 0, bad = 0;
  for (;;) {
    int n = 0;
    for (; n <= nargs; n++)
      if (fscanf(f, "%llx", &w[n]) != 1) break;
    if (n <= nargs) break;
    double a = dbl(w[0]), r = dbl(w[nargs]), got;
    if (!strcmp(name, "sin")) got = bm_sin(a);
    else if (!strcmp(name, "cos")) got = bm_cos(a);
    else if (!strcmp(name, "exp")) got = bm_exp(a);
    else if (!strcmp(name, "sign")) got = bm_sign(a);
    else got = bm_hypot3(a, dbl(w[1]), dbl(w[2]));
    cases++;
    if (!same(got, r)) { if (bad++ < 5) fprintf(stderr, "%s: %llx -> want %llx\n", name, w[0], w[nargs]); }
  }
  fclose(f);
  printf("%s: %d cases, %d differ\n", name, cases, bad);
  return bad;
}

int main(int argc, char **argv) {
  if (argc < 2) { fprintf(stderr, "usage: goldens <golden-dir>\n"); return 2; }
  int bad = 0;
  bad += run(argv[1], "sin", 1) != 0;
  bad += run(argv[1], "cos", 1) != 0;
  bad += run(argv[1], "exp", 1) != 0;
  bad += run(argv[1], "sign", 1) != 0;
  bad += run(argv[1], "hypot3", 3) != 0;
  return bad != 0;
}
