//! The tags and attributes a view may use, as data (`[node.tags]`, `[attr.table]` in VIEWS.md),
//! defined once: reading a node, landing, lowering to DOM attributes and the render check's
//! misplaced-attribute finding all read this table. `tests/table.rs` compares it with VIEWS.md's tables
//! and with `Tag` and `Attrs` in `packages/view`.

/// Which namespace an element is made in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ns {
    Html,
    Svg,
}

/// The table's rows of tags, as VIEWS.md groups them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagGroup {
    /// `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, `path`.
    SvgShape,
    /// `text`, `tspan`.
    SvgText,
    /// `svg`, `g`, `foreignObject`.
    SvgContainer,
    HtmlBlock,
    HtmlText,
    HtmlList,
    /// `label`, `input`, `select`, `option`, `textarea`, `button`.
    HtmlNative,
}

impl TagGroup {
    /// The start of the first column of VIEWS.md's tag table that holds this group.
    pub fn doc(self) -> &'static str {
        match self {
            TagGroup::SvgShape | TagGroup::SvgText | TagGroup::SvgContainer => "SVG",
            TagGroup::HtmlBlock => "HTML blocks",
            TagGroup::HtmlText => "HTML text",
            TagGroup::HtmlList => "HTML lists and tables",
            TagGroup::HtmlNative => "HTML native controls",
        }
    }
}

/// One tag.
#[derive(Debug, PartialEq, Eq)]
pub struct TagInfo {
    pub name: &'static str,
    pub ns: Ns,
    pub group: TagGroup,
}

/// A tag, by its place in [`TAGS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TagId(pub u8);

impl TagId {
    pub fn info(self) -> &'static TagInfo {
        &TAGS[self.0 as usize]
    }
    pub fn name(self) -> &'static str {
        self.info().name
    }
}

macro_rules! tags {
    ($($name:literal $ns:ident $group:ident),* $(,)?) => {
        /// Every tag a view may make, in `Tag`'s order.
        pub const TAGS: &[TagInfo] = &[$(TagInfo { name: $name, ns: Ns::$ns, group: TagGroup::$group }),*];
    };
}

tags! {
    "svg" Svg SvgContainer, "g" Svg SvgContainer, "rect" Svg SvgShape, "circle" Svg SvgShape,
    "ellipse" Svg SvgShape, "line" Svg SvgShape, "polyline" Svg SvgShape, "polygon" Svg SvgShape,
    "path" Svg SvgShape, "text" Svg SvgText, "tspan" Svg SvgText, "foreignObject" Svg SvgContainer,
    "div" Html HtmlBlock, "p" Html HtmlBlock, "pre" Html HtmlBlock, "section" Html HtmlBlock,
    "details" Html HtmlBlock, "summary" Html HtmlBlock, "h1" Html HtmlBlock, "h2" Html HtmlBlock,
    "h3" Html HtmlBlock, "h4" Html HtmlBlock, "hr" Html HtmlBlock,
    "span" Html HtmlText, "b" Html HtmlText, "i" Html HtmlText, "em" Html HtmlText,
    "strong" Html HtmlText, "code" Html HtmlText, "small" Html HtmlText, "sub" Html HtmlText,
    "sup" Html HtmlText, "br" Html HtmlText,
    "ul" Html HtmlList, "ol" Html HtmlList, "li" Html HtmlList, "table" Html HtmlList,
    "thead" Html HtmlList, "tbody" Html HtmlList, "tr" Html HtmlList, "th" Html HtmlList, "td" Html HtmlList,
    "label" Html HtmlNative, "input" Html HtmlNative, "select" Html HtmlNative, "option" Html HtmlNative,
    "textarea" Html HtmlNative, "button" Html HtmlNative,
}

/// The tag named `name` (a member of `Tag`), if there is one.
pub fn tag(name: &str) -> Option<TagId> {
    TAGS.iter().position(|t| t.name == name).map(|i| TagId(i as u8))
}

/// What an attribute's value is, in Bench's own types.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttrTy {
    Num,
    /// `f64 in 0...1`.
    Unit,
    Int,
    Bool,
    Str,
    /// `[vec2]`.
    Points,
    /// `[f64]`.
    Nums,
    Color,
    Cap,
    Join,
    Anchor,
    Baseline,
    Weight,
    Face,
    Transforms,
    InputKind,
    Vec2,
    Gesture,
    Drag,
    Over,
    Drop,
}

impl AttrTy {
    /// The type as VIEWS.md and `Attrs` write it.
    pub fn doc(self) -> &'static str {
        match self {
            AttrTy::Num => "f64",
            AttrTy::Unit => "f64 in 0...1",
            AttrTy::Int => "int",
            AttrTy::Bool => "bool",
            AttrTy::Str => "String",
            AttrTy::Points => "[vec2]",
            AttrTy::Nums => "[f64]",
            AttrTy::Color => "Color",
            AttrTy::Cap => "Cap",
            AttrTy::Join => "Join",
            AttrTy::Anchor => "Anchor",
            AttrTy::Baseline => "Baseline",
            AttrTy::Weight => "Weight",
            AttrTy::Face => "Face",
            AttrTy::Transforms => "[Transform]",
            AttrTy::InputKind => "InputKind",
            AttrTy::Vec2 => "vec2",
            AttrTy::Gesture => "Gesture",
            AttrTy::Drag => "Drag",
            AttrTy::Over => "Over",
            AttrTy::Drop => "Drop",
        }
    }
}

/// How an attribute reaches the DOM.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dom {
    /// An attribute of the same name (an HTML element writes `opacity` as CSS).
    Same,
    /// An attribute of another name.
    Name(&'static str),
    /// A CSS declaration, in the element's `style`.
    Css(&'static str),
    /// Present when true, absent when false.
    Presence,
    /// Not the DOM's: the kit reads it (a gesture, `at`, `key`).
    Kit,
}

/// Which tags take an attribute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagSel {
    Any,
    /// Any but `input`, `select`, `option`, `textarea` and `button`.
    NotNative,
    Only(&'static [&'static str]),
    SvgShapes,
    SvgShapesAndText,
    /// The shapes, `text` and `g`.
    SvgPaint,
    SvgElements,
    HtmlElements,
}

/// The `[node.tags]` members that are SVG shapes, which several rows name.
pub const SVG_SHAPES: &[&str] = &["rect", "circle", "ellipse", "line", "polyline", "polygon", "path"];

impl TagSel {
    pub fn takes(self, t: &TagInfo) -> bool {
        match self {
            TagSel::Any => true,
            TagSel::NotNative => !matches!(t.name, "input" | "select" | "option" | "textarea" | "button"),
            TagSel::Only(names) => names.contains(&t.name),
            TagSel::SvgShapes => t.group == TagGroup::SvgShape,
            TagSel::SvgShapesAndText => matches!(t.group, TagGroup::SvgShape | TagGroup::SvgText),
            TagSel::SvgPaint => t.group == TagGroup::SvgShape || matches!(t.name, "text" | "g"),
            TagSel::SvgElements => t.ns == Ns::Svg,
            TagSel::HtmlElements => t.ns == Ns::Html,
        }
    }
}

/// One attribute: its Bench name, its type, how it is written in the DOM and which tags take it.
#[derive(Debug, PartialEq, Eq)]
pub struct AttrInfo {
    pub name: &'static str,
    pub ty: AttrTy,
    pub dom: Dom,
    pub tags: TagSel,
    /// The row of VIEWS.md's table the attribute is in (0-based), which `tests/table.rs` checks.
    pub row: usize,
}

/// An attribute, by its place in [`ATTRS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AttrId(pub u8);

impl AttrId {
    pub fn info(self) -> &'static AttrInfo {
        &ATTRS[self.0 as usize]
    }
}

const GEOMETRY_BOXES: TagSel = TagSel::Only(&["rect", "svg", "foreignObject"]);
const POSITIONED: TagSel = TagSel::Only(&["rect", "svg", "foreignObject", "text", "tspan"]);

macro_rules! attrs {
    ($($row:literal: $name:literal $ty:ident $dom:expr, $tags:expr;)*) => {
        /// Every attribute, in VIEWS.md's order.
        pub const ATTRS: &[AttrInfo] = &[$(AttrInfo { name: $name, ty: AttrTy::$ty, dom: $dom, tags: $tags, row: $row }),*];
    };
}

use Dom::{Css, Kit, Name, Presence, Same};

attrs! {
    0: "x" Num Same, POSITIONED;
    0: "y" Num Same, POSITIONED;
    0: "width" Num Same, GEOMETRY_BOXES;
    0: "height" Num Same, GEOMETRY_BOXES;
    1: "cx" Num Same, TagSel::Only(&["circle"]);
    1: "cy" Num Same, TagSel::Only(&["circle"]);
    1: "r" Num Same, TagSel::Only(&["circle"]);
    2: "rx" Num Same, TagSel::Only(&["ellipse", "rect"]);
    2: "ry" Num Same, TagSel::Only(&["ellipse", "rect"]);
    3: "x1" Num Same, TagSel::Only(&["line"]);
    3: "y1" Num Same, TagSel::Only(&["line"]);
    3: "x2" Num Same, TagSel::Only(&["line"]);
    3: "y2" Num Same, TagSel::Only(&["line"]);
    4: "points" Points Same, TagSel::Only(&["polyline", "polygon"]);
    5: "d" Str Same, TagSel::Only(&["path"]);
    6: "dx" Num Same, TagSel::SvgShapesAndText;
    6: "dy" Num Same, TagSel::SvgShapesAndText;
    6: "strokeWidth" Num Name("stroke-width"), TagSel::SvgShapesAndText;
    6: "fontSize" Num Name("font-size"), TagSel::SvgShapesAndText;
    7: "fill" Color Same, TagSel::SvgPaint;
    7: "stroke" Color Same, TagSel::SvgPaint;
    8: "color" Color Css("color"), TagSel::HtmlElements;
    8: "background" Color Css("background"), TagSel::HtmlElements;
    9: "opacity" Unit Same, TagSel::Any;
    10: "dash" Nums Name("stroke-dasharray"), TagSel::SvgShapes;
    11: "cap" Cap Name("stroke-linecap"), TagSel::SvgShapes;
    11: "join" Join Name("stroke-linejoin"), TagSel::SvgShapes;
    12: "anchor" Anchor Name("text-anchor"), TagSel::Only(&["text", "tspan"]);
    12: "baseline" Baseline Name("dominant-baseline"), TagSel::Only(&["text", "tspan"]);
    13: "weight" Weight Css("font-weight"), TagSel::Any;
    13: "face" Face Css("font-family"), TagSel::Any;
    14: "transform" Transforms Same, TagSel::SvgElements;
    15: "style" Str Same, TagSel::Any;
    15: "class" Str Same, TagSel::Any;
    15: "title" Str Same, TagSel::Any;
    16: "kind" InputKind Name("type"), TagSel::Only(&["input"]);
    17: "min" Num Same, TagSel::Only(&["input"]);
    17: "max" Num Same, TagSel::Only(&["input"]);
    17: "step" Num Same, TagSel::Only(&["input"]);
    18: "checked" Bool Presence, TagSel::Only(&["input", "option"]);
    18: "disabled" Bool Presence, TagSel::Only(&["input", "select", "textarea", "button"]);
    18: "open" Bool Presence, TagSel::Only(&["details"]);
    19: "placeholder" Str Same, TagSel::Only(&["input", "textarea"]);
    19: "maxLength" Int Name("maxlength"), TagSel::Only(&["input", "textarea"]);
    19: "rows" Int Same, TagSel::Only(&["input", "textarea"]);
    19: "cols" Int Same, TagSel::Only(&["input", "textarea"]);
    20: "colspan" Int Same, TagSel::Only(&["th", "td"]);
    20: "rowspan" Int Same, TagSel::Only(&["th", "td"]);
    21: "at" Vec2 Kit, TagSel::Any;
    21: "from" Vec2 Kit, TagSel::Any;
    22: "on" Gesture Kit, TagSel::Any;
    23: "drag" Drag Kit, TagSel::NotNative;
    23: "over" Over Kit, TagSel::NotNative;
    24: "drop" Drop Kit, TagSel::Any;
    25: "key" Str Kit, TagSel::Any;
    26: "passes" Int Kit, TagSel::Only(&[]);
}

/// The attribute named `name` (a field of `Attrs`), if there is one.
pub fn attr(name: &str) -> Option<&'static AttrInfo> {
    ATTRS.iter().find(|a| a.name == name)
}

/// The id of the attribute named `name`.
pub fn attr_id(name: &str) -> Option<AttrId> {
    ATTRS.iter().position(|a| a.name == name).map(|i| AttrId(i as u8))
}
