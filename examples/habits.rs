//! What four bots do where the book gives a rule `HeuristicBot` was tuned
//! by, and what `HeuristicBot` would do in the same spot.  Every seat plays
//! [`common::bot`] (with `BOT=desktop` the desktop's `ExpectBot`), and at
//! each decision a fresh `HeuristicBot` is asked the same question.  One CSV
//! row a spot, `research/habits.py` makes the tables:
//!
//! - `eat`: an eat is on offer.  `swap` is an eat into a meld the hand
//!   already holds, its one copy of the card left loose (the book's 吃進已成
//!   組的牌); `pair` an eat into a pair.  Last, whether the card is the seat's
//!   own draw rather than the draw or discard of the seat before it.
//! - `wait`: some discard leaves the hand waiting, by `HeuristicBot`'s
//!   [`Terms::waits`]: the most unseen cards a discard waits on, and what
//!   each bot's discard waits on.
//! - `lone`: the hand holds cards that go with nothing (孤張) of two
//!   families or more: loose in the layout with the fewest loose cards and
//!   no 搭子 with another loose card or a general.  The families held, and the family
//!   each bot's discard is of, or `kept` for a card that is not lone.  Last,
//!   the lone cards held of each of those families.
//! - `partial`: the hand holds a 搭子, two loose cards one unseen card short
//!   of a run, a lone general counting as loose: 兵卒, 將士象 with the
//!   general held, 車馬炮, or 士象 without it.  The kinds held, and the kind
//!   each bot's discard is of, or `lone` for a lone card, `beside` for a
//!   card whose only mate is in a pair, `kept` for a card in a meld.  Last,
//!   the lone cards held, then for each bot's discard the unseen cards its
//!   搭子 waits on and the fewest and the most any card of that kind held
//!   waits on (zeros if it broke no 搭子).
//!
//! ```sh
//! BOT=desktop cargo run --release --example habits -- [rounds] [seed] > habits.csv
//! ```
use std::cell::RefCell;
use std::rc::Rc;
use tsap_oo::susik::{Card, Hand, Meld, Rank, Solver};
use tsap_oo::{
    Claim, ClaimOptions, HeuristicBot, Rules, Seat, Step, Strategy, Table, View, discardable,
};

mod common;

const FAMILIES: [&str; 3] = ["士象", "車馬炮", "兵卒"];

const KINDS: [&str; 4] = ["兵卒", "將士象", "車馬炮", "士象"];

/// What a card is to the hand that might discard it
#[derive(Clone, Copy)]
enum Part {
    /// In a meld, a pair among them
    Kept,
    /// Loose with nothing to go with, of this family
    Lone(usize),
    /// Loose with no mate but a pair's card
    Beside,
    /// In a 搭子 of this kind, waiting on this many unseen cards
    Partial(usize, u8),
}

const fn family(rank: Rank) -> usize {
    match rank {
        Rank::General | Rank::Advisor | Rank::Elephant => 0,
        Rank::Chariot | Rank::Horse | Rank::Cannon => 1,
        Rank::Soldier => 2,
    }
}

struct Logged {
    bot: Box<dyn Strategy>,
    rules: Rules,
    /// The layout for the most 胡, and the one with the fewest loose cards
    rich: Solver,
    tight: Solver,
    log: Rc<RefCell<Vec<String>>>,
}

impl Logged {
    fn act(&mut self, view: &View<'_>, claim: Claim) -> &'static str {
        let offer = view.offer().expect("an offer").card;
        match claim {
            Claim::Pass => "pass",
            Claim::Pong => "pong",
            Claim::Eat(Meld::Pair(_)) => "pair",
            Claim::Eat(meld) => {
                let hand = view.hand();
                let held = hand.count(offer) == 1
                    && self
                        .rich
                        .layout(hand)
                        .is_some_and(|layout| layout.melds.contains(&meld));
                if held { "swap" } else { "eat" }
            }
        }
    }

    /// The hand's loose cards, and what each card is to the hand
    ///
    /// Lone as `HeuristicBot`'s `prospects` has it: loose, and no card
    /// outside the melds of three or more (a pair's, a lone general's) and
    /// no unseen third card would make a meld of its family with it.
    fn parts(&mut self, view: &View<'_>) -> (Hand, impl Fn(Card) -> Part + use<>) {
        let hand = view.hand();
        let layout = self.tight.layout(hand).expect("loose cards are allowed");
        let outside = |size| {
            let melds = layout.melds.iter().filter(|meld| meld.size() >= size);
            melds.fold(hand, |rest, meld| rest - meld.cards())
        };
        let (loose, free, core) = (layout.loose, outside(3), outside(2));
        let live = Seat::ALL
            .into_iter()
            .flat_map(|seat| view.exposed(seat))
            .flat_map(|meld| meld.cards())
            .chain(view.discards().iter().map(|&(_, card)| card))
            .fold(Hand::FULL - hand, Hand::without);
        // The unseen cards that make a meld of `card` and a mate in `pool`
        let outs = move |card: Card, pool: Hand| -> u8 {
            let mate = |other: Card| {
                other != card
                    && family(other.rank) == family(card.rank)
                    && (card.rank == Rank::Soldier || other.color == card.color)
                    && hand.count(other) < 3
            };
            Hand::FULL
                .distinct()
                .filter(|&(third, _)| {
                    mate(third)
                        && pool
                            .distinct()
                            .any(|(other, _)| other != third && mate(other))
                })
                .map(|(third, _)| live.count(third))
                .sum()
        };
        let part = move |card: Card| {
            let general =
                |(other, _): (Card, u8)| other.rank == Rank::General && other.color == card.color;
            let kind = match family(card.rank) {
                2 => 0,
                1 => 2,
                _ if core.distinct().any(general) => 1,
                _ => 3,
            };
            if !loose.contains(card) {
                Part::Kept
            } else if outs(card, free) == 0 {
                Part::Lone(family(card.rank))
            } else {
                match outs(card, core) {
                    0 => Part::Beside,
                    live => Part::Partial(kind, live),
                }
            }
        };
        (loose, part)
    }

    fn row(&self, view: &View<'_>, kind: &str, rest: &str) {
        self.log.borrow_mut().push(format!(
            "{kind},{},{},{rest}",
            view.hand().len(),
            view.pile_len().saturating_sub(self.rules.dead())
        ));
    }
}

impl Strategy for Logged {
    fn claim(&mut self, view: &View<'_>, options: &ClaimOptions) -> Claim {
        let played = self.bot.claim(view, options);
        if options.eats.is_empty() || options.forced() {
            return played;
        }
        let heuristic = HeuristicBot::new(&self.rules).claim(view, options);
        let swap = options
            .eats
            .iter()
            .any(|&meld| self.act(view, Claim::Eat(meld)) == "swap");
        let (a, b) = (self.act(view, played), self.act(view, heuristic));
        let own = view.offer().expect("an offer").source == view.seat();
        let row = format!("{},{a},{b},{}", u8::from(swap), u8::from(own));
        self.row(view, "eat", &row);
        played
    }

    fn discard(&mut self, view: &View<'_>) -> Card {
        let played = self.bot.discard(view);
        let heuristic = HeuristicBot::new(&self.rules).discard(view);
        let hand = view.hand();
        let mut terms = HeuristicBot::new(&self.rules);
        let mut waits = |card: Card| terms.terms(view, hand.without(card)).map_or(0, |t| t.waits);
        let most = discardable(hand, view.locked())
            .distinct()
            .map(|(card, _)| waits(card))
            .max()
            .unwrap_or(0);
        if most > 0 {
            let row = format!("{most},{},{},", waits(played), waits(heuristic));
            self.row(view, "wait", &row);
        }
        let (loose, part) = self.parts(view);
        let mut held = [0; 3];
        let mut partials = Vec::new();
        for (card, n) in loose.distinct() {
            match part(card) {
                Part::Lone(family) => held[family] += n,
                Part::Partial(kind, live) => partials.push((kind, live)),
                Part::Kept | Part::Beside => {}
            }
        }
        let families: Vec<_> = (0..3).filter(|&f| held[f] > 0).collect();
        if families.len() >= 2 {
            let name = |card| match part(card) {
                Part::Lone(family) => FAMILIES[family],
                _ => "kept",
            };
            let join = |each: &dyn Fn(usize) -> String| {
                let parts: Vec<_> = families.iter().map(|&f| each(f)).collect();
                parts.join("+")
            };
            let row = format!(
                "{},{},{},{}",
                join(&|f| FAMILIES[f].into()),
                name(played),
                name(heuristic),
                join(&|f| held[f].to_string())
            );
            self.row(view, "lone", &row);
        }
        if !partials.is_empty() {
            let kinds: Vec<_> = (0..KINDS.len())
                .filter(|&kind| partials.iter().any(|&(k, _)| k == kind))
                .map(|kind| KINDS[kind])
                .collect();
            let name = |card| match part(card) {
                Part::Kept => "kept",
                Part::Lone(_) => "lone",
                Part::Beside => "beside",
                Part::Partial(kind, _) => KINDS[kind],
            };
            let span = |card| match part(card) {
                Part::Partial(kind, live) => {
                    let of = || partials.iter().filter(|&&(k, _)| k == kind).map(|p| p.1);
                    let (least, most) = (of().min().unwrap_or(live), of().max().unwrap_or(live));
                    format!("{live}+{least}+{most}")
                }
                _ => "0+0+0".into(),
            };
            let row = format!(
                "{},{},{},{}+{}+{}",
                kinds.join("+"),
                name(played),
                name(heuristic),
                held.iter().sum::<u8>(),
                span(played),
                span(heuristic)
            );
            self.row(view, "partial", &row);
        }
        played
    }
}

fn main() {
    let mut args = std::env::args().skip(1).map(|s| s.parse::<u64>().ok());
    let rounds = args.next().flatten().unwrap_or(100);
    let seed = args.next().flatten().unwrap_or(0);
    let rules = Rules::new();
    let rows = common::deals(rules, rounds, seed, |round| {
        let log = Rc::<RefCell<Vec<String>>>::default();
        let seats = Seat::ALL.map(|_| {
            Some(Box::new(Logged {
                bot: common::bot(&rules),
                rules,
                rich: Solver::new(rules.concealed, Some(0)).locked(),
                tight: Solver::new(rules.concealed, Some(16)).locked(),
                log: Rc::clone(&log),
            }) as Box<dyn Strategy>)
        });
        let mut table = Table::new(round, seats);
        assert_eq!(table.run(), Ok(Step::Finished));
        drop(table);
        log.take()
    });
    println!("round,kind,cards,draws,spot,played,heuristic,more");
    for (i, round) in rows.iter().enumerate() {
        for row in round {
            println!("{i},{row}");
        }
    }
}
