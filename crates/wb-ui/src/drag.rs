//! A render view's record drag (`[drag.record]`, `[drag.over]`, `[drag.point]`, `[drag.skip]`;
//! The retired JS view module's drag.js): what a handle sends and where its record comes from, with no DOM. A drag names
//! a `record` Control and a record; the kit fills the record's phase field, its point field and the
//! slot a target under the pointer fits, all by type (`drag_schema`). The thin layer sends the node
//! ids painted under the pointer, in the browser's `elementsFromPoint` order (a browser fact, in the
//! value of a pointer event), and the search for the target is made here against the tree the core
//! holds. [`crate::dragger`] is a drag's life, [`crate::check_drag`] its render check.

use crate::controls::{Field, N012, Record, Refusal};
use crate::controls_read::field_of;
use crate::dom::DomNode;
use crate::drag_schema::{DragSchema, Role, Shape};
use crate::node::Extent;
use crate::play::Phase;
use crate::view::View;
use bench_check::{Checked, DeclInfo, FieldSig};
use bench_rt::{Rec, Val, val_eq};

pub use crate::release::DRAG_SLOP;

/// What the phase field is told (`DragPhase`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragPhase {
    /// At each change of the record, at most once a frame.
    Preview,
    /// At the release.
    Commit,
    /// On leaving every target.
    Outside,
    /// After a preview that will have no commit.
    Cancel,
}

impl DragPhase {
    pub const ALL: [DragPhase; 4] = [
        DragPhase::Preview,
        DragPhase::Commit,
        DragPhase::Outside,
        DragPhase::Cancel,
    ];

    /// The member of `DragPhase` the field is given.
    pub fn name(self) -> &'static str {
        match self {
            DragPhase::Preview => "preview",
            DragPhase::Commit => "commit",
            DragPhase::Outside => "outside",
            DragPhase::Cancel => "cancel",
        }
    }

    /// How the Control is played: a preview or `outside` is still in flight, a commit or a `cancel`
    /// is the drag's last send.
    pub fn play(self) -> Phase {
        match self {
            DragPhase::Preview | DragPhase::Outside => Phase::Preview,
            DragPhase::Commit | DragPhase::Cancel => Phase::Commit,
        }
    }
}

/// The value of an `over`, as a field a record holds, and its shape.
#[derive(Clone, Debug, PartialEq)]
pub struct OverValue {
    pub shape: Shape,
    pub field: Field,
}

fn fields_of<'a>(ck: &'a Checked, rec: &'a Rec) -> Option<&'a [FieldSig]> {
    match ck.decl(rec.decl)? {
        DeclInfo::Record { fields } => Some(fields),
        _ => None,
    }
}

fn named<'v>(ck: &Checked, v: &'v Val, name: &str) -> Option<&'v Val> {
    let Val::Record(rec) = v else { return None };
    let at = fields_of(ck, rec)?.iter().position(|f| f.name == name)?;
    rec.fields.get(at)
}

impl OverValue {
    /// Reads the value an `over: over(<value>)` made. A value no record field holds is `None`: it
    /// fits no drag.
    pub fn read(ck: &Checked, over: &Val) -> Option<OverValue> {
        let v = named(ck, over, "value")?;
        Some(OverValue {
            shape: Shape::of_val(v)?,
            field: field_of(ck, v)?,
        })
    }
}

/// One handle's drag: the Control, the record its author wrote, the record's type and where its point starts.
#[derive(Clone, Debug)]
pub struct DragSpec {
    pub control: String,
    /// The record as written: the fields the author gave, in the order the type declares them.
    pub literal: Record,
    pub schema: DragSchema,
    /// Where the point starts: the handle's `from`, else its `at` (`[drag.point]`).
    pub start: Option<[f64; 2]>,
    /// The `Drag` value, the thing's identity: a drag with an equal one is the dragged thing.
    val: Val,
}

fn unreadable(why: &str) -> Refusal {
    Refusal {
        code: N012,
        message: format!(
            "a drag's payload is no well-typed record ({why}), so nothing is sent and the run is unchanged"
        ),
    }
}

impl DragSpec {
    /// Reads a `drag: drag(<input>, <record>)` value. A payload that is no record of a declared type
    /// (a view can build a `Drag` by hand) is N012, never trusted.
    pub fn read(ck: &Checked, drag: &Val, start: Option<[f64; 2]>) -> Result<DragSpec, Refusal> {
        let Some(Val::Str(control)) = named(ck, drag, "control") else {
            return Err(unreadable("its control is no name"));
        };
        let Some(Val::Record(r)) = named(ck, drag, "record") else {
            return Err(unreadable("its record is no record"));
        };
        let schema = DragSchema::of_decl(ck, r.decl).ok_or_else(|| unreadable("its record's type is no record"))?;
        let mut literal = Record::new();
        for (sig, val) in fields_of(ck, r).unwrap_or(&[]).iter().zip(&r.fields) {
            if matches!(val, Val::None) {
                continue;
            }
            let f =
                field_of(ck, val).ok_or_else(|| unreadable(&format!("its field `{}` is {}", sig.name, val.show())))?;
            literal.set(&sig.name, f);
        }
        Ok(DragSpec {
            control: (**control).clone(),
            literal,
            schema,
            start,
            val: drag.clone(),
        })
    }

    /// Whether `drag` is the value of this drag's own handle: the same Control and the same record.
    /// So a copy of the handle is the dragged thing as well, whatever else it says.
    pub fn is_dragged(&self, drag: &Val) -> bool {
        val_eq(&self.val, drag)
    }

    /// Whether a target of this shape fits: the record has one optional field of its type.
    pub fn fits(&self, over: &OverValue) -> bool {
        self.schema.slot_for(over.shape).is_some()
    }

    /// Whether the drag sends only over a target: released over none, it cancels (`[drag.over]`).
    pub fn needs_target(&self) -> bool {
        self.schema.has_slots()
    }

    /// The record sent: the author's, the target in the slot its shape fits, the point and the phase.
    /// Fields are in the order the type declares them, so equal records are equal values.
    pub fn record(&self, over: Option<&OverValue>, point: Option<[f64; 2]>, phase: DragPhase) -> Record {
        let slot = over.and_then(|o| self.schema.slot_for(o.shape).map(|n| (n, &o.field)));
        let mut out = Record::new();
        for f in &self.schema.fields {
            let given = match f.role {
                Role::Phase => Some(Field::Member(phase.name().into())),
                Role::Point => point.map(|p| Field::Vec(p.to_vec())),
                Role::Slot(_) => slot.filter(|(n, _)| *n == f.name).map(|(_, v)| v.clone()),
                Role::Plain => None,
            };
            if let Some(v) = given.or_else(|| self.literal.get(&f.name).cloned()) {
                out.set(&f.name, v);
            }
        }
        out
    }

    /// The same record as sent, with its phase field told `phase` instead (the `outside` and `cancel`
    /// that follow a preview carry the last record sent).
    pub fn rephased(&self, record: &Record, phase: DragPhase) -> Record {
        let mut out = record.clone();
        if let Some(name) = self.schema.phase() {
            out.set(name, Field::Member(phase.name().into()));
        }
        out
    }
}

/// The frame point a drag sends: the pointer's, or with a `start` that point moved as far as the
/// pointer has traveled since the press (`from` is the pointer then, `to` now), so what is dragged
/// does not jump to the pointer. Held inside the frame.
pub fn framed_point(start: Option<[f64; 2]>, from: [f64; 2], to: [f64; 2], extent: &Extent) -> [f64; 2] {
    let one = |i: usize| {
        let x = start.map_or(to[i], |s| s[i] + (to[i] - from[i]));
        let (lo, hi) = (extent.min[i].min(extent.max[i]), extent.min[i].max(extent.max[i]));
        x.max(lo).min(hi)
    };
    [one(0), one(1)]
}

/// The target a pointer is over.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    /// The node whose `over` it is.
    pub node: u32,
    pub over: OverValue,
}

/// The target under the pointer: of what is painted there, top first (`hits`, from the page), the first
/// node with a fitting `over` at or around each, alone. A hit on or inside the dragged thing is not looked
/// under, so a preview that moves it under the pointer hides no target (`[drag.skip]`); a node the view
/// does not hold is no hit.
pub fn target_under(ck: &Checked, view: &View, hits: &[u32], drag: &DragSpec) -> Option<Target> {
    for &hit in hits {
        let chain = view.chain(hit);
        if chain.iter().any(|n| is_dragged(n, drag)) {
            continue;
        }
        for n in chain {
            let over = n
                .gestures
                .as_ref()
                .and_then(|g| g.over.as_ref())
                .and_then(|v| OverValue::read(ck, v));
            if let Some(over) = over.filter(|o| drag.fits(o)) {
                return Some(Target { node: n.id, over });
            }
        }
    }
    None
}

fn is_dragged(n: &DomNode, drag: &DragSpec) -> bool {
    n.gestures
        .as_ref()
        .and_then(|g| g.drag.as_ref())
        .is_some_and(|v| drag.is_dragged(v))
}

/// Every target of the view a drag can find: the ones not on or inside the dragged thing, which is what
/// `target_under` can reach with no layout. A lifted element is inside what it was written in
/// (`[land.at]`), so a label of the handle is skipped with it.
pub fn overs_for(ck: &Checked, view: &View, drag: &DragSpec) -> Vec<OverValue> {
    fn walk(ck: &Checked, view: &View, n: &DomNode, drag: &DragSpec, out: &mut Vec<OverValue>) {
        // a kit-made holder stands for the element it holds, which is listed on its own
        let skipped = n.holds.is_some() || view.chain(n.id).iter().any(|x| is_dragged(x, drag));
        if !skipped && let Some(o) = n.gestures.as_ref().and_then(|g| g.over.as_ref()) {
            out.extend(OverValue::read(ck, o));
        }
        for k in &n.kids {
            walk(ck, view, k, drag, out);
        }
    }
    let mut out = Vec::new();
    if let Some(root) = view.dom() {
        walk(ck, view, root, drag, &mut out);
    }
    out
}
