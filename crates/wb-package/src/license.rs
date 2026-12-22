//! The manifest's `license`: the syntax of an SPDX license expression. There is no SPDX list here, so
//! any identifier of the right shape passes.

/// The usual file at a package's root for the text of the license it declares ([`is_license_text`] says what else does).
pub const LICENSE_PATH: &str = "LICENSE";

fn is_operator(token: &str) -> bool {
    ["and", "or", "with"].iter().any(|o| token.eq_ignore_ascii_case(o))
}

fn is_id(token: &str) -> bool {
    !token.is_empty()
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        && !is_operator(token)
}

/// An identifier, one with `+` ("or later"), or a LicenseRef.
fn is_license(token: &str) -> bool {
    match token.strip_prefix("LicenseRef-") {
        Some(rest) => is_id(token) && !rest.is_empty(),
        None => is_id(token.strip_suffix('+').unwrap_or(token)),
    }
}

/// Splits as `/[()]|[^ ()]+/g` does.
fn tokens(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, c) in text.char_indices() {
        let special = matches!(c, '(' | ')' | ' ');
        if special {
            if let Some(s) = start.take() {
                out.push(&text[s..i]);
            }
            if c != ' ' {
                out.push(&text[i..i + 1]);
            }
        } else if start.is_none() {
            start = Some(i);
        }
    }
    if let Some(s) = start {
        out.push(&text[s..]);
    }
    out
}

#[derive(Clone, Copy, PartialEq)]
enum Expect {
    Operand,
    License,
    Group,
    Exception,
}

/// Whether `text` is an SPDX license expression: identifiers, joined with AND, OR or WITH in capitals,
/// and parentheses. A loop, not a descent, so deep parentheses cannot overflow the stack.
pub fn is_license_expression(text: &str) -> bool {
    let mut depth = 0usize;
    let mut expect = Expect::Operand;
    for token in tokens(text) {
        match expect {
            Expect::Operand => {
                if token == "(" {
                    depth += 1;
                } else if is_license(token) {
                    expect = Expect::License;
                } else {
                    return false;
                }
            }
            Expect::Exception => {
                if !is_id(token) || token.starts_with("LicenseRef-") {
                    return false;
                }
                expect = Expect::Group;
            }
            _ if token == "AND" || token == "OR" => expect = Expect::Operand,
            Expect::License if token == "WITH" => expect = Expect::Exception,
            _ if token == ")" && depth > 0 => {
                depth -= 1;
                expect = Expect::Group;
            }
            _ => return false,
        }
    }
    depth == 0 && matches!(expect, Expect::License | Expect::Group)
}

/// What a path's name says of a file that may hold license terms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LicenseName {
    /// A license or attribution text, to print.
    Text,
    /// It looks like one and is not printed: a report names it.
    Unprinted,
}

/// A word of a file's name that says the file is a license or its terms.
const LICENSE_WORDS: &[&str] = &[
    "license",
    "licence",
    "licenses",
    "licences",
    "copying",
    "unlicense",
    "eula",
];
/// Words that say a file is an attribution.
const ATTRIBUTION_WORDS: &[&str] = &["notice", "notices", "copyright"];
/// The words that make a capitalized part of a name count (`ThirdPartyNotices`); "license" is not one.
const CAPITALIZED_WORDS: &[&str] = &["notice", "notices", "copying", "copyright"];
/// Words a picture or office file's name may hold beside a license word or id and still be named for it.
const FILLER_WORDS: &[&str] = &["third", "party", "thirdparty"];
/// Common SPDX identifiers, lowercase: a text file named for one is its text (`MIT.txt`, `OFL.txt`).
const COMMON_IDS: &[&str] = &[
    "0bsd",
    "agpl-3.0",
    "agpl-3.0-only",
    "agpl-3.0-or-later",
    "apache-2.0",
    "bsd-2-clause",
    "bsd-3-clause",
    "bsl-1.0",
    "cc-by-4.0",
    "cc-by-sa-4.0",
    "cc0-1.0",
    "gpl-2.0",
    "gpl-2.0-only",
    "gpl-2.0-or-later",
    "gpl-3.0",
    "gpl-3.0-only",
    "gpl-3.0-or-later",
    "isc",
    "lgpl-2.1",
    "lgpl-2.1-only",
    "lgpl-2.1-or-later",
    "lgpl-3.0",
    "lgpl-3.0-only",
    "lgpl-3.0-or-later",
    "mit",
    "mit-0",
    "mpl-2.0",
    "ofl",
    "ofl-1.1",
    "unlicense",
    "zlib",
];
/// The extensions a text document's name may end in, which are no part of its stem.
const DOCUMENT_EXTENSIONS: &[&str] = &["txt", "text", "md", "markdown", "rst", "html", "htm"];
/// The REUSE layout's file of copyright lines, by its lowercase name.
const REUSE_FILE: &str = "reuse.toml";
/// Folders whose files are license texts (the REUSE layout's `LICENSES/`).
const LICENSE_FOLDERS: &[&str] = &["license", "licence", "licenses", "licences"];
/// A license agreement spelled as one word or several: its PDF is named, though not every word of it says license.
const AGREEMENTS: &[&str] = &["licenseagreement", "licenceagreement"];
/// Source and data files: named for what they are about, not license texts.
const SOURCE_EXTENSIONS: &[&str] = &[
    "bench", "js", "mjs", "cjs", "ts", "jsx", "tsx", "rs", "py", "go", "c", "h", "cpp", "hpp", "cc", "java", "swift",
    "rb", "sh", "css", "wgsl", "glsl", "json", "csv", "tsv", "toml", "yaml", "yml", "lock",
];
/// Formats that are not read as text.
const BINARY_EXTENSIONS: &[&str] = &[
    "pdf", "rtf", "doc", "docx", "odt", "png", "jpg", "jpeg", "gif", "webp", "svg", "ico", "zip", "gz", "tar", "bin",
    "exe", "wasm",
];

fn words(name: &str) -> impl Iterator<Item = &str> {
    name.split(['-', '_', '.', ' ']).filter(|w| !w.is_empty())
}

/// The parts of a name that start with a capital after a lowercase letter (`ThirdPartyNotices`), lowercased.
fn capitalized_parts(name: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut lower = false;
    for c in name.chars() {
        if matches!(c, '-' | '_' | '.' | ' ') || (lower && c.is_ascii_uppercase()) {
            parts.push(String::new());
        }
        lower = c.is_ascii_lowercase();
        if let Some(part) = parts.last_mut()
            && c.is_ascii_alphanumeric()
        {
            part.push(c.to_ascii_lowercase());
        }
    }
    parts
}

/// Whether all of a lowercase stem names a license: words that each say license, attribution or an id, one of them
/// license or attribution. `copyright` alone is not enough: a picture of that name is just a picture.
fn whole_name_says(stem: &str) -> bool {
    let says = |w: &str| w != "copyright" && (LICENSE_WORDS.contains(&w) || ATTRIBUTION_WORDS.contains(&w));
    let belongs = |w: &str| says(w) || FILLER_WORDS.contains(&w) || COMMON_IDS.contains(&w);
    words(stem).any(says) && words(stem).all(belongs)
}

/// What the name of `path` says, in any letter case. A source or data file is never one, `REUSE.toml` aside. A text
/// file is one to print when its name holds a [`LICENSE_WORDS`] or [`ATTRIBUTION_WORDS`] word, its stem is a
/// [`COMMON_IDS`] id, or it is under a [`LICENSE_FOLDERS`] folder; a name that only holds "license" inside a word
/// (`LicenseAgreement.txt`) is not printed. A picture, PDF or office file is one, and not printed, only when its whole
/// name says so (`LICENSE.pdf`), so a picture of license plates is none, or when it names a license agreement
/// (`LicenseAgreement.pdf`).
pub fn license_name(path: &str) -> Option<LicenseName> {
    let mut parts = path.rsplit('/');
    let written = parts.next().unwrap_or_default();
    let name = written.to_ascii_lowercase();
    if name == REUSE_FILE {
        return Some(LicenseName::Text);
    }
    let (stem, extension) = name.rsplit_once('.').unwrap_or((&name, ""));
    if SOURCE_EXTENSIONS.contains(&extension) {
        return None;
    }
    let in_license_folder = parts.any(|folder| LICENSE_FOLDERS.contains(&folder.to_ascii_lowercase().as_str()));
    if BINARY_EXTENSIONS.contains(&extension) {
        // an id alone says nothing of a picture, unless its folder says what the ids are
        let joined: String = words(stem).collect();
        let says = whole_name_says(stem)
            || AGREEMENTS.iter().any(|a| joined.contains(a))
            || (in_license_folder && COMMON_IDS.contains(&stem));
        return says.then_some(LicenseName::Unprinted);
    }
    let stem = if DOCUMENT_EXTENSIONS.contains(&extension) {
        stem
    } else {
        name.as_str()
    };
    let says = words(&name).any(|w| LICENSE_WORDS.contains(&w) || ATTRIBUTION_WORDS.contains(&w))
        || capitalized_parts(written)
            .iter()
            .any(|w| CAPITALIZED_WORDS.contains(&w.as_str()))
        || COMMON_IDS.contains(&stem)
        || in_license_folder;
    if says {
        Some(LicenseName::Text)
    } else if ["license", "licence", "licensing"].iter().any(|w| name.contains(w)) {
        Some(LicenseName::Unprinted)
    } else {
        None
    }
}

/// Whether `path` is named as a license file, printable or not: it is part of its package whatever its encoding.
pub fn is_license_file(path: &str) -> bool {
    license_name(path).is_some()
}

/// Whether `path` can be the text a declared license asks for: a text at the package's root that is named as a license
/// ([`LICENSE_PATH`], `LICENSE-MIT`, `COPYING`, `MIT.txt`), not only as an attribution (`NOTICE`, `REUSE.toml`), or a
/// text directly in a [`LICENSE_FOLDERS`] folder at the root (the REUSE layout's `LICENSES/<id>.txt`), a README or an
/// attribution aside.
pub fn is_license_text(path: &str) -> bool {
    if license_name(path) != Some(LicenseName::Text) {
        return false;
    }
    let lower = path.to_ascii_lowercase();
    let (folder, name) = match lower.split_once('/') {
        Some((folder, name)) => (Some(folder), name),
        None => (None, lower.as_str()),
    };
    let (stem, extension) = name.rsplit_once('.').unwrap_or((name, ""));
    let stem = if DOCUMENT_EXTENSIONS.contains(&extension) {
        stem
    } else {
        name
    };
    let says_license = COMMON_IDS.contains(&stem) || words(name).any(|w| LICENSE_WORDS.contains(&w));
    match folder {
        None => says_license,
        // any id is a text's name there, one this list does not hold too
        Some(folder) => {
            LICENSE_FOLDERS.contains(&folder)
                && !name.contains('/')
                && name != REUSE_FILE
                && (says_license || !words(name).any(|w| w == "readme" || ATTRIBUTION_WORDS.contains(&w)))
        }
    }
}

/// Whether a link at `path` hides license texts, since it is not read: a link named as a license file, or a linked
/// folder that holds them by its name.
pub fn link_hides_license(path: &str, folder: bool) -> bool {
    if folder {
        let name = path.rsplit('/').next().unwrap_or_default().to_ascii_lowercase();
        LICENSE_FOLDERS.contains(&name.as_str())
    } else {
        is_license_file(path)
    }
}
