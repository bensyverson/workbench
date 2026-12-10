file(GLOB UNITS "${CMAKE_CURRENT_SOURCE_DIR}/units/u*.c")
idf_component_register(
  SRCS "app.c" "fbench.c" "units/bench_math.c" ${UNITS}
  INCLUDE_DIRS "." "units"
  PRIV_REQUIRES esp_timer esp_hw_support)
# The emitted C's own flags (crates/bench-c/README.md), on the emitted files only: the app's own files
# keep ESP-IDF's gnu17. ESP-IDF makes every warning an error; three stay warnings, visible in the build log
# (README.md Traps), all in bench-c's test host but the last: its printf("%u") of a u32, which is
# `unsigned long` under riscv32-esp-elf-gcc; its `i < 0u` loop when an entry returns no bytes; and gcc's
# -Wmaybe-uninitialized on `fq` in bench_math.c's __kernel_rem_pio2 at -O2.
set_source_files_properties(${UNITS} fbench.c
  PROPERTIES COMPILE_OPTIONS "-std=c11;-ffp-contract=off;-Wall;-Wextra;-Wno-error=format;-Wno-error=type-limits")
set_source_files_properties("units/bench_math.c"
  PROPERTIES COMPILE_OPTIONS "-std=c11;-ffp-contract=off;-Wall;-Wextra;-Wno-error=maybe-uninitialized")
