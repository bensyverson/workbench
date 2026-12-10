//! The ESP32 profiles. Every number here is measured, not guessed: the C3's come from the spike that
//! ran bench-c's emitted C on an ESP32-C3 under Espressif's QEMU (ESP-IDF v6.1.1, gcc 15.2 `-O2`):
//! project/2026-12-10-esp32-c3-spike-findings.md, "Measurements". An S3 profile waits for a board.

use crate::needs::Need;
use crate::profile::{Emulated, Limit, LimitKind, Limits, Profile, Stack};

/// The ESP32-C3 (RV32IMC, 160 MHz): no float unit, so every float runs in libgcc's software
/// routines, and a 64-bit integer operation is several 32-bit ones. It runs everything else.
pub static ESP32_C3: Profile = Profile {
    name: "esp32-c3",
    subject: "A Program on the `esp32-c3` target",
    supplies: &[
        Need::Heap,
        Need::Text,
        Need::Loop,
        Need::Recursion,
        Need::Trap,
        Need::Fail,
        Need::SmallInt,
        Need::FloatRem,
        Need::Saturating,
    ],
    // The findings' "Soft float and bench-math" table: instructions an operation, QEMU `-icount`.
    emulates: &[
        Emulated {
            need: Need::F32,
            cost: "about 71 to 340 instructions an `f32` operation where an integer's is one: \
                   an add 71, a multiply 113, a square root 340",
        },
        Emulated {
            need: Need::F64,
            cost: "about 100 to 904 instructions an `f64` operation where an integer's is one: \
                   an add 100, a multiply 212, a square root 904; bench-math's `sin` about 3,800 and `pow` about 13,700",
        },
        Emulated {
            need: Need::WideInt,
            cost: "an add 5 instructions, a multiply 10, a divide 83",
        },
    ],
    tip: |_, _| None,
    limits: Limits {
        // The app's largest free heap block once a 32 KB task stack for the run exists (188,416
        // bytes before it): a run's linear memory is one block (the findings, "Memory a run needs").
        memory: Some(Limit {
            bytes: 155_648,
            kind: LimitKind::Hard,
        }),
        // FreeRTOS's high-water mark: 288 bytes before the entry call, then about 15.5 a call deep
        // for small functions (6,036 at depth 372); the task the spike gave each run had 32 KB.
        // A report: the platform sizes the task's stack from it (the findings, "C stack").
        stack: Some(Stack {
            base: 288,
            per_frame: 16,
            limit: Limit {
                bytes: 32 << 10,
                kind: LimitKind::Report,
            },
        }),
    },
};
