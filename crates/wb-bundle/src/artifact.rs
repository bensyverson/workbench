//! What a page published as a Claude.ai artifact must declare to the host, computed from the page's capability set.

/// A host capability a page may use. The artifact host does nothing for one the page has not declared.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Capability {
    /// Saving a file: the Run view's Actions section and the Download button.
    Downloads,
    /// The in-page agent's model calls (the Ask box).
    Sample,
}

/// The capabilities every page uses today, until a Program's own set is derived from it.
pub const PAGE_SET: [Capability; 2] = [Capability::Downloads, Capability::Sample];

/// The JSON object an agent hands to `declare_capabilities` for `set`: one key per capability, in the host's order
/// (`downloads` before `sample`), each once however often `set` lists it.
pub fn declaration(set: &[Capability]) -> String {
    let mut sorted = set.to_vec();
    sorted.sort();
    sorted.dedup();
    let members: Vec<&str> = sorted
        .iter()
        .map(|c| match c {
            Capability::Downloads => "\"downloads\": true",
            Capability::Sample => "\"sample\": {}",
        })
        .collect();
    format!("{{{}}}", members.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_set_declares_downloads_and_sample() {
        assert_eq!(declaration(&PAGE_SET), r#"{"downloads": true, "sample": {}}"#);
    }

    #[test]
    fn a_set_declares_only_its_own_capabilities() {
        assert_eq!(declaration(&[Capability::Sample]), r#"{"sample": {}}"#);
        assert_eq!(declaration(&[Capability::Downloads]), r#"{"downloads": true}"#);
        assert_eq!(declaration(&[]), "{}");
    }

    #[test]
    fn order_and_repeats_do_not_change_the_declaration() {
        let a = declaration(&[Capability::Sample, Capability::Downloads, Capability::Sample]);
        assert_eq!(a, declaration(&PAGE_SET));
    }
}
