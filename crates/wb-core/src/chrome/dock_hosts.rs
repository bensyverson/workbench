//! The dock's frame and its pane hosts: the diff draws the frame, and each host is moved into its body or the stash around it.

use super::dock::Dock;
use super::dock_draw::{Dragging, Look, Role, draw};
use super::dock_events::Gesture;
use std::collections::HashMap;
use wb_abi::Patch;
use wb_ui::dom::DomNode;

impl Dock {
    /// The patches that make the page show what the dock is now: the frame's diff, with the pane hosts moved around it.
    /// Empty when nothing changed since the last call.
    pub fn render(&mut self) -> Vec<Patch> {
        if !self.dirty {
            return Vec::new();
        }
        self.dirty = false;
        let drag = match self.gesture {
            Gesture::Drag { pane, .. } => Some(Dragging {
                pane,
                hover: self.hover,
            }),
            _ => None,
        };
        let drawn = draw(&Look {
            layout: &self.layout,
            panes: &self.panes,
            narrow: self.narrow,
            menu: self.menu,
            drag,
        });
        let Ok(shown) = self.view.show(drawn.root) else {
            return Vec::new();
        };
        let reset = matches!(shown.first(), Some(Patch::Clear { id }) if *id == self.place.host);
        let old_bodies = std::mem::take(&mut self.bodies);
        self.read_frame(&drawn.roles);
        // a body that is not in the new frame is removed by it, and takes what is in it
        let mut out = Vec::new();
        for (host, at) in &mut self.placed {
            let kept = !reset && old_bodies.contains(&at.parent) && self.bodies.contains(&at.parent);
            if at.parent != self.place.stash && !kept {
                out.push(Patch::Move {
                    id: *host,
                    parent: self.place.stash,
                    before: 0,
                });
                at.parent = self.place.stash;
            }
        }
        out.extend(shown);
        self.place_hosts(&mut out);
        out
    }

    /// Reads the roles and the bodies off the frame the page now holds.
    fn read_frame(&mut self, by_key: &HashMap<String, Role>) {
        self.roles.clear();
        self.body_of.clear();
        let mut stack: Vec<&DomNode> = self.view.dom().into_iter().collect();
        while let Some(n) = stack.pop() {
            if let Some(role) = n.key.as_ref().and_then(|k| by_key.get(k)) {
                self.roles.insert(n.id, *role);
                match role {
                    Role::Body(tile) => {
                        self.bodies.insert(n.id);
                        for t in self.layout.tiles().into_iter().filter(|t| t.id == *tile) {
                            self.body_of.extend(t.views.iter().map(|&v| (v, n.id)));
                        }
                    }
                    Role::Section(pane) => {
                        self.bodies.insert(n.id);
                        self.body_of.insert(*pane, n.id);
                    }
                    _ => {}
                }
            }
            stack.extend(&n.kids);
        }
    }

    /// Moves each pane's host to where its pane is shown, and hides those of a tile's tabs that are not active.
    fn place_hosts(&mut self, out: &mut Vec<Patch>) {
        let (stash, narrow) = (self.place.stash, self.narrow);
        for (host, at) in &mut self.placed {
            let pane = self.panes.iter().find(|p| p.host == *host).map(|p| p.id);
            let body = pane.and_then(|p| self.body_of.get(&p).copied());
            let parent = body.unwrap_or(stash);
            let hidden = match (body, pane) {
                (Some(_), Some(p)) if !narrow => self.layout.tile_of(p).is_some_and(|t| t.active != Some(p)),
                _ => false,
            };
            if parent != at.parent {
                out.push(Patch::Move {
                    id: *host,
                    parent,
                    before: 0,
                });
                at.parent = parent;
            }
            if hidden != at.hidden {
                out.push(if hidden {
                    Patch::Attr {
                        id: *host,
                        name: "hidden".into(),
                        value: String::new(),
                    }
                } else {
                    Patch::RemoveAttr {
                        id: *host,
                        name: "hidden".into(),
                    }
                });
                at.hidden = hidden;
            }
        }
    }
}
