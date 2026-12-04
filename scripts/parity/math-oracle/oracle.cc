// The exact oracle for crates/bench-math: V8 14.6.202.34's own ieee754.cc
// (verbatim, in this folder), compiled without fused multiply-add, run over the
// sample that `node scripts/parity/math-goldens.mjs --sample <dir>` wrote.
//
//   oracle <args-dir> <golden-dir>
//
// Reads <args-dir>/<name>.args (one case per line: hex u64 argument words) and
// writes <golden-dir>/<name>.txt (the same words, then the result). Every NaN
// is written as 7ff8000000000000.
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <fstream>
#include <functional>
#include <iostream>
#include <map>
#include <sstream>
#include <string>
#include <vector>

#include "src/base/ieee754.h"

namespace ie = v8::base::ieee754;
using Fn = std::function<double(const std::vector<double>&)>;

static double from_bits(uint64_t b) { double d; memcpy(&d, &b, 8); return d; }
static uint64_t to_bits(double d) { uint64_t b; memcpy(&b, &d, 8); return b; }

// V8's Float64Round (builtins: ceil, then step down if it overshot by half).
static double js_round(double x) {
  double v = std::ceil(x);
  if (v - 0.5 > x) v -= 1.0;
  return v;
}
static double js_sign(double x) { return x < 0 ? -1.0 : x > 0 ? 1.0 : x; }
static double js_min(double a, double b) {
  if (std::isnan(a) || std::isnan(b)) return NAN;
  if (a == 0 && b == 0) return std::signbit(a) ? a : b;
  return a < b ? a : b;
}
static double js_max(double a, double b) {
  if (std::isnan(a) || std::isnan(b)) return NAN;
  if (a == 0 && b == 0) return std::signbit(a) ? b : a;
  return a > b ? a : b;
}

// src/builtins/math.tq, FastMathHypot, two and three arguments.
static double hypot2(double a, double b) {
  a = std::fabs(a); b = std::fabs(b);
  if (a == INFINITY || b == INFINITY) return INFINITY;
  double max = (std::isnan(a) || std::isnan(b)) ? NAN : (a > b ? a : b);
  if (std::isnan(max)) return NAN;
  if (max == 0) return 0;
  return std::sqrt((a / max) * (a / max) + (b / max) * (b / max)) * max;
}
static double hypot3(double a, double b, double c) {
  a = std::fabs(a); b = std::fabs(b); c = std::fabs(c);
  if (a == INFINITY || b == INFINITY || c == INFINITY) return INFINITY;
  if (std::isnan(a) || std::isnan(b) || std::isnan(c)) return NAN;
  double max = a > b ? a : b;
  if (c > max) max = c;
  if (max == 0) return 0;
  double pa = (a / max) * (a / max);
  double pb = (b / max) * (b / max);
  double comp = (pa + pb) - pa - pb;
  double pc = (c / max) * (c / max) - comp;
  return std::sqrt(pa + pb + pc) * max;
}

int main(int argc, char** argv) {
  if (argc != 3) { fprintf(stderr, "usage: oracle <args-dir> <golden-dir>\n"); return 2; }
  std::map<std::string, Fn> fns = {
      {"sin", [](auto& a) { return ie::sin(a[0]); }},
      {"cos", [](auto& a) { return ie::cos(a[0]); }},
      {"tan", [](auto& a) { return ie::tan(a[0]); }},
      {"asin", [](auto& a) { return ie::asin(a[0]); }},
      {"acos", [](auto& a) { return ie::acos(a[0]); }},
      {"atan", [](auto& a) { return ie::atan(a[0]); }},
      {"exp", [](auto& a) { return ie::exp(a[0]); }},
      {"log", [](auto& a) { return ie::log(a[0]); }},
      {"log2", [](auto& a) { return ie::log2(a[0]); }},
      {"log10", [](auto& a) { return ie::log10(a[0]); }},
      {"cbrt", [](auto& a) { return ie::cbrt(a[0]); }},
      {"sqrt", [](auto& a) { return std::sqrt(a[0]); }},
      {"floor", [](auto& a) { return std::floor(a[0]); }},
      {"ceil", [](auto& a) { return std::ceil(a[0]); }},
      {"trunc", [](auto& a) { return std::trunc(a[0]); }},
      {"round", [](auto& a) { return js_round(a[0]); }},
      {"sign", [](auto& a) { return js_sign(a[0]); }},
      {"abs", [](auto& a) { return std::fabs(a[0]); }},
      {"atan2", [](auto& a) { return ie::atan2(a[0], a[1]); }},
      {"pow", [](auto& a) { return ie::legacy::pow(a[0], a[1]); }},
      {"hypot", [](auto& a) { return hypot2(a[0], a[1]); }},
      {"min", [](auto& a) { return js_min(a[0], a[1]); }},
      {"max", [](auto& a) { return js_max(a[0], a[1]); }},
      {"hypot3", [](auto& a) { return hypot3(a[0], a[1], a[2]); }},
  };
  int total = 0;
  for (auto& [name, fn] : fns) {
    std::ifstream in(std::string(argv[1]) + "/" + name + ".args");
    if (!in) { fprintf(stderr, "missing %s.args\n", name.c_str()); return 1; }
    std::ofstream out(std::string(argv[2]) + "/" + name + ".txt");
    std::string line;
    while (std::getline(in, line)) {
      if (line.empty()) continue;
      std::istringstream ws(line);
      std::vector<double> args;
      std::string w;
      std::string text;
      while (ws >> w) {
        args.push_back(from_bits(strtoull(w.c_str(), nullptr, 16)));
        text += w + " ";
      }
      double r = fn(args);
      uint64_t rb = std::isnan(r) ? 0x7ff8000000000000ULL : to_bits(r);
      char buf[17];
      snprintf(buf, sizeof buf, "%016llx", (unsigned long long)rb);
      out << text << buf << "\n";
      total++;
    }
  }
  printf("oracle: %d cases\n", total);
  return 0;
}
