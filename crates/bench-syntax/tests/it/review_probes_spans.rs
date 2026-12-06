//! Reviewer probe (review-syntax46): every node's span covers its children's, over the goldens'
//! corpus, strings and seeded mutants.

use crate::common;

use bench_syntax::parse;
use common::{dump::dump, goldens, mutate};
use wb_base::Value;

/// Every node's `range` (UTF-16) lies inside the nearest ancestor that has one.
fn uncovered(v: &Value, parent: Option<[f64; 2]>, path: &str, out: &mut Vec<String>) {
    match v {
        Value::Array(items) => {
            for (i, x) in items.iter().enumerate() {
                uncovered(x, parent, &format!("{path}[{i}]"), out);
            }
        }
        Value::Object(m) => {
            let own = v.get("range").and_then(Value::as_array).and_then(|r| {
                let (a, b) = (r.first()?.as_f64()?, r.get(1)?.as_f64()?);
                Some([a, b])
            });
            let mut here = parent;
            if let Some([a, b]) = own {
                if a > b {
                    out.push(format!("{path}: inverted range {a}..{b}"));
                }
                if let Some([pa, pb]) = parent
                    && (a < pa || b > pb)
                {
                    out.push(format!("{path}: {a}..{b} outside parent {pa}..{pb}"));
                }
                here = Some([a, b]);
            }
            for (k, x) in m.iter() {
                if k != "range" && k != "loc" && k != "diagnostics" {
                    uncovered(x, here, &format!("{path}.{k}"), out);
                }
            }
        }
        _ => {}
    }
}

#[test]
fn every_node_span_covers_its_children() {
    common::big_stack(|| {
        let (corpus, strings, golden) = (goldens::corpus(), goldens::test_strings(), goldens::mutants());
        let pool = goldens::pool(&corpus, &strings);
        let mut all: Vec<String> = pool.clone();
        all.extend(mutate::mutants(&pool, golden.seed, golden.count));
        let (mut bad, mut clean_bad) = (Vec::new(), 0);
        for src in &all {
            let p = parse(src);
            let mut out = Vec::new();
            uncovered(dump(src, &p).get("tree").unwrap(), None, "tree", &mut out);
            if !out.is_empty() {
                if p.ok() {
                    clean_bad += 1;
                }
                if bad.len() < 8 {
                    bad.push(format!(
                        "{:?}: {:?}",
                        src.chars().take(60).collect::<String>(),
                        &out[..out.len().min(3)]
                    ));
                }
            }
        }
        assert!(
            bad.is_empty(),
            "{clean_bad} clean parses; examples:\n{}",
            bad.join("\n")
        );
    });
}
