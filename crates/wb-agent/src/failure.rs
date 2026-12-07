//! What the page does about a `sample` error, by its code (`SampleErrorCode`).

/// What a page does: `Hide` the feature for the view, `Tell` the person and keep the control, say nothing (`Silent`), or
/// call it the page's own `Bug`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureAct {
    Hide,
    Tell,
    Silent,
    Bug,
}

/// Every `SampleErrorCode`.
pub const SAMPLE_FAILURES: &[(&str, FailureAct)] = &[
    ("not_granted", FailureAct::Hide),
    ("sampling_disabled", FailureAct::Hide),
    ("not_declared", FailureAct::Hide),
    ("capability_disabled", FailureAct::Hide),
    ("capability_removed", FailureAct::Hide),
    // the request is a page tool: with no tools there is nothing to offer
    ("tools_unavailable", FailureAct::Hide),
    ("rate_limited", FailureAct::Tell),
    ("session_expired", FailureAct::Tell),
    ("image_rejected", FailureAct::Tell),
    ("refused", FailureAct::Tell),
    ("empty_completion", FailureAct::Tell),
    ("invalid_json", FailureAct::Tell),
    ("upstream_error", FailureAct::Tell),
    ("cancelled", FailureAct::Silent),
    ("invalid_request", FailureAct::Bug),
    ("prompt_too_large", FailureAct::Bug),
    ("transform_error", FailureAct::Bug),
    ("queue_overflow", FailureAct::Bug),
    // the page passes no images
    ("images_unavailable", FailureAct::Bug),
];

const NOTICES: &[(&str, &str)] = &[
    (
        "rate_limited",
        "Claude is not taking more requests for now. Try again later.",
    ),
    (
        "session_expired",
        "Your Claude session has expired. Sign in again, then ask.",
    ),
    ("image_rejected", "Claude did not accept an image. Try again."),
    ("refused", "Claude declined this request. Ask for something different."),
    ("empty_completion", "Claude wrote no answer. Ask for something simpler."),
    ("invalid_json", "Claude's answer could not be read. Try again."),
    (
        "upstream_error",
        "The connection to Claude failed, so the answer may be unfinished. Try again.",
    ),
];
const USAGE_LIMIT: &str = "You have reached your Claude usage limit. Try again after it resets.";

/// Said when the feature is taken away from a request that had changed the text.
pub const GONE: &str = "Claude is no longer available here. This request had changed the text.";

/// A rejected `sample`, as the page treats it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub act: FailureAct,
    /// The code in the table: an unknown one is `upstream_error`.
    pub code: String,
    /// What to tell the person, for a `Tell` or a `Bug`.
    pub notice: Option<String>,
    /// What may stay on screen as the answer.
    pub text: String,
}

/// A rejected `sample`'s `code`, `reason` and `text`. Anything that is no error of the contract's is an `upstream_error`.
pub fn failure_of(code: Option<&str>, reason: Option<&str>, text: Option<&str>) -> Failure {
    let known = code.and_then(|c| SAMPLE_FAILURES.iter().find(|(n, _)| *n == c));
    let (code, act) = known.map_or(("upstream_error", FailureAct::Tell), |(n, a)| (*n, *a));
    let notice = match act {
        FailureAct::Tell if code == "rate_limited" && reason == Some("usage_limit") => Some(USAGE_LIMIT.to_string()),
        FailureAct::Tell => NOTICES.iter().find(|(n, _)| *n == code).map(|(_, m)| (*m).to_string()),
        FailureAct::Bug => Some(format!(
            "This page has a bug, so Claude could not finish the request ({code})."
        )),
        _ => None,
    };
    // a refused answer is withdrawn
    let text = if code == "refused" { "" } else { text.unwrap_or("") };
    Failure {
        act,
        code: code.to_string(),
        notice,
        text: text.to_string(),
    }
}
