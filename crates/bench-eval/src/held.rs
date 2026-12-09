//! A Program that holds its checked program (issue `AwBTjS`). A `Program<'a>` borrows its
//! `Checked`, so a host that rebuilds from text kept every `Checked` it made for as long as it
//! lived. A `HeldProgram` owns its `Checked` (or borrows it, for a host that already holds it), and
//! keeps the machine with the `Checked` taken off between calls: each `with` lends the machine a
//! borrow of the `Checked` for one call. Dropping the last holder frees the `Checked`. No `unsafe`.

use crate::interp::Loose;
use crate::{Budget, Program, RunError, Val};
use bench_check::{Checked, DeclRef};
use std::cell::RefCell;
use std::ops::Deref;
use std::rc::Rc;

/// A checked program, borrowed for `'a` or shared by count. Cheap to clone.
#[derive(Clone)]
pub enum CheckedRef<'a> {
    Borrowed(&'a Checked),
    Shared(Rc<Checked>),
}

impl CheckedRef<'_> {
    /// Whether both are the one `Checked`.
    pub fn same(&self, other: &CheckedRef<'_>) -> bool {
        std::ptr::eq::<Checked>(&**self, &**other)
    }
}

impl Deref for CheckedRef<'_> {
    type Target = Checked;
    fn deref(&self) -> &Checked {
        match self {
            CheckedRef::Borrowed(ck) => ck,
            CheckedRef::Shared(ck) => ck,
        }
    }
}

impl<'a> From<&'a Checked> for CheckedRef<'a> {
    fn from(ck: &'a Checked) -> CheckedRef<'a> {
        CheckedRef::Borrowed(ck)
    }
}

impl From<Rc<Checked>> for CheckedRef<'_> {
    fn from(ck: Rc<Checked>) -> Self {
        CheckedRef::Shared(ck)
    }
}

impl From<Checked> for CheckedRef<'_> {
    fn from(ck: Checked) -> Self {
        CheckedRef::Shared(Rc::new(ck))
    }
}

/// A program's state with its `Checked` taken off.
pub(crate) struct LooseProgram {
    m: Loose,
    declared: Option<usize>,
    budget: Budget,
    programs: Vec<(String, DeclRef)>,
}

impl<'a> Program<'a> {
    pub(crate) fn detach(self) -> LooseProgram {
        LooseProgram {
            m: self.m.detach(),
            declared: self.declared,
            budget: self.budget,
            programs: self.programs,
        }
    }
}

impl LooseProgram {
    fn attach(self, ck: &Checked) -> Program<'_> {
        Program {
            m: self.m.attach(ck),
            declared: self.declared,
            budget: self.budget,
            programs: self.programs,
        }
    }
}

/// A Program with the `Checked` it was built from: what a host keeps when it must be able to drop
/// the `Checked` with the Program.
pub struct HeldProgram<'a> {
    ck: CheckedRef<'a>,
    loose: RefCell<Option<LooseProgram>>,
}

impl<'a> HeldProgram<'a> {
    /// Builds with `make` on `ck` and holds the result, with what else `make` gives (which cannot
    /// borrow the `Checked`). `make` is any of `Program`'s constructors.
    pub fn hold<X, E>(
        ck: impl Into<CheckedRef<'a>>,
        make: impl for<'l> FnOnce(&'l Checked) -> Result<(Program<'l>, X), E>,
    ) -> Result<(HeldProgram<'a>, X), E> {
        let ck = ck.into();
        let (program, x) = make(&ck)?;
        let loose = program.detach();
        Ok((
            HeldProgram {
                ck,
                loose: RefCell::new(Some(loose)),
            },
            x,
        ))
    }

    /// `Program::new`, held.
    pub fn new(ck: impl Into<CheckedRef<'a>>, budget: Budget) -> Result<HeldProgram<'a>, RunError> {
        HeldProgram::hold(ck, |ck| Program::new(ck, budget).map(|p| (p, ()))).map(|(p, ())| p)
    }

    /// `Program::new_with_params`, held: each param in `params` (a `let` holding a `ParamF64` or
    /// `ParamInt`) takes the number given as the constants computed from it are built.
    pub fn with_params(
        ck: impl Into<CheckedRef<'a>>,
        budget: Budget,
        params: &[(DeclRef, Val)],
    ) -> Result<HeldProgram<'a>, RunError> {
        HeldProgram::hold(ck, |ck| Program::new_with_params(ck, budget, params).map(|p| (p, ()))).map(|(p, ())| p)
    }

    /// The checked program it runs.
    pub fn checked(&self) -> &CheckedRef<'a> {
        &self.ck
    }

    /// Runs `f` on the program. Not reentrant: `f` may not use this `HeldProgram` again (it
    /// panics). A panic in `f` loses the program, and every later call panics.
    pub fn with<R>(&self, f: impl for<'l> FnOnce(&mut Program<'l>) -> R) -> R {
        let mut slot = self
            .loose
            .try_borrow_mut()
            .expect("a HeldProgram is used again inside its own `with`");
        let loose = slot.take().expect("a HeldProgram lost its program to a panic");
        let mut program = loose.attach(&self.ck);
        let r = f(&mut program);
        *slot = Some(program.detach());
        r
    }
}
