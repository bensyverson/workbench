//! Package paths: relative, `/`-separated, normalized. The same rules everywhere a path comes in
//! (a manifest, a bundle, a zip), so one package means one set of names on every host.

/// A package's modules are the `.bench` files its manifest lists; a file whose name ends in this, lowercase,
/// is a module.
pub const MODULE_SUFFIX: &str = ".bench";

/// Whether `p` is a package module: a file name ending in `.bench`.
pub fn is_module_path(p: &str) -> bool {
    p.ends_with(MODULE_SUFFIX)
}

/// Whether a part of `p` starts with `.`: such a path (`.DS_Store`, `.git/config`) is never part of a package.
pub fn is_dot_path(p: &str) -> bool {
    p.split('/').any(|s| s.starts_with('.'))
}

/// The format controls (Unicode general category Cf) a path may not hold, as inclusive code point ranges:
/// bidi overrides and isolates, zero-width marks, the word joiner and invisible operators, the byte order
/// mark, the soft hyphen, the interlinear annotation marks and the tag characters. They change how a name
/// reads without showing, so two names look alike or one reads backwards.
pub const FORMAT_CONTROLS: &[(u32, u32)] = &[
    (0x00ad, 0x00ad),
    (0x0600, 0x0605),
    (0x061c, 0x061c),
    (0x06dd, 0x06dd),
    (0x070f, 0x070f),
    (0x0890, 0x0891),
    (0x08e2, 0x08e2),
    (0x180e, 0x180e),
    (0x200b, 0x200f),
    (0x202a, 0x202e),
    (0x2060, 0x2064),
    (0x2066, 0x206f),
    (0xfeff, 0xfeff),
    (0xfff9, 0xfffb),
    (0x110bd, 0x110bd),
    (0x110cd, 0x110cd),
    (0x13430, 0x1343f),
    (0x1bca0, 0x1bca3),
    (0x1d173, 0x1d17a),
    (0xe0001, 0xe0001),
    (0xe0020, 0xe007f),
];

/// Whether `c` is in [`FORMAT_CONTROLS`].
pub fn is_format_control(c: char) -> bool {
    let c = c as u32;
    FORMAT_CONTROLS.iter().any(|&(lo, hi)| (lo..=hi).contains(&c))
}

/// The first two of `paths` where one is a folder holding the other (`a` and `a/b`): no folder can hold a
/// file and a folder of one name. Returns `(file, a path inside it)`.
pub fn file_and_folder<'a>(paths: impl IntoIterator<Item = &'a str>) -> Option<(&'a str, &'a str)> {
    let all: Vec<&str> = paths.into_iter().collect();
    let set: std::collections::HashSet<&str> = all.iter().copied().collect();
    for &p in &all {
        for (i, _) in p.match_indices('/') {
            if let Some(&f) = set.get(&p[..i]) {
                return Some((f, p));
            }
        }
    }
    None
}

/// ECMAScript's `String.prototype.trim` set: what the retired JS package module's `s === s.trim()` called space.
fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\u{b}' | '\u{c}' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}' | '\n' | '\r'
    )
}

/// Whether `p` is a normalized relative path: no leading `/`, no `.` or `..` or empty part, no backslash,
/// no control character or format control ([`FORMAT_CONTROLS`]), no `:` (so no drive letter or scheme), no `?`, `#` or `%` (a URL reads them as a
/// query, a fragment or an escape), no part with a leading or trailing space.
pub fn is_package_path(p: &str) -> bool {
    !p.is_empty()
        && !p.contains(['\\', ':', '?', '#', '%'])
        && !p
            .chars()
            .any(|c| c <= '\u{1f}' || c == '\u{7f}' || is_format_control(c))
        && p.split('/')
            .all(|s| !s.is_empty() && s != "." && s != ".." && !s.starts_with(is_js_space) && !s.ends_with(is_js_space))
}

/// The path a relative specifier names from the file at `from`, or `None` when it leaves the package or
/// is not normalized (a trailing `/` or an empty part).
pub fn resolve_relative(from: &str, specifier: &str) -> Option<String> {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for s in specifier.split('/') {
        match s {
            "" => return None,
            "." => {}
            ".." => {
                parts.pop()?;
            }
            s => parts.push(s),
        }
    }
    if parts.is_empty() { None } else { Some(parts.join("/")) }
}
