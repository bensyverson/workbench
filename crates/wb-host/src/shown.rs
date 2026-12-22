//! A text a person is shown, with every character that would read differently from what it is written out. The
//! dialog that holds a request and every listing of a server's name use it.

/// The marks around a code point written out. The first is itself written out where the text has it, so that every
/// one on the screen is the dialog's.
const OPEN: char = '\u{27e8}';
const CLOSE: char = '\u{27e9}';

/// `text` as it is shown, its line breaks kept.
pub fn visible(text: &str) -> String {
    escaped(text, true)
}

/// `text` as one line.
pub fn line(text: &str) -> String {
    escaped(text, false)
}

fn escaped(text: &str, breaks: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c == OPEN || (hidden(c) && !(breaks && c == '\n')) {
            out.push(OPEN);
            out.push_str(&format!("U+{:04X}", u32::from(c)));
            out.push(CLOSE);
        } else {
            out.push(c);
        }
    }
    out
}

/// Whether a screen draws nothing for `c`, draws it as a plain space, or lets it move what is around it or draw over
/// its neighbor: controls, format and bidirectional marks, variation selectors, spaces but U+0020, code points with no
/// drawing of their own and the overlay marks. Ordinary accents are left.
fn hidden(c: char) -> bool {
    let n = u32::from(c);
    c.is_control()
        || (c.is_whitespace() && c != ' ')
        || matches!(
            n,
            0x00AD | 0x034F | 0x061C | 0x115F | 0x1160 | 0x17B4 | 0x17B5 | 0x180B..=0x180F | 0x200B..=0x200F
                | 0x2028..=0x202E | 0x2060..=0x206F | 0x2800 | 0x3164 | 0xE000..=0xF8FF | 0xFE00..=0xFE0F | 0xFEFF
                | 0xFFA0 | 0xFFF0..=0xFFFC | 0x110BD | 0x110CD | 0x13430..=0x1345F | 0x16FE4 | 0x1BCA0..=0x1BCA3
                | 0x1D159 | 0x1D173..=0x1D17A | 0xE0000..=0xE0FFF | 0xF0000..=0x10FFFF
                // the marks that strike or ring the character before them
                | 0x0334..=0x0338 | 0x20D0..=0x20FF
        )
        || n & 0xFFFE == 0xFFFE
        || (0xFDD0..=0xFDEF).contains(&n)
}

/// `json`, the same value, with each character a screen would not show as it is written as a `\uXXXX` escape. Such a
/// character stands only inside a string, so the text stays JSON and reads as it did.
pub fn json_escaped(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    for c in json.chars() {
        if hidden(c) && c != '\n' {
            let mut units = [0_u16; 2];
            for unit in c.encode_utf16(&mut units) {
                out.push_str(&format!("\\u{unit:04x}"));
            }
        } else {
            out.push(c);
        }
    }
    out
}
