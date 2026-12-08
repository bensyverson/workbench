//! The single-file page embeds the thin layer's modules by name: a module `web/` imports that the bundle does not list
//! would be a reference error in the page (a published artifact), and every test over `web/` passes without it.

use std::path::Path;

#[test]
fn every_module_the_page_imports_is_in_the_bundle() {
    let web = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web");
    let page = wb_bundle::build(&[], &[], None);
    let mut missing = Vec::new();
    for name in [
        "boot.js",
        "host.js",
        "runner.js",
        "device-feed.js",
        "devices.js",
        "measure.js",
        "dom.js",
    ] {
        let text = std::fs::read_to_string(web.join(name)).expect("a web file");
        for line in text.lines().filter(|l| l.starts_with("import ")) {
            let Some(from) = line.split("from \"./").nth(1).and_then(|r| r.split('"').next()) else {
                continue;
            };
            let src = std::fs::read_to_string(web.join(from)).expect("an imported module");
            // the first exported name of the module stands for it: its definition is in the page
            let marker = src
                .lines()
                .find_map(|l| {
                    l.strip_prefix("export function ")
                        .or_else(|| l.strip_prefix("export const "))
                })
                .and_then(|r| r.split(['(', ' ', '=']).next());
            if let Some(m) = marker
                && !page.contains(&format!("function {m}"))
                && !page.contains(&format!("const {m}"))
            {
                missing.push(format!("{name} imports {from}, whose `{m}` is not in the page"));
            }
        }
    }
    assert!(missing.is_empty(), "{missing:?}");
}
