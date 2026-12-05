//! Package paths: relative, `/`-separated, normalized. The same rules everywhere a path comes in
//! (a manifest, a bundle, a zip), so one package means one set of names on every host.

/// A package's modules are exactly its files whose names end in this, lowercase.
pub const MODULE_SUFFIX: &str = ".bench";

/// Whether `p` is a package module: a file name ending in `.bench`.
pub fn is_module_path(p: &str) -> bool {
    p.ends_with(MODULE_SUFFIX)
}

/// Whether a part of `p` starts with `.`: such a path (`.DS_Store`, `.git/config`) is never part of a package.
pub fn is_dot_path(p: &str) -> bool {
    p.split('/').any(|s| s.starts_with('.'))
}

/// ECMAScript's `String.prototype.trim` set: what kit/package's `s === s.trim()` called space.
fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\u{b}' | '\u{c}' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}' | '\n' | '\r'
    )
}

/// Whether `p` is a normalized relative path: no leading `/`, no `.` or `..` or empty part, no backslash,
/// no control character, no `:` (so no drive letter or scheme), no `?`, `#` or `%` (a URL reads them as a
/// query, a fragment or an escape), no part with a leading or trailing space.
pub fn is_package_path(p: &str) -> bool {
    !p.is_empty()
        && !p.contains(['\\', ':', '?', '#', '%'])
        && !p.chars().any(|c| c <= '\u{1f}' || c == '\u{7f}')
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
