//! Regression tests found in review (rev55e): S116 against a union input's case limits and shared queue,
//! conversions into a union case, and the matrices that showed the rest sound.
use crate::common;
use common::*;

fn plates(steps: &str) -> wb_workbench::Composition {
    file("let p = Plates()\nlet q = Plates()\n", &["p", "q"], steps)
}

fn conv(c: &wb_workbench::Composition) -> Vec<(String, Vec<f64>, Vec<f64>, String)> {
    let r = c.record.as_ref().expect("record");
    r.wires
        .iter()
        .flat_map(|w| {
            w.conversions
                .iter()
                .map(|c| (c.field.clone(), c.scale.clone(), c.offset.clone(), c.kind.clone()))
        })
        .collect()
}

const CHAIN: &str = "  .edge(from: p.frame.a, to: q.frame.a, scale: [2.0], offset: [1.0])\n\
         .edge(from: q.frame.a, to: p.frame.b, scale: [3.0], offset: [5.0])\n\
         .edge(from: p.frame.b, to: q.frame.b, scale: [7.0], offset: [11.0])";

#[test]
fn chain_forward() {
    let c = plates(&format!("  .wire(from: p.out.reading, to: q.in.want_metric)\n{CHAIN}"));
    println!("{}", describe(&c));
    for x in conv(&c) {
        println!("{x:?}");
    }
}

#[test]
fn chain_inverse() {
    let c = plates(&format!("  .wire(from: q.out.reading, to: p.in.want_metric)\n{CHAIN}"));
    println!("{}", describe(&c));
    for x in conv(&c) {
        println!("{x:?}");
    }
}

#[test]
fn cycle() {
    let c = plates(&format!(
        "  .wire(from: p.out.reading, to: q.in.want_metric)\n{CHAIN}\n.edge(from: p.frame.a, to: q.frame.b, scale: [42.0], offset: [67.0])"
    ));
    println!("agree: {}", describe(&c));
    let c = plates(&format!(
        "  .wire(from: p.out.reading, to: q.in.want_metric)\n{CHAIN}\n.edge(from: p.frame.a, to: q.frame.b, scale: [42.0], offset: [68.0])"
    ));
    println!("disagree: {}", describe(&c));
}

#[test]
fn mm_to_m_unit_and_own() {
    let c = plates(
        "  .wire(from: p.out.reading, to: q.in.want_metric)\n\
         .edge(from: p.frame.a, to: q.frame.b, scale: [0.001], offset: [4.0])",
    );
    println!("{}", describe(&c));
    for x in conv(&c) {
        println!("{x:?}");
    }
}

fn q116(pp: u8, qp: u8, from: &str, to: &str, opt: &str) -> String {
    let c = hub_paced(
        &format!(".pace({pp})"),
        &format!(".pace({qp})"),
        &format!("  .wire(from: p.out.{from}, to: q.in.{to}{opt})"),
    );
    let q = c.record.as_ref().and_then(|r| r.wires[0].queue.clone());
    format!(
        "p{pp} q{qp} {from}->{to}{opt}: queue {q:?} diag [{}]",
        describe(&c)
            .lines()
            .next()
            .unwrap_or("")
            .chars()
            .take(60)
            .collect::<String>()
    )
}

#[test]
fn s116_matrix() {
    for (pp, qp) in [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2), (2, 0), (2, 1), (2, 2)] {
        for (f, t) in [
            ("sent", "a"),
            ("sent", "small"),
            ("few", "small"),
            ("sent", "keep"),
            ("few", "a"),
        ] {
            println!("{}", q116(pp, qp, f, t, ""));
        }
    }
    println!("{}", q116(2, 1, "sent", "a", ", overflow: .keepLast"));
    println!("{}", q116(2, 1, "sent", "a", ", delay: true"));
}

const BUS: &str = r#"bench 1

union Ev { add(n: int, w: f64), clear(n: int, w: f64) }

export builder Bus {
  x: int = 0,
}

record State {
  count: int = 0,
}

pub language Bus {
  fn init(p: Bus) -> State {
    return State()
  }

  fn step(st: inout State, p: Bus, ev: [Ev max 8, add max 2]) {
    st.count += 1
  }
}
"#;

fn bus(parts: &str, wires: &str) -> wb_workbench::Composition {
    let m = packages().with_package("bus", BUS);
    let text = format!(
        "bench 1\nuse \"workbench\" {{ Workbench }}\nuse \"hub\" {{ Hub }}\nuse \"bus\" {{ Bus }}\nlet p = Hub()\nlet q = Hub()\nlet b = Bus()\npub let w = Workbench()\n  .part(p)\n  .part(q)\n  .part(b)\n{wires}{parts}  .show(p)\n"
    );
    compose_in(&m, &text, "w")
}

#[test]
fn s116_a_case_with_its_own_max_is_held_to_it() {
    let c = bus("", "  .wire(from: p.out.sent, to: b.in.add)\n");
    only(&c, "S116", "2");
}

#[test]
fn s116_ok_a_case_with_its_own_max_that_the_bound_fits() {
    clean(&bus(
        "",
        "  .wire(from: p.out.few, to: b.in.add)\n  .wire(from: q.out.few, to: b.in.clear)\n",
    ));
    clean(&bus("", "  .wire(from: q.out.sent, to: b.in.clear)\n"));
}

#[test]
fn s116_cases_of_one_port_share_its_total() {
    // Each wire alone fits the total of 8 (and the case's own max); together they can hold 9.
    let c = bus(
        "",
        "  .wire(from: p.out.few, to: b.in.add)\n  .wire(from: q.out.sent, to: b.in.clear)\n",
    );
    only(&c, "S116", "9 records");
}

const MEAS: &str = r#"bench 1

use "units" { mm, m }

record Meas { len: f64 @ mm }
record Raw { len: f64 }
union Cmd { add(len: f64 @ m), clear }

export builder Meter {
  x: int = 0,
}

record State {
  count: int = 0,
}

pub language Meter {
  fn init(p: Meter) -> State {
    return State()
  }

  fn step(st: inout State, p: Meter, ev: [Cmd max 8], out_events: inout [Meas max 2], raw_events: inout [Raw max 2]) {
    st.count += 1
  }

  fn text(st: State, p: Meter) -> String {
    return "meter {st.count}"
  }
}
"#;

fn meter(wire: &str) -> wb_workbench::Composition {
    let m = packages().with_package("meas", MEAS);
    let text = format!(
        "bench 1\nuse \"workbench\" {{ Workbench }}\nuse \"meas\" {{ Meter }}\nlet p = Meter()\nlet q = Meter()\npub let w = Workbench()\n  .part(p)\n  .part(q)\n{wire}\n  .show(p)\n"
    );
    compose_in(&m, &text, "w")
}

#[test]
fn frames_a_tagged_field_into_a_union_case_converts() {
    let c = meter("  .wire(from: p.out.out_events, to: q.in.add)");
    clean(&c);
    let got = conv(&c);
    assert_eq!(
        got,
        [("len".to_string(), vec![0.001], vec![0.0], "quantity".to_string())]
    );
}

#[test]
fn s252_an_untagged_field_into_a_tagged_union_case() {
    let c = meter("  .wire(from: p.out.raw_events, to: q.in.add)");
    only(&c, "S252", "len");
}

#[test]
fn set_of_a_tagged_field() {
    let c = plates(
        "  .wire(from: p.out.lens, to: q.in.want_reading)\n\
         .set(q.in.want_reading.at, 3.0)",
    );
    println!("{}", describe(&c));
    for x in conv(&c) {
        println!("{x:?}");
    }
}
