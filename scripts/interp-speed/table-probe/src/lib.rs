//! Probe for leaf 5f7rUc: can a module generated at run time share this core's memory and table,
//! be called by the core through a function pointer, and call the core's exports as imports?

use std::alloc::{alloc as raw_alloc, Layout};

/// A "run block" the compiled code and the core both update: steps left, trap kind, trap site.
#[repr(C)]
pub struct RunBlock {
    pub steps_left: i64,
    pub trap_kind: i32,
    pub trap_site: i32,
}

static mut BLOCK: RunBlock = RunBlock { steps_left: 0, trap_kind: 0, trap_site: 0 };

#[no_mangle]
pub extern "C" fn run_block() -> *mut RunBlock {
    &raw mut BLOCK
}

#[no_mangle]
pub extern "C" fn alloc(bytes: usize) -> *mut u8 {
    unsafe { raw_alloc(Layout::from_size_align(bytes.max(8), 8).unwrap()) }
}

/// A primitive the generated module imports (stands for bench-math's sin).
#[no_mangle]
pub extern "C" fn core_sin(x: f64) -> f64 {
    x.sin()
}

/// A trivial primitive, to time a cross-module call.
#[no_mangle]
pub extern "C" fn core_add(a: f64, b: f64) -> f64 {
    a + b
}

/// Fills n f64s at a fresh allocation with 0.001 * i.
#[no_mangle]
pub extern "C" fn make_list(n: u32) -> *mut f64 {
    let p = alloc(n as usize * 8) as *mut f64;
    for i in 0..n as usize {
        unsafe { *p.add(i) = 0.001 * i as f64 };
    }
    p
}

/// Grows the memory by allocating and leaking `mb` megabytes (to check a grow after instantiation).
#[no_mangle]
pub extern "C" fn grow(mb: u32) -> u32 {
    let p = alloc(mb as usize * 1024 * 1024);
    unsafe { *p = 1 };
    core::arch::wasm32::memory_size(0) as u32
}

/// Calls a compiled function the host put in the shared table at `slot`.
#[no_mangle]
pub extern "C" fn call_compiled(slot: u32, ptr: *mut f64, n: u32) -> f64 {
    // SAFETY (probe): on wasm32 a function pointer is a table index; call_indirect checks the type.
    let f: extern "C" fn(*mut f64, u32) -> f64 = unsafe { core::mem::transmute(slot as usize) };
    f(ptr, n)
}

/// Calls the compiled function `reps` times, to time the core-to-compiled call.
#[no_mangle]
pub extern "C" fn call_compiled_many(slot: u32, ptr: *mut f64, n: u32, reps: u32) -> f64 {
    let f: extern "C" fn(*mut f64, u32) -> f64 = unsafe { core::mem::transmute(slot as usize) };
    let mut s = 0.0;
    for _ in 0..reps {
        s += f(ptr, n);
    }
    s
}
