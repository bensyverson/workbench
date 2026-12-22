//! What a page published as a Claude.ai artifact must declare to the host, computed from the page's capability set.

use std::collections::{BTreeMap, BTreeSet};
use wb_base::{Value, canonical};

/// A host capability a page may use. The artifact host does nothing for one the page has not declared.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Capability {
    /// Saving a file: the Run view's Actions section and the Download button.
    Downloads,
    /// The in-page agent's model calls (the Ask box) and a Program's asks.
    Sample,
    /// `Sample` for a page whose `Model` constants search.
    SampleSearch,
    /// Values kept outside the page: a Program's `persist` fields (`host.store`).
    Db,
    /// The person's id, which the per-person `db` path needs (`data/users/<id>/`).
    User,
}

/// The capabilities every page uses today, until a Program's own set is derived from it.
pub const PAGE_SET: [Capability; 2] = [Capability::Downloads, Capability::Sample];

/// The capabilities a page publishing `set` must declare: what every page uses ([`PAGE_SET`]) and what each capability
/// the Program uses needs of an artifact host (`wb_host::DEFS`); `searches` says a `Model` constant of the Program asks
/// for web search. The one function from a Program's set to its declaration, with [`declaration`].
pub fn capabilities(set: &wb_host::CapabilitySet, searches: bool) -> Vec<Capability> {
    let mut all = PAGE_SET.to_vec();
    if searches {
        all.retain(|c| *c != Capability::Sample);
        all.push(Capability::SampleSearch);
    }
    all.extend(set.artifact_needs(&wb_host::DEFS).into_iter().map(|n| match n {
        wb_host::ArtifactNeed::Downloads => Capability::Downloads,
        wb_host::ArtifactNeed::Db => Capability::Db,
        wb_host::ArtifactNeed::User => Capability::User,
    }));
    all.sort();
    all.dedup();
    all
}

/// The JSON object an agent hands to `declare_capabilities` for `set`: one key per capability, in the host's order
/// (`downloads` before `sample`), each once however often `set` lists it.
pub fn declaration(set: &[Capability]) -> String {
    declaration_with_tools(set, &BTreeMap::new())
}

/// [`declaration`] for a page that calls `tools`, the names of each server's: an `mcp` key after the others, each server
/// and tool once, sorted. A page that calls none has no such key.
pub fn declaration_with_tools(set: &[Capability], tools: &BTreeMap<String, BTreeSet<String>>) -> String {
    let mut sorted = set.to_vec();
    sorted.sort();
    sorted.dedup();
    let mut members: Vec<String> = sorted
        .iter()
        .map(|c| match c {
            Capability::Downloads => "\"downloads\": true",
            Capability::Sample => "\"sample\": {}",
            Capability::SampleSearch => "\"sample\": {\"webSearch\": true}",
            Capability::Db => "\"db\": {}",
            Capability::User => "\"user\": {}",
        })
        .map(str::to_string)
        .collect();
    if !tools.is_empty() {
        let text = |s: &String| canonical(&Value::string(s.clone()));
        let servers: Vec<String> = tools
            .iter()
            .map(|(server, names)| {
                let names: Vec<String> = names.iter().map(text).collect();
                format!("{{\"server\": {}, \"tools\": [{}]}}", text(server), names.join(", "))
            })
            .collect();
        members.push(format!("\"mcp\": {{\"servers\": [{}]}}", servers.join(", ")));
    }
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

    fn caps(set: &[wb_host::Capability]) -> String {
        declaration(&capabilities(&set.iter().copied().collect(), false))
    }

    #[test]
    fn a_program_that_uses_nothing_declares_the_page_set() {
        assert_eq!(caps(&[]), declaration(&PAGE_SET));
        assert_eq!(
            caps(&[wb_host::Capability::Date]),
            declaration(&PAGE_SET),
            "a clock needs nothing of the host"
        );
    }

    #[test]
    fn a_kept_value_adds_db_and_user() {
        assert_eq!(
            caps(&[wb_host::Capability::Store]),
            r#"{"downloads": true, "sample": {}, "db": {}, "user": {}}"#
        );
    }

    #[test]
    fn a_program_that_saves_and_keeps_declares_each_need_once() {
        let both = caps(&[
            wb_host::Capability::FileSave,
            wb_host::Capability::Store,
            wb_host::Capability::Date,
        ]);
        assert_eq!(both, r#"{"downloads": true, "sample": {}, "db": {}, "user": {}}"#);
    }

    #[test]
    fn a_searching_model_declares_web_search_in_sample_s_place() {
        let asks = [wb_host::Capability::Model].into_iter().collect();
        assert_eq!(
            declaration(&capabilities(&asks, true)),
            r#"{"downloads": true, "sample": {"webSearch": true}}"#
        );
        assert_eq!(declaration(&capabilities(&asks, false)), declaration(&PAGE_SET));
    }

    #[test]
    fn order_and_repeats_do_not_change_the_declaration() {
        let a = declaration(&[Capability::Sample, Capability::Downloads, Capability::Sample]);
        assert_eq!(a, declaration(&PAGE_SET));
    }
}
