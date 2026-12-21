//! What an [`ExpectBot`] decision costs, the numbers behind batch 4C of
//! `doc/expectation.md`: one sits in seat 1 among three [`HeuristicBot`]s
//! and every claim and discard it ranks is timed, the call the hint would
//! make.  Single-threaded, so it also runs as WASI under node, whose V8 is
//! the browser's wasm engine:
//!
//! ```sh
//! cargo run --release --example expect_time -- [rounds] [seed base] [gate] [deep] [deeper] [budget] [players] [threshold] [base] [chances] [belly]
//! cargo build --release --example expect_time --target wasm32-wasip1
//! node --no-warnings research/wasi.mjs target/wasm32-wasip1/release/examples/expect_time.wasm [rounds] [seed base] [gate] [deep] [deeper] [budget] [players] [threshold] [base] [chances] [belly]
//! ```
//!
//! `gate` (default 10) is [`ExpectBot::gated`]'s; a wider one adds a row for
//! each card count above 10.  With `deep`, the bot plays past the gate by
//! [`ExpectBot::shallow`] with that `deep`, and every count up to 20 has a
//! row; with `deeper`, three claims deep to that many cards
//! ([`ExpectBot::deeper`]); with `budget`, deeper still by
//! [`ExpectBot::budget`].  `players` (default 4) is the table's size and
//! `threshold` (default 10) the 胡 to win and `base` the 底 (default 0, none),
//! the leaves read from that table's [`Eval::of`].  With `chances`, the
//! bot also works out its pick's chance to win to that many cards, as the
//! hint does at [`Rules::new`]'s table ([`ExpectBot::chances`]); 0 is none.
//! `belly` (default 0, off) is 1 for 大肚胡牌 ([`Rules::belly`]).
use rand::SeedableRng as _;
use rand::rngs::SmallRng;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;
use tsap_oo::susik::Card;
use tsap_oo::{
    Claim, ClaimOptions, Eval, ExpectBot, HeuristicBot, Phase, Round, Rules, Seat, Step, Strategy,
    Table, View,
};

/// Concealed cards once discarded, and the microseconds the ranking took
type Decision = (usize, u128);

struct Timed {
    bot: ExpectBot,
    log: Rc<RefCell<Vec<Decision>>>,
}

impl Timed {
    fn record(&self, view: &View<'_>, start: Instant) {
        let micros = start.elapsed().as_micros();
        let discarding = matches!(view.phase(), Phase::Discard(_));
        let cards = view.hand().len() - usize::from(discarding);
        self.log.borrow_mut().push((cards, micros));
    }
}

impl Strategy for Timed {
    fn claim(&mut self, view: &View<'_>, options: &ClaimOptions) -> Claim {
        let start = Instant::now();
        let claim = self.bot.claims(view, options)[0].0;
        self.record(view, start);
        claim
    }

    fn discard(&mut self, view: &View<'_>) -> Card {
        let start = Instant::now();
        let card = self.bot.discards(view)[0].0;
        self.record(view, start);
        card
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut arg = |default: u64| args.next().and_then(|s| s.parse().ok()).unwrap_or(default);
    let (rounds, base, gate) = (arg(1000), arg(0), arg(10) as usize);
    let deep = args.next().map(|s| s.parse::<usize>().unwrap());
    let mut rest = |default: usize| args.next().map_or(default, |s| s.parse().unwrap());
    let (deeper, budget, players, threshold) = (rest(0), rest(0), rest(4), rest(10));
    let base_points = rest(0) as u32;
    let chances = rest(0);
    let belly = rest(0) > 0;
    let mut rules = Rules::new();
    rules.players = players;
    rules.threshold = threshold as u32;
    rules.base = (base_points > 0).then_some(base_points);
    rules.belly = belly;
    let mut bot = ExpectBot::new(&rules).gated(gate);
    if let Some(deep) = deep {
        bot = bot
            .shallow(Eval::of(&rules), deep)
            .deeper(deeper)
            .budget(budget);
    }
    if chances > 0 {
        bot = bot.chances(chances);
    }
    let log = Rc::<RefCell<Vec<Decision>>>::default();

    // The bots sit through every round, as a client's do, and keep what
    // they have worked out about the hands they met.
    let mut seats =
        Seat::ALL.map(|_| Some(Box::new(HeuristicBot::new(&rules)) as Box<dyn Strategy>));
    seats[1] = Some(Box::new(Timed {
        bot,
        log: Rc::clone(&log),
    }));
    let mut table: Option<Table> = None;
    for seed in base..base + rounds {
        let mut rng = SmallRng::seed_from_u64(seed);
        let round = Round::deal(rules, Seat::ALL[seed as usize % players], &mut rng);
        let table = match &mut table {
            Some(table) => {
                *table.round_mut() = round;
                table
            }
            None => table.insert(Table::new(round, std::mem::take(&mut seats))),
        };
        assert_eq!(table.run(), Ok(Step::Finished));
    }

    println!("seed base {base}, {rounds} rounds");
    println!("| cards | decisions | mean ms | p50 | p95 | p99 | max |");
    println!("| --- | ---: | ---: | ---: | ---: | ---: | ---: |");
    // Each row keeps the decisions with this many concealed cards
    let mut rows = vec![
        ("all".to_owned(), 0..=usize::MAX),
        (format!("over {gate}"), gate + 1..=usize::MAX),
        (format!("{gate} or fewer"), 0..=gate),
    ];
    let last = if deep.is_some() { 20 } else { gate };
    rows.extend((11..=last).map(|cards| (cards.to_string(), cards..=cards)));
    for (label, keep) in rows {
        let mut micros: Vec<u128> = log
            .borrow()
            .iter()
            .filter(|d| keep.contains(&d.0))
            .map(|d| d.1)
            .collect();
        micros.sort_unstable();
        let n = micros.len();
        // A gate of 20 leaves no decision past it
        if n == 0 {
            continue;
        }
        let ms = |q: f64| micros[((n as f64 * q) as usize).min(n - 1)] as f64 / 1e3;
        let mean = micros.iter().sum::<u128>() as f64 / n as f64 / 1e3;
        println!(
            "| {label} | {n} | {mean:.2} | {:.2} | {:.2} | {:.2} | {:.2} |",
            ms(0.5),
            ms(0.95),
            ms(0.99),
            ms(1.0),
        );
    }
}
