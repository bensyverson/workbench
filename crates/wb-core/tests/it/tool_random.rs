//! Random sequences of what a person, a listing, a performer, the editor and the watchdog can do to a Program that calls
//! tools, checked against a small model (bench/HOST.md `[host.invoke]`, `[host.approval]`, `[host.outcome]`): nothing
//! that may change something is called without a yes, no push is called twice or told two outcomes, and no Program is
//! told a lie about whether a call may have left.

use crate::fetch_page::*;
use crate::session_run_calls::{OK, SILENT, VOUCHES, artifact, open_in, program};
use std::collections::BTreeSet;
use wb_abi::{Frame, Request, RunJob};
use wb_core::chrome::held_dialog::HeldAct;
use wb_core::session_run::Taken;

const TOOLS: [&str; 3] = ["send", "find", "else_"];
const LISTINGS: [&str; 3] = [SILENT, VOUCHES, r#"{"missing":"mcp"}"#];
const DECLINES: &str = r#"{"error":{"code":"cancelled"}}"#;

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (self.0 >> 33) % n
    }
}

struct Sent {
    tag: String,
    t: f64,
    answered: Option<&'static str>,
    /// The worker that took it is gone.
    dead: bool,
    /// Left behind by a branch.
    gone: bool,
}

struct Model {
    p: Page,
    text: String,
    now: f64,
    sent: Vec<Sent>,
    /// The tools *Send all* covers.
    all: BTreeSet<String>,
    /// A listing has vouched for the reads.
    vouched: bool,
    /// A branch after a recovery may drop an outcome for good.
    recovered: bool,
    may_lack: bool,
    trail: Vec<String>,
}

fn tool_of(a: &wb_run::Asked) -> String {
    let to = a.request.get("to").expect("a tool");
    let text = |k: &str| to.get(k).and_then(|v| v.as_str()).expect("a name").to_owned();
    format!("{}/{}", text("server"), text("name"))
}

fn is_read(tool: &str) -> bool {
    tool.ends_with("/find")
}

impl Model {
    /// Takes in what was called since the last look; `by` is the press that did it.
    fn performed(&mut self, by: Option<HeldAct>) {
        let new: Vec<_> = self.p.performed[self.sent.len()..].to_vec();
        for (i, (_, asked)) in new.iter().enumerate() {
            let tool = tool_of(asked);
            let yes = i == 0 && matches!(by, Some(HeldAct::Send));
            let unasked = is_read(&tool) && self.vouched;
            assert!(
                yes || unasked || self.all.contains(&tool),
                "{tool} with no yes: {:?}",
                self.trail
            );
            let tag = field(asked, "tag");
            assert!(
                !self.sent.iter().any(|s| s.tag == tag && !s.gone),
                "{tag} called twice: {:?}",
                self.trail
            );
            self.sent.push(Sent {
                tag,
                t: asked.t.as_f64(),
                answered: None,
                dead: false,
                gone: false,
            });
        }
    }

    fn press(&mut self, act: HeldAct) {
        if self.p.run.held_node(act).is_none() || self.p.run.held_shown().is_none() {
            return;
        }
        let shown = self.p.run.held_markup();
        if act == HeldAct::SendAll {
            let named = ["Desk: send", "Desk: find", "Else: find"]
                .iter()
                .find(|n| shown.contains(*n))
                .expect("a destination");
            self.all.insert(named.replace(": ", "/"));
        }
        self.p.press(act);
        self.p.drain();
        self.performed(Some(act));
    }

    fn list(&mut self, rng: &mut Rng) {
        if self.p.listings.is_empty() {
            return;
        }
        let at = rng.below(self.p.listings.len() as u64) as usize;
        let (tag, _) = self.p.listings.remove(at);
        let said = LISTINGS[[0, 0, 0, 1, 2][rng.below(5) as usize]];
        if let Some(f) = self.p.run.listed_frame(tag, said) {
            self.vouched |= said == VOUCHES;
            self.p.carry(&f);
        }
        self.p.drain();
        self.performed(None);
    }

    fn answer(&mut self, pick: u64, with: u64) {
        let open: Vec<usize> = (0..self.sent.len())
            .filter(|i| self.sent[*i].answered.is_none() && !self.sent[*i].dead)
            .collect();
        let Some(&i) = open.get(pick as usize % open.len().max(1)) else {
            return;
        };
        let (kind, said) = [("done", OK), ("refused", DECLINES)][usize::from(with.is_multiple_of(4))];
        self.sent[i].answered = Some(kind);
        let tag = self.p.performed[i].0;
        if let Some(f) = self.p.run.performed_frame(tag, said) {
            self.p.carry(&f);
        }
        self.p.drain();
        self.performed(None);
    }

    fn frames(&mut self, seconds: f64) {
        self.p.frames(seconds);
        self.p.confirm(Ok(()));
        self.performed(None);
    }

    fn edit(&mut self, text: String) {
        self.now += 10_000.0;
        self.all.clear();
        let taken = self.p.edit(&text, self.now);
        self.text = text;
        assert!(matches!(taken, Taken::InPlace), "{taken:?}: {:?}", self.trail);
        self.performed(None);
    }

    fn branch(&mut self, rng: &mut Rng) {
        let now_t = self.p.run.live().expect("a run").t();
        let to = (rng.below(now_t as u64 + 1) as f64) + 0.5;
        if to >= now_t || to <= 1.0 {
            return;
        }
        let patches = self.p.run.seek(to);
        let announced = self.p.run.take_step();
        self.p.carry(&Frame {
            patches,
            ..Frame::default()
        });
        self.p.drain();
        let f = self.p.run.show_frame(0);
        self.p.carry(&f);
        self.performed(None);
        // a listing or a press while scrubbed back
        match rng.below(3) {
            0 => self.list(rng),
            1 => self.press(HeldAct::Send),
            _ => {}
        }
        if let Some((step, _)) = announced.or(self.p.run.take_step()) {
            self.p.core.at_step(step, self.p.run.moves(), self.now);
        }
        self.sent.iter_mut().for_each(|s| s.gone |= s.t > to);
        self.may_lack |= self.recovered;
        let text = format!("{}\n// b\n", self.text);
        self.edit(text);
    }

    /// The watchdog, after some of the log's tail did not arrive.
    fn lose(&mut self, rng: &mut Rng) {
        if rng.below(2) == 0 {
            self.p.log_arrives = false;
            for _ in 0..rng.below(4) {
                match rng.below(4) {
                    0 => self.press(HeldAct::Send),
                    1 => self.list(rng),
                    2 => self.answer(rng.below(8), rng.below(4)),
                    _ => self.frames(1.0),
                }
            }
            self.p.log_arrives = true;
        }
        self.all.clear();
        self.vouched = false;
        self.recovered = true;
        self.sent.iter_mut().for_each(|s| s.dead = true);
        let frame = self.p.core.run_lost(0.0).expect("a recovery");
        let mut job = frame
            .requests
            .iter()
            .find_map(|r| match r {
                Request::Run { bytes, .. } => RunJob::decode(bytes).ok(),
                _ => None,
            })
            .expect("a job");
        job.name = "app.bench".into();
        job.text = self.text.clone();
        self.p.run = (self.p.make)(&self.p.denied);
        self.p.confirms.clear();
        self.p.listings.clear();
        assert_eq!(self.p.take(&job), Taken::Recovered);
        self.p.drain();
        self.p.loaded(Some("{}"));
        self.performed(None);
    }

    fn check(&self, pushed: &[String], done: bool) {
        let said = self.p.said();
        for tag in pushed {
            let told = |what: &str| count(&said, &format!("|{what} {tag} "));
            let kept = || self.sent.iter().filter(|s| s.tag == *tag && !s.gone);
            let left = kept().count();
            let refused_by_place = kept().filter(|s| s.answered == Some("refused")).count();
            let why = || format!("{tag}: left {left}, said {said:?}: {:?}", self.trail);
            let outcomes = told("done") + told("refused") + told("failed");
            assert!(outcomes <= 1, "two outcomes: {}", why());
            assert!(
                told("refused") == 0 || left == refused_by_place,
                "refused, yet it left: {}",
                why()
            );
            assert!(told("done") <= left, "done, never called: {}", why());
            assert!(
                !said.contains(&format!("|failed {tag} interrupted")) || left > 0 || tag.ends_with('r'),
                "a write interrupted that never left: {}",
                why()
            );
            if done && !self.may_lack {
                assert_eq!(outcomes, 1, "no outcome: {}", why());
            }
        }
    }
}

fn sequence(seed: u64) {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let mut pushes = Vec::new();
    let mut tags = Vec::new();
    for tick in [1_u32, 2, 3, 5, 7, 8] {
        for i in 0..=u32::from(rng.below(3) == 0) {
            let tool = TOOLS[rng.below(3) as usize];
            // a read's tag ends in `r`: a lost one may be interrupted though it never left
            let tag = format!("{tick}.{i}{}", if tool == "send" { "w" } else { "r" });
            tags.push(tag.clone());
            pushes.push((tick, tool, tag));
        }
    }
    let named: Vec<_> = pushes.iter().map(|(t, tool, tag)| (*t, *tool, tag.as_str())).collect();
    let text = program(&named);
    let mut m = Model {
        p: open_in(artifact, &[], &text),
        text,
        now: 10_000.0,
        sent: Vec::new(),
        all: BTreeSet::new(),
        vouched: false,
        recovered: false,
        may_lack: false,
        trail: vec![format!("seed {seed}")],
    };
    for _ in 0..30 {
        let op = rng.below(20);
        m.trail.push(format!("{op}@{}", m.p.run.live().expect("a run").t()));
        match op {
            0..=3 => m.frames(1.0),
            4..=7 => m.list(&mut rng),
            8 | 9 => m.press(HeldAct::Send),
            10 => m.press(HeldAct::Decline),
            11 => m.press(HeldAct::SendAll),
            12 => m.press(HeldAct::SendNone),
            13 | 14 => m.answer(rng.below(8), rng.below(4)),
            15 => {
                let text = format!("{}\n// e\n", m.text);
                m.edit(text);
            }
            16 | 17 => m.branch(&mut rng),
            _ => m.lose(&mut rng),
        }
        m.check(&tags, false);
    }
    // to rest: every listing answered, every call decided and answered
    for _ in 0..30 {
        m.frames(1.0);
        while !m.p.listings.is_empty() {
            m.list(&mut rng);
        }
        let mut presses = 0;
        while m.p.run.held_shown().is_some() {
            m.press([HeldAct::Send, HeldAct::Decline][rng.below(2) as usize]);
            presses += 1;
            assert!(presses < 40, "the dialog does not let go: {:?}", m.trail);
        }
        for _ in 0..m.sent.len() {
            m.answer(0, 1);
        }
    }
    assert!(!m.p.run.has_more(), "{:?}", m.trail);
    m.check(&tags, true);
}

/// `SEED=<n>` plays one sequence alone.
fn play(seeds: std::ops::Range<u64>) {
    if let Some(one) = std::env::var("SEED").ok().and_then(|s| s.parse().ok()) {
        return sequence(one);
    }
    seeds.for_each(sequence);
}

#[test]
fn random_sequences_keep_every_promise_of_a_tool_call() {
    play(0..80);
}

#[test]
#[ignore = "prerelease"]
fn random_tool_sequences_sweep_1() {
    play(80..700);
}

#[test]
#[ignore = "prerelease"]
fn random_tool_sequences_sweep_2() {
    play(700..1320);
}
