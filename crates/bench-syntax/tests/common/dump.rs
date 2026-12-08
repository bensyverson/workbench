//! Test-only: the tree as JSON in exactly the shape the retired JS `parseBench` returned
//! (`{ ok, tree, diagnostics }`, with `range` in UTF-16 units and `loc` on every node), so a
//! canonical dump of it can be compared with the frozen goldens.

use bench_syntax::ast::*;
use bench_syntax::{Ast, Parsed};
use wb_base::{OffsetMap, Span, Value};

pub fn dump(src: &str, parsed: &Parsed) -> Value {
    let map = OffsetMap::new(src);
    let d = Dump {
        ast: &parsed.ast,
        map: &map,
    };
    let diagnostics = parsed
        .diagnostics
        .iter()
        .map(|x| {
            x.to_json(&map)
                .expect("a diagnostic range lies on character boundaries inside the source")
        })
        .collect();
    Value::object([
        ("ok", Value::Bool(parsed.diagnostics.is_empty())),
        ("tree", d.file(&parsed.file)),
        ("diagnostics", Value::Array(diagnostics)),
    ])
}

struct Dump<'a> {
    ast: &'a Ast,
    map: &'a OffsetMap,
}

fn num(n: f64) -> Value {
    Value::Number(n)
}
fn s(text: &str) -> Value {
    Value::string(text)
}
fn opt_s(text: &Option<String>) -> Value {
    text.as_deref().map_or(Value::Null, Value::string)
}

impl Dump<'_> {
    fn range(&self, span: Span) -> Value {
        let [a, b] = self
            .map
            .range16(span)
            .expect("a span lies on character boundaries inside the source");
        Value::Array(vec![num(a as f64), num(b as f64)])
    }

    fn node(&self, ty: &str, span: Span, props: Vec<(&str, Value)>) -> Value {
        let loc = self
            .map
            .loc(span)
            .expect("a span lies on character boundaries inside the source");
        let pos =
            |p: wb_base::Position| Value::object([("line", num(p.line as f64)), ("column", num(p.column as f64))]);
        let mut fields = vec![
            ("type", s(ty)),
            ("range", self.range(span)),
            ("loc", Value::object([("start", pos(loc.start)), ("end", pos(loc.end))])),
        ];
        fields.extend(props);
        Value::object(fields)
    }

    fn list<T>(&self, items: &[T], f: impl Fn(&Self, &T) -> Value) -> Value {
        Value::Array(items.iter().map(|x| f(self, x)).collect())
    }

    fn opt<T: Copy>(&self, id: Option<T>, f: impl Fn(&Self, T) -> Value) -> Value {
        id.map_or(Value::Null, |x| f(self, x))
    }

    // ---- types ----

    fn ty(&self, id: TypeId) -> Value {
        let t = &self.ast[id];
        let (name, props): (&str, Vec<(&str, Value)>) = match &t.kind {
            TypeKind::Named { name, qualifier } => {
                ("NamedType", vec![("name", s(name)), ("qualifier", opt_s(qualifier))])
            }
            TypeKind::Optional(inner) => ("OptionalType", vec![("inner", self.ty(*inner))]),
            TypeKind::List { elem, max, .. } => (
                "ListType",
                vec![("elem", self.ty(*elem)), ("max", self.opt(*max, Self::expr))],
            ),
            TypeKind::Map { key, value, .. } => ("MapType", vec![("key", self.ty(*key)), ("value", self.ty(*value))]),
            TypeKind::Ranged { base, .. } => ("RangedType", vec![("base", self.ty(*base))]),
            TypeKind::New(inner) => ("NewType", vec![("inner", self.ty(*inner))]),
            TypeKind::Generic { name, args, .. } => (
                "GenericType",
                vec![("name", s(name)), ("args", self.list(args, |d, x| d.ty(*x)))],
            ),
            TypeKind::Set(elem) => ("SetType", vec![("elem", self.ty(*elem))]),
            TypeKind::Tagged { base, frame, .. } => ("TaggedType", vec![("base", self.ty(*base)), ("frame", s(frame))]),
            TypeKind::Path(parts) => (
                "PathType",
                vec![("path", Value::Array(parts.iter().map(|p| s(p)).collect()))],
            ),
            TypeKind::Tuple(items) => ("TupleType", vec![("items", self.list(items, |d, x| d.ty(*x)))]),
            TypeKind::Func {
                params,
                ret,
                fails,
                fail_type,
                gpu,
            } => {
                let mut props = vec![
                    ("params", self.list(params, |d, x| d.ty(*x))),
                    ("ret", self.opt(*ret, Self::ty)),
                    ("fails", Value::Bool(*fails)),
                    ("failType", self.opt(*fail_type, Self::ty)),
                ];
                // Only a `gpu` type says so, so the goldens of files without the word stay as they were.
                if *gpu {
                    props.push(("gpu", Value::Bool(true)));
                }
                ("FuncType", props)
            }
        };
        self.node(name, t.span, props)
    }

    // ---- expressions ----

    fn arg(&self, a: &Arg) -> Value {
        self.node(
            "Arg",
            a.span,
            vec![
                ("label", opt_s(&a.label)),
                ("inout", Value::Bool(a.inout)),
                ("value", self.expr(a.value)),
            ],
        )
    }

    fn args(&self, args: &[Arg]) -> Value {
        self.list(args, Self::arg)
    }

    fn body(&self, b: Body) -> Value {
        match b {
            Body::Expr(e) => self.expr(e),
            Body::Block(b) => self.block(b),
        }
    }

    fn arm(&self, a: &MatchArm) -> Value {
        self.node(
            "MatchArm",
            a.span,
            vec![
                ("patterns", self.list(&a.patterns, |d, x| d.pattern(*x))),
                ("body", self.body(a.body)),
            ],
        )
    }

    fn expr(&self, id: ExprId) -> Value {
        let e = &self.ast[id];
        let (name, props): (&str, Vec<(&str, Value)>) = match &e.kind {
            ExprKind::Int { value, raw } => ("Int", vec![("value", num(*value)), ("raw", s(raw))]),
            ExprKind::Float { value, raw } => ("Float", vec![("value", num(*value)), ("raw", s(raw))]),
            ExprKind::String(parts) => ("String", vec![("parts", self.list(parts, Self::string_part))]),
            ExprKind::Char(c) => ("Char", vec![("value", s(&c.map(String::from).unwrap_or_default()))]),
            ExprKind::Bool(b) => ("Bool", vec![("value", Value::Bool(*b))]),
            ExprKind::None => ("None", vec![]),
            ExprKind::Ident(n) => ("Ident", vec![("name", s(n))]),
            ExprKind::Dot { name, args } => (
                "Dot",
                vec![
                    ("name", s(name)),
                    ("args", args.as_ref().map_or(Value::Null, |a| self.args(a))),
                ],
            ),
            ExprKind::AnonRecord(args) => ("AnonRecord", vec![("args", self.args(args))]),
            ExprKind::List(items) => ("List", vec![("items", self.list(items, |d, x| d.expr(*x)))]),
            ExprKind::Map(entries) => (
                "Map",
                vec![(
                    "entries",
                    self.list(entries, |d, (k, v)| {
                        Value::object([("key", d.expr(*k)), ("value", d.expr(*v))])
                    }),
                )],
            ),
            ExprKind::Collection(t) => ("Collection", vec![("collectionType", self.ty(*t))]),
            ExprKind::Tuple(items) => ("Tuple", vec![("items", self.list(items, |d, x| d.expr(*x)))]),
            ExprKind::Paren(x) => ("Paren", vec![("expr", self.expr(*x))]),
            ExprKind::Lambda { params, ret, body } => (
                "Lambda",
                vec![
                    (
                        "params",
                        self.list(params, |d, p| {
                            d.node(
                                "LambdaParam",
                                p.span,
                                vec![("name", s(&p.name)), ("paramType", d.opt(p.param_type, Self::ty))],
                            )
                        }),
                    ),
                    ("ret", self.opt(*ret, Self::ty)),
                    ("body", self.body(*body)),
                ],
            ),
            ExprKind::Unary { op, operand } => {
                ("Unary", vec![("op", s(op.as_str())), ("operand", self.expr(*operand))])
            }
            ExprKind::Try(x) => ("Try", vec![("operand", self.expr(*x))]),
            ExprKind::Binary { op, left, right } => (
                "Binary",
                vec![
                    ("op", s(op.as_str())),
                    ("left", self.expr(*left)),
                    ("right", self.expr(*right)),
                ],
            ),
            ExprKind::Is { operand, pattern } => (
                "Is",
                vec![("operand", self.expr(*operand)), ("pattern", self.pattern(*pattern))],
            ),
            ExprKind::Member { object, name, optional } => (
                "Member",
                vec![
                    ("object", self.expr(*object)),
                    ("name", s(name)),
                    ("optional", Value::Bool(*optional)),
                ],
            ),
            ExprKind::Call { callee, args } => {
                ("Call", vec![("callee", self.expr(*callee)), ("args", self.args(args))])
            }
            ExprKind::Index { object, index, default } => (
                "Index",
                vec![
                    ("object", self.expr(*object)),
                    ("index", self.expr(*index)),
                    ("default", self.opt(*default, Self::expr)),
                ],
            ),
            ExprKind::Fail(x) => ("Fail", vec![("arg", self.expr(*x))]),
            ExprKind::IfExpr { cond, then, otherwise } => (
                "IfExpr",
                vec![
                    ("cond", self.expr(*cond)),
                    ("then", self.expr(*then)),
                    ("else", self.expr(*otherwise)),
                ],
            ),
            ExprKind::MatchExpr { subject, arms } => (
                "MatchExpr",
                vec![("subject", self.expr(*subject)), ("arms", self.list(arms, Self::arm))],
            ),
            ExprKind::Range { start, end } => ("Range", vec![("start", self.expr(*start)), ("end", self.expr(*end))]),
            ExprKind::Bounds { lo, hi } => ("Bounds", vec![("lo", self.expr(*lo)), ("hi", self.expr(*hi))]),
        };
        self.node(name, e.span, props)
    }

    fn string_part(&self, p: &StringPart) -> Value {
        match p {
            StringPart::Text { span, value } => self.node("Text", *span, vec![("value", s(value))]),
            StringPart::Interp { span, expr, format } => self.node(
                "Interp",
                *span,
                vec![("expr", self.expr(*expr)), ("format", opt_s(format))],
            ),
        }
    }

    // ---- patterns ----

    fn pattern(&self, id: PatternId) -> Value {
        let p = &self.ast[id];
        let (name, props): (&str, Vec<(&str, Value)>) = match &p.kind {
            PatternKind::Case {
                qualifier,
                name,
                binders,
            } => (
                "CasePattern",
                vec![
                    ("qualifier", opt_s(qualifier)),
                    ("name", s(name)),
                    (
                        "binders",
                        binders.as_ref().map_or(Value::Null, |bs| {
                            self.list(bs, |d, b| {
                                d.node("Binder", b.span, vec![("field", s(&b.field)), ("local", s(&b.local))])
                            })
                        }),
                    ),
                ],
            ),
            PatternKind::Literal(e) => ("LiteralPattern", vec![("value", self.expr(*e))]),
            PatternKind::Wildcard => ("WildcardPattern", vec![]),
        };
        self.node(name, p.span, props)
    }

    // ---- statements ----

    fn block(&self, id: BlockId) -> Value {
        let b = &self.ast[id];
        self.node("Block", b.span, vec![("stmts", self.list(&b.stmts, |d, x| d.stmt(*x)))])
    }

    fn binding(&self, b: &Binding) -> Value {
        self.node("Binding", b.span, vec![("name", s(&b.name))])
    }

    fn binding_pattern(&self, p: &BindingPattern) -> Value {
        match p {
            BindingPattern::Name(b) => self.binding(b),
            BindingPattern::Tuple { span, items } => {
                self.node("TuplePattern", *span, vec![("items", self.list(items, Self::binding))])
            }
        }
    }

    fn stmt(&self, id: StmtId) -> Value {
        let st = &self.ast[id];
        let (name, props): (&str, Vec<(&str, Value)>) = match &st.kind {
            StmtKind::Let {
                mutable,
                pattern,
                decl_type,
                value,
            } => (
                "Let",
                vec![
                    ("mutable", Value::Bool(*mutable)),
                    ("pattern", self.binding_pattern(pattern)),
                    ("declType", self.opt(*decl_type, Self::ty)),
                    ("value", self.opt(*value, Self::expr)),
                ],
            ),
            StmtKind::Assign { op, target, value } => (
                "Assign",
                vec![
                    ("op", s(op.as_str())),
                    ("target", self.expr(*target)),
                    ("value", self.expr(*value)),
                ],
            ),
            StmtKind::If { cond, then, otherwise } => (
                "If",
                vec![
                    ("cond", self.expr(*cond)),
                    ("then", self.block(*then)),
                    (
                        "else",
                        self.opt(*otherwise, |d, e| match e {
                            Else::Block(b) => d.block(b),
                            Else::If(i) => d.stmt(i),
                        }),
                    ),
                ],
            ),
            StmtKind::Match { subject, arms } => (
                "Match",
                vec![("subject", self.expr(*subject)), ("arms", self.list(arms, Self::arm))],
            ),
            StmtKind::For { binding, iter, body } => (
                "For",
                vec![
                    ("binding", self.binding_pattern(binding)),
                    ("iter", self.expr(*iter)),
                    ("body", self.block(*body)),
                ],
            ),
            StmtKind::While { cond, body } => ("While", vec![("cond", self.expr(*cond)), ("body", self.block(*body))]),
            StmtKind::Break => ("Break", vec![]),
            StmtKind::Continue => ("Continue", vec![]),
            StmtKind::Return(v) => ("Return", vec![("value", self.opt(*v, Self::expr))]),
            StmtKind::Expr(e) => ("ExprStmt", vec![("expr", self.expr(*e))]),
        };
        self.node(name, st.span, props)
    }

    // ---- declarations ----

    fn field(&self, f: &Field) -> Value {
        self.node(
            "Field",
            f.span,
            vec![
                ("name", s(&f.name)),
                ("fieldType", self.ty(f.field_type)),
                ("default", self.opt(f.default, Self::expr)),
            ],
        )
    }

    fn decl(&self, d: &Decl) -> Value {
        let h = d.head();
        let mut props = vec![("name", s(&h.name))];
        let name = match d {
            Decl::Fn(f) => {
                props.push(("typeParams", Value::Array(f.type_params.iter().map(|t| s(t)).collect())));
                props.push((
                    "params",
                    self.list(&f.params, |d, p| {
                        d.node(
                            "Param",
                            p.span,
                            vec![
                                ("name", s(&p.name)),
                                ("paramType", d.ty(p.param_type)),
                                ("inout", Value::Bool(p.inout)),
                                ("default", d.opt(p.default, Self::expr)),
                            ],
                        )
                    }),
                ));
                props.push(("ret", self.opt(f.ret, Self::ty)));
                props.push((
                    "fails",
                    f.fails
                        .map_or(Value::Null, |t| Value::object([("errorType", self.opt(t, Self::ty))])),
                ));
                props.push(("body", self.block(f.body)));
                "FnDecl"
            }
            Decl::Record {
                type_params, fields, ..
            } => {
                if !type_params.is_empty() {
                    props.push(("typeParams", Value::Array(type_params.iter().map(|t| s(t)).collect())));
                }
                props.push(("fields", self.list(fields, Self::field)));
                "RecordDecl"
            }
            Decl::Enum { members, .. } => {
                props.push((
                    "members",
                    self.list(members, |d, m| d.node("EnumMember", m.span, vec![("name", s(&m.name))])),
                ));
                "EnumDecl"
            }
            Decl::Union { cases, .. } => {
                props.push((
                    "cases",
                    self.list(cases, |d, c| {
                        d.node(
                            "UnionCase",
                            c.span,
                            vec![("name", s(&c.name)), ("fields", d.list(&c.fields, Self::field))],
                        )
                    }),
                ));
                "UnionDecl"
            }
            Decl::Name { .. } => "NameDecl",
            Decl::Builder { fields, .. } => {
                props.push(("fields", self.list(fields, Self::field)));
                "BuilderDecl"
            }
            Decl::File { .. } => "FileDecl",
            Decl::Frame { .. } => "FrameDecl",
            Decl::Language { .. } => "LanguageDecl",
            Decl::Ui { .. } => "UiDecl",
            Decl::Alias { alias_of, .. } => {
                props.push(("aliasOf", self.ty(*alias_of)));
                "AliasDecl"
            }
            Decl::Const { decl_type, value, .. } => {
                props.push(("declType", self.opt(*decl_type, Self::ty)));
                props.push(("value", self.expr(*value)));
                "ConstDecl"
            }
        };
        props.push(("pub", Value::Bool(h.public)));
        props.push(("doc", opt_s(&h.doc)));
        self.node(name, h.span, props)
    }

    fn file(&self, f: &File) -> Value {
        let uses = self.list(&f.uses, |d, u| {
            let names = u.names.as_ref().map_or(Value::Null, |ns| {
                d.list(ns, |d, n| {
                    Value::object([
                        ("name", s(&n.name)),
                        ("as", opt_s(&n.alias)),
                        ("range", d.range(n.span)),
                    ])
                })
            });
            d.node(
                "Use",
                u.span,
                vec![
                    ("path", s(&u.path)),
                    ("isFile", Value::Bool(u.is_file)),
                    ("names", names),
                ],
            )
        });
        self.node(
            "File",
            f.span,
            vec![
                ("edition", f.edition.map_or(Value::Null, num)),
                ("uses", uses),
                ("decls", self.list(&f.decls, Self::decl)),
            ],
        )
    }
}
