//! The tagged leaves of a port's type (`[frame.ports]`): where a number is measured in a frame. The
//! checker erases a tag from the type (`[frame.erased]`) and keeps it beside the syntax node of the type
//! as written, so the walk goes through the type and its syntax together.

use bench_check::{Checked, DeclInfo, DeclRef, FileId, FrameTag, TyId, TyKind};
use bench_syntax::ast::{Decl, TypeId, TypeKind};

/// A number at a field path (`at.x`, `[]` for a list's items; empty for the port's whole value), with
/// the frame tag the package wrote on it, if any.
#[derive(Clone, Debug)]
pub struct Leaf {
    pub path: String,
    pub tag: Option<FrameTag>,
    /// An `f64`, `vec2` or `vec3`: what a tag may stand on, so an untagged one against a tagged one is S252.
    pub number: bool,
}

pub fn leaves(ck: &Checked, ty: TyId, file: FileId, node: Option<TypeId>) -> Vec<Leaf> {
    let mut out = Vec::new();
    Walk {
        ck,
        seen: Vec::new(),
        out: &mut out,
    }
    .go(ty, file, node, "", 0);
    out
}

struct Walk<'a> {
    ck: &'a Checked,
    seen: Vec<DeclRef>,
    out: &'a mut Vec<Leaf>,
}

fn join(path: &str, name: &str) -> String {
    if path.is_empty() {
        name.to_string()
    } else {
        format!("{path}.{name}")
    }
}

impl Walk<'_> {
    /// The alias a `Named` type node names, found in its file or any other (a package's own or an import).
    fn alias_of(&self, file: FileId, node: TypeId) -> Option<(FileId, TypeId)> {
        let TypeKind::Named { name, .. } = &self.ck.file(file).parsed.ast[node].kind else {
            return None;
        };
        let find = |f: FileId| {
            self.ck.file(f).parsed.file.decls.iter().find_map(|d| match d {
                Decl::Alias { head, alias_of } if &head.name == name => Some((f, *alias_of)),
                _ => None,
            })
        };
        find(file).or_else(|| (0..self.ck.files.len()).filter_map(|i| find(FileId(i as u32))).next())
    }

    fn go(&mut self, ty: TyId, file: FileId, node: Option<TypeId>, path: &str, depth: usize) {
        if depth > 32 {
            return;
        }
        let ck = self.ck;
        if let Some(n) = node
            && let Some(tag) = ck.file(file).tag(n)
        {
            self.out.push(Leaf {
                path: path.to_string(),
                tag: Some(tag),
                number: true,
            });
            return;
        }
        let kind_of = |n: Option<TypeId>| n.map(|n| ck.file(file).parsed.ast[n].kind.clone());
        let nk = kind_of(node);
        match ck.types.kind(ty) {
            TyKind::Optional(inner) => {
                let n = match nk {
                    Some(TypeKind::Optional(t)) => Some(t),
                    _ => None,
                };
                self.go(*inner, file, n, path, depth + 1);
            }
            TyKind::Range { base, .. } => {
                let n = match nk {
                    Some(TypeKind::Ranged { base, .. }) => Some(base),
                    _ => None,
                };
                self.go(*base, file, n, path, depth + 1);
            }
            TyKind::List { elem, .. } => {
                let n = match nk {
                    Some(TypeKind::List { elem, .. }) => Some(elem),
                    _ => None,
                };
                self.go(*elem, file, n, &join(path, "[]"), depth + 1);
            }
            TyKind::Tuple(xs) => {
                let items = match nk {
                    Some(TypeKind::Tuple(items)) => items,
                    _ => Vec::new(),
                };
                for (i, x) in xs.iter().enumerate() {
                    self.go(
                        *x,
                        file,
                        items.get(i).copied(),
                        &join(path, &format!("[{i}]")),
                        depth + 1,
                    );
                }
            }
            TyKind::Record(d) => {
                if self.seen.contains(d) {
                    return;
                }
                self.seen.push(*d);
                if let (Some(DeclInfo::Record { fields: sigs }), Some(Decl::Record { fields, .. })) =
                    (ck.decl(*d), ck.file(d.file).parsed.file.decls.get(d.index as usize))
                {
                    for (s, f) in sigs.iter().zip(fields) {
                        self.go(s.ty, d.file, Some(f.field_type), &join(path, &s.name), depth + 1);
                    }
                }
                self.seen.pop();
            }
            TyKind::Union(d) => {
                if self.seen.contains(d) {
                    return;
                }
                self.seen.push(*d);
                if let (Some(DeclInfo::Union { cases: sigs }), Some(Decl::Union { cases, .. })) =
                    (ck.decl(*d), ck.file(d.file).parsed.file.decls.get(d.index as usize))
                {
                    for (s, c) in sigs.iter().zip(cases) {
                        for (fs, f) in s.fields.iter().zip(&c.fields) {
                            self.go(
                                fs.ty,
                                d.file,
                                Some(f.field_type),
                                &join(&join(path, &s.name), &fs.name),
                                depth + 1,
                            );
                        }
                    }
                }
                self.seen.pop();
            }
            _ => {
                if let Some(n) = node
                    && let Some((f, alias)) = self.alias_of(file, n)
                {
                    self.go(ty, f, Some(alias), path, depth + 1);
                    return;
                }
                let shown = ck.types.show(ty);
                self.out.push(Leaf {
                    path: path.to_string(),
                    tag: None,
                    number: matches!(shown.as_str(), "f64" | "vec2" | "vec3"),
                });
            }
        }
    }
}
