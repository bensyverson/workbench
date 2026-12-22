//! Random sequences of what a person, a performer, the editor and the watchdog can do to a Program that pushes equal and
//! different writes, checked against a small model (bench/HOST.md `[host.approval]`, `[host.outcome]`): nothing is
//! performed without a yes, a warned write goes only on a yes of its own, and no Program is told a lie about whether a
//! write may have left.

use crate::fetch_page::*;
use std::collections::BTreeSet;
use wb_abi::schema::job_kind;
use wb_abi::{Frame, Request, RunJob};
use wb_core::chrome::held_dialog::HeldAct;
use wb_core::session_run::Taken;
use wb_run::{Outcome, Refusal};

const KEYS: [&str; 2] = ["/a", "/b"];

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (self.0 >> 33) % n
    }
}

/// Writes at some of the first ticks, `/a` or `/b` by `plan`'s bits; every outcome is noted.
fn program(plan: u64, persist: bool, limit: bool) -> String {
    let mut ask = String::from("st.n = st.n + 1\n");
    for (i, tick) in [1, 2, 3, 5, 7, 8, 11].into_iter().enumerate() {
        let k = (plan >> i & 1) as usize;
        let twice = if plan >> (8 + i) & 3 == 0 { 2 } else { 1 };
        ask += &format!("    if st.n == {tick} {{\n      st.sent = st.sent + 1\n");
        for _ in 0..twice {
            ask += &format!("      st.p{k} = st.p{k} + 1\n");
            ask += &format!(
                "      asks.push(Fetch(to: api, method: .post, path: \"{}\", tag: \"t\"))\n",
                KEYS[k]
            );
        }
        ask += "    }\n";
    }
    let mut text = app(&ask)
        .replace("n: int = 0,", "n: int = 0,\n  p0: int = 0,\n  p1: int = 0,")
        .replace("|done {request.tag}", "{request.path}=D")
        .replace("\"|refused {why}\"", "\"{request.path}={why}\"")
        .replace("\"|failed {request.tag} \" + why", "\"{request.path}=F \" + why")
        .replace("text(\"{st.n} {st.said}\")", "text(\"{st.n}\")");
    if !persist {
        text = text.replace("persist sent: int = 0", "sent: int = 0");
    }
    if limit {
        text = text.replace("a.example\")", "a.example\", limit: .(perHour: 5))");
    }
    text
}

#[derive(Clone, Copy, PartialEq)]
enum Answer {
    None,
    Done,
    Failed,
    Declined,
}

struct Sent {
    key: usize,
    t: f64,
    answer: Answer,
    /// The worker that took it is gone, or the run.
    dead: bool,
    /// Left behind by a branch or a new run.
    gone: bool,
}

struct Model {
    p: Page,
    text: String,
    now: f64,
    sent: Vec<Sent>,
    /// *Send all* is in force.
    all: bool,
    /// Keys handed over by earlier runs, and those the person said yes to in this one.
    earlier: BTreeSet<usize>,
    yes: BTreeSet<usize>,
    recovered: bool,
    /// A branch after a recovery may drop an outcome for good (as before this change).
    may_lack: bool,
    runs: u32,
    /// No branch goes back past the last start over: the model does not keep the earlier state.
    floor: f64,
    trail: Vec<String>,
}

impl Model {
    /// Takes in what was performed since the last look; `by` is the press that did it.
    fn performed(&mut self, by: Option<HeldAct>) {
        let new: Vec<_> = self.p.performed[self.sent.len()..].to_vec();
        if by == Some(HeldAct::Send) {
            assert_eq!(new.len(), 1, "one Send, one request: {:?}", self.trail);
        }
        for (i, (_, asked)) in new.iter().enumerate() {
            let key = KEYS.iter().position(|k| *k == field(asked, "path")).expect("a key");
            let own_yes = by == Some(HeldAct::Send) && i == 0;
            if own_yes {
                self.yes.insert(key);
            } else {
                assert!(self.all, "performed with no yes: {:?}", self.trail);
                let warned = self.earlier.contains(&key) && !self.yes.contains(&key);
                assert!(
                    !warned,
                    "sent before, performed with no yes of its own: {:?}",
                    self.trail
                );
            }
            self.sent.push(Sent {
                key,
                t: asked.t.as_f64(),
                answer: Answer::None,
                dead: false,
                gone: false,
            });
        }
    }

    fn press(&mut self, act: HeldAct) {
        if self.p.run.held_node(act).is_none() || self.p.run.held_shown().is_none() {
            return;
        }
        let warns = self.p.run.held_markup().contains("already sent");
        if act == HeldAct::SendAll {
            assert!(!warns, "Send all offered on a warned write: {:?}", self.trail);
            self.all = true;
        }
        if act == HeldAct::SendNone {
            self.all = false;
        }
        self.p.press(act);
        self.p.drain();
        self.performed(Some(act));
    }

    fn answer(&mut self, pick: u64, with: u64) {
        let open: Vec<usize> = (0..self.sent.len())
            .filter(|i| self.sent[*i].answer == Answer::None && !self.sent[*i].dead)
            .collect();
        let Some(&i) = open.get(pick as usize % open.len().max(1)) else {
            return;
        };
        let (answer, outcome) = match with % 4 {
            0 => (Answer::Failed, Outcome::Failed("x".into())),
            1 => (Answer::Declined, Outcome::Refused(Refusal::Declined)),
            _ => (Answer::Done, done()),
        };
        self.sent[i].answer = answer;
        self.p.answer(i, outcome);
        self.performed(None);
    }

    fn frames(&mut self, seconds: f64) {
        self.p.frames(seconds);
        self.p.confirm(Ok(()));
        self.performed(None);
    }

    fn edit(&mut self, text: String) -> Taken {
        self.now += 10_000.0;
        self.all = false;
        let taken = self.p.edit(&text, self.now);
        self.text = text;
        assert!(
            matches!(taken, Taken::InPlace | Taken::Restarted),
            "{taken:?}: {:?}",
            self.trail
        );
        taken
    }

    /// Scrubs back, lets the person press while there, and edits from that moment.
    fn branch(&mut self, rng: &mut Rng) {
        let now_t = self.p.run.live().expect("a run").t();
        let to = (rng.below(now_t as u64 + 1) as f64) + 0.5;
        if to >= now_t || to <= self.floor + 1.0 {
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
        for _ in 0..rng.below(3) {
            self.press([HeldAct::Send, HeldAct::Decline][rng.below(2) as usize]);
        }
        if let Some((step, _)) = announced.or(self.p.run.take_step()) {
            self.p.core.at_step(step, self.p.run.moves(), self.now);
        }
        self.all = false;
        for s in &mut self.sent {
            s.gone |= s.t > to;
        }
        self.may_lack |= self.recovered;
        let text = format!("{}\n// b\n", self.text);
        self.edit(text);
        self.performed(None);
    }

    /// The watchdog, after some of the log's tail did not arrive.
    fn lose(&mut self, rng: &mut Rng) {
        if rng.below(2) == 0 {
            self.p.log_arrives = false;
            for _ in 0..rng.below(4) {
                match rng.below(4) {
                    0 => self.press(HeldAct::Send),
                    1 => self.press(HeldAct::Decline),
                    2 => self.answer(rng.below(8), rng.below(4)),
                    _ => self.frames(1.0),
                }
            }
            self.p.log_arrives = true;
        }
        self.all = false;
        self.recovered = true;
        self.sent.iter_mut().for_each(|s| s.dead = true);
        // as `Page::lose`, but with the editor core's own steps, so that a later edit is not stale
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
        assert_eq!(self.p.take(&job), Taken::Recovered);
        self.p.drain();
        self.p.loaded(Some("{}"));
        self.performed(None);
    }

    /// Everything decided and answered, so that nothing of the old state's is still to come.
    fn rest(&mut self, rng: &mut Rng) {
        loop {
            self.p.confirm(Ok(()));
            while self.p.run.held_shown().is_some() {
                self.press([HeldAct::Send, HeldAct::Decline][rng.below(2) as usize]);
            }
            while self.sent.iter().any(|s| s.answer == Answer::None && !s.dead) {
                self.answer(0, 2);
            }
            // an outcome is stamped just ahead of T, so T passes it; a tick on the way may write again
            self.frames(0.3);
            let live = self.p.run.live().expect("a run");
            let ahead = live.log_from(0).iter().any(|i| i.t.as_f64() > live.t());
            if !ahead
                && self.p.run.held_shown().is_none()
                && !self.sent.iter().any(|s| s.answer == Answer::None && !s.dead)
            {
                break;
            }
        }
    }

    /// An edit that changes the state's type: the state starts over, and what was sent is an earlier state's.
    fn start_over(&mut self, rng: &mut Rng) {
        self.rest(rng);
        self.runs += 1;
        let field = format!("  z{}: int = 0,\n  p0: int = 0,", self.runs);
        let text = self.text.replacen("  p0: int = 0,", &field, 1);
        self.earlier.extend(self.sent.iter().map(|s| s.key));
        self.yes.clear();
        self.sent.iter_mut().for_each(|s| (s.gone, s.dead) = (true, true));
        self.floor = self.p.run.live().expect("a run").t();
        self.edit(text);
        self.performed(None);
    }

    fn check(&self, done: bool) {
        // after a start over, outcomes of the earlier state reach the new one, whose counts then say nothing
        if self.runs > 0 {
            return;
        }
        let state = self.p.run.live().expect("a run").state_json();
        let number = |name: &str| state.get(name).and_then(|v| v.as_f64()).expect("a count") as usize;
        let said = state.get("said").and_then(|v| v.as_str()).expect("said");
        for (k, key) in KEYS.iter().enumerate() {
            let pushed = number(&format!("p{k}"));
            let told = |what: &str| count(said, &format!("{key}={what}"));
            let kept = || self.sent.iter().filter(|s| s.key == k && !s.gone);
            let answered = |a: Answer| kept().filter(|s| s.answer == a).count();
            let left = kept().count();
            let why = || format!("{key}: pushed {pushed}, left {left}, said {said:?}: {:?}", self.trail);
            assert!(left <= pushed, "performed twice: {}", why());
            assert!(
                told("declined") <= pushed - left + answered(Answer::Declined),
                "declined, yet it left: {}",
                why()
            );
            assert!(
                told("F interrupted") <= left,
                "interrupted, yet it never left: {}",
                why()
            );
            assert!(told("D") <= answered(Answer::Done), "done, unsent: {}", why());
            assert!(told("F x") <= answered(Answer::Failed), "failed, unsent: {}", why());
            let outcomes = count(said, &format!("{key}="));
            assert!(outcomes <= pushed, "two outcomes: {}", why());
            if done && !self.may_lack {
                assert_eq!(outcomes, pushed, "no outcome: {}", why());
            }
        }
    }
}

fn sequence(seed: u64) {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let (persist, limit) = (rng.below(3) == 0, rng.below(4) == 0);
    let text = program(rng.below(1 << 20), persist, limit);
    let mut p = Page::asking();
    let units: Vec<u16> = text.encode_utf16().collect();
    p.core.load("app.bench", &units, 0.0);
    let j = settled(&mut p.core, None, 1000.0);
    assert_eq!(j.kind, job_kind::TEXT);
    p.take(&j);
    p.loaded(Some("{}"));
    let mut m = Model {
        p,
        text,
        now: 10_000.0,
        sent: Vec::new(),
        all: false,
        earlier: BTreeSet::new(),
        yes: BTreeSet::new(),
        recovered: false,
        may_lack: false,
        runs: 0,
        floor: 0.0,
        trail: vec![format!("seed {seed} persist {persist} limit {limit}")],
    };
    for _ in 0..24 {
        let op = rng.below(20);
        m.trail.push(format!("{op}@{}", m.p.run.live().expect("a run").t()));
        match op {
            0..=4 => m.frames(1.0),
            5..=7 => m.press(HeldAct::Send),
            8 => m.press(HeldAct::Decline),
            9 => m.press(HeldAct::SendAll),
            10 => m.press(HeldAct::SendNone),
            11..=13 => m.answer(rng.below(8), rng.below(4)),
            14 => {
                let text = format!("{}\n// e\n", m.text);
                m.edit(text);
                m.performed(None);
            }
            15 | 16 => m.branch(&mut rng),
            17 | 18 => m.lose(&mut rng),
            _ if seed.is_multiple_of(4) => m.start_over(&mut rng),
            _ => m.frames(2.0),
        }
        m.check(false);
    }
    // to rest: every write decided, every performed one answered
    for _ in 0..30 {
        m.frames(1.0);
        let mut presses = 0;
        while m.p.run.held_shown().is_some() {
            m.press([HeldAct::Send, HeldAct::Decline][rng.below(2) as usize]);
            presses += 1;
            assert!(presses < 40, "the dialog does not let go: {:?}", m.trail);
        }
        for _ in 0..m.sent.len() {
            m.answer(0, 2);
        }
    }
    assert!(!m.p.run.has_more(), "{:?}", m.trail);
    m.check(true);
}

/// `SEED=<n>` plays one sequence alone.
fn play(seeds: std::ops::Range<u64>) {
    if let Some(one) = std::env::var("SEED").ok().and_then(|s| s.parse().ok()) {
        return sequence(one);
    }
    seeds.for_each(sequence);
}

#[test]
fn random_sequences_keep_every_promise_of_the_dialog() {
    play(0..120);
}

// The wide sweep, in parts that run side by side.

#[test]
#[ignore = "prerelease"]
fn random_sequences_sweep_1() {
    play(120..420);
}

#[test]
#[ignore = "prerelease"]
fn random_sequences_sweep_2() {
    play(420..720);
}

#[test]
#[ignore = "prerelease"]
fn random_sequences_sweep_3() {
    play(720..1020);
}

#[test]
#[ignore = "prerelease"]
fn random_sequences_sweep_4() {
    play(1020..1320);
}
