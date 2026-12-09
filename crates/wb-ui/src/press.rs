//! What a click sends, given what its press began on (the retired JS view module's press.js). The browser clicks the
//! element around two when a press moves from one to the other, and an update in place may give the
//! element under the pointer another item while the button is down. So a click is held to the
//! element pressed, and sends what was read there at the press, as a drag's handle is. A click on a
//! label's words is also clicked again by the browser on the label's control, and one thing a person
//! does sends once.
//!
//! No DOM: an element is a node id (any `Copy + PartialEq`), and what a click sends is any value.
//! Which control a label passes a click to is the page's fact, reported with the click (`Passes`).

/// A click the browser passes on: to which control, and whether that control says for itself what the
/// person did (a bound checkbox's own `change`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Passes<E> {
    pub control: E,
    pub bound: bool,
}

/// What the press in flight began on.
#[derive(Clone, Debug, PartialEq)]
enum Pressed<E, S> {
    /// No press.
    No,
    /// A press on nothing that sends.
    Nothing,
    On {
        el: E,
        send: Option<S>,
    },
}

/// One view's presses, one at a time.
#[derive(Clone, Debug)]
pub struct Presses<E: Copy + PartialEq, S: Clone> {
    pressed: Pressed<E, S>,
    /// The control whose click is the one a label passed on.
    passed: Option<E>,
}

impl<E: Copy + PartialEq, S: Clone> Default for Presses<E, S> {
    fn default() -> Self {
        Presses {
            pressed: Pressed::No,
            passed: None,
        }
    }
}

impl<E: Copy + PartialEq, S: Clone> Presses<E, S> {
    pub fn new() -> Presses<E, S> {
        Presses::default()
    }

    /// The primary button went down: `el` is the sending element at or around the target, and `send`
    /// what it sends.
    pub fn down(&mut self, el: Option<E>, send: Option<S>) {
        self.pressed = match el {
            Some(el) => Pressed::On { el, send },
            None => Pressed::Nothing,
        };
    }

    /// The press ends with no click.
    pub fn cancel(&mut self) {
        self.pressed = Pressed::No;
    }

    /// Called once the browser is done with a click: the control a label passed it to is clicked no more.
    pub fn settle(&mut self) {
        self.passed = None;
    }

    fn held(&mut self, el: Option<E>, send: Option<S>, count: u32) -> Option<S> {
        if count == 0 {
            return send;
        }
        match std::mem::replace(&mut self.pressed, Pressed::No) {
            Pressed::No => send,
            Pressed::Nothing => None,
            Pressed::On { el: began, send: sent } => (el == Some(began)).then_some(sent).flatten(),
        }
    }

    /// What a click sends, or `None`. A key's click and `el.click()` have no press (`count` 0), and
    /// neither has one a browser or a tool makes with none: each sends what the element sends now. A
    /// label's click that a sending element decides also decides for the click then made on the
    /// label's control (`target`); with a `bound` control, whose `change` says what happened, neither
    /// sends.
    pub fn click(
        &mut self,
        el: Option<E>,
        send: Option<S>,
        count: u32,
        target: Option<E>,
        passes: Option<Passes<E>>,
    ) -> Option<S> {
        if self.passed.is_some() && self.passed == target {
            self.passed = None;
            return None;
        }
        let sent = self.held(el, send, count);
        let Some(passes) = passes.filter(|_| el.is_some()) else {
            return sent;
        };
        self.passed = Some(passes.control);
        if passes.bound { None } else { sent }
    }
}
