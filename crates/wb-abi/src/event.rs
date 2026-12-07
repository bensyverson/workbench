//! An event the page forwards from a view's node, as flat words the page writes and the core reads
//! (`web/abi.js`'s `encodeEvent` is the writer, generated from `schema::event_words`).
//!
//! Layout: `schema::event_words::WORDS` little-endian `u32`s, then `UNDER_LEN` node ids (one word each), then the value's UTF-8 bytes padded to a
//! whole word. The four floats are `f32` bits.

use crate::schema::event_words as w;

/// One event on a node the core asked to listen on (`Patch::Listen`).
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// The node the listener was added to.
    pub node: u32,
    /// The element that was hit: `node`, or one inside it.
    pub target: u32,
    /// A `schema::event` kind.
    pub kind: u32,
    /// `schema::mods` bits.
    pub mods: u32,
    /// The pointer's id; 0 for an event that has none.
    pub pointer: u32,
    /// The point in CSS pixels from the top left of the marked box, and that box's size (`schema::event::POINTER_DOWN`).
    pub x: f32,
    pub y: f32,
    pub box_w: f32,
    pub box_h: f32,
    /// A native control's value as text (`INPUT`, `CHANGE_VALUE`); empty for the rest.
    pub value: String,
    /// The node ids painted under the pointer, top first, as the browser's `elementsFromPoint` lists
    /// them (a browser fact only the page knows); empty for an event that has none or when unknown.
    pub under: Vec<u32>,
}

/// Why bytes are not an event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventDecodeError {
    Short,
    Utf8,
}

impl Event {
    /// Writes the event into `out` (cleared first).
    pub fn encode(&self, out: &mut Vec<u8>) {
        out.clear();
        let mut head = [0u32; w::WORDS as usize];
        head[w::NODE as usize] = self.node;
        head[w::TARGET as usize] = self.target;
        head[w::KIND as usize] = self.kind;
        head[w::MODS as usize] = self.mods;
        head[w::POINTER as usize] = self.pointer;
        head[w::X as usize] = self.x.to_bits();
        head[w::Y as usize] = self.y.to_bits();
        head[w::BOX_W as usize] = self.box_w.to_bits();
        head[w::BOX_H as usize] = self.box_h.to_bits();
        head[w::VALUE_LEN as usize] = self.value.len() as u32;
        head[w::UNDER_LEN as usize] = self.under.len() as u32;
        for word in head.iter().chain(&self.under) {
            out.extend_from_slice(&word.to_le_bytes());
        }
        out.extend_from_slice(self.value.as_bytes());
        out.resize(out.len().div_ceil(4) * 4, 0);
    }

    /// Reads an event back. A value that runs past the bytes, or is not UTF-8, is refused.
    pub fn decode(bytes: &[u8]) -> Result<Event, EventDecodeError> {
        let head_len = w::WORDS as usize * 4;
        let head = bytes.get(..head_len).ok_or(EventDecodeError::Short)?;
        let word = |i: u32| {
            let at = i as usize * 4;
            u32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]])
        };
        let len = word(w::VALUE_LEN) as usize;
        let ids_end = (word(w::UNDER_LEN) as usize)
            .checked_mul(4)
            .and_then(|n| n.checked_add(head_len))
            .ok_or(EventDecodeError::Short)?;
        let ids = bytes.get(head_len..ids_end).ok_or(EventDecodeError::Short)?;
        let under = ids.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect();
        let end = ids_end.checked_add(len).ok_or(EventDecodeError::Short)?;
        let padded = ids_end
            .checked_add(len.div_ceil(4) * 4)
            .ok_or(EventDecodeError::Short)?;
        if bytes.len() < padded {
            return Err(EventDecodeError::Short);
        }
        let value = std::str::from_utf8(&bytes[ids_end..end]).map_err(|_| EventDecodeError::Utf8)?;
        Ok(Event {
            node: word(w::NODE),
            target: word(w::TARGET),
            kind: word(w::KIND),
            mods: word(w::MODS),
            pointer: word(w::POINTER),
            x: f32::from_bits(word(w::X)),
            y: f32::from_bits(word(w::Y)),
            box_w: f32::from_bits(word(w::BOX_W)),
            box_h: f32::from_bits(word(w::BOX_H)),
            value: value.to_owned(),
            under,
        })
    }
}

/// A box as the page reports it: left, top, right, bottom in CSS pixels from the marked box's top left.
pub type Rect4 = [f32; 4];

/// What the page sees of a view at a pointer's release (`web/dom.js`'s `visibleOf`): the geometry a release outside is
/// judged by, a browser fact only the page knows. It travels beside the release's [`Event`] (`live_event_seen`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    /// The view's box, less what clipping and the window cut off.
    pub view: Rect4,
    /// The same box for a view with no frame: also what it draws outside its element's box.
    pub overflow: Rect4,
    /// The box a host marked as holding the view, if any.
    pub area: Option<Rect4>,
}

/// Why bytes are not a [`Seen`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SeenDecodeError {
    Short,
    NotFinite,
}

impl Seen {
    /// Writes the boxes into `out` (cleared first).
    pub fn encode(&self, out: &mut Vec<u8>) {
        use crate::schema::{seen_flags, seen_words as s};
        out.clear();
        let mut words = [0u32; s::WORDS as usize];
        words[s::FLAGS as usize] = if self.area.is_some() { seen_flags::HAS_AREA } else { 0 };
        let mut put = |at: u32, r: &Rect4| {
            for (i, v) in r.iter().enumerate() {
                words[at as usize + i] = v.to_bits();
            }
        };
        put(s::VIEW, &self.view);
        put(s::OVERFLOW, &self.overflow);
        if let Some(a) = &self.area {
            put(s::AREA, a);
        }
        for w in words {
            out.extend_from_slice(&w.to_le_bytes());
        }
    }

    /// Reads the boxes back. Fewer bytes than the layout, or a bound that is not finite, is refused.
    pub fn decode(bytes: &[u8]) -> Result<Seen, SeenDecodeError> {
        use crate::schema::{seen_flags, seen_words as s};
        let head = bytes.get(..s::WORDS as usize * 4).ok_or(SeenDecodeError::Short)?;
        let word = |i: u32| {
            let at = i as usize * 4;
            u32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]])
        };
        let rect = |at: u32| -> Result<Rect4, SeenDecodeError> {
            let mut r = [0.0f32; 4];
            for (i, v) in r.iter_mut().enumerate() {
                *v = f32::from_bits(word(at + i as u32));
                if !v.is_finite() {
                    return Err(SeenDecodeError::NotFinite);
                }
            }
            Ok(r)
        };
        Ok(Seen {
            view: rect(s::VIEW)?,
            overflow: rect(s::OVERFLOW)?,
            area: if word(s::FLAGS) & seen_flags::HAS_AREA != 0 {
                Some(rect(s::AREA)?)
            } else {
                None
            },
        })
    }
}
