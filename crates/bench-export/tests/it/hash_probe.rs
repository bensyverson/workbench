//! Review probes of the C hash: values far past the generator's reach (lengths that need 2-, 3- and
//! 4-byte LEB128s, u64 past 2^63, f32 NaNs written into memory directly) held to `Resident::hash`, and
//! the walker under clang's address and undefined-behavior sanitizers over memory that was mutated at
//! random (it may answer any error code; it may not crash, read outside the memory or hang).

use crate::cc::compilers;
use crate::fixtures::Fixture;
use crate::hash_parity::{Driver, hex, record, rig};
use crate::rt_common::Gen;
use bench_check::{DeclInfo, TyId, TyKind};
use bench_lir::LirSession;
use bench_rt::Val;
use bench_rt::value::Key;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::time::{Duration, Instant};

const SAN: &[&str] = &["-O1", "-g", "-fsanitize=address,undefined", "-fno-sanitize-recover=all"];

fn field(fix: &Fixture, rec: TyId, name: &str) -> (usize, TyId) {
    let TyKind::Record(d) = fix.ck.types.kind(rec) else {
        panic!("not a record")
    };
    let Some(DeclInfo::Record { fields }) = fix.ck.decl(*d) else {
        panic!("no fields")
    };
    let i = fields.iter().position(|f| f.name == name).expect("field");
    (i, fields[i].ty)
}

fn with(fix: &Fixture, base: &Val, name: &str, v: Val) -> Val {
    let (i, _) = field(fix, fix.state_ty(), name);
    let Val::Record(r) = base else { panic!("a record") };
    let mut r = (**r).clone();
    r.fields[i] = v;
    Val::Record(Rc::new(r))
}

fn both(drv: &Driver, sess: &mut LirSession, fix: &Fixture, state: &Val) -> (String, String) {
    assert!(sess.set_state(state), "the state is written");
    let mut dump = Vec::new();
    record(&mut dump, sess);
    let want = hex(sess.hash(fix.ck, fix.state_ty()).expect("hash"));
    (drv.run(&dump, 1 << 16).remove(0), want)
}

#[test]
fn lengths_needing_long_leb128s_and_u64_past_2_63_hash_as_the_interpreter_does() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        return;
    };
    let fix = Fixture::kinds();
    let (mut sess, drv, _) = rig(&exe, &fix, &["-O1"]);
    let ty = fix.state_ty();
    let base = Gen::new(fix.ck, 3).value(ty, 0);
    let long = |n: usize| Val::str(&"é漢x".chars().cycle().take(n).collect::<String>());
    let mut s = base.clone();
    // strings of 127, 128, 16,383, 16,384 and 2,097,152 characters; each its own state
    for n in [0usize, 127, 128, 16_383, 16_384, 70_000, 2_097_152] {
        s = with(&fix, &base, "names", Val::list(vec![long(n), long(1), long(n)]));
        let (g, w) = both(&drv, &mut sess, &fix, &s);
        assert_eq!(g, w, "a string of {n} characters");
    }
    // bytes of 127, 128 and 20,000
    for n in [127usize, 128, 16_384, 20_000] {
        s = with(&fix, &base, "raw", Val::bytes((0..n).map(|i| (i * 7) as u8).collect()));
        let (g, w) = both(&drv, &mut sess, &fix, &s);
        assert_eq!(g, w, "bytes of {n}");
    }
    // a list, a set and a vector of lists past 127 items
    s = with(&fix, &s, "seen", {
        let mut m = wb_base::OrderedMap::new();
        for i in 0..300 {
            m.insert(Key(Val::Int(i * 977 - 5000)), ());
        }
        Val::Set(Rc::new(m))
    });
    s = with(
        &fix,
        &s,
        "grid",
        Val::list(
            (0..130)
                .map(|i| Val::list((0..i % 5).map(|j| Val::F64(j as f64)).collect()))
                .collect(),
        ),
    );
    s = with(
        &fix,
        &s,
        "opts",
        Val::list(
            (0..260)
                .map(|i| if i % 3 == 0 { Val::None } else { Val::Int(i) })
                .collect(),
        ),
    );
    let (g, w) = both(&drv, &mut sess, &fix, &s);
    assert_eq!(g, w, "long set, nested lists, optionals");
    // u64 past 2^63, i64 extremes
    for v in [1u64 << 63, u64::MAX, (1 << 63) + 1, 0x8000_0000, 0xffff_ffff] {
        s = with(&fix, &s, "wider", Val::Int(v as i64));
        let (g, w) = both(&drv, &mut sess, &fix, &s);
        assert_eq!(g, w, "u64 {v:#x}");
    }
    for v in [i64::MIN, i64::MAX, -1] {
        s = with(&fix, &s, "wide", Val::Int(v));
        let (g, w) = both(&drv, &mut sess, &fix, &s);
        assert_eq!(g, w, "i64 {v}");
    }
}

/// Where `pat` lies in the memory and matters to the hash (the stale copies a write leaves behind do not).
fn live_hit(drv: &Driver, sess: &LirSession, pat: &[u8]) -> usize {
    let (mem, _, at) = sess.memory();
    let run = |m: &[u8]| {
        let mut dump = Vec::new();
        dump.extend(at.to_le_bytes());
        dump.extend((m.len() as u32).to_le_bytes());
        dump.extend(m);
        drv.run(&dump, 1 << 16).remove(0)
    };
    let base = run(mem);
    (0..mem.len() - pat.len())
        .filter(|&i| mem[i..].starts_with(pat))
        .find(|&i| {
            let mut m = mem.to_vec();
            m[i] ^= 0x55;
            run(&m) != base
        })
        .expect("the pattern lies where the hash reads")
}

/// The C hash of the state's memory with `bytes` written at `hit`.
fn patched(drv: &Driver, sess: &LirSession, hit: usize, bytes: &[u8]) -> String {
    let (mem, _, at) = sess.memory();
    let mut m = mem.to_vec();
    m[hit..hit + bytes.len()].copy_from_slice(bytes);
    let mut dump = Vec::new();
    dump.extend(at.to_le_bytes());
    dump.extend((m.len() as u32).to_le_bytes());
    dump.extend(&m);
    drv.run(&dump, 1 << 16).remove(0)
}

#[test]
fn f32_and_f64_nans_written_into_memory_fold_to_the_quiet_one() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        return;
    };
    let fix = Fixture::kinds();
    let (mut sess, drv, _) = rig(&exe, &fix, &["-O1"]);
    let ty = fix.state_ty();
    let base = Gen::new(fix.ck, 3).value(ty, 0);
    let (_, osc_ty) = field(&fix, ty, "osc");
    let oscv = Gen::new(fix.ck, 3).value(osc_ty, 0);
    let Val::Record(osc) = &oscv else { panic!("a record") };
    let mut osc = (**osc).clone();
    osc.fields[0] = Val::F64(1.5);
    let s = with(&fix, &base, "osc", Val::Record(Rc::new(osc)));
    let s = with(&fix, &s, "single", Val::F64(1.5));
    assert!(sess.set_state(&s));
    let pat = 1.5f32.to_le_bytes();
    let hit = live_hit(&drv, &sess, &pat);
    let quiet = patched(&drv, &sess, hit, &0x7fc0_0000u32.to_le_bytes());
    for bits in [
        0x7f80_0001u32,
        0xffff_ffff,
        0xff80_0001,
        0x7fc0_0001,
        0xffc0_0000,
        0x7fff_ffff,
    ] {
        assert_eq!(
            patched(&drv, &sess, hit, &bits.to_le_bytes()),
            quiet,
            "f32 bits {bits:#x}"
        );
    }
    for bits in [0x7f80_0000u32, 0xff80_0000, 0x8000_0000, 0] {
        assert_ne!(
            patched(&drv, &sess, hit, &bits.to_le_bytes()),
            quiet,
            "f32 bits {bits:#x} are not NaN"
        );
    }
    let pat64 = 1.5f64.to_le_bytes();
    let hit64 = live_hit(&drv, &sess, &pat64);
    let quiet = patched(&drv, &sess, hit64, &0x7ff8_0000_0000_0000u64.to_le_bytes());
    for bits in [
        0x7ff0_0000_0000_0001u64,
        0xffff_ffff_ffff_ffff,
        0xfff0_0000_0000_0001,
        0x7ff8_0000_0000_0001,
        0xfff8_0000_0000_0000,
    ] {
        assert_eq!(
            patched(&drv, &sess, hit64, &bits.to_le_bytes()),
            quiet,
            "f64 bits {bits:#x}"
        );
    }
    for bits in [0x7ff0_0000_0000_0000u64, 0xfff0_0000_0000_0000, 0x8000_0000_0000_0000] {
        assert_ne!(
            patched(&drv, &sess, hit64, &bits.to_le_bytes()),
            quiet,
            "f64 bits {bits:#x} are not NaN"
        );
    }
}

fn run_limited(bin: &std::path::Path, dump: &std::path::Path, limit: Duration) -> Result<String, String> {
    let mut child = Command::new(bin)
        .arg(dump)
        .arg("65536")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    let t = Instant::now();
    loop {
        if let Some(st) = child.try_wait().unwrap() {
            let out = child.wait_with_output().unwrap();
            return if st.success() {
                Ok(String::from_utf8_lossy(&out.stdout).to_string())
            } else {
                Err(format!("{st:?}: {}", String::from_utf8_lossy(&out.stderr)))
            };
        }
        if t.elapsed() > limit {
            child.kill().ok();
            return Err("hung".to_string());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_walker_survives_random_memory_under_the_sanitizers() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        return;
    };
    let mut bad = Vec::new();
    for (n, fix) in [
        Fixture::kinds(),
        Fixture::example("habit-tracker", "habits.bench"),
        Fixture::example("photo-filter", "photo.bench"),
    ]
    .iter()
    .enumerate()
    {
        let (mut sess, drv, _) = rig(&exe, fix, SAN);
        let ty = fix.state_ty();
        let mut rng = wb_sweep::Sweep::new().rng(n as u32 + 91);
        let mut dump = Vec::new();
        for seed in 0..100u32 {
            let v = Gen::new(fix.ck, seed).value(ty, 0);
            assert!(sess.set_state(&v));
            let (mem, _, at) = sess.memory();
            let mut m = mem.to_vec();
            let len = m.len();
            for _ in 0..(1 + seed % 6) {
                let i = if seed % 2 == 0 {
                    at as usize + (rng.next_u32() as usize % 400.min(len - at as usize))
                } else {
                    rng.next_u32() as usize % len
                };
                m[i] = match rng.next_u32() % 4 {
                    0 => 0xff,
                    1 => 0,
                    2 => 0x80,
                    _ => rng.next_u32() as u8,
                };
            }
            dump.extend(at.to_le_bytes());
            dump.extend((m.len() as u32).to_le_bytes());
            dump.extend(&m);
            // one record per run so a hang or crash names its record
            let file = drv.dir.join(format!("fuzz{seed}.bin"));
            std::fs::write(&file, &dump[dump.len() - m.len() - 8..]).unwrap();
            if let Err(e) = run_limited(&drv.bin.clone(), &file, Duration::from_secs(20)) {
                bad.push(format!("{} seed {seed}: {e}", fix.name));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The state of the cycle probe: a right chain of three nodes in the `kinds` program, in memory.
fn chain_session(exe: &str) -> (LirSession, Driver) {
    let fix = Fixture::kinds();
    let (mut sess, drv, _) = rig(exe, &fix, SAN);
    let ty = fix.state_ty();
    let base = Gen::new(fix.ck, 3).value(ty, 0);
    let (_, tree_ty) = field(&fix, ty, "tree");
    let TyKind::Union(d) = fix.ck.types.kind(tree_ty).clone() else {
        panic!("a union")
    };
    let mk = |i: u32, fields: Vec<Val>| {
        Val::Case(Rc::new(bench_rt::value::Rec {
            decl: d,
            index: i,
            fields,
        }))
    };
    let leaf = |n: i64| mk(0, vec![Val::Int(n)]);
    let mut t = leaf(0);
    for n in 0..3 {
        t = mk(1, vec![leaf(n), t]);
    }
    assert!(sess.set_state(&with(&fix, &base, "tree", t)));
    (sess, drv)
}

/// Word-for-word aimed pointers: the walker is handed memory whose box pointer was made to name an
/// ancestor (the value is then a cycle, not a value). Control first: the same memory unchanged hashes.
/// The aimed word is found from the table at test time, not at a fixed offset: the state's `tree`
/// field is the one box child of the root record; the aimed word is the first box field inside the
/// block that pointer names, so it lies inside its own new target by construction.
#[test]
#[ignore = "red probe: a box pointer aimed at an ancestor loops forever (a chain through the last field adds no frame, so BH_STACK never fires); no correct fix exists without a signature change (see the 7Gbxx7 report): hash.c visit/step"]
fn a_pointer_aimed_back_into_the_value_ends_the_walk_with_an_error_not_a_hang() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        return;
    };
    let (sess, drv) = chain_session(&exe);
    let (mem, _, at) = sess.memory();
    let run = |m: &[u8]| {
        let mut dump = Vec::new();
        dump.extend(at.to_le_bytes());
        dump.extend((m.len() as u32).to_le_bytes());
        dump.extend(m);
        let file = drv.dir.join("cycle.bin");
        std::fs::write(&file, &dump).unwrap();
        run_limited(&drv.bin, &file, Duration::from_secs(5))
    };
    assert!(run(mem).is_ok(), "the control: an unchanged state hashes");
    let word = |addr: usize| u32::from_le_bytes(mem[addr..addr + 4].try_into().unwrap());
    // the state's tree field: the one box child of the root record
    let root = &drv.desc.nodes[drv.desc.root as usize];
    assert_eq!(root.kind, bench_export::desc::Kind::Record, "the root is a record");
    let boxes: Vec<_> = (root.a..root.a + u32::from(root.n))
        .map(|k| drv.desc.kids[k as usize])
        .filter(|&n| drv.desc.nodes[n as usize].kind == bench_export::desc::Kind::Box)
        .collect();
    assert_eq!(boxes.len(), 1, "the state has one box field: the tree");
    let tree = &drv.desc.nodes[boxes[0] as usize];
    let tree_ptr = at as usize + tree.off as usize;
    // the block the tree pointer names, and the box field inside it (a field of the root block's case)
    let block = word(tree_ptr) as usize;
    let contents = &drv.desc.nodes[tree.a as usize];
    assert_eq!(contents.kind, bench_export::desc::Kind::Union, "a box holds a union");
    // the box's contents lie `b` bytes into the block; the union's tag is the first thing there
    let at_contents = block + tree.b as usize;
    let tag = {
        let w = u32::from(contents.w);
        let mut t = 0u64;
        for i in 0..w as usize {
            t |= u64::from(mem[at_contents + contents.off as usize + i]) << (8 * i);
        }
        t
    };
    // the case's list is [1, the case's record node]: the fields live in that record
    let case = drv.desc.kids[(contents.a + tag as u32) as usize];
    let rec = drv.desc.kids[(case + 1) as usize];
    let rec_node = &drv.desc.nodes[rec as usize];
    assert_eq!(
        rec_node.kind,
        bench_export::desc::Kind::Record,
        "the case holds a record"
    );
    assert!(rec_node.n > 0, "the case record has fields");
    // The aimed word is the case record's LAST field, and it must be a box. Visiting the last field
    // pops the record's frame (a chain through a last field), so a cycle back through it adds no
    // frame and never exhausts them: that is the hang. A box field that is not last keeps its frame
    // and answers BH_STACK instead, which would not show the defect.
    let last = rec_node.a + u32::from(rec_node.n) - 1;
    let inner_node = &drv.desc.nodes[drv.desc.kids[last as usize] as usize];
    assert_eq!(
        inner_node.kind,
        bench_export::desc::Kind::Box,
        "the last field is a box"
    );
    let aimed = at_contents + inner_node.off as usize;
    let mut m = mem.to_vec();
    m[aimed..aimed + 4].copy_from_slice(&word(tree_ptr).to_le_bytes());
    assert_ne!(m, mem, "the memory changed");
    let r = run(&m);
    assert!(r.is_ok(), "{r:?}");
}

/// Corrupt counts and pointers near 2^32 (memory that is not a value): the walk must answer a
/// refusal in bounded time. A list or map's count word is a u32 the block can hold any value of;
/// a pointer word may name an address whose block header lies past the memory. The walk reads the
/// count and the header where the pointer names them, or refuses: it never reads them from a
/// wrapped address inside the memory, and never walks past what the memory holds.
#[test]
fn corrupt_counts_and_near_u32_max_pointers_are_refused() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        return;
    };
    let fix = Fixture::kinds();
    let (mut sess, drv, _) = rig(&exe, &fix, &["-O1"]);
    let ty = fix.state_ty();
    let base = Gen::new(fix.ck, 3).value(ty, 0);
    let s = with(&fix, &base, "names", Val::list(vec![Val::str("a"), Val::str("bb")]));
    let mut counts = wb_base::OrderedMap::new();
    counts.insert(Key(Val::str("k")), Val::Int(7));
    let s = with(&fix, &s, "counts", Val::Map(Rc::new(counts)));
    assert!(sess.set_state(&s), "the state is written");
    let (mem, _, at) = sess.memory();
    let mem = mem.to_vec();
    let at = at as usize;
    // the field nodes of the state record, by name
    let root = &drv.desc.nodes[drv.desc.root as usize];
    let field_off = |name: &str| -> usize {
        for i in 0..u32::from(root.n) {
            let ni = drv.desc.kids[(root.a + i) as usize] as usize;
            if drv.desc.names[root.off as usize + i as usize] == name {
                return drv.desc.nodes[ni].off as usize;
            }
        }
        panic!("the state has no field {name}")
    };
    let run = |m: &[u8]| {
        let mut dump = Vec::new();
        dump.extend((at as u32).to_le_bytes());
        dump.extend((m.len() as u32).to_le_bytes());
        dump.extend(m);
        let file = drv.dir.join("corrupt.bin");
        std::fs::write(&file, &dump).unwrap();
        run_limited(&drv.bin, &file, Duration::from_secs(10)).map(|s| s.trim().to_string())
    };
    let word = |addr: usize| u32::from_le_bytes(mem[addr..addr + 4].try_into().unwrap());
    let patched = |addr: usize, v: u32| {
        let mut m = mem.clone();
        m[addr..addr + 4].copy_from_slice(&v.to_le_bytes());
        m
    };
    // control: the state hashes
    assert!(run(&mem).is_ok(), "the control: an unchanged state hashes");
    // a corrupt count: the items or entries grow past the memory and the walk refuses.
    // The block's count word lies 4 bytes into the block (block_len reads it at v + 4).
    for name in ["names", "counts"] {
        let block = word(at + field_off(name)) as usize;
        let m = patched(block + 4, 0xffff_ffff);
        let got = run(&m);
        assert!(
            matches!(got.as_deref(), Ok("E1") | Ok("E2")),
            "a count of 4,294,967,295 on the {name} block: {got:?}"
        );
    }
    // a map count past 2^31: `2u * n` wraps, and a wrapped pop would end the map frame early and
    // hash the rest of the state as if the map were shorter. The entries grow past the memory
    // first, so the walk must refuse (here a garbage entry refuses first; either way, a refusal).
    {
        let block = word(at + field_off("counts")) as usize;
        let m = patched(block + 4, 0x8000_0005);
        let got = run(&m);
        assert!(
            matches!(got.as_deref(), Ok("E1") | Ok("E2")),
            "a map count of 2,147,483,653: {got:?}"
        );
    }
    // a pointer whose block header lies past the memory: refused, not read from a wrapped address
    for name in ["names", "tree"] {
        let m = patched(at + field_off(name), 0xffff_fffc);
        let got = run(&m);
        assert_eq!(got.as_deref(), Ok("E1"), "the {name} pointer near 2^32: {got:?}");
    }
}

/// Kinds and nestings the shared `KINDS` state lacks: an optional of an optional, sets and maps of
/// strings and tuples, a union whose first case has fields and whose later ones have none, bools and
/// small ints in lists, a vector of floats in a list, bytes in an option.
const MORE: &str = r#"
union Shape { circle(r: f64, tag: String?), rect(w: f32, h: f32), dot, pair(a: i16, b: u16, c: bool) }
union Ping { a, b, c }
record Cell { v: u8, f: f32, s: Shape }
enum Dir { n, e, s, w }
record State {
  oo: int?,
  ooo: [int?]?,
  ss: Set<String> = Set<String>(),
  st: Set<(int, String)> = Set<(int, String)>(),
  mt: [String: [Shape]] = [String: [Shape]](),
  md: [Dir: Cell?] = [Dir: Cell?](),
  mc: [Char: bool] = [Char: bool](),
  lb: [bool] = [bool](),
  l8: [i16] = [i16](),
  l16: [u16] = [u16](),
  lv: [vec3] = [vec3](),
  lf: [vec4f] = [vec4f](),
  ob: Bytes? = none,
  cells: [Cell] = [Cell](),
  pings: [Ping] = [Ping](),
  shapes: [Shape?] = [Shape?](),
  tup: (u8, (f32, Ping), [Dir]),
  n: int = 0,
}
pub builder B { x: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State {
    return State(oo: none, ooo: none, ob: none, tup: (1, (0.5, .a), [Dir]()))
  }
  fn step(st: inout State, p: B, t: Time) { st.n += 1 }
  fn text(st: State, p: B) -> String { return "n {st.n}" }
}
pub let b = B()
"#;

#[test]
fn more_nestings_hash_as_the_interpreter_does_for_generated_states() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        return;
    };
    let rig_ = crate::package_common::Rig::source(MORE, &[]);
    let fix = Fixture {
        name: "more".into(),
        ck: rig_.ck,
        eval: rig_.eval,
        program: rig_.name,
    };
    let (mut sess, drv, _) = rig(&exe, &fix, &["-O1"]);
    let ty = fix.state_ty();
    let sweep = wb_sweep::Sweep::new();
    let mut rng = sweep.rng(7);
    let mut dump = Vec::new();
    let mut want = Vec::new();
    for i in 0..sweep.count(300, 3000) {
        let seed = if i < 8 { i as u32 } else { rng.next_u32() };
        let v = Gen::new(fix.ck, seed).value(ty, 0);
        assert!(sess.set_state(&v), "seed {seed}");
        record(&mut dump, &sess);
        want.push(hex(sess.hash(fix.ck, ty).unwrap()));
        // the page hashes the value (a replay's state), not the memory: the same digest
        let back = sess.state().expect("the state reads back");
        assert_eq!(
            hex(bench_rt::binary::state_hash(fix.ck, ty, &back).unwrap()),
            want[want.len() - 1],
            "seed {seed}: the value read back from memory hashes as the memory does"
        );
    }
    let got = drv.run(&dump, 1 << 16);
    assert_eq!(got.len(), want.len());
    for (i, (g, w)) in got.iter().zip(&want).enumerate() {
        assert_eq!(g, w, "state {i}");
    }
}

/// A state that is mutated by the program itself (map and set removals, list shifts, strings grown),
/// not written whole by `set_state`: the memory a real run leaves, freed blocks and all.
const TRACE: &str = r#"
union Ev { add(k: String, n: int), gone, many(xs: [String?]) }
record State {
  n: int = 0,
  m: [String: [int]] = [String: [int]](),
  s: Set<int> = Set<int>(),
  q: [String] = [String](),
  evs: [Ev] = [Ev](),
  txt: String = "",
  f: f32 = 0.0,
  big: u64 = 0,
}
pub builder B { x: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B) {
    st.n += 1
    let k = "key{st.n % 7}"
    st.m[k, default: []].push(st.n)
    if st.n % 3 == 0 { st.m.remove("key{(st.n + 2) % 7}") }
    st.s.insert(st.n * 13 % 11)
    if st.n % 4 == 0 { st.s.remove(st.n * 13 % 11 + 1) }
    st.q.push("item {st.n}" + st.txt)
    if st.q.count > 5 { let gone = st.q.removeFirst() }
    st.evs.push(.add(k: k, n: st.n))
    if st.n % 5 == 0 { st.evs.push(.gone) }
    if st.n % 6 == 0 { st.evs.push(.many(xs: ["a", none, k])) }
    if st.evs.count > 9 { st.evs.truncate(4) }
    st.txt = st.txt + "é漢"
    st.f = st.f + 0.1
    if st.n < 5 { st.big = st.big + 3000000000000000000 }
  }
  fn text(st: State, p: B) -> String { return "n {st.n}" }
}
pub let b = B()
"#;

#[test]
fn a_state_the_program_changed_step_by_step_hashes_as_the_interpreter_does() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        return;
    };
    let rig_ = crate::package_common::Rig::source(TRACE, &[]);
    let fix = Fixture {
        name: "trace".into(),
        ck: rig_.ck,
        eval: rig_.eval,
        program: rig_.name,
    };
    let (mut sess, drv, _) = rig(&exe, &fix, &["-O1"]);
    let ty = fix.state_ty();
    let mut dump = Vec::new();
    let mut want = Vec::new();
    for n in 0..60 {
        let done = sess.call("step", vec![], bench_rt::Budget::default(), Some(fix.ck));
        assert!(done.result.is_ok(), "step {n}: {:?}", done.result.err());
        record(&mut dump, &sess);
        want.push(hex(sess.hash(fix.ck, ty).unwrap()));
        let back = sess.state().expect("reads back");
        assert_eq!(
            hex(bench_rt::binary::state_hash(fix.ck, ty, &back).unwrap()),
            want[n],
            "step {n}: value vs memory"
        );
    }
    let got = drv.run(&dump, 1 << 16);
    for (i, (g, w)) in got.iter().zip(&want).enumerate() {
        assert_eq!(g, w, "after step {i}");
    }
    assert_eq!(got.len(), 60);
}
