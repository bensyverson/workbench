/* The C build's math library: bench-math's functions, bit-exact (bench_math.c). Compile bench_math.c with
 * -ffp-contract=off. The names are bench-lir's `host_math` imports with a `bm_` prefix. */
#ifndef BENCH_MATH_H
#define BENCH_MATH_H

double bm_sin(double x);
double bm_cos(double x);
double bm_tan(double x);
double bm_asin(double x);
double bm_acos(double x);
double bm_cbrt(double x);
double bm_exp(double x);
double bm_log(double x);
double bm_sign(double x);
double bm_atan2(double y, double x);
double bm_pow(double x, double y);
double bm_hypot(double a, double b);
double bm_hypot3(double a, double b, double c);
double bm_fmod(double x, double y);
double bm_round_half_up(double x);
double bm_round_half_away(double x);
double bm_round_half_even(double x);

#endif
