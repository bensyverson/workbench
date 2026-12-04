// The file and its declarations, ported from parser-decl.js.

use crate::core::*;
use crate::lexer::{Kind, Val};
use crate::tree::{Node, V};

const STAGE2_WORDS: [&str; 4] = ["name", "builder", "language", "file"];
const DECL_STARTS: [&str; 9] = ["fn", "pub", "record", "enum", "union", "type", "let", "var", "use"];

struct Head {
    publ: bool,
    doc: Option<String>,
}

fn with_head(head: &Head, mut props: Props) -> Props {
    props.push(("pub", head.publ.into()));
    props.push(("doc", head.doc.clone().into()));
    props
}

enum Item {
    Use(Node),
    Decl(Node),
}

impl<'a> Parser<'a> {
    pub fn parse_file(&mut self) -> Node {
        let first = self.tok().clone();
        let mut edition = V::Null;
        if self.is_kw("bench") {
            self.next();
            let n = self.tok().clone();
            if n.kind == Kind::Int {
                self.next();
                let v = match n.value {
                    Val::Num(v) => v,
                    _ => 0.0,
                };
                edition = V::Num(v);
                if v != 1.0 {
                    self.error(EDITION, format!("Edition {} is not known.", n.text), "This parser reads `bench 1`.", n.start, n.end, None);
                }
            } else {
                self.error(EDITION, "The edition line needs a number.".into(), "The first line is `bench 1`.", first.start, n.start, None);
            }
            if first.line != 1 {
                self.error(EDITION, "`bench 1` must be the first line of the file.".into(), "Move the edition line to the top.", first.start, first.end, None);
            }
        } else {
            self.error(
                EDITION,
                "The first line of every file is `bench 1`.".into(),
                "Add `bench 1` as the first line.",
                first.start,
                first.end,
                Some(vec![(0, 0, "bench 1\n".to_string())]),
            );
        }
        let mut uses: Vec<Node> = Vec::new();
        let mut decls: Vec<Node> = Vec::new();
        while self.tok().kind != Kind::Eof {
            let before = self.i;
            let saved = self.save();
            let r = if self.is_kw("use") { self.parse_use().map(Item::Use) } else { self.parse_decl().map(Item::Decl) };
            match r {
                Ok(Item::Use(u)) => {
                    if !decls.is_empty() {
                        let (s, e) = (u.start, u.end);
                        self.error(USE_FIRST, "A `use` comes before every other declaration.".into(), "Move it up, right after `bench 1`.", s, e, None);
                    }
                    uses.push(u);
                }
                Ok(Item::Decl(d)) => decls.push(d),
                Err(Bail) => {
                    self.restore(saved);
                    self.recover(before);
                }
            }
        }
        let end = self.tokens[self.tokens.len() - 1].end;
        self.node("File", 0, end, vec![("edition", edition), ("uses", uses.into()), ("decls", decls.into())])
    }

    /// Skips to the next line that starts a declaration, past any braces.
    fn recover(&mut self, before: usize) {
        let mut depth: i32 = 0;
        for k in before..self.i {
            let t = &self.tokens[k];
            if t.kind == Kind::Punct && &*t.text == "{" {
                depth += 1;
            } else if t.kind == Kind::Punct && &*t.text == "}" {
                depth = (depth - 1).max(0);
            }
        }
        if self.i == before {
            self.next();
        }
        while self.tok().kind != Kind::Eof {
            let t = self.tok().clone();
            if depth <= 0 && t.nl && t.kind == Kind::Kw && DECL_STARTS.contains(&&*t.text) {
                return;
            }
            if t.kind == Kind::Punct && &*t.text == "{" {
                depth += 1;
            } else if t.kind == Kind::Punct && &*t.text == "}" {
                depth -= 1;
            }
            self.next();
        }
    }

    fn parse_use(&mut self) -> R<Node> {
        let start = self.next().start;
        let s = self.tok().clone();
        if s.kind != Kind::Str {
            return self.unexpected("a quoted file or package name, as `use \"geo.bench\" { f }`", None);
        }
        self.next();
        let parts = s.parts.clone().unwrap_or_default();
        if parts.iter().any(|x| x.is_expr) {
            return self.fail(UNEXPECTED, "A use path has no interpolation.".into(), "Write a plain string.", s.start, s.end);
        }
        let path: String = parts.iter().map(|x| x.value.as_str()).collect();
        let mut names: Option<Vec<V>> = None;
        if self.is_p("{") && !self.tok().nl {
            self.next();
            let mut list: Vec<V> = Vec::new();
            self.within(false, false, |p| {
                while !p.is_p("}") {
                    let n = p.expect_ident("a name")?;
                    let mut alias: Option<String> = None;
                    if p.is_kw("as") {
                        p.next();
                        alias = Some(p.expect_ident("a new name after `as`")?.text.to_string());
                    }
                    list.push(V::Obj(vec![("name", (&*n.text).into()), ("as", alias.into()), ("range", V::Range(n.start, p.last_end))]));
                    if p.is_p(",") {
                        p.next();
                    } else {
                        break;
                    }
                }
                Ok(())
            })?;
            self.expect_p("}")?;
            names = Some(list);
        }
        let is_file = path.ends_with(".bench");
        Ok(self.mk(
            "Use",
            start,
            vec![("path", path.into()), ("isFile", is_file.into()), ("names", names.map_or(V::Null, V::List))],
        ))
    }

    fn parse_decl(&mut self) -> R<Node> {
        let doc = self.tok().doc.as_ref().map(|d| d.to_string());
        let start = self.tok().start;
        let mut publ = false;
        if self.is_kw("pub") {
            self.next();
            publ = true;
        }
        let t = self.tok().clone();
        if t.kind == Kind::Ident && STAGE2_WORDS.contains(&&*t.text) {
            return self.fail(
                STAGE2,
                format!("`{}` declarations are module syntax, which is stage 2.", t.text),
                "Stage 1 parses the core language only (fn, record, enum, union, type, let).",
                t.start,
                t.end,
            );
        }
        const WHAT: &str = "a declaration (fn, record, enum, union, type or let)";
        if t.kind != Kind::Kw {
            return self.unexpected(WHAT, None);
        }
        let head = Head { publ, doc };
        match &*t.text {
            "fn" => self.parse_fn(start, &head),
            "record" => self.parse_record(start, &head),
            "enum" => self.parse_enum(start, &head),
            "union" => self.parse_union(start, &head),
            "type" => {
                self.next();
                let name = self.expect_ident("a type name")?.text.to_string();
                self.expect_p("=")?;
                let alias_of = self.parse_type()?;
                Ok(self.mk("AliasDecl", start, with_head(&head, vec![("name", name.into()), ("aliasOf", alias_of.into())])))
            }
            "let" => {
                self.next();
                let name = self.expect_ident("a constant name")?.text.to_string();
                let mut decl_type = None;
                if self.is_p(":") {
                    self.next();
                    decl_type = Some(self.parse_type()?);
                }
                self.expect_p("=")?;
                let value = self.parse_expr()?;
                Ok(self.mk("ConstDecl", start, with_head(&head, vec![("name", name.into()), ("declType", decl_type.into()), ("value", value.into())])))
            }
            "var" => self.fail(TOP_LEVEL_VAR, "There are no top-level `var`s.".into(), "Use `let NAME: T = value` for a constant, or pass state in as a parameter.", t.start, t.end),
            _ => self.unexpected(WHAT, None),
        }
    }

    /// A type followed by `in` is a module range, `f64 in a...b`.
    fn no_range(&mut self) -> R<()> {
        if self.is_kw("in") {
            let t = self.tok().clone();
            return self.fail(STAGE2, "A range on a field, `f64 in a...b`, is module syntax, which is stage 2.".into(), "Stage 1 parses the core language only.", t.start, t.end);
        }
        Ok(())
    }

    fn parse_fn(&mut self, start: usize, head: &Head) -> R<Node> {
        self.next();
        let name = self.expect_ident("a function name")?.text.to_string();
        let mut type_params: Vec<V> = Vec::new();
        if self.is_p("<") {
            self.next();
            while !self.is_p(">") {
                type_params.push(self.expect_ident("a type parameter name")?.text.to_string().into());
                if self.is_p(",") {
                    self.next();
                } else {
                    break;
                }
            }
            self.expect_p(">")?;
        }
        self.expect_p("(")?;
        let mut params: Vec<Node> = Vec::new();
        self.within(false, false, |p| {
            while !p.is_p(")") {
                let n = p.expect_ident("a parameter name")?;
                p.expect_p(":")?;
                let mut inout = false;
                if p.is_kw("inout") {
                    p.next();
                    inout = true;
                }
                let param_type = p.parse_type()?;
                p.no_range()?;
                let mut dflt = None;
                if p.is_p("=") {
                    p.next();
                    dflt = Some(p.parse_expr()?);
                }
                params.push(p.mk(
                    "Param",
                    n.start,
                    vec![("name", (&*n.text).into()), ("paramType", param_type.into()), ("inout", inout.into()), ("default", dflt.into())],
                ));
                if p.is_p(",") {
                    p.next();
                } else {
                    break;
                }
            }
            Ok(())
        })?;
        self.expect_p(")")?;
        let mut ret = None;
        if self.is_p("->") {
            self.next();
            ret = Some(self.parse_type()?);
        }
        let mut fails = V::Null;
        if self.is_kw("fails") {
            self.next();
            let error_type = if self.is_p("{") { None } else { Some(self.parse_type()?) };
            fails = V::Obj(vec![("errorType", error_type.into())]);
        }
        let body = self.parse_block()?;
        Ok(self.mk(
            "FnDecl",
            start,
            with_head(
                head,
                vec![
                    ("name", name.into()),
                    ("typeParams", V::List(type_params)),
                    ("params", params.into()),
                    ("ret", ret.into()),
                    ("fails", fails),
                    ("body", body.into()),
                ],
            ),
        ))
    }

    /// `name: Type [= default]`.
    fn parse_field(&mut self) -> R<Node> {
        let n = self.expect_name("a field name")?;
        self.expect_p(":")?;
        let field_type = self.parse_type()?;
        self.no_range()?;
        let mut dflt = None;
        if self.is_p("=") {
            self.next();
            dflt = Some(self.parse_expr()?);
        }
        Ok(self.mk("Field", n.start, vec![("name", (&*n.text).into()), ("fieldType", field_type.into()), ("default", dflt.into())]))
    }

    /// Items up to the closing `}` or `)`, separated by commas.
    fn list<T>(&mut self, close: &str, mut item: impl FnMut(&mut Self) -> R<T>) -> R<Vec<T>> {
        let mut out = Vec::new();
        self.within(false, false, |p| {
            while !p.is_p(close) {
                out.push(item(p)?);
                if p.is_p(",") {
                    p.next();
                } else {
                    break;
                }
            }
            Ok(())
        })?;
        self.expect_p(close)?;
        Ok(out)
    }

    fn parse_record(&mut self, start: usize, head: &Head) -> R<Node> {
        self.next();
        let name = self.expect_ident("a record name")?.text.to_string();
        self.expect_p("{")?;
        let fields = self.list("}", |p| p.parse_field())?;
        Ok(self.mk("RecordDecl", start, with_head(head, vec![("name", name.into()), ("fields", fields.into())])))
    }

    fn parse_enum(&mut self, start: usize, head: &Head) -> R<Node> {
        self.next();
        let name = self.expect_ident("an enum name")?.text.to_string();
        self.expect_p("{")?;
        let members = self.list("}", |p| {
            let m = p.expect_name("a member name")?;
            Ok(p.mk("EnumMember", m.start, vec![("name", (&*m.text).into())]))
        })?;
        Ok(self.mk("EnumDecl", start, with_head(head, vec![("name", name.into()), ("members", members.into())])))
    }

    fn parse_union(&mut self, start: usize, head: &Head) -> R<Node> {
        self.next();
        let name = self.expect_ident("a union name")?.text.to_string();
        self.expect_p("{")?;
        let cases = self.list("}", |p| {
            let c = p.expect_name("a case name")?;
            let mut fields: Vec<Node> = Vec::new();
            if p.is_p("(") {
                p.next();
                fields = p.list(")", |q| q.parse_field())?;
            }
            Ok(p.mk("UnionCase", c.start, vec![("name", (&*c.text).into()), ("fields", fields.into())]))
        })?;
        Ok(self.mk("UnionDecl", start, with_head(head, vec![("name", name.into()), ("cases", cases.into())])))
    }
}
