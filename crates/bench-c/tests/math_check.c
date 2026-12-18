/* Replays golden files through bench_math.c: each line is hex u64 words, the arguments then the result
 * (the format of crates/bench-math/tests/golden/<fn>.txt). Every NaN equals every NaN.
 *   math_check <dir> <name>...      prints "<name> <cases> <differ>" per name; exits 1 if any differ */
#include "bench_math.h"

#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

static double dbl(uint64_t b) {
  double d;
  memcpy(&d, &b, 8);
  return d;
}

static int same(double a, double b) {
  if (isnan(a) && isnan(b)) return 1;
  uint64_t x, y;
  memcpy(&x, &a, 8);
  memcpy(&y, &b, 8);
  return x == y;
}

struct Fn {
  const char *file;
  int nargs;
  double (*f1)(double);
  double (*f2)(double, double);
  double (*f3)(double, double, double);
};

static const struct Fn FNS[] = {
    {"sin", 1, bm_sin, 0, 0},
    {"cos", 1, bm_cos, 0, 0},
    {"tan", 1, bm_tan, 0, 0},
    {"asin", 1, bm_asin, 0, 0},
    {"acos", 1, bm_acos, 0, 0},
    {"cbrt", 1, bm_cbrt, 0, 0},
    {"exp", 1, bm_exp, 0, 0},
    {"log", 1, bm_log, 0, 0},
    {"sign", 1, bm_sign, 0, 0},
    {"round", 1, bm_round_half_up, 0, 0},
    {"round_away", 1, bm_round_half_away, 0, 0},
    {"round_even", 1, bm_round_half_even, 0, 0},
    {"atan2", 2, 0, bm_atan2, 0},
    {"pow", 2, 0, bm_pow, 0},
    {"hypot", 2, 0, bm_hypot, 0},
    {"fmod", 2, 0, bm_fmod, 0},
    {"hypot3", 3, 0, 0, bm_hypot3},
};

int main(int argc, char **argv) {
  if (argc < 3) {
    fprintf(stderr, "usage: math_check <dir> <name>...\n");
    return 2;
  }
  int failed = 0;
  for (int a = 2; a < argc; a++) {
    const struct Fn *fn = 0;
    for (size_t i = 0; i < sizeof FNS / sizeof FNS[0]; i++)
      if (!strcmp(FNS[i].file, argv[a])) fn = &FNS[i];
    if (!fn) {
      fprintf(stderr, "no function %s\n", argv[a]);
      return 2;
    }
    char path[1024];
    snprintf(path, sizeof path, "%s/%s.txt", argv[1], fn->file);
    FILE *f = fopen(path, "r");
    if (!f) {
      fprintf(stderr, "%s: cannot open\n", path);
      return 2;
    }
    unsigned long long w[4];
    int cases = 0, bad = 0;
    for (;;) {
      int n = 0;
      for (; n <= fn->nargs; n++)
        if (fscanf(f, "%llx", &w[n]) != 1) break;
      if (n <= fn->nargs) break;
      double got = fn->nargs == 1   ? fn->f1(dbl(w[0]))
                   : fn->nargs == 2 ? fn->f2(dbl(w[0]), dbl(w[1]))
                                    : fn->f3(dbl(w[0]), dbl(w[1]), dbl(w[2]));
      cases++;
      if (!same(got, dbl(w[fn->nargs]))) {
        if (bad++ < 3) fprintf(stderr, "%s: first word %llx want %llx\n", fn->file, w[0], w[fn->nargs]);
      }
    }
    fclose(f);
    printf("%s %d %d\n", fn->file, cases, bad);
    failed |= bad != 0 || cases == 0;
  }
  return failed;
}
