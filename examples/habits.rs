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

    /// The hand's lone cards of each family, and each card's family if lone
    ///
    /// Lone as `HeuristicBot`'s `prospects` has it: loose, and no card
    /// outside the melds of three or more (a pair's, a lone general's) and
    /// no unseen third card would make a meld of its family with it.
    fn lone(&mut self, view: &View<'_>) -> ([u8; 3], impl Fn(Card) -> Option<usize> + use<>) {
        let hand = view.hand();
        let layout = self.tight.layout(hand).expect("loose cards are allowed");
        let (loose, free) = (
            layout.loose,
            layout
                .melds
                .iter()
                .filter(|meld| meld.size() >= 3)
                .fold(hand, |rest, meld| rest - meld.cards()),
        );
        let live = Seat::ALL
            .into_iter()
            .flat_map(|seat| view.exposed(seat))
            .flat_map(|meld| meld.cards())
            .chain(view.discards().iter().map(|&(_, card)| card))
            .fold(Hand::FULL - hand, Hand::without);
        let alone = move |card: Card| {
            let mate = |other: Card| {
                other != card
                    && family(other.rank) == family(card.rank)
                    && (card.rank == Rank::Soldier || other.color == card.color)
                    && hand.count(other) < 3
            };
            loose.contains(card)
                && !Hand::FULL.distinct().any(|(third, _)| {
                    mate(third)
                        && live.contains(third)
                        && free
                            .distinct()
                            .any(|(other, _)| other != third && mate(other))
                })
        };
        let mut held = [0; 3];
        for (card, n) in loose.distinct().filter(|&(card, _)| alone(card)) {
            held[family(card.rank)] += n;
        }
        (held, move |card| alone(card).then(|| family(card.rank)))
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
        let (held, alone) = self.lone(view);
        let families: Vec<_> = (0..3).filter(|&f| held[f] > 0).collect();
        if families.len() >= 2 {
            let name = |card| alone(card).map_or("kept", |f| FAMILIES[f]);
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
