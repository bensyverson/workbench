//! The file and its declarations.

use crate::ast::UI_ENTRY_WORDS;
use crate::ast::*;
use crate::codes::*;
use crate::core::*;
use crate::lexer::{Kind, Val};
use wb_base::{Edit, Span};

const MODULE_WORDS: [&str; 6] = ["name", "builder", "language", "file", "frame", "ui"];
const DECL_STARTS: [&str; 9] = ["fn", "pub", "record", "enum", "union", "type", "let", "var", "use"];

/// What a declaration has before its keyword; its name and span come once it is parsed.
struct Prefix {
    start: usize,
    public: bool,
    export: bool,
    doc: Option<String>,
}

impl Prefix {
    fn head(&self, p: &Parser, name: String) -> Head {
        Head {
            span: p.span_from(self.start),
            name,
            public: self.public,
            export: self.export,
            doc: self.doc.clone(),
        }
    }
}

enum Item {
    Use(Use),
    Decl(Decl),
}

impl Parser<'_> {
    pub fn parse_file(&mut self) -> File {
        let first = self.tok().clone();
        let mut edition = None;
        if self.is_kw("bench") {
            self.next();
            let n = self.tok().clone();
            if n.kind == Kind::Int {
                self.next();
                let v = if let Val::Num(v) = n.value { v } else { 0.0 };
                edition = Some(v);
                if v != 1.0 {
                    self.error(
                        EDITION,
                        format!("Edition {} is not known.", n.text),
                        "This parser reads `bench 1`.",
                        n.start,
                        n.end,
                        Vec::new(),
                    );
                }
            } else {
                self.error(
                    EDITION,
                    "The edition line needs a number.".into(),
                    "The first line is `bench 1`.",
                    first.start,
                    n.start,
                    Vec::new(),
                );
            }
            if self.src.as_bytes()[..first.start].contains(&b'\n') {
                self.error(
                    EDITION,
                    "`bench 1` must be the first line of the file.".into(),
                    "Move the edition line to the top.",
                    first.start,
                    first.end,
                    Vec::new(),
                );
            }
        } else {
            self.error(
                EDITION,
                "The first line of every file is `bench 1`.".into(),
                "Add `bench 1` as the first line.",
                first.start,
                first.end,
                vec![Edit {
                    range: Span::new(0, 0),
                    text: "bench 1\n".to_string(),
                }],
            );
        }
        let mut uses: Vec<Use> = Vec::new();
        let mut decls: Vec<Decl> = Vec::new();
        while self.tok().kind != Kind::Eof {
            let before = self.i;
            let saved = self.save();
            let r = if self.is_kw("use") {
                self.parse_use().map(Item::Use)
            } else {
                self.parse_decl().map(Item::Decl)
            };
            match r {
                Ok(Item::Use(u)) => {
                    if !decls.is_empty() {
                        self.error(
                            USE_FIRST,
                            "A `use` comes before every other declaration.".into(),
                            "Move it up, right after `bench 1`.",
                            u.span.start,
                            u.span.end,
                            Vec::new(),
                        );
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
        let end = self.tokens.last().map_or(0, |t| t.end);
        File {
            span: Span::new(0, end),
            edition,
            uses,
            decls,
        }
    }

    /// Skips to the next line that starts a declaration, past any braces.
    fn recover(&mut self, before: usize) {
        let mut depth = self.brace_depth(before);
        if self.i == before {
            self.next();
        }
        while self.tok().kind != Kind::Eof {
            let t = self.tok().clone();
            let module_word = t.kind == Kind::Ident
                && ((MODULE_WORDS.contains(&t.text) && self.peek(1).kind == Kind::Ident && !self.peek(1).nl)
                    || (t.text == "export" && self.starts_decl_at(1)));
            if depth <= 0 && t.nl && ((t.kind == Kind::Kw && DECL_STARTS.contains(&t.text)) || module_word) {
                return;
            }
            if t.kind == Kind::Punct && t.text == "{" {
                depth += 1;
            } else if t.kind == Kind::Punct && t.text == "}" {
                depth -= 1;
            }
            self.next();
        }
    }

    fn parse_use(&mut self) -> R<Use> {
        let start = self.next().start;
        let s = self.tok().clone();
        let path_span = Span::new(s.start, s.end);
        let (path, bare) = if s.kind == Kind::Ident {
            self.next();
            if self.is_p(".") && !self.tok().nl {
                return self.fail(
                    UNEXPECTED,
                    format!("A file in `use` is a quoted path, but `{}.` is not quoted.", s.text),
                    "Quote the file's path, as `use \"geo.bench\" { f }`; a package is named bare, as `use geo { f }`.",
                    s.start,
                    self.last_end,
                );
            }
            (s.text.to_string(), true)
        } else if s.kind == Kind::Str {
            self.next();
            let parts = s.parts.clone().unwrap_or_default();
            if parts.iter().any(|x| x.is_expr) {
                return self.fail(
                    UNEXPECTED,
                    "A use path has no interpolation.".into(),
                    "Write a plain string.",
                    s.start,
                    s.end,
                );
            }
            (parts.iter().map(|x| x.value.as_str()).collect(), false)
        } else {
            return self.unexpected(
                "a package name or a quoted file path, as `use geo { f }` or `use \"geo.bench\" { f }`",
                None,
            );
        };
        let mut names: Option<Vec<UseName>> = None;
        if self.is_p("{") && !self.tok().nl {
            self.next();
            let mut list: Vec<UseName> = Vec::new();
            self.within(false, false, |p| {
                while !p.is_p("}") {
                    let n = p.expect_ident("a name")?;
                    let mut alias: Option<String> = None;
                    if p.is_kw("as") {
                        p.next();
                        alias = Some(p.expect_ident("a new name after `as`")?.text.to_string());
                    }
                    list.push(UseName {
                        span: p.span_from(n.start),
                        name: n.text.to_string(),
                        alias,
                    });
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
        Ok(Use {
            span: self.span_from(start),
            path,
            is_file,
            bare,
            path_span,
            names,
        })
    }

    fn parse_decl(&mut self) -> R<Decl> {
        let doc = self.tok().doc.as_ref().map(|d| d.to_string());
        let start = self.tok().start;
        let mut public = false;
        let mut export = false;
        if self.is_kw("pub") {
            self.next();
            public = true;
        } else if self.tok().kind == Kind::Ident && self.tok().text == "export" && self.starts_decl_at(1) {
            self.next();
            public = true;
            export = true;
        }
        let t = self.tok().clone();
        const WHAT: &str = "a declaration (fn, record, enum, union, type or let)";
        let prefix = Prefix {
            start,
            public,
            export,
            doc,
        };
        if t.kind == Kind::Ident && MODULE_WORDS.contains(&t.text) {
            return match t.text {
                "name" => self.parse_name_decl(&prefix),
                "builder" => self.parse_builder(&prefix),
                "file" => self.parse_file_decl(&prefix),
                "frame" => self.parse_frame_decl(&prefix),
                "ui" => self.parse_ui(&prefix),
                _ => self.parse_language(&prefix),
            };
        }
        if t.kind != Kind::Kw {
            return self.unexpected(WHAT, None);
        }
        match t.text {
            "fn" => self.parse_fn(&prefix),
            "record" => {
                self.next();
                let name = self.expect_ident("a record name")?.text.to_string();
                let type_params = self.type_params()?;
                self.expect_p("{")?;
                let fields = self.list("}", |p| p.parse_field())?;
                Ok(Decl::Record {
                    head: prefix.head(self, name),
                    type_params,
                    fields,
                })
            }
            "enum" => {
                self.next();
                let name = self.expect_ident("an enum name")?.text.to_string();
                self.expect_p("{")?;
                let members = self.list("}", |p| {
                    let doc = p.tok().doc.as_ref().map(|d| d.to_string());
                    let m = p.expect_name("a member name")?;
                    Ok(EnumMember {
                        span: p.span_from(m.start),
                        name: m.text.to_string(),
                        doc,
                    })
                })?;
                Ok(Decl::Enum {
                    head: prefix.head(self, name),
                    members,
                })
            }
            "union" => self.parse_union(&prefix),
            "type" => {
                self.next();
                let name = self.expect_ident("a type name")?.text.to_string();
                self.expect_p("=")?;
                let alias_of = self.parse_type()?;
                Ok(Decl::Alias {
                    head: prefix.head(self, name),
                    alias_of,
                })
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
                Ok(Decl::Const {
                    head: prefix.head(self, name),
                    decl_type,
                    value,
                })
            }
            "var" => self.fail(
                TOP_LEVEL_VAR,
                "There are no top-level `var`s.".into(),
                "Use `let NAME: T = value` for a constant, or pass state in as a parameter.",
                t.start,
                t.end,
            ),
            _ => self.unexpected(WHAT, None),
        }
    }

    /// Whether a declaration word is `k` tokens ahead, on the same line (what `export` may precede).
    fn starts_decl_at(&self, k: usize) -> bool {
        let t = self.peek(k);
        !t.nl
            && ((t.kind == Kind::Kw && DECL_STARTS.contains(&t.text) && t.text != "use")
                || (t.kind == Kind::Ident && MODULE_WORDS.contains(&t.text)))
    }

    /// `name <Name>[<<T> in <T1>, <T2>>] [shared] [from <file>[.<path>]]`.
    fn parse_name_decl(&mut self, prefix: &Prefix) -> R<Decl> {
        self.next();
        let name = self
            .expect_ident("a name for the kind of name, as `name Op`")?
            .text
            .to_string();
        let (mut binder, mut listed) = (None, Vec::new());
        if self.is_p("<") && !self.tok().nl {
            self.next();
            binder = Some(
                self.expect_ident("the type variable, as `name Col<T in f64, String>`")?
                    .text
                    .to_string(),
            );
            if !self.is_kw("in") {
                return self.unexpected("`in` and the listed types, as `name Col<T in f64, String>`", None);
            }
            self.next();
            loop {
                listed.push(self.parse_type()?);
                if self.is_p(",") {
                    self.next();
                } else {
                    break;
                }
            }
            self.expect_close_angle()?;
        }
        let mut shared = false;
        let t = self.tok().clone();
        if t.kind == Kind::Ident && t.text == "shared" && !t.nl {
            self.next();
            shared = true;
        }
        let mut from = None;
        let t = self.tok().clone();
        if t.kind == Kind::Ident && t.text == "from" && !t.nl {
            self.next();
            let c = self.expect_ident("a file constant after `from`")?;
            let mut path = Vec::new();
            loop {
                if self.is_p(".") && !self.tok().nl && self.peek(1).kind == Kind::Ident {
                    self.next();
                    path.push(PathStep::Field(self.next().text.to_string()));
                } else if self.is_p("[") && self.is_p_at("]", 1) && !self.tok().nl {
                    self.next();
                    self.next();
                    path.push(PathStep::Each);
                } else {
                    break;
                }
            }
            from = Some(DataSource {
                span: self.span_from(c.start),
                constant: c.text.to_string(),
                path,
            });
        }
        Ok(Decl::Name {
            head: prefix.head(self, name),
            kind: NameDecl {
                binder,
                listed,
                shared,
                from,
            },
        })
    }

    fn parse_builder(&mut self, prefix: &Prefix) -> R<Decl> {
        self.next();
        let name = self.expect_ident("a builder name")?.text.to_string();
        self.expect_p("{")?;
        let fields = self.list_with("}", true, |p| p.parse_field())?;
        Ok(Decl::Builder {
            head: prefix.head(self, name),
            fields,
        })
    }

    /// `frame <F>: <dims>` or `frame <F>: unit [in <G>(scale: <n>)]` (`[frame.decl]`, `[frame.unit]`).
    fn parse_frame_decl(&mut self, prefix: &Prefix) -> R<Decl> {
        self.next();
        let name = self.expect_ident("a frame name, as `frame World: 2`")?.text.to_string();
        self.expect_p(":")?;
        let t = self.tok().clone();
        let kind = if t.kind == Kind::Int {
            self.next();
            let dims = if let Val::Num(n) = t.value { n } else { 0.0 };
            let mut unit = None;
            if self.is_kw("in") && !self.tok().nl {
                self.next();
                let first = self.expect_ident("the unit the axes are measured in, as `frame Plan: 2 in mm`")?;
                let (mut name, mut qualifier) = (first.text.to_string(), None);
                let (start, mut end) = (first.start, first.end);
                if self.is_p(".") {
                    self.next();
                    let second = self.expect_ident("a unit name after the `.`")?;
                    qualifier = Some(std::mem::replace(&mut name, second.text.to_string()));
                    end = second.end;
                }
                unit = Some(FrameUnit {
                    name,
                    qualifier,
                    span: Span::new(start, end),
                });
            }
            FrameDecl::Space {
                dims,
                dims_span: Span::new(t.start, t.end),
                unit,
            }
        } else if t.kind == Kind::Ident && t.text == "unit" {
            self.next();
            let mut of = None;
            if self.is_kw("in") && !self.tok().nl {
                self.next();
                let b = self.expect_ident("the unit this one is measured in")?;
                let (base, base_span) = (b.text.to_string(), Span::new(b.start, b.end));
                self.expect_p("(")?;
                let label = self.expect_ident("`scale:`")?;
                if label.text != "scale" {
                    return self.unexpected("`scale: <n>`", None);
                }
                self.expect_p(":")?;
                let scale = self.parse_expr()?;
                self.expect_p(")")?;
                of = Some(UnitOf { base, base_span, scale });
            }
            FrameDecl::Unit { of }
        } else {
            return self.unexpected("the number of axes (1, 2 or 3) or `unit`, as `frame World: 2`", None);
        };
        Ok(Decl::Frame {
            head: prefix.head(self, name),
            kind,
        })
    }

    /// `file <constant>: <T> = "<path>"`.
    fn parse_file_decl(&mut self, prefix: &Prefix) -> R<Decl> {
        self.next();
        let name = self.expect_ident("a file constant name")?.text.to_string();
        self.expect_p(":")?;
        let decl_type = self.parse_type()?;
        self.expect_p("=")?;
        let s = self.tok().clone();
        if s.kind != Kind::Str {
            return self.unexpected("a quoted path, as `file DATA: String = \"data.txt\"`", None);
        }
        self.next();
        let parts = s.parts.clone().unwrap_or_default();
        if parts.iter().any(|x| x.is_expr) {
            return self.fail(
                UNEXPECTED,
                "A file path has no interpolation.".into(),
                "Write a plain string.",
                s.start,
                s.end,
            );
        }
        let path: String = parts.iter().map(|x| x.value.as_str()).collect();
        Ok(Decl::File {
            head: prefix.head(self, name),
            decl_type,
            path,
        })
    }

    /// `language <B> { fn <hook>(...) { ... } ... }`.
    fn parse_language(&mut self, prefix: &Prefix) -> R<Decl> {
        self.next();
        let name = self.expect_ident("the root builder's name")?.text.to_string();
        self.expect_p("{")?;
        let mut hooks: Vec<FnDecl> = Vec::new();
        self.within(false, false, |p| {
            while !p.is_p("}") {
                let doc = p.tok().doc.as_ref().map(|d| d.to_string());
                let start = p.tok().start;
                if !p.is_kw("fn") {
                    return p.unexpected("a hook, `fn check(...) { ... }`", None);
                }
                let hook_prefix = Prefix {
                    start,
                    public: false,
                    export: false,
                    doc,
                };
                let Decl::Fn(f) = p.parse_fn(&hook_prefix)? else {
                    unreachable!("parse_fn gives a Fn")
                };
                hooks.push(f);
            }
            Ok(())
        })?;
        self.expect_p("}")?;
        Ok(Decl::Language {
            head: prefix.head(self, name),
            hooks,
        })
    }

    /// `ui <B> { fn … | frame … | control … | preview … }` (`[ui.block]`).
    fn parse_ui(&mut self, prefix: &Prefix) -> R<Decl> {
        self.next();
        let name = self.expect_ident("the root builder's name")?.text.to_string();
        self.expect_p("{")?;
        let mut entries: Vec<UiEntry> = Vec::new();
        self.within(false, false, |p| {
            while !p.is_p("}") {
                if p.tok().kind == Kind::Eof {
                    return p.unexpected("`}` to close the `ui` block", None);
                }
                entries.push(p.parse_ui_entry()?);
            }
            Ok(())
        })?;
        self.expect_p("}")?;
        Ok(Decl::Ui {
            head: prefix.head(self, name),
            entries,
        })
    }

    fn parse_ui_entry(&mut self) -> R<UiEntry> {
        let doc = self.tok().doc.as_ref().map(|d| d.to_string());
        let start = self.tok().start;
        let prefix = Prefix {
            start,
            public: false,
            export: false,
            doc,
        };
        let t = self.tok().clone();
        let word_is = |w: &str| (t.kind == Kind::Ident || t.kind == Kind::Kw) && t.text == w;
        if word_is("fn") || word_is("frame") || word_is("action") {
            let Decl::Fn(f) = self.parse_fn(&prefix)? else {
                unreachable!("parse_fn gives a Fn")
            };
            return Ok(if word_is("fn") {
                UiEntry::Fn(f)
            } else if word_is("action") {
                UiEntry::Action(f)
            } else {
                UiEntry::Frame(f)
            });
        }
        if word_is("control") {
            self.next();
            let name = self.expect_ident("a Control's name")?.text.to_string();
            self.expect_p("=")?;
            let value = self.parse_expr()?;
            return Ok(UiEntry::Control {
                head: prefix.head(self, name),
                value,
            });
        }
        if word_is("page") {
            self.next();
            self.expect_p("=")?;
            let value = self.parse_expr()?;
            return Ok(UiEntry::Page {
                head: prefix.head(self, "page".to_string()),
                value,
            });
        }
        if word_is("preview") {
            self.next();
            let name = self.expect_ident("a preview's name")?.text.to_string();
            self.expect_p("(")?;
            let mut old_args = Vec::new();
            self.within(false, false, |p| {
                while !p.is_p(")") {
                    old_args.push(p.parse_expr()?);
                    if !p.is_p(",") {
                        break;
                    }
                    p.next();
                }
                Ok(())
            })?;
            self.expect_p(")")?;
            let mut ret = None;
            if self.is_p("->") {
                self.next();
                ret = Some(self.parse_type()?);
            }
            let body = self.parse_block()?;
            let head = prefix.head(self, name);
            return Ok(UiEntry::Preview {
                f: FnDecl {
                    head,
                    type_params: Vec::new(),
                    params: Vec::new(),
                    ret,
                    fails: None,
                    body,
                },
                old_args,
            });
        }
        // Anything else is the checker's to refuse, with the nearest entry word: skip its tokens
        // up to the next line that starts an entry or closes the block.
        let word = t.text.to_string();
        if t.kind == Kind::Punct {
            return self.unexpected("an entry: `fn`, `frame`, `control`, `preview` or `action`", None);
        }
        self.next();
        let mut depth = 0i32;
        while self.tok().kind != Kind::Eof {
            let u = self.tok().clone();
            let starts = (u.kind == Kind::Kw || u.kind == Kind::Ident) && UI_ENTRY_WORDS.contains(&u.text);
            if depth == 0 && u.nl && (starts || (u.kind == Kind::Punct && u.text == "}")) {
                break;
            }
            if u.kind == Kind::Punct && (u.text == "{" || u.text == "(" || u.text == "[") {
                depth += 1;
            } else if u.kind == Kind::Punct && (u.text == "}" || u.text == ")" || u.text == "]") {
                if depth == 0 {
                    break;
                }
                depth -= 1;
            }
            self.next();
        }
        Ok(UiEntry::Unknown {
            word,
            span: self.span_from(start),
        })
    }

    /// `<T, U>` after a declaration's name, or nothing.
    fn type_params(&mut self) -> R<Vec<String>> {
        let mut type_params: Vec<String> = Vec::new();
        if self.is_p("<") {
            self.next();
            while !self.is_p(">") {
                type_params.push(self.expect_ident("a type parameter name")?.text.to_string());
                if self.is_p(",") {
                    self.next();
                } else {
                    break;
                }
            }
            self.expect_p(">")?;
        }
        Ok(type_params)
    }

    fn parse_fn(&mut self, prefix: &Prefix) -> R<Decl> {
        self.next();
        let name = self.expect_ident("a function name")?.text.to_string();
        let type_params = self.type_params()?;
        self.expect_p("(")?;
        let mut params: Vec<Param> = Vec::new();
        self.within(false, false, |p| {
            while !p.is_p(")") {
                let doc = p.tok().doc.as_ref().map(|d| d.to_string());
                let n = p.expect_ident("a parameter name")?;
                p.expect_p(":")?;
                let mut inout = false;
                if p.is_kw("inout") {
                    p.next();
                    inout = true;
                }
                // The parameter is a tree level between the function and its type and default.
                let (param_type, default) = p.nested(|p| {
                    let param_type = p.parse_type()?;
                    let mut default = None;
                    if p.is_p("=") {
                        p.next();
                        default = Some(p.parse_expr()?);
                    }
                    Ok((param_type, default))
                })?;
                params.push(Param {
                    span: p.span_from(n.start),
                    name: n.text.to_string(),
                    param_type,
                    inout,
                    default,
                    doc,
                });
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
        let mut fails = None;
        if self.is_kw("fails") {
            self.next();
            fails = Some(if self.is_p("{") { None } else { Some(self.parse_type()?) });
        }
        let body = self.parse_block()?;
        let head = prefix.head(self, name);
        Ok(Decl::Fn(FnDecl {
            head,
            type_params,
            params,
            ret,
            fails,
            body,
        }))
    }

    /// A case's field: `name: Type [= default]`, or a bare type for the unnamed field of a one-field
    /// case (`keep((Bag) -> bool)`, `[case.one-field-binder]`), which has the empty name.
    fn parse_case_field(&mut self) -> R<Field> {
        let named = self.tok().kind != Kind::Punct && self.is_p_at(":", 1);
        if named || self.tok().kind == Kind::Kw || self.tok().kind == Kind::Eof || self.is_p(")") || self.is_p(",") {
            return self.parse_field();
        }
        let start = self.tok().start;
        let field_type = self.nested(|p| p.parse_type())?;
        Ok(Field {
            span: self.span_from(start),
            name: String::new(),
            field_type,
            default: None,
            out: false,
            persist: false,
            keep: false,
            doc: None,
        })
    }

    /// `name: Type [= default]`.
    fn parse_field(&mut self) -> R<Field> {
        let start = self.tok().start;
        let doc = self.tok().doc.as_ref().map(|d| d.to_string());
        let (mut out, mut persist, mut keep) = (false, false, false);
        // `persist`, `keep` and `out` are words only before a name: each may also be a field's name
        loop {
            let t = self.tok();
            if t.kind != Kind::Ident || self.peek(1).kind == Kind::Punct || self.peek(1).nl {
                break;
            }
            match t.text {
                "out" if !out => out = true,
                "persist" if !persist => persist = true,
                "keep" if !keep => keep = true,
                _ => break,
            }
            self.next();
        }
        let n = self.expect_name("a field name")?;
        if out && self.is_p("=") {
            return self.parse_out_path(start, n.text.to_string(), doc, (persist, keep));
        }
        self.expect_p(":")?;
        // The field is a tree level between its owner and its type and default.
        let (field_type, default) = self.nested(|p| {
            let field_type = p.parse_type()?;
            let mut default = None;
            if p.is_p("=") {
                p.next();
                default = Some(p.parse_expr()?);
            }
            Ok((field_type, default))
        })?;
        Ok(Field {
            span: self.span_from(start),
            name: n.text.to_string(),
            field_type,
            default,
            out,
            persist,
            keep,
            doc,
        })
    }

    /// `out <port> = <field>.<field>`: a value output that reads a path of the state (`[port.out-path]`).
    fn parse_out_path(
        &mut self,
        start: usize,
        name: String,
        doc: Option<String>,
        (persist, keep): (bool, bool),
    ) -> R<Field> {
        self.expect_p("=")?;
        let path_start = self.tok().start;
        let mut parts = vec![self.expect_name("a field of the state")?.text.to_string()];
        while self.is_p(".") {
            self.next();
            parts.push(self.expect_name("a field name")?.text.to_string());
        }
        let field_type = self.ty(path_start, TypeKind::Path(parts));
        Ok(Field {
            span: self.span_from(start),
            name,
            field_type,
            default: None,
            out: true,
            persist,
            keep,
            doc,
        })
    }

    /// Items up to the closing `}` or `)`, separated by commas.
    fn list<T>(&mut self, close: &str, item: impl FnMut(&mut Self) -> R<T>) -> R<Vec<T>> {
        self.list_with(close, false, item)
    }

    /// A comma-separated list up to `close`. `comma_hint`: an item on the next line with no comma
    /// before it says commas separate items, even across lines (a builder's fields).
    fn list_with<T>(&mut self, close: &str, comma_hint: bool, mut item: impl FnMut(&mut Self) -> R<T>) -> R<Vec<T>> {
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
        let t = self.tok().clone();
        if comma_hint && t.nl && t.kind == Kind::Ident && !self.is_p(close) {
            return self.unexpected(
                &format!("`{close}`"),
                Some(&format!(
                    "Fields are separated by commas, even on separate lines: write `,` after the field before, or `{close}` to end the list."
                )),
            );
        }
        self.expect_p(close)?;
        Ok(out)
    }

    fn parse_union(&mut self, prefix: &Prefix) -> R<Decl> {
        self.next();
        let name = self.expect_ident("a union name")?.text.to_string();
        self.expect_p("{")?;
        let cases = self.list("}", |p| {
            let doc = p.tok().doc.as_ref().map(|d| d.to_string());
            let c = p.expect_name("a case name")?;
            let mut fields: Vec<Field> = Vec::new();
            if p.is_p("(") {
                p.next();
                // The case is a tree level between the union and its fields.
                fields = p.nested(|p| p.list(")", |q| q.parse_case_field()))?;
            }
            Ok(UnionCase {
                span: p.span_from(c.start),
                name: c.text.to_string(),
                fields,
                doc,
            })
        })?;
        Ok(Decl::Union {
            head: prefix.head(self, name),
            cases,
        })
    }
}
