// Stand-in for V8's src/base/overflowing-math.h (not V8 code): wrapping
// integer helpers and a plain division.
#ifndef ORACLE_OVERFLOWING_MATH_H_
#define ORACLE_OVERFLOWING_MATH_H_

#include <cstdint>
#include <type_traits>

namespace v8 {
namespace base {

template <typename T>
inline T NegateWithWraparound(T x) {
  using U = std::make_unsigned_t<T>;
  return static_cast<T>(U{0} - static_cast<U>(x));
}

template <typename T>
inline T SubWithWraparound(T a, T b) {
  using U = std::make_unsigned_t<T>;
  return static_cast<T>(static_cast<U>(a) - static_cast<U>(b));
}

inline double Divide(double x, double y) { return x / y; }

}  // namespace base
}  // namespace v8

#endif
