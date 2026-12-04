//! Spike: an editor core. The page keeps a textarea; this owns the text model, the history and
//! the highlighting, and answers every call with one flat frame (see `frame.rs`).
//!
//! Raw exports, no bindgen. Every call returns the frame length (read it at `frame_ptr()`),
//! or a negative error: -1 range not on character boundaries, -2 nothing to undo or redo.
#![allow(unsafe_code, reason = "raw wasm exports: the page hands over memory by pointer")]

pub mod frame;
pub mod history;
pub mod model;

use frame::{EditInfo, build};
use model::{Model, Policy, from_utf16};
use std::cell::RefCell;

/// The whole editor state; one document per wasm instance.
pub struct Core {
    pub model: Model,
    pub win: (usize, usize),
    pub out: Vec<u8>,
}

impl Core {
    pub fn new() -> Core {
        Core {
            model: Model::default(),
            win: (0, 0),
            out: Vec::new(),
        }
    }

    pub fn frame(&mut self, edit: Option<&EditInfo>) -> i32 {
        build(&self.model, self.win, edit, &mut self.out);
        self.out.len() as i32
    }

    pub fn set_text(&mut self, units: &[u16], now: f64) -> i32 {
        self.model.last_edit = now - 1e9;
        self.model.set_text(from_utf16(units));
        self.frame(None)
    }

    pub fn edit(&mut self, start: usize, end: usize, units: &[u16], now: f64) -> i32 {
        match self.model.edit(start, end, &from_utf16(units), now) {
            Some(()) => self.frame(None),
            None => -1,
        }
    }

    pub fn step(&mut self, undo: bool, now: f64) -> i32 {
        let r = if undo { self.model.undo(now) } else { self.model.redo(now) };
        match r {
            Some((start16, del16, text, caret16)) => self.frame(Some(&EditInfo {
                start16,
                del16,
                text,
                caret16,
            })),
            None => -2,
        }
    }

    pub fn compose(&mut self, on: bool, now: f64) -> i32 {
        if on {
            self.model.composing = true;
            // An open typing run ends where a composition begins.
            self.model.history.close();
        } else {
            self.model.end_composition(now);
        }
        self.frame(None)
    }
}

impl Default for Core {
    fn default() -> Core {
        Core::new()
    }
}

thread_local! {
    static CORE: RefCell<Core> = RefCell::new(Core::new());
}

fn with<R>(f: impl FnOnce(&mut Core) -> R) -> R {
    CORE.with(|c| f(&mut c.borrow_mut()))
}

/// Memory for the page to write into (UTF-16 units are 2 bytes).
#[unsafe(no_mangle)]
pub extern "C" fn alloc(bytes: usize) -> *mut u8 {
    let mut v = Vec::<u16>::with_capacity(bytes.div_ceil(2).max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p.cast()
}

/// # Safety
/// `ptr` and `bytes` must be a pair `alloc` returned.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dealloc(ptr: *mut u8, bytes: usize) {
    // SAFETY: rebuilds the Vec<u16> alloc forgot, with the same capacity.
    drop(unsafe { Vec::<u16>::from_raw_parts(ptr.cast(), 0, bytes.div_ceil(2).max(1)) });
}

fn units<'a>(ptr: *const u16, len: usize) -> &'a [u16] {
    if len == 0 {
        return &[];
    }
    // SAFETY: the page wrote `len` aligned u16 units at `ptr` (from alloc) before this call.
    unsafe { std::slice::from_raw_parts(ptr, len) }
}

#[unsafe(no_mangle)]
pub extern "C" fn frame_ptr() -> *const u8 {
    with(|c| c.out.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn set_policy(p: u32) {
    with(|c| {
        c.model.policy = match p {
            1 => Policy::SkipComposing,
            2 => Policy::Debounce,
            _ => Policy::Always,
        }
    })
}

/// Lines `lo..hi` get spans in each frame; `hi == 0` means all lines. Returns a fresh frame.
#[unsafe(no_mangle)]
pub extern "C" fn set_window(lo: u32, hi: u32) -> i32 {
    with(|c| {
        c.win = (lo as usize, hi as usize);
        c.frame(None)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn set_text(ptr: *const u16, len: usize, now: f64) -> i32 {
    with(|c| c.set_text(units(ptr, len), now))
}

#[unsafe(no_mangle)]
pub extern "C" fn edit(start: u32, end: u32, ptr: *const u16, len: usize, now: f64) -> i32 {
    with(|c| c.edit(start as usize, end as usize, units(ptr, len), now))
}

#[unsafe(no_mangle)]
pub extern "C" fn undo(now: f64) -> i32 {
    with(|c| c.step(true, now))
}

#[unsafe(no_mangle)]
pub extern "C" fn redo(now: f64) -> i32 {
    with(|c| c.step(false, now))
}

/// 1 starts an IME composition, 0 ends it.
#[unsafe(no_mangle)]
pub extern "C" fn compose(on: u32, now: f64) -> i32 {
    with(|c| c.compose(on != 0, now))
}

/// Reparses a deferred edit if typing has paused; returns a frame, or 0 when nothing was pending.
#[unsafe(no_mangle)]
pub extern "C" fn tick(now: f64) -> i32 {
    with(|c| if c.model.tick(now) { c.frame(None) } else { 0 })
}

/// The core's text as UTF-16 units written into the frame buffer, for the page's sync check.
/// Returns the unit count; read them at `frame_ptr()`.
#[unsafe(no_mangle)]
pub extern "C" fn text_units() -> i32 {
    with(|c| {
        c.out.clear();
        for u in c.model.text.encode_utf16() {
            c.out.extend_from_slice(&u.to_le_bytes());
        }
        (c.out.len() / 2) as i32
    })
}
