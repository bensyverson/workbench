//! Legal, unique identifiers.

use bench_gpu::names::{identifier_problem, safe_name};
use std::collections::HashSet;

fn name(raw: &str, taken: &mut HashSet<String>) -> String {
    safe_name(raw, taken)
}

#[test]
fn a_bench_name_becomes_a_legal_one() {
    let mut t = HashSet::new();
    assert_eq!(name("lambda λ@0:382", &mut t), "lambda_0_382");
    assert_eq!(name("f.0", &mut t), "f_0");
    assert_eq!(name("9lives", &mut t), "_9lives");
    assert_eq!(name("", &mut t), "v");
    assert_eq!(name("é", &mut t), "v_");
}

#[test]
fn words_glsl_owns_and_the_emitters_prefixes_are_moved_aside() {
    let mut t = HashSet::new();
    assert_eq!(name("float", &mut t), "float_");
    assert_eq!(name("float", &mut t), "float_1");
    assert_eq!(name("texture", &mut t), "texture_");
    assert_eq!(name("main", &mut t), "main_");
    assert_eq!(name("u_k", &mut t), "x_u_k");
    assert_eq!(name("wb_end1", &mut t), "x_wb_end1");
    assert_eq!(name("gl_Position", &mut t), "x_gl_Position");
    assert_eq!(name("a__b", &mut t), "a_b");
}

#[test]
fn a_taken_name_gets_a_number() {
    let mut t = HashSet::new();
    let names: Vec<String> = (0..4).map(|_| name("x", &mut t)).collect();
    assert_eq!(names, ["x", "x_", "x_1", "x_2"]);
    // Whatever it makes passes the verifier's rule.
    for n in &names {
        assert_eq!(identifier_problem(n), None, "{n}");
    }
}

#[test]
fn identifier_problems_are_named() {
    assert!(identifier_problem("9a").is_some());
    assert!(identifier_problem("a b").is_some());
    assert!(identifier_problem("a__b").unwrap().contains("double underscore"));
    assert!(identifier_problem("vec3").unwrap().contains("keyword"));
    assert!(identifier_problem("mix").unwrap().contains("built-in"));
    assert!(identifier_problem("wb_x").unwrap().contains("wb_"));
    assert_eq!(identifier_problem("color_2"), None);
}
