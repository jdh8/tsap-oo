//! Every pair the desktop [`ExpectBot`] may eat, by what the eat does to the
//! hand's [`ceiling`] with no general from outside and with one, and what
//! the bot makes of it.  Seat 1 plays it among three `HeuristicBot`s, the
//! A/B table, or with `BOT=desktop` among three more of itself.  One CSV
//! row a decision on stdout, and on stderr one for each hand a discard
//! leaves waiting: what it waits on, the DP's chance to win and whether it
//! won.
//!
//! Beside the exact ceiling each pair row has the pair limit as a player
//! counts it at the table (`../tsap-oo-book/src/material/pairs.md`), read
//! strictly and hopefully, and the loose cards the eat leaves.
//!
//! ```sh
//! cargo run --release --example overspend -- [rounds] [seed base] > pairs.csv 2> waiting.csv
//! ```
//!
//! `research/overspend.py` makes the tables of the two files.
use rand::SeedableRng as _;
use rand::rngs::SmallRng;
use std::cell::RefCell;
use std::rc::Rc;
use tsap_oo::susik::{
    Card, Color, Hand, Meld, Rank, Solver, Values, completions, locked_completions,
};
use tsap_oo::{
    Claim, ClaimOptions, Eval, ExpectBot, Graph, Outlook, Payoff, Prune, Round, Rules, Seat, Step,
    Strategy, Table, View, ceiling, discardable,
};

mod common;

/// The pair limit of the book's three steps: `base` lone generals and
/// four-card melds, moved three pairs at a time by the 胡 the rich melds
/// have over a hand of seven melds of 1 胡, against what the threshold asks
fn limit(threshold: u32, base: i32, excess: i32) -> i32 {
    base + 3 * (excess - (threshold as i32 - 7)).div_euclid(2)
}

/// What a meld adds to the count's base and to its 胡 over 1 a three cards
fn tally(values: &Values, meld: &Meld) -> (i32, i32) {
    let hu = values.score(meld) as i32;
    match meld.size() {
        1 => (1, 0),
        2 => (0, 0),
        3 => (0, hu - 1),
        _ => (1, hu - 2),
    }
}

/// Every base and excess the soldiers `n` of each colour can add, from
/// option `from` on: a quad or a triplet of one colour, or a set of colours
fn soldiers(
    rules: &Rules,
    n: [u8; 4],
    live: [bool; 4],
    hopeful: bool,
    from: u8,
    got: (i32, i32),
    out: &mut Vec<(i32, i32)>,
) {
    out.push(got);
    let card = Card::new(Color::Red, Rank::Soldier);
    for option in from..23 {
        let mut left = n;
        let gain = if option < 8 {
            // Four of a colour, then three
            let (i, same) = (usize::from(option % 4), 4 - option / 4);
            if n[i] < same {
                continue;
            }
            left[i] -= same;
            match same {
                4 => tally(&rules.concealed, &Meld::Quad(card)),
                _ if hopeful && live[i] => tally(&rules.exposed, &Meld::Quad(card)),
                _ => tally(&rules.concealed, &Meld::Triplet(card)),
            }
        } else {
            let mask = option - 7;
            let held = |i: usize| mask >> i & 1 == 1;
            if (0..4).any(|i| held(i) && n[i] == 0) {
                continue;
            }
            (0..4).filter(|&i| held(i)).for_each(|i| left[i] -= 1);
            let more = hopeful && (0..4).any(|i| !held(i) && live[i]);
            let colors = mask.count_ones() + u32::from(more);
            if colors < 3 {
                continue;
            }
            let set = Color::ALL.into_iter().take(colors as usize).collect();
            tally(&rules.concealed, &Meld::Soldiers(set))
        };
        let got = (got.0 + gain.0, got.1 + gain.1);
        soldiers(rules, left, live, hopeful, option, got, out);
    }
}

/// The pair limit a player counts for `hand` beside `exposed`, the best of
/// the ways to read the generals and the soldiers
///
/// Read strictly, only whole melds are rich.  Read hopefully, so is a
/// general with one of its 士象 while the other is in `live`, two colours
/// of soldiers while a third is, and three of a kind or three colours take
/// a live fourth.  No general comes from outside, as in the ceiling the
/// rows are grouped by.
// ponytail: exposed melds are never extended and the 21 cards are never
// counted, as in the book; the exact answer is `ceiling`
fn count(rules: &Rules, exposed: &[Meld], hand: Hand, live: Hand, hopeful: bool) -> i32 {
    let n = |color, rank| hand.count(Card::new(color, rank));
    let (mut base, mut excess) = (0, 0);
    let mut add = |(b, e): (i32, i32)| {
        base += b;
        excess += e;
    };
    for meld in exposed {
        add(tally(&rules.exposed, meld));
    }
    let (mut generals, mut courts) = (0, 0);
    for color in Color::ALL {
        for rank in &Rank::ALL[1..6] {
            let card = Card::new(color, *rank);
            match hand.count(card) {
                4 => add(tally(&rules.concealed, &Meld::Quad(card))),
                3 if hopeful && live.contains(card) => {
                    add(tally(&rules.exposed, &Meld::Quad(card)));
                }
                3 => add(tally(&rules.concealed, &Meld::Triplet(card))),
                _ => {}
            }
        }
        // 士象 in a set of three or four stay there
        let free = |rank| Some(n(color, rank)).filter(|&n| n < 3).unwrap_or(0);
        let (g, a, e) = (
            n(color, Rank::General),
            free(Rank::Advisor),
            free(Rank::Elephant),
        );
        let wait = |rank| u8::from(hopeful) * live.count(Card::new(color, rank));
        generals += i32::from(g);
        // Whole 將士象, 將士 waiting for 象 and 將象 waiting for 士
        courts += (0..=g)
            .flat_map(|x| (0..=g - x).map(move |p| (x, p)))
            .filter(|&(x, p)| x <= e && x + p <= a && p <= wait(Rank::Elephant))
            .map(|(x, p)| x + p + (g - x - p).min(e - x).min(wait(Rank::Advisor)))
            .max()
            .map_or(0, i32::from);
    }
    let mut sets = Vec::new();
    let held = Color::ALL.map(|color| n(color, Rank::Soldier));
    let more = Color::ALL.map(|color| live.contains(Card::new(color, Rank::Soldier)));
    soldiers(rules, held, more, hopeful, 0, (0, 0), &mut sets);
    sets.iter()
        .flat_map(|&(b, e)| {
            (0..=courts)
                .map(move |k| limit(rules.threshold, base + b + generals - k, excess + e + k))
        })
        .max()
        .expect("no soldier set is a choice")
}

/// The cards of `hand` in no meld of three and no partial a card of `live`
/// completes, generals aside: a pair whose third is gone is two of them
fn orphans(hand: Hand, live: Hand) -> usize {
    let whole = |meld: &Meld| meld.size() >= 3;
    hand.iter()
        .filter(|&card| card.rank != Rank::General)
        .filter(|&card| !completions(hand.without(card), card).iter().any(whole))
        .filter(|&card| {
            !live.distinct().any(|(draw, n)| {
                n > 0
                    && completions(hand, draw)
                        .iter()
                        .any(|m| whole(m) && m.contains(card))
            })
        })
        .count()
}

struct Logged {
    bot: ExpectBot,
    win: Solver,
    log: Rc<RefCell<Vec<String>>>,
    /// A row for each hand left waiting by a discard
    waiting: Rc<RefCell<Vec<String>>>,
}

impl Logged {
    /// Unseen cards `hand` wins on beside `base`: generals, which any seat's
    /// draw brings and no discard does, and the rest
    fn waits(&mut self, rules: &Rules, hand: Hand, base: u32, live: Hand) -> (u32, u32) {
        let (mut generals, mut others) = (0, 0);
        for (card, n) in live.distinct() {
            let wins = locked_completions(hand, card).iter().any(|meld| {
                self.win
                    .best(hand - meld.cards().without(card))
                    .and_then(|rest| u32::try_from(rest).ok())
                    .is_some_and(|rest| base + rules.exposed.score(meld) + rest >= rules.threshold)
            });
            if wins && card.rank == Rank::General {
                generals += u32::from(n);
            } else if wins {
                others += u32::from(n);
            }
        }
        (generals, others)
    }
}

impl Strategy for Logged {
    fn claim(&mut self, view: &View<'_>, options: &ClaimOptions) -> Claim {
        let answers = self.bot.claims(view, options);
        let played = answers[0].0;
        let offer = view.offer().expect("an offer");
        let pair = Claim::Eat(Meld::Pair(offer.card));
        if options.forced() || !options.eats.contains(&Meld::Pair(offer.card)) {
            return played;
        }
        let rules = view.rules();
        let (hand, exposed) = (view.hand(), view.exposed(view.seat()));
        let shown = Seat::ALL
            .into_iter()
            .flat_map(|seat| view.exposed(seat))
            .flat_map(|meld| meld.cards())
            .chain(view.discards().iter().map(|&(_, card)| card))
            .chain([offer.card]);
        let live = shown.fold(Hand::FULL - hand, Hand::without);
        let base: u32 = exposed.iter().map(|meld| rules.exposed.score(meld)).sum();
        let eaten = [exposed, &[Meld::Pair(offer.card)]].concat();
        let rest = hand.without(offer.card);
        let top = |exposed: &[Meld], hand, g| {
            ceiling(rules, exposed, hand, live, g).map_or(-1, |hu| hu as i32)
        };
        let value = |want: &dyn Fn(Claim) -> bool| {
            answers
                .iter()
                .filter(|a| want(a.0))
                .map(|a| a.1)
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let kings: u32 = live
            .distinct()
            .filter(|(card, _)| card.rank == Rank::General)
            .map(|(_, n)| u32::from(n))
            .sum();
        let pass = self.waits(rules, hand, base, live);
        // The discard after the eat that waits on the most
        let eat = discardable(rest, Some(offer.card))
            .distinct()
            .map(|(card, _)| self.waits(rules, rest.without(card), base, live))
            .max_by_key(|&(g, o)| g + o)
            .unwrap_or((0, 0));
        self.log.borrow_mut().push(format!(
            "{},{},{},{},{},{},{},{},{},{},{:.4},{:.4},{:.4},{},{},{},{},{},{},{},{},{},{},{},{}{}",
            hand.len(),
            base,
            view.pile_len().saturating_sub(rules.dead()),
            live.len(),
            kings,
            top(exposed, hand, 0),
            top(exposed, hand, 1),
            top(&eaten, rest, 0),
            top(&eaten, rest, 1),
            match played {
                p if p == pair => "pair",
                Claim::Pass => "pass",
                _ => "other",
            },
            value(&|c| c == pair),
            value(&|c| c == Claim::Pass),
            value(&|c| c != pair && c != Claim::Pass),
            pass.0,
            pass.1,
            eat.0,
            eat.1,
            u8::from(offer.source == view.seat()),
            exposed.iter().filter(|meld| meld.size() == 2).count(),
            count(rules, &eaten, rest, live, false),
            count(rules, &eaten, rest, live, true),
            orphans(rest, live),
            hand,
            exposed
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(" "),
            offer.card.color.name(),
            offer.card,
        ));
        played
    }

    fn discard(&mut self, view: &View<'_>) -> Card {
        let card = self.bot.discard(view);
        let rules = view.rules();
        let hand = view.hand().without(card);
        let exposed = view.exposed(view.seat());
        let shown = Seat::ALL
            .into_iter()
            .flat_map(|seat| view.exposed(seat))
            .flat_map(|meld| meld.cards())
            .chain(view.discards().iter().map(|&(_, card)| card));
        let live = shown.fold(Hand::FULL - view.hand(), Hand::without);
        let base: u32 = exposed.iter().map(|meld| rules.exposed.score(meld)).sum();
        let (generals, others) = self.waits(rules, hand, base, live);
        if generals + others == 0 {
            return card;
        }
        let draws = view.pile_len().saturating_sub(rules.dead());
        // The DP's chance to win from here, where the bot plays by it whole
        let chance = if hand.len() <= 14 {
            // `ExpectBot::new`'s at four players and 10 胡
            let outlook = Outlook::default();
            let graph = Graph::new(rules, live, &[(hand, base)], Prune::default());
            graph.values(&outlook, draws, Payoff::Win)[graph.roots()[0]]
        } else {
            f64::NAN
        };
        let kings: u32 = live
            .distinct()
            .filter(|(card, _)| card.rank == Rank::General)
            .map(|(_, n)| u32::from(n))
            .sum();
        self.waiting.borrow_mut().push(format!(
            "{},{},{},{},{},{},{},{:.4}",
            hand.len(),
            base,
            draws,
            live.len(),
            kings,
            generals,
            others,
            chance
        ));
        card
    }
}

/// Play round `seed`: a row for each pair seat 1 might eat, and one for
/// each hand it left waiting
fn play(seed: u64) -> (Vec<String>, Vec<String>) {
    let rules = Rules::new();
    let mut rng = SmallRng::seed_from_u64(seed);
    let round = Round::deal(rules, Seat::ALL[(seed % 4) as usize], &mut rng);
    let log = Rc::<RefCell<Vec<String>>>::default();
    let waiting = Rc::<RefCell<Vec<String>>>::default();
    let mut seats = Seat::ALL.map(|_| Some(common::bot(&rules)));
    seats[1] = Some(Box::new(Logged {
        bot: ExpectBot::new(&rules)
            .gated(14)
            .shallow(Eval::of(&rules), 17),
        win: Solver::new(rules.concealed, None).locked(),
        log: Rc::clone(&log),
        waiting: Rc::clone(&waiting),
    }));
    let mut table = Table::new(round, seats);
    assert_eq!(table.run(), Ok(Step::Finished));
    let result = table.round().result().expect("finished");
    let won = result.winner == Some(Seat::ALL[1]);
    let end = format!(",{},{}", u8::from(won), u8::from(result.winner.is_some()));
    drop(table);
    let rows = |log: Rc<RefCell<Vec<String>>>| {
        log.take()
            .into_iter()
            .map(|row| format!("{seed},{row}{end}"))
            .collect()
    };
    (rows(log), rows(waiting))
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut arg = |default: u64| args.next().and_then(|s| s.parse().ok()).unwrap_or(default);
    let (rounds, base) = (arg(100), arg(0));
    // The book's examples: lone generals and four-card melds, 胡 over, limit
    for (count, excess, pairs) in [
        (2, 3, 2),
        (3, 1, 0),
        (4, 1, 1),
        (3, 3, 3),
        (2, 4, 2),
        (1, 6, 4),
        (6, 0, 0),
    ] {
        assert_eq!(limit(10, count, excess), pairs);
    }
    assert_eq!(
        [0, 1, 2, 3, 4].map(|excess| limit(8, 0, excess)),
        [-3, 0, 0, 3, 3]
    );
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()) as u64;
    let rows: Vec<(Vec<String>, Vec<String>)> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|t| {
                scope.spawn(move || {
                    (t..rounds)
                        .step_by(threads as usize)
                        .map(|i| play(base + i))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("a round panicked"))
            .collect()
    });
    println!(
        "seed,cards,base,draws,live,kings,c0b,c1b,c0a,c1a,played,v_pair,v_pass,v_other,\
         pass_g,pass_o,eat_g,eat_o,own,pairs,strict,hopeful,orphans,hand,exposed,offer,won,ended"
    );
    eprintln!("seed,cards,base,draws,live,kings,generals,others,chance,won,ended");
    for (pairs, waiting) in rows {
        for row in pairs {
            println!("{row}");
        }
        for row in waiting {
            eprintln!("{row}");
        }
    }
}
