//! The one gesture that holds the text at a time on a Program's page: a Control's preview or a param slider's drag. The
//! text it began on is kept with its owner, so its release is described against the text the editor holds; when another
//! source writes while one owns it, the owner's gesture ends first, its preview committed as its own edit.

use super::{Inner, Reply, commit_of};

/// What owns the gesture base.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Owner {
    /// A Control, by the address it writes (`to:`).
    Control(String),
    /// A param slider, by its index.
    Slider(usize),
}

/// The text a gesture began on, and who is making it.
pub(super) struct GestureBase {
    pub owner: Owner,
    pub text: String,
}

/// The edits one event made, composed: each is described against the text the first began on, and the editor takes an
/// event's commit as one step.
#[derive(Default)]
pub(super) struct Made {
    from: Option<String>,
}

impl Made {
    /// Records the edit from `base` to `text` into the reply's commit; none when the text is where the event began.
    pub fn record(&mut self, reply: &mut Reply, base: &str, text: &str) {
        let origin = self.from.get_or_insert_with(|| base.to_owned());
        reply.commit = (origin != text).then(|| commit_of(None, origin, text));
    }
}

impl Inner<'_> {
    /// `owner` is about to write: a gesture another owner holds ends first, its preview (the text in force) committed as
    /// its own edit, and the base is free for `owner`'s gesture to begin on the committed text.
    pub(super) fn take_gesture(&mut self, owner: &Owner, reply: &mut Reply, made: &mut Made) {
        if self.control_base.as_ref().is_some_and(|g| &g.owner != owner)
            && let Some(g) = self.control_base.take()
        {
            let text = self.in_force();
            made.record(reply, &g.text, &text);
        }
    }

    /// The text `owner`'s gesture began on: the text in force when it has none yet, which it then holds.
    pub(super) fn gesture_base(&mut self, owner: &Owner) -> String {
        let in_force = self.in_force();
        match &self.control_base {
            Some(g) if &g.owner == owner => g.text.clone(),
            _ => {
                self.control_base = Some(GestureBase {
                    owner: owner.clone(),
                    text: in_force.clone(),
                });
                in_force
            }
        }
    }
}
