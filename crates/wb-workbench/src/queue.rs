//! The bound of an Event wire's queue, sized at composition as in synchronous dataflow (the retired JS workbench module's
//! `queues.js`): queues live in workbench time, so how many records can wait for a consumer's step
//! depends only on the clocks and the per-step maxes, never on the machine.

use wb_run::{Clock, Seconds};

/// A non-negative rational, exact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Q {
    pub n: i128,
    pub d: i128,
}

impl Q {
    pub const fn new(n: i128, d: i128) -> Q {
        Q { n, d }
    }
    pub fn of(s: Seconds) -> Q {
        let t = s.text();
        let (n, d) = t.split_once('/').unwrap_or((&t, "1"));
        Q::new(n.parse().unwrap_or(0), d.parse().unwrap_or(1))
    }
}

/// The real-time driver never steps frame parts closer than this in workbench time.
pub const MIN_FRAME: Q = Q::new(1, 240);
/// The most workbench time a real-time driver advances per display frame (wb-run's default).
pub const CATCH_UP: Q = Q::new(1, 15);

fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 { a.abs() } else { gcd(b, a % b) }
}

/// `ceil(span / period)`.
pub fn ceil_div(span: Q, period: Q) -> i128 {
    let num = span.n * period.d;
    let den = span.d * period.n;
    if den == 0 { 0 } else { (num + den - 1).div_euclid(den) }
}

/// Whether `p / o` is a whole number.
fn divides(p: Q, o: Q) -> bool {
    let num = p.n * o.d;
    let den = p.d * o.n;
    den != 0 && num % den == 0
}

fn same(a: Q, b: Q) -> bool {
    a.n * b.d == b.n * a.d
}

/// The most distinct instants the tick periods make in any half-open window of `span`: exact when the
/// union's repeating pattern is small enough to walk, else a sum over the periods no other divides.
pub fn tick_instants(periods: &[Q], span: Q) -> i128 {
    let kept: Vec<Q> = periods
        .iter()
        .enumerate()
        .filter(|(i, p)| {
            !periods.iter().enumerate().any(|(j, o)| {
                let other = if j < *i { same(*o, **p) } else { !same(*o, **p) };
                other && divides(**p, *o)
            })
        })
        .map(|(_, p)| *p)
        .collect();
    let bound: i128 = kept.iter().map(|p| ceil_div(span, *p)).sum();
    if kept.len() < 2 {
        return bound;
    }
    // Many periods with unrelated denominators can pass i128: the sum is the safe bound then.
    let Some(d) = kept.iter().try_fold(1i128, |l, p| (l / gcd(l, p.d)).checked_mul(p.d)) else {
        return bound;
    };
    let Some(ns) = kept
        .iter()
        .map(|p| p.n.checked_mul(d).map(|x| x / p.d))
        .collect::<Option<Vec<i128>>>()
    else {
        return bound;
    };
    let g = ns.iter().copied().fold(0, gcd);
    if g == 0 {
        return bound;
    }
    let ks: Vec<i128> = ns.iter().map(|n| n / g).collect();
    let mut m = 1i128;
    for k in &ks {
        m = m / gcd(m, *k) * k;
        if m > 100_000 {
            return bound;
        }
    }
    // The window in units of the finest common step.
    let (Some(wn), Some(wd)) = (span.n.checked_mul(d), span.d.checked_mul(g)) else {
        return bound;
    };
    let width = Q::new(wn, wd);
    let reach = (width.n + width.d - 1).div_euclid(width.d);
    let on = |x: i128| ks.iter().any(|k| x % k == 0);
    let mut prefix = vec![0i128];
    for x in 0..(m + reach) {
        let last = prefix[x as usize];
        prefix.push(last + i128::from(on(x)));
    }
    let mut best = 0;
    for x in 0..m {
        if !on(x) {
            continue;
        }
        let end = if width.d == 1 { x + width.n } else { x + reach };
        best = best.max(prefix[end as usize] - prefix[x as usize]);
    }
    best.min(bound)
}

fn tick_periods(all: &[Clock]) -> Vec<Q> {
    all.iter()
        .filter_map(|c| match c {
            Clock::Tick(s) => Some(Q::of(*s)),
            _ => None,
        })
        .collect()
}

/// The most times a part can step in any window of `span`.
fn steps_in(c: Clock, span: Q, all: &[Clock]) -> i128 {
    match c {
        Clock::Tick(s) => ceil_div(span, Q::of(s)),
        Clock::Audio { .. } => c.period().map_or(0, |s| ceil_div(span, Q::of(s))),
        Clock::Frame => ceil_div(span, MIN_FRAME),
        Clock::Demand => {
            let frames = if all.iter().any(|x| matches!(x, Clock::Frame)) {
                ceil_div(span, MIN_FRAME)
            } else {
                0
            };
            frames + tick_instants(&tick_periods(all), span)
        }
    }
}

/// How many steps of the producer can fall between two steps of the consumer, and so how many times the
/// producer's per-step records can be waiting when the consumer steps.
pub fn producer_steps(producer: Clock, consumer: Clock, all: &[Clock]) -> i128 {
    match (consumer, producer) {
        (Clock::Demand, _) | (Clock::Frame, Clock::Frame) => 1,
        (Clock::Frame, Clock::Demand) => 1 + tick_instants(&tick_periods(all), CATCH_UP),
        (Clock::Tick(s), p) => steps_in(p, Q::of(s), all),
        (c @ Clock::Audio { .. }, p) => c.period().map_or(0, |s| steps_in(p, Q::of(s), all)),
        (Clock::Frame, p) => steps_in(p, CATCH_UP, all),
    }
}

/// A clock as a message says it.
pub fn clock_text(c: Clock) -> String {
    match c {
        Clock::Tick(s) => format!("ticks every {} s", s.text()),
        Clock::Frame => "steps once per display frame, at most every 1/240 s".to_string(),
        Clock::Demand => "steps on demand, at most once per instant".to_string(),
        Clock::Audio { rate, block } => format!("steps every {block} samples at {rate} Hz"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_unrelated_periods_fall_back_to_the_sum_instead_of_overflowing() {
        let primes = [
            997, 991, 983, 977, 971, 967, 953, 947, 941, 937, 929, 919, 911, 907, 887, 883,
        ];
        let periods: Vec<Q> = primes.iter().map(|p| Q::new(1, *p)).collect();
        let span = Q::new(1, 10);
        let sum: i128 = periods.iter().map(|p| ceil_div(span, *p)).sum();
        assert_eq!(tick_instants(&periods, span), sum);
    }
}
