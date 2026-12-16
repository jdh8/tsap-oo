//! What a gate of 0 cards costs against the gate of 15 under one budget,
//! the check of `doc/eval.md`, T and U.  The bot gated at 15 sits in seat 1
//! among [`HeuristicBot`]s and plays every move; at each hand of 15 cards
//! or fewer the same bot gated at 0 is asked too, and both are timed.  The
//! gate of 15 expands such a hand whole, so its values are the truth the
//! other's move is read by.  Single-threaded, so it also runs as WASI under
//! node (`examples/expect_time.rs`):
//!
//! ```sh
//! cargo run --release --example gate_budget -- rounds seed_base deep deeper budget players threshold limit_ms [base]
//! ```
//!
//! `base` is the 底 (default 0, none).
//!
//! A hand is cut when any value differs: a graph whose claims run out
//! inside the budget is the whole graph, bit for bit.  It prints a tab-separated
//! row for each, the state to find it again by, then the summary.  A move past
//! the limit is timed three times more on the same hand and the median of
//! those is what counts, so a stall of the machine does not.  Past the gate,
//! where the two are one bot, such a move prints a row of its own: `past`, the
//! seed, the cards, the pile, the hand, the first time and the median.
use rand::SeedableRng as _;
use rand::rngs::SmallRng;
use std::cell::RefCell;
use std::fmt::Debug;
use std::rc::Rc;
use std::time::Instant;
use tsap_oo::susik::Card;
use tsap_oo::{
    Claim, ClaimOptions, Eval, ExpectBot, HeuristicBot, Phase, Round, Rules, Seat, Step, Strategy,
    Table, View,
};

const GATE: usize = 15;

#[derive(Default)]
struct Log {
    seed: u64,
    /// Points lost in the round so far
    round: f64,
    /// Hands inside the gate, those cut, and those whose move changes
    hands: u64,
    cut: u64,
    changed: u64,
    worst: f64,
    /// Milliseconds inside the gate by the gate of 15 and of 0
    inside: [Vec<f64>; 2],
    /// Milliseconds past it, where the two are one bot
    past: Vec<f64>,
    /// Moves first timed past the limit, inside the gate, as `inside`
    stalls: [u64; 2],
    /// The same past the gate, as `past`
    past_stalls: u64,
}

struct Checked {
    /// Gated at 15 and at 0
    bots: [ExpectBot; 2],
    limit: f64,
    log: Rc<RefCell<Log>>,
}

/// The value the whole graph gives `best`'s move short of the best's
fn loss<A: PartialEq>(whole: &[(A, f64)], best: &A) -> f64 {
    let (_, value) = whole.iter().find(|(action, _)| action == best).unwrap();
    whole[0].1 - value
}

fn timed<A>(bot: &mut ExpectBot, ask: &impl Fn(&mut ExpectBot) -> A) -> (A, f64) {
    let start = Instant::now();
    let answer = ask(bot);
    (answer, start.elapsed().as_secs_f64() * 1e3)
}

/// The median of three more timings of one hand
fn again<A>(bot: &mut ExpectBot, ask: &impl Fn(&mut ExpectBot) -> A) -> f64 {
    let mut ms = [(); 3].map(|()| timed(bot, ask).1);
    ms.sort_unstable_by(f64::total_cmp);
    ms[1]
}

impl Checked {
    fn ask<A: Copy + PartialEq + Debug>(
        &mut self,
        view: &View<'_>,
        ask: impl Fn(&mut ExpectBot) -> Vec<(A, f64)>,
    ) -> A {
        let discarding = matches!(view.phase(), Phase::Discard(_));
        let cards = view.hand().len() - usize::from(discarding);
        let mut log = self.log.borrow_mut();
        if cards > GATE {
            let (ranked, first) = timed(&mut self.bots[0], &ask);
            let mut ms = first;
            if first > self.limit {
                ms = again(&mut self.bots[0], &ask);
                log.past_stalls += 1;
                println!(
                    "past\t{}\t{cards}\t{}\t{}\t{first:.2}\t{ms:.2}",
                    log.seed,
                    view.pile_len(),
                    view.hand(),
                );
            }
            log.past.push(ms);
            return ranked[0].0;
        }
        // Take turns at going first, so neither always finds the caches warm
        let first = (log.hands % 2) as usize;
        let mut answers = [vec![], vec![]];
        let mut ms = [0.0; 2];
        for i in [first, 1 - first] {
            (answers[i], ms[i]) = timed(&mut self.bots[i], &ask);
            if ms[i] > self.limit {
                log.stalls[i] += 1;
                ms[i] = again(&mut self.bots[i], &ask);
            }
            log.inside[i].push(ms[i]);
        }
        let [whole, budgeted] = answers;
        log.hands += 1;
        let same = |(a, b): (&(A, f64), &(A, f64))| a.0 == b.0 && a.1.to_bits() == b.1.to_bits();
        if !whole.iter().zip(&budgeted).all(same) {
            let lost = loss(&whole, &budgeted[0].0);
            log.cut += 1;
            log.changed += u64::from(whole[0].0 != budgeted[0].0);
            log.worst = log.worst.max(lost);
            log.round += lost;
            println!(
                "{}\t{cards}\t{}\t{}\t{:?}\t{:?}\t{lost:.4}\t{:.2}\t{:.2}",
                log.seed,
                view.pile_len(),
                view.hand(),
                whole[0].0,
                budgeted[0].0,
                ms[0],
                ms[1],
            );
        }
        whole[0].0
    }
}

impl Strategy for Checked {
    fn claim(&mut self, view: &View<'_>, options: &ClaimOptions) -> Claim {
        self.ask(view, |bot| bot.claims(view, options))
    }

    fn discard(&mut self, view: &View<'_>) -> Card {
        self.ask(view, |bot| bot.discards(view))
    }
}

fn main() {
    let mut args: Vec<u64> = std::env::args()
        .skip(1)
        .map(|s| s.parse().unwrap())
        .collect();
    if args.len() == 8 {
        args.push(0);
    }
    let [
        rounds,
        base,
        deep,
        deeper,
        budget,
        players,
        threshold,
        limit,
        base_points,
    ] = args[..]
    else {
        panic!("rounds seed_base deep deeper budget players threshold limit_ms [base]");
    };
    let mut rules = Rules::new();
    rules.players = players as usize;
    rules.threshold = threshold as u32;
    rules.base = (base_points > 0).then_some(base_points as u32);
    let bots = [GATE, 0].map(|gate| {
        ExpectBot::new(&rules)
            .gated(gate)
            .shallow(Eval::of(&rules), deep as usize)
            .deeper(deeper as usize)
            .budget(budget as usize)
    });
    let limit = limit as f64;
    let log = Rc::<RefCell<Log>>::default();
    let mut seats =
        Seat::ALL.map(|_| Some(Box::new(HeuristicBot::new(&rules)) as Box<dyn Strategy>));
    seats[1] = Some(Box::new(Checked {
        bots,
        limit,
        log: Rc::clone(&log),
    }));

    println!("seed\tcards\tpile\thand\tmove at 15\tmove at 0\tpoints lost\tms at 15\tms at 0");
    let mut table: Option<Table> = None;
    let (mut sum, mut squares) = (0.0, 0.0);
    for seed in base..base + rounds {
        log.borrow_mut().seed = seed;
        let mut rng = SmallRng::seed_from_u64(seed);
        let round = Round::deal(rules, Seat::ALL[(seed % players) as usize], &mut rng);
        let table = match &mut table {
            Some(table) => {
                *table.round_mut() = round;
                table
            }
            None => table.insert(Table::new(round, std::mem::take(&mut seats))),
        };
        assert_eq!(table.run(), Ok(Step::Finished));
        let lost = std::mem::take(&mut log.borrow_mut().round);
        sum += lost;
        squares += lost * lost;
    }

    let log = log.borrow();
    let n = rounds as f64;
    let mean = sum / n;
    let error = ((squares / n - mean * mean).max(0.0) / (n - 1.0)).sqrt();
    println!("seed base {base}, {rounds} rounds");
    println!(
        "{} hands of {GATE} cards or fewer: {} cut, {} change the move, worst {:.4} points",
        log.hands, log.cut, log.changed, log.worst
    );
    println!(
        "lost: {mean:.5} ± {error:.5} points a deal, upper 95% {:.5}",
        1.96f64.mul_add(error, mean)
    );
    println!("| hands | timed | mean ms | p99 | max | past {limit} ms | stalls |");
    println!("| --- | ---: | ---: | ---: | ---: | ---: | ---: |");
    for (label, times, first) in [
        ("inside, gate 15", &log.inside[0], log.stalls[0]),
        ("inside, gate 0", &log.inside[1], log.stalls[1]),
        ("past the gate", &log.past, log.past_stalls),
    ] {
        let mut ms = times.clone();
        ms.sort_unstable_by(f64::total_cmp);
        let n = ms.len();
        let Some(max) = ms.last() else { continue };
        let over = ms.iter().filter(|&&ms| ms > limit).count() as u64;
        println!(
            "| {label} | {n} | {:.2} | {:.2} | {max:.2} | {over} | {} |",
            ms.iter().sum::<f64>() / n as f64,
            ms[(n * 99 / 100).min(n - 1)],
            first.saturating_sub(over),
        );
    }
}
