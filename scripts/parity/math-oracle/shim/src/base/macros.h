// Stand-in for the few names ieee754.cc takes from V8's src/base/macros.h
// (not V8 code).
#ifndef ORACLE_MACROS_H_
#define ORACLE_MACROS_H_

#include <cstdint>
#include <cstring>

#define V8_INLINE inline
#define V8_WARN_UNUSED_RESULT

namespace v8 {
namespace base {

template <class Dest, class Source>
inline Dest bit_cast(const Source& source) {
  static_assert(sizeof(Dest) == sizeof(Source), "size mismatch");
  Dest dest;
  memcpy(&dest, &source, sizeof(dest));
  return dest;
}

}  // namespace base
}  // namespace v8

#endif
