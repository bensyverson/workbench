//! The manifest's `license`: the syntax of an SPDX license expression. There is no SPDX list here, so
//! any identifier of the right shape passes.

/// The file at a package's root that holds the text of the license it declares.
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
