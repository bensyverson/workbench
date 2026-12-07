//! What a person does to the dock with a pointer: a tab pressed and dragged (a move after 5 px, decided from the nodes under
//! the pointer), a gutter dragged or nudged by its arrow keys, and the dock's width.

use super::dock::Dock;
use super::dock_draw::{Drop, NARROW_PX, Role, Zone};
use super::dock_model::{Dir, Node, PaneId};
use wb_abi::Event;
use wb_abi::schema::event;

/// How far a pressed tab travels before it is a drag, in CSS pixels.
pub const DRAG_PX: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Gesture {
    Idle,
    /// A tab went down and has not travelled far enough to be a drag.
    Press {
        pane: PaneId,
        pointer: u32,
        x: f32,
        y: f32,
    },
    Drag {
        pane: PaneId,
        pointer: u32,
    },
    /// A gutter is held: kid `i` of `split` follows the pointer.
    Gutter {
        split: u32,
        i: usize,
        pointer: u32,
    },
}

impl Dock {
    /// A pointer, input or resize event on a node the dock made. True when the page changed.
    pub fn event(&mut self, ev: &Event) -> bool {
        match ev.kind {
            event::RESIZE => self.resized(ev),
            event::POINTER_DOWN => self.down(ev),
            event::POINTER_MOVE => self.moved(ev),
            event::POINTER_UP => self.up(ev),
            event::POINTER_CANCEL => self.cancel(ev),
            event::INPUT => self.nudged(ev),
            _ => false,
        }
    }

    fn resized(&mut self, ev: &Event) -> bool {
        if self.role(ev.node) != Some(Role::Root) {
            return false;
        }
        let narrow = ev.box_w <= NARROW_PX;
        if narrow == self.narrow {
            return false;
        }
        self.narrow = narrow;
        self.menu = None;
        self.end_gesture();
        self.dirty = true;
        true
    }

    fn down(&mut self, ev: &Event) -> bool {
        match self.role(ev.node) {
            Some(Role::Tab { pane, .. }) if !self.narrow => {
                self.gesture = Gesture::Press {
                    pane,
                    pointer: ev.pointer,
                    x: ev.x,
                    y: ev.y,
                };
            }
            Some(Role::Gutter { split, i }) => {
                self.gesture = Gesture::Gutter {
                    split,
                    i,
                    pointer: ev.pointer,
                };
            }
            _ => {}
        }
        false
    }

    fn moved(&mut self, ev: &Event) -> bool {
        match self.gesture {
            Gesture::Press { pane, pointer, x, y } if pointer == ev.pointer => {
                if (ev.x - x).hypot(ev.y - y) < DRAG_PX {
                    return false;
                }
                self.gesture = Gesture::Drag { pane, pointer };
                self.menu = None;
                self.hover = self.drop_at(&ev.under);
                self.dirty = true;
                true
            }
            Gesture::Drag { pointer, .. } if pointer == ev.pointer => {
                let hover = self.drop_at(&ev.under);
                if hover == self.hover {
                    return false;
                }
                self.hover = hover;
                self.dirty = true;
                true
            }
            Gesture::Gutter { split, i, pointer } if pointer == ev.pointer => self.drag_gutter(split, i, ev),
            _ => false,
        }
    }

    fn up(&mut self, ev: &Event) -> bool {
        match self.gesture {
            Gesture::Drag { pane, pointer } if pointer == ev.pointer => {
                let known = self.known();
                let drop = self.drop_at(&ev.under).or(self.hover);
                self.end_gesture();
                if let Some(d) = drop {
                    let next = match d {
                        Drop::Zone {
                            tile,
                            zone: Zone::Center,
                        } => self.layout.move_view(pane, tile, None, &known),
                        Drop::Zone {
                            tile,
                            zone: Zone::Edge(side),
                        } => self.layout.split_with(pane, tile, side, &known),
                        Drop::Insert { tile, index } => self.layout.move_view(pane, tile, index, &known),
                    };
                    self.arrange(next);
                }
                self.dirty = true;
                true
            }
            Gesture::Gutter { pointer, .. } if pointer == ev.pointer => {
                self.end_gesture();
                self.save();
                false
            }
            Gesture::Press { pointer, .. } if pointer == ev.pointer => {
                self.end_gesture();
                false
            }
            _ => false,
        }
    }

    fn cancel(&mut self, ev: &Event) -> bool {
        let mine = match self.gesture {
            Gesture::Press { pointer, .. } | Gesture::Drag { pointer, .. } | Gesture::Gutter { pointer, .. } => {
                pointer == ev.pointer
            }
            Gesture::Idle => false,
        };
        if !mine {
            return false;
        }
        let was_drag = matches!(self.gesture, Gesture::Drag { .. });
        let was_gutter = matches!(self.gesture, Gesture::Gutter { .. });
        self.end_gesture();
        if was_gutter {
            self.save();
        }
        self.dirty |= was_drag;
        was_drag
    }

    fn end_gesture(&mut self) {
        if matches!(self.gesture, Gesture::Drag { .. }) {
            self.dirty = true;
        }
        self.gesture = Gesture::Idle;
        self.hover = None;
    }

    /// The drop a pointer over `under` (node ids, top first) would make: a zone, or a place in a tab strip.
    fn drop_at(&self, under: &[u32]) -> Option<Drop> {
        under.iter().find_map(|&id| match self.role(id)? {
            Role::Zone { tile, zone } => Some(Drop::Zone { tile, zone }),
            Role::Tab { tile, pane } => {
                let index = self
                    .layout
                    .tiles()
                    .into_iter()
                    .find(|t| t.id == tile)?
                    .views
                    .iter()
                    .position(|&v| v == pane);
                Some(Drop::Insert { tile, index })
            }
            Role::Strip(tile) => Some(Drop::Insert { tile, index: None }),
            _ => None,
        })
    }

    /// Kid `i` of a split follows a pointer held on the gutter after it; the point is in the split's own box.
    fn drag_gutter(&mut self, split: u32, i: usize, ev: &Event) -> bool {
        let Some(s) = self.split(split) else { return false };
        let (at, extent) = if s.0 == Dir::Row {
            (ev.x, ev.box_w)
        } else {
            (ev.y, ev.box_h)
        };
        if extent <= 0.0 {
            return false;
        }
        let before: f64 = s.1.iter().take(i).sum();
        self.resize(split, i, f64::from(at / extent) - before)
    }

    /// The arrow keys on a focused gutter, as the page sends them: the new position, in percent of the split.
    fn nudged(&mut self, ev: &Event) -> bool {
        let Some(Role::Gutter { split, i }) = self.role(ev.node) else {
            return false;
        };
        let Ok(percent) = ev.value.trim().parse::<f64>() else {
            return false;
        };
        let Some(s) = self.split(split) else { return false };
        let before: f64 = s.1.iter().take(i).sum();
        let changed = self.resize(split, i, percent / 100.0 - before);
        self.save();
        changed
    }

    fn split(&self, id: u32) -> Option<(Dir, Vec<f64>)> {
        fn find(n: &Node, id: u32) -> Option<(Dir, Vec<f64>)> {
            match n {
                Node::Tile(_) => None,
                Node::Split(s) if s.id == id => Some((s.dir, s.sizes.clone())),
                Node::Split(s) => s.kids.iter().find_map(|k| find(k, id)),
            }
        }
        find(self.layout.root.as_ref()?, id)
    }

    fn resize(&mut self, split: u32, i: usize, size: f64) -> bool {
        let before = self.layout.clone();
        self.arrange(before.resize(split, i, size));
        self.layout != before
    }
}
