//! A person's files for the run worker (bench/HOST.md `[host.file-control]`, `[host.gestures]`): the page hands over
//! each file of one pick or drop, then gives them to the Control the element named.

use crate::{answer, bytes, with};

/// Holds one file of a pick or drop (its name, the media type the browser reports and its bytes) until `live_files`.
#[unsafe(no_mangle)]
pub extern "C" fn live_file_add(
    name: *const u8,
    name_len: usize,
    media: *const u8,
    media_len: usize,
    file: *const u8,
    file_len: usize,
) -> i32 {
    let name = String::from_utf8_lossy(bytes(name, name_len)).into_owned();
    let media = String::from_utf8_lossy(bytes(media, media_len)).into_owned();
    let file = bytes(file, file_len).to_vec();
    crate::live::session(|s| s.add_file(&name, &media, file));
    0
}

/// Gives the held files to `control`, as the element at `node` named it: a frame as `live_event`'s, or 0.
#[unsafe(no_mangle)]
pub extern "C" fn live_files(node: u32, control: *const u8, len: usize) -> i32 {
    let control = String::from_utf8_lossy(bytes(control, len)).into_owned();
    match crate::live::session(|s| s.files_frame(node, &control)) {
        Some(frame) => with(|s| answer(s, frame)),
        None => 0,
    }
}

/// The run's record as text at `frame_ptr()`, returning its length (not used by the page; for tests, which replay it).
#[unsafe(no_mangle)]
pub extern "C" fn live_record() -> i32 {
    let text = crate::live::session(|s| s.live().map(|l| l.record().to_text()));
    with(|s| {
        s.out = text.unwrap_or_default().into_bytes();
        s.out.len() as i32
    })
}
