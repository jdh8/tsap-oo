//! 兵兵卒 at the discard that leaves the hand waiting, under a 底 of 1 with
//! 點花, or with `base` 0 at the default settlement: throw the odd soldier and wait with every card in a meld (a
//! general, a pair's third card: one 胡 more), or throw one of the pair and
//! wait on the other two colours (three 胡 more).
//!
//! Four desktop `ExpectBot`s play (`web/src/lib.rs`'s bot for this table:
//! the DP from 15 concealed cards, a graph two claims deep to 17).  A spot
//! is a discard where the concealed hand's only soldiers are two of one
//! colour and one of another, either may be thrown, and each throw leaves a
//! wait with an unseen card to win on.  There the pile is reshuffled
//! `shuffles` times with every hand as it is (`View::peek`), both throws
//! are played out on each by fresh bots, and the seat is paid as
//! `Game::settle` pays it.  The round then goes on as the bots play it.
//!
//! One CSV row a spot: the 胡 a win on the two colours would make less 3
//! (`h`); for the odd soldier thrown and then for one of the pair, the
//! unseen cards waited on and the least and the most 胡 they win at; what
//! the bot threw (`odd`, `pair` or `other`); the mean points of each throw,
//! the share of the shuffles it won, and the mean and the standard deviation
//! of the difference, odd less pair.  `research/soldiers.py` makes the
//! tables.
//!
//! ```sh
//! cargo run --release --features peek --example soldiers -- [rounds] [seed] [shuffles] [base] > soldiers.csv
//! ```
use rand::SeedableRng as _;
use rand::rngs::SmallRng;
use tsap_oo::susik::{Card, Hand, Rank};
use tsap_oo::{
    Eval, ExpectBot, Phase, Round, RoundResult, Rules, Seat, Strategy, View, discardable,
};

mod common;

fn bots(rules: &Rules) -> [Box<dyn Strategy>; Seat::COUNT] {
    Seat::ALL.map(|_| {
        Box::new(ExpectBot::new(rules).gated(15).shallow(Eval::of(rules), 17)) as Box<dyn Strategy>
    })
}

/// Let the pending seat act; `false` once the round is over
fn step(round: &mut Round, bots: &mut [Box<dyn Strategy>; Seat::COUNT]) -> bool {
    match round.phase() {
        Phase::Finished => return false,
        Phase::Claim(seat) => {
            let options = round.claim_options(seat);
            let claim = bots[seat.index()].claim(&View::new(round, seat), &options);
            round.claim(seat, claim).expect("a legal claim");
        }
        Phase::Discard(seat) => {
            let card = bots[seat.index()].discard(&View::new(round, seat));
            round.discard(seat, card).expect("a legal discard");
        }
    }
    true
}

/// What `seat` is paid, as `Game::settle` has it
fn points(rules: &Rules, result: &RoundResult, seat: Seat) -> f64 {
    let others = rules.players as f64 - 1.0;
    match (result.winner, result.foul) {
        (Some(winner), _) => {
            let pay = f64::from(rules.pays(result.hu) + result.flower_hu());
            if winner == seat { others * pay } else { -pay }
        }
        (None, Some(foul)) => {
            let pay = f64::from(rules.foul());
            if foul == seat { -others * pay } else { pay }
        }
        (None, None) => 0.0,
    }
}

/// The pair's card and the odd soldier, if those are the hand's soldiers
/// and either may be thrown
fn soldiers(hand: Hand, locked: Option<Card>) -> Option<(Card, Card)> {
    let held: Vec<_> = hand
        .distinct()
        .filter(|(card, _)| card.rank == Rank::Soldier)
        .collect();
    let (pair, odd) = match held[..] {
        [(pair, 2), (odd, 1)] | [(odd, 1), (pair, 2)] => (pair, odd),
        _ => return None,
    };
    let free = discardable(hand, locked);
    (free.contains(pair) && free.contains(odd)).then_some((pair, odd))
}

/// The unseen cards `hand` wins on, and the least and the most 胡 they win at
fn waits(round: &Round, seat: Seat, hand: Hand, live: Hand) -> Option<(u8, u32, u32)> {
    let wins: Vec<_> = Card::ALL
        .into_iter()
        .filter(|&card| live.contains(card))
        .filter_map(|card| Some((live.count(card), round.win(seat, hand, card)?.0)))
        .collect();
    let hu = || wins.iter().map(|&(_, hu)| hu);
    Some((wins.iter().map(|w| w.0).sum(), hu().min()?, hu().max()?))
}

fn probe(round: &Round, seat: Seat, rng: &mut SmallRng, shuffles: usize) -> Option<String> {
    let rules = *round.rules();
    let view = View::new(round, seat);
    let hand = view.hand();
    let (pair, odd) = soldiers(hand, view.locked())?;
    let live = Seat::ALL
        .into_iter()
        .flat_map(|seat| view.exposed(seat))
        .flat_map(|meld| meld.cards())
        .chain(view.discards().iter().map(|&(_, card)| card))
        .fold(Hand::FULL - hand, Hand::without);
    let whole = waits(round, seat, hand.without(odd), live)?;
    let colours = waits(round, seat, hand.without(pair), live)?;
    let played = match bots(&rules)[seat.index()].discard(&view) {
        card if card == odd => "odd",
        card if card == pair => "pair",
        _ => "other",
    };
    let (mut sum, mut won) = ([0.0; 2], [0.0; 2]);
    let (mut diff, mut squares) = (0.0, 0.0);
    for _ in 0..shuffles {
        let shuffled = view.peek(rng);
        let mut paid = [0.0; 2];
        for (i, card) in [odd, pair].into_iter().enumerate() {
            let mut round = shuffled.clone();
            round.discard(seat, card).expect("a legal discard");
            let mut bots = bots(&rules);
            while step(&mut round, &mut bots) {}
            let result = round.result().expect("a finished round");
            paid[i] = points(&rules, result, seat);
            sum[i] += paid[i];
            won[i] += f64::from(u8::from(result.winner == Some(seat)));
        }
        let d = paid[0] - paid[1];
        diff += d;
        squares += d * d;
    }
    let k = shuffles as f64;
    let mean = diff / k;
    let sd = ((squares - k * mean * mean) / (k - 1.0).max(1.0)).sqrt();
    Some(format!(
        "{},{},{},{},{},{},{},{},{},{played},{:.4},{:.4},{:.4},{:.4},{mean:.4},{sd:.4}",
        hand.len(),
        view.pile_len().saturating_sub(rules.dead()),
        colours.1 - 3,
        whole.0,
        whole.1,
        whole.2,
        colours.0,
        colours.1,
        colours.2,
        sum[0] / k,
        sum[1] / k,
        won[0] / k,
        won[1] / k,
    ))
}

fn main() {
    let mut args = std::env::args().skip(1).map(|s| s.parse::<u64>().ok());
    let rounds = args.next().flatten().unwrap_or(100);
    let seed = args.next().flatten().unwrap_or(0);
    let shuffles = args.next().flatten().unwrap_or(32) as usize;
    let mut rules = Rules::new();
    // 底 and 點花 together, or with 0 neither: the default settlement
    let base = args.next().flatten().unwrap_or(1) as u32;
    (rules.base, rules.flower) = ((base > 0).then_some(base), base > 0);
    let rows = common::deals(rules, rounds, seed, |mut round| {
        // The deal's own shuffles, whatever thread plays it
        let key = round.hand(Seat::ALL[0]).to_bits() as u64 ^ seed;
        let mut rng = SmallRng::seed_from_u64(key);
        let mut bots = bots(&rules);
        let mut rows = Vec::new();
        loop {
            if let Phase::Discard(seat) = round.phase() {
                rows.extend(probe(&round, seat, &mut rng, shuffles));
            }
            if !step(&mut round, &mut bots) {
                break rows;
            }
        }
    });
    println!(
        "round,cards,draws,h,odd_live,odd_least,odd_most,pair_live,pair_least,pair_most,\
         played,odd_points,pair_points,odd_won,pair_won,diff,sd"
    );
    for (i, round) in rows.iter().enumerate() {
        for row in round {
            println!("{i},{row}");
        }
    }
}
