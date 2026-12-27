//! ToG experiments. DEALS writes every paired result, MOVES instead
//! measures single-thread play against three greedy seats. OPPONENTS
//! selects the non-focal seats for A/B in turn order from seat 1.
use super::{CANDIDATE, candidate_bot};
use new::{Phase, Rules, Seat, View};
use rand::{SeedableRng as _, rngs::SmallRng};
use std::io::Write as _;
use std::time::Instant;

pub fn opponents(rules: &old::Rules, seed: u64) -> [Option<old::ExpectBot>; 4] {
    let Ok(pool) = std::env::var("OPPONENTS") else {
        return Default::default();
    };
    assert_eq!(rules.players, 4);
    let offset = match pool.as_str() {
        "HHH" | "GGG" | "SSS" | "EEE" => 0,
        "HGE" => (seed % 3) as usize,
        _ => panic!("expected HHH, GGG, SSS, EEE or HGE"),
    };
    let mut seats = [const { None }; 4];
    for i in 0..3 {
        seats[(CANDIDATE + 1 + i) % 4] = match pool.as_bytes()[(offset + i) % 3] {
            b'H' => None,
            b'G' => Some(old::ExpectBot::new(rules)),
            // The control of `BASELINE_GATE=10 BASELINE_SHALLOW=0 BASELINE_BUDGET=0`
            b'S' => Some(
                old::ExpectBot::new(rules)
                    .gated(10)
                    .shallow(old::Eval::of(rules), 0)
                    .budget(0),
            ),
            b'E' => Some(
                old::ExpectBot::new(rules)
                    .gated(0)
                    .shallow(old::Eval::of(rules), 20)
                    .deeper(18)
                    .budget(8_000_000),
            ),
            _ => unreachable!(),
        }
    }
    seats
}

/// Include fallbacks and forced replies. Keep file I/O, legal move
/// generation by the engine and settlement outside the measured call.
pub fn time(path: std::ffi::OsString, base: u64, n: u64) {
    assert!(std::env::var_os("OPPONENTS").is_none());
    let mut log = std::io::BufWriter::new(std::fs::File::create_new(path).unwrap());
    writeln!(log, "seed\tdealer\tkind\tcards\tns").unwrap();
    let rules = Rules::new();
    let mut greedy = new::HeuristicBot::new(&rules);
    let warm = std::env::var("WARMUP").map_or(0, |x| x.parse::<u64>().unwrap());
    for (first, count, record) in [(1_000_000_000_000, warm, false), (base, n, true)] {
        for i in 0..count {
            let seed = first + i;
            let dealer = i as usize % 4;
            let mut round =
                new::Round::deal(rules, Seat::ALL[dealer], &mut SmallRng::seed_from_u64(seed));
            let mut policy = candidate_bot(&rules, seed);
            loop {
                let (seat, claim) = match round.phase() {
                    Phase::Claim(s) => (s, true),
                    Phase::Discard(s) => (s, false),
                    Phase::Finished => break,
                };
                let view = View::new(&round, seat);
                let focal = seat.index() == CANDIDATE;
                let bot: &mut dyn new::Strategy = if focal { policy.as_mut() } else { &mut greedy };
                let cards = view.hand().len() - usize::from(!claim);
                let elapsed = if claim {
                    let options = round.claim_options(seat);
                    let start = Instant::now();
                    let act = bot.claim(&view, &options);
                    let ns = start.elapsed().as_nanos();
                    round.claim(seat, act).unwrap();
                    ns
                } else {
                    let start = Instant::now();
                    let act = bot.discard(&view);
                    let ns = start.elapsed().as_nanos();
                    round.discard(seat, act).unwrap();
                    ns
                };
                if focal && record {
                    let kind = if claim { "claim" } else { "discard" };
                    writeln!(log, "{seed}\t{dealer}\t{kind}\t{cards}\t{elapsed}").unwrap();
                }
            }
            if record {
                writeln!(log, "{seed}\t{dealer}\tend\t0\t0").unwrap();
            }
        }
    }
    log.flush().unwrap();
}
