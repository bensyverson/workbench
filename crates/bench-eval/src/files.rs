//! The value of each `file` declaration, built from what the checker read from the package's files
//! (`Checked::data_files`, `data_glob_files`): `[file.text]`, `[file.json]`, `[file.glob]`,
//! `[file.missing]`. A file is read once, in dependency order with the `let`s, so any function may read it.

use crate::interp::{Frame, Machine};
use crate::run_error;
use bench_check::{DeclInfo, DeclRef, TyId, TyKind};
use bench_rt::{Key, R, RunError, Val};
use bench_syntax::ast::{Decl, ExprId, ExprKind, PathStep};
use std::rc::Rc;
use wb_base::{OrderedMap, Value};

impl Machine<'_> {
    /// Gives the `file` declaration `d` its value; the build runs it in `Checked::const_order`, among
    /// the `let`s, so a field default may read either. A file the host did not serve, or that does
    /// not read as its type, stops the build.
    pub(crate) fn build_file(&mut self, d: DeclRef) -> Result<(), RunError> {
        let ck = self.ck;
        let f = ck.file(d.file);
        let Some(Decl::File { head, path, .. }) = f.parsed.file.decls.get(d.index as usize) else {
            return Ok(());
        };
        let Some(DeclInfo::Const { ty }) = ck.decl(d) else {
            return Ok(());
        };
        let fail = |message: String| RunError::DataFile {
            name: head.name.clone(),
            path: format!("{path} (declared in {})", f.path),
            message,
        };
        self.files_phase = true;
        let v = self.file_value(d, *ty, path);
        self.files_phase = false;
        let v = v.map_err(fail)?;
        self.consts.insert(d, v);
        Ok(())
    }

    fn file_value(&mut self, d: DeclRef, ty: TyId, path: &str) -> Result<Val, String> {
        let ck = self.ck;
        let json = path.ends_with(".json");
        if path.contains('*') {
            let Some(files) = ck.data_glob_files.get(&d) else {
                return Err(match ck.data_globs.get(&d) {
                    Some(_) => "the host listed the files but did not serve them all".to_string(),
                    None => "the host did not list the files this glob matches".to_string(),
                });
            };
            let TyKind::Map(_, vt, _) = ck.types.kind(ty).clone() else {
                return Err("a glob is not a map".to_string());
            };
            let mut m: OrderedMap<Key, Val> = OrderedMap::new();
            for (stem, value) in files.iter() {
                let v = if json {
                    self.read_json(vt, value)
                        .map_err(|e| format!("the match `{stem}`: {e}"))?
                } else {
                    text(value)?
                };
                m.insert(Key(Val::str(stem)), v);
            }
            return Ok(Val::Map(Rc::new(m)));
        }
        if ty == bench_check::ty::BYTES {
            return match ck.data_bytes.get(&d) {
                Some(b) => Ok(Val::bytes(b.clone())),
                None => Err("the host did not serve this file".to_string()),
            };
        }
        let Some(value) = ck.data_files.get(&d) else {
            return Err("the host did not serve this file".to_string());
        };
        if json { self.read_json(ty, value) } else { text(value) }
    }

    /// One JSON value as `ty`, a missing field's default run by this machine. A default that reads
    /// a constant is refused: the constants are built after the files.
    fn read_json(&mut self, ty: TyId, j: &Value) -> Result<Val, String> {
        let ck = self.ck;
        bench_rt::json::file_json_to_val(ck, ty, j, &mut |decl, e| {
            self.unready.set(false);
            let v = self.eval_default(decl, e).map_err(|f| format!("{:?}", run_error(f)))?;
            if self.unready.get() {
                return Err(
                    "it reads a constant that is not built yet (a dependency-order bug): write the field in the JSON"
                        .to_string(),
                );
            }
            Ok(v)
        })
    }
}

impl<'a> Machine<'a> {
    /// `<Name>(<text>)` of a data kind (`[dataname.from-text]`): the name the text spells, or `none`.
    /// A kind a Program declares is looked up among the names its Programs declared (`nametype.rs`).
    pub(crate) fn name_from_text(&mut self, fr: &mut Frame<'a>, id: ExprId) -> R {
        let span = fr.span(id);
        let ExprKind::Call { callee, args } = &fr.file.parsed.ast[id].kind else {
            return Err(self.internal(fr.fid, span));
        };
        let kind = match fr.info(*callee).map(|i| self.kind(i.ty)) {
            Some(TyKind::NameKind(k)) => *k,
            _ => return Err(self.internal(fr.fid, span)),
        };
        let names = self.ck.data_names.get(&kind);
        let Some(arg) = args.first() else {
            return Err(self.internal(fr.fid, span));
        };
        let text = self.eval(fr, arg.value)?;
        Ok(match &text {
            Val::Str(s)
                if names.map_or_else(|| self.declared_name(kind, s), |ns| ns.iter().any(|n| n == s.as_str())) =>
            {
                text.clone()
            }
            _ => Val::None,
        })
    }

    /// `<n>.entry` of a name `name` of the data kind `kind` (`[dataname.entry]`, `[settle.data-entry]`):
    /// the record of the file that holds the path's last field, or the string itself when the path
    /// ends in `[]`; for a glob kind, the matching file's value. The first holder in file order.
    pub(crate) fn name_entry(&self, kind: DeclRef, name: &str) -> Option<Val> {
        let ck = self.ck;
        let file = *ck.data_sources.get(&kind)?;
        let root = self.consts.get(&file)?;
        let Decl::Name { kind: nd, .. } = &ck.file(kind.file).parsed.file.decls[kind.index as usize] else {
            return None;
        };
        let steps = nd.from.as_ref().map_or(&[][..], |f| f.path.as_slice());
        match root {
            Val::Map(m) if steps.is_empty() => m.get(&Key(Val::str(name))).cloned(),
            _ => self.holder_of(root, steps, name, None),
        }
    }

    fn holder_of(&self, v: &Val, steps: &[PathStep], name: &str, holder: Option<&Val>) -> Option<Val> {
        let Some((step, rest)) = steps.split_first() else {
            return match v {
                Val::Str(s) if s.as_str() == name => Some(holder.unwrap_or(v).clone()),
                _ => None,
            };
        };
        match (step, v) {
            (PathStep::Each, Val::List(items)) => items.iter().find_map(|x| self.holder_of(x, rest, name, None)),
            (PathStep::Field(f), Val::Record(r)) => {
                let Some(DeclInfo::Record { fields }) = self.ck.decl(r.decl) else {
                    return None;
                };
                let i = fields.iter().position(|x| &x.name == f)?;
                self.holder_of(&r.field(self.ck, i), rest, name, Some(v))
            }
            _ => None,
        }
    }
}

fn text(v: &Value) -> Result<Val, String> {
    match v {
        Value::String(s) => Ok(Val::str(s)),
        _ => Err("the host's text is not text".to_string()),
    }
}
