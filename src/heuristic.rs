//! A greedy bot.

use crate::Seat;
use crate::ceiling::{BLOCKS, Reach, SLOTS, ceiling, member, members, slot};
use crate::round::{Claim, ClaimOptions, Phase, discardable, options};
use crate::rules::Rules;
use crate::strategy::Strategy;
use crate::view::View;
use susik::{Card, Hand, Layout, Meld, Rank, Solver, Values};

/// What a loose card, or a 胡 short of the threshold, costs a hand.
const WEIGHT: i32 = 4;

/// Loose-card costs of the two solvers: the first lays a hand out for 胡,
/// the second for the fewest loose cards.
// ponytail: two points of the 胡/loose trade-off, found by arena play; a
// solver returning the whole frontier would be exact.
const COSTS: [u32; 2] = [1, 16];

/// What a 胡 is worth in the units of [`prospects`]: the loose cards only
/// settle what the melds leave open.
// ponytail: one knob found by arena play, like `COSTS` and `OWN`.
const SCALE: i32 = 32;

/// What each unseen copy of a loose card adds to its grade.
const OWN: i32 = 2;

/// Copies of a card in the deck, and the most finishing cards a 搭子 is
/// graded on.
const COPIES: i32 = 4;

/// What each unseen card a hand would win on adds to its grade: more than
/// any 搭子 is graded per finishing card, since a win is taken from any seat.
// ponytail: one knob, set before its A/B and not tuned.
const WAIT: i32 = 8;

/// What a dead hand costs: more than any hand is worth, so one is kept only
/// when every choice is dead.
const DEAD: i32 = 1000;

/// The draws left from which [`HeuristicBot::discards`] keeps the hand's
/// [`ceiling`]: 23 cards in the pile at a table of four
const EARLY: usize = 17;

/// What the terms of a grade weigh, but for [`Terms::hu`], which weighs
/// [`SCALE`]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Weights {
    loose: i32,
    short: i32,
    own: i32,
    kept: i32,
    lonely: i32,
    waits: i32,
    /// Of each 胡 of a meld claimed
    gain: i32,
}

/// The weights found by arena play, at every table but that of [`STAGES`]
const FLAT: Weights = Weights {
    loose: -SCALE * WEIGHT,
    short: -SCALE * WEIGHT / 2,
    own: OWN,
    kept: 1,
    lonely: -1,
    waits: WAIT,
    gain: SCALE,
};

/// The weights at each [`stage`] of a round: the fit of `examples/fit.rs` to
/// 200,000 rounds at seed base 3,000,000,000, scaled to [`SCALE`] a 胡
///
/// Only for [`Rules::new`], the table they were fitted and measured at.
// ponytail: one rule set; another needs its own fit and its own A/B.
const STAGES: [Weights; 3] = [
    Weights {
        loose: -55,
        short: -15,
        own: -3,
        kept: 3,
        lonely: -2,
        waits: 26,
        gain: 22,
    },
    Weights {
        loose: -40,
        short: -13,
        own: -3,
        kept: 2,
        lonely: -2,
        waits: 29,
        gain: 25,
    },
    Weights {
        loose: -29,
        short: -14,
        own: -5,
        kept: 2,
        lonely: -3,
        waits: 35,
        gain: 26,
    },
];

/// The stage of a round with `pile` cards left in the pile, as the `fit`
/// example cuts it: 23 or more, 14 to 22, 13 or fewer
const fn stage(pile: usize) -> usize {
    match pile {
        23.. => 0,
        14..=22 => 1,
        _ => 2,
    }
}

/// The weights under `rules` with `pile` cards left in the pile
fn weights(rules: &Rules, pile: usize) -> Weights {
    if *rules == Rules::new() {
        STAGES[stage(pile)]
    } else {
        FLAT
    }
}

/// The terms of a hand's grade, each before its weight
///
/// [`HeuristicBot`] lays a hand out twice, once for 胡 and once for the
/// fewest loose cards, and grades it by whichever layout comes out higher.
/// These are that layout's counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Terms {
    /// 胡 of the melds
    pub hu: i32,
    /// Cards outside every meld
    pub loose: i32,
    /// Half-胡 the melds fall short of the threshold, after the half-胡
    /// the 搭子 among the loose cards may bring
    pub short: i32,
    /// Unseen copies of the loose cards, each of which would pair one
    pub own: i32,
    /// Over the loose cards in a 搭子: the 胡 of the meld each would be
    /// eaten into, times the unseen cards that would finish it, four at
    /// most
    pub kept: i32,
    /// Over the loose cards that go with nothing: four times the 胡 of the
    /// meld each would be eaten into
    pub lonely: i32,
    /// Unseen cards the hand would win on
    pub waits: i32,
}

impl Terms {
    /// The grade at `weights`, in [`SCALE`]ths of a 胡
    const fn grade(&self, weights: Weights) -> i32 {
        SCALE * self.hu
            + weights.loose * self.loose
            + weights.short * self.short
            + weights.own * self.own
            + weights.kept * self.kept
            + weights.lonely * self.lonely
            + weights.waits * self.waits
    }
}

/// A greedy bot: grades a hand by its 胡 less a cost for every loose card
/// and every 胡 short of the threshold, and takes whichever claim or discard
/// grades highest
///
/// A hand that already holds its ten races to meld its loose cards; one
/// that does not keeps the melds that can still reach ten, counting the 胡
/// of each 搭子, two cards one short of a meld, that a card not yet seen
/// could finish.  Among loose cards it keeps the 搭子, the dearer the meld
/// and the more cards left to finish it the longer, and sheds the cards that
/// go with nothing, starting with the ones another seat would most like to
/// pick up late.  It counts the cards it has seen — its own, the melds on
/// the table, the discards — but never guesses at another seat's hand.  It
/// is deterministic and looks one decision ahead, but for the draw it would
/// forgo: the seat next to draw claims only what beats the mean of its best
/// answers to every card it might draw instead.  Its own draw has no such
/// second chance, so it takes whatever beats leaving the hand as it is.
#[derive(Debug, Clone)]
pub struct HeuristicBot {
    solvers: [Solver; 2],
    exposed: Values,
    threshold: u32,
    /// Lays a hand out for the 胡 its melds are worth beyond a general a
    /// card
    surplus: Solver,
    /// 胡 of a general
    general: i32,
    /// 胡 of the meld a loose card of each [`family`] would be eaten into
    eaten: [i32; 3],
    /// The cards the seat has not seen: in other hands or the pile
    live: Hand,
    /// For [`ceiling`]
    rules: Rules,
    /// Cards in the seat's exposed melds, with those of the claim weighed
    shown: usize,
    /// [`weights`] of the decision at hand
    weights: Weights,
    /// Memo of the [`ceiling`]'s tables, kept for good
    reach: Reach,
    /// What the layouts of each block say, whatever is live, by [`slot`]:
    /// a hand is laid out block by block, and a block is mostly the one it
    /// was a decision ago, so these are kept for good
    blocks: Vec<Option<Block>>,
}

/// The layouts of a hand, or of its cards in one block, as far as a grade
/// reads them
#[derive(Debug, Clone, Copy)]
struct Laid {
    /// The score of the layout for `surplus`
    surplus: i32,
    /// Of the layout at each of [`COSTS`]: its score, its loose cards, and
    /// the cards outside its melds of three cards or more
    layouts: [(i32, Hand, Hand); 2],
}

/// What the cards of a hand in one block say
#[derive(Debug, Clone, Copy)]
struct Block {
    laid: Laid,
    /// The most 胡 they make with each card of the block and no card loose,
    /// by [`member`]
    wins: [Option<i32>; 4],
}

impl HeuristicBot {
    /// A bot for `rules`
    #[must_use]
    pub fn new(rules: &Rules) -> Self {
        Self {
            solvers: COSTS.map(|cost| rules.solver(rules.concealed, Some(cost))),
            exposed: rules.exposed,
            threshold: rules.threshold,
            surplus: rules.solver(surplus(rules.concealed), Some(0)),
            general: to_i32(rules.concealed.single),
            eaten: [
                rules.exposed.court,
                rules.exposed.field,
                rules.exposed.three_soldiers,
            ]
            .map(to_i32),
            live: Hand::EMPTY,
            rules: *rules,
            shown: 0,
            weights: FLAT,
            reach: Reach::new(rules),
            blocks: vec![None; SLOTS],
        }
    }

    /// Count the unseen cards and the 胡 the seat still needs from its hand
    fn start(&mut self, view: &View<'_>) -> i32 {
        self.weights = weights(&self.rules, view.pile_len());
        let shown = Seat::ALL
            .into_iter()
            .flat_map(|seat| view.exposed(seat))
            .flat_map(|meld| meld.cards())
            .chain(view.discards().iter().map(|&(_, card)| card))
            .chain(view.offer().map(|offer| offer.card));
        self.live = shown.fold(Hand::FULL - view.hand(), Hand::without);
        let mine = view.exposed(view.seat());
        self.shown = mine.iter().map(Meld::size).sum();
        let have: u32 = mine.iter().map(|meld| self.exposed.score(meld)).sum();
        to_i32(self.threshold) - to_i32(have)
    }

    /// Whether `hand` cannot be worth `need` even if a general came for
    /// every card it gave up, and one more to win on
    ///
    /// A general is the only card that comes unasked, and it pushes another
    /// card out.  A hand that falls short at that rate can be walked, one
    /// drawn general at a time, down to nothing but generals and then to a
    /// 相公; a hand that does not can always answer a general by discarding
    /// and stay so, or win.  Only the melds worth more than a general a card
    /// — a concealed quad, soldiers of four colours — are worth keeping
    /// through that, which is what `surplus` counts.
    fn dead(&self, hand: Hand, laid: &Laid, need: i32) -> bool {
        (to_i32(hand.len()) + 1) * self.general + laid.surplus < need
    }

    /// The layouts of `hand`: those of its blocks side by side, since no
    /// meld spans two
    fn laid(&mut self, hand: Hand) -> Laid {
        let mut laid = self.block(0, hand).laid;
        for block in 1..BLOCKS.len() {
            let part = self.block(block, hand).laid;
            laid.surplus += part.surplus;
            for (sum, layout) in laid.layouts.iter_mut().zip(part.layouts) {
                // Blocks share no card, so their cards add as bits; `+`
                // checks every count.
                let join = |a: Hand, b: Hand| Hand::from_bits_retain(a.to_bits() | b.to_bits());
                *sum = (
                    sum.0 + layout.0,
                    join(sum.1, layout.1),
                    join(sum.2, layout.2),
                );
            }
        }
        laid
    }

    /// The layouts of the cards of `hand` in one block of [`BLOCKS`]
    fn block(&mut self, block: usize, hand: Hand) -> Block {
        let slot = slot(block, hand);
        if let Some(laid) = self.blocks[slot] {
            return laid;
        }
        let part = Hand::from_bits_retain(hand.to_bits() & BLOCKS[block]);
        let exists = "layouts with loose cards always exist";
        let surplus = self.surplus.best(part).expect(exists);
        let layouts = [0, 1].map(|i| {
            let layout = self.solvers[i].layout(part).expect(exists);
            (layout.score, layout.loose, free(part, &layout))
        });
        let wins = std::array::from_fn(|i| {
            let card = Card::from_index(member(block, i % members(block)));
            let melds = self.rules.winning(part, card);
            melds
                .into_iter()
                .filter_map(|meld| {
                    // At 16 a loose card, a layout without any comes first.
                    let layout = self.solvers[1].layout(part - meld.cards().without(card))?;
                    let hu = to_i32(self.exposed.score(&meld)) + layout.score;
                    layout.loose.is_empty().then_some(hu)
                })
                .max()
        });
        let block = Block {
            laid: Laid { surplus, layouts },
            wins,
        };
        self.blocks[slot] = Some(block);
        block
    }

    /// Grade `hand` when its melds must be worth `need` to win
    fn value(&mut self, hand: Hand, need: i32) -> i32 {
        let weights = self.weights;
        self.terms_of(hand, need)
            .map_or(-SCALE * DEAD, |terms| terms.grade(weights))
    }

    /// The terms of `hand`'s grade when its melds must be worth `need` to
    /// win, unless it is dead: of its two layouts, the one that grades
    /// higher
    ///
    /// A hand is dead by [`dead`](Self::dead), or when its [`ceiling`] with
    /// at most one general from outside, the most its layout can reach if
    /// every card it wants comes, is short of `need`.
    fn terms_of(&mut self, hand: Hand, need: i32) -> Option<Terms> {
        let laid = self.laid(hand);
        if self.dead(hand, &laid, need) || self.reach(hand) < need {
            return None;
        }
        // The winning card melds with at most two others, so a hand that
        // cannot be laid out with two loose cards or fewer waits on nothing.
        let waits = if laid.layouts[1].1.len() > 2 {
            0
        } else {
            self.waits(hand, need)
        };
        let weights = self.weights;
        laid.layouts
            .into_iter()
            .zip(COSTS)
            .map(|((score, cards, free), cost)| {
                let loose = to_i32(cards.len());
                let hu = score + to_i32(cost) * loose;
                let [own, kept, lonely, hope] =
                    prospects(hand, cards, free, self.live, self.eaten, self.general);
                Terms {
                    hu,
                    loose,
                    short: (2 * (need - hu) - hope).max(0),
                    own,
                    kept,
                    lonely,
                    waits,
                }
            })
            .max_by_key(|terms| terms.grade(weights))
    }

    /// The 胡 `hand` can reach beside the seat's melds with at most one
    /// general from outside, 0 when no layout exists
    fn reach(&mut self, hand: Hand) -> i32 {
        self.reach
            .get(self.shown, hand, self.live, 1)
            .map_or(0, to_i32)
    }

    /// How many unseen cards `hand` would win on
    fn waits(&mut self, hand: Hand, need: i32) -> i32 {
        let wins = self.wins(hand);
        self.live
            .distinct()
            .filter(|&(card, _)| wins[card.index()].is_some_and(|hu| hu >= need))
            .map(|(_, n)| i32::from(n))
            .sum()
    }

    /// The hand's value after its best discard other than `locked`
    fn after_discard(&mut self, hand: Hand, locked: Card, need: i32) -> i32 {
        discardable(hand, Some(locked))
            .distinct()
            .map(|(card, _)| self.value(hand.without(card), need))
            .max()
            // A drawn general or a kong may leave nothing: a 相公.
            .unwrap_or(-SCALE * DEAD)
    }

    /// The grade of claiming `card` into `meld` and discarding
    fn take(&mut self, hand: Hand, meld: Meld, card: Card, need: i32) -> i32 {
        let gain = to_i32(self.exposed.score(&meld));
        let rest = hand - meld.cards().without(card);
        self.shown += meld.size();
        let grade = self.weights.gain * gain + self.after_discard(rest, card, need - gain);
        self.shown -= meld.size();
        grade
    }

    /// The grade of winning on `card`, if the hand does: its 胡, as a hand
    /// with no loose card and nothing short grades
    fn win(&mut self, hand: Hand, card: Card, need: i32) -> Option<i32> {
        self.wins(hand)[card.index()]
            .filter(|&hu| hu >= need)
            .map(|hu| SCALE * hu)
    }

    /// The most 胡 `hand` and each card make with no card loose, by
    /// [`Card::index`]: what the card's block makes with it beside the
    /// other blocks, none of which may hold a loose card either
    fn wins(&mut self, hand: Hand) -> [Option<i32>; 28] {
        let parts: [Block; 9] = std::array::from_fn(|block| self.block(block, hand));
        let score = |part: &Block| part.laid.layouts[1].0;
        let open = |part: &Block| usize::from(!part.laid.layouts[1].1.is_empty());
        let hu: i32 = parts.iter().map(score).sum();
        let others: usize = parts.iter().map(open).sum();
        let mut wins = [None; 28];
        for (block, part) in parts.iter().enumerate() {
            if others > open(part) {
                continue;
            }
            for i in 0..members(block) {
                wins[member(block, i)] = part.wins[i].map(|win| win + hu - score(part));
            }
        }
        wins
    }

    /// What `hand` is worth with a draw to come, when leaving the drawn
    /// card grades `pass`: the mean, over the cards not yet seen, of the
    /// best answer to each
    ///
    /// A win and a kong are taken unasked and a general cannot be left;
    /// any other card is claimed only when that beats `pass`.
    // ponytail: the draw is taken for certain, though a pong of the card
    // passed takes it away and a pile down to its dead cards has none.
    fn draw(&mut self, hand: Hand, need: i32, pass: i32) -> i32 {
        let (live, wins) = (self.live, self.wins(hand));
        let total: i32 = live
            .distinct()
            .map(|(card, n)| {
                let grade = if let Some(hu) = wins[card.index()].filter(|&hu| hu >= need) {
                    SCALE * hu
                } else if hand.count(card) == 3 {
                    self.take(hand, Meld::Quad(card), card, need)
                } else {
                    let options = options(hand, card, true);
                    let best = options
                        .pong
                        .then_some(Meld::Triplet(card))
                        .into_iter()
                        .chain(weighed(&options, hand, card))
                        .map(|meld| self.take(hand, meld, card, need))
                        .max();
                    match best {
                        Some(best) if options.forced() => best,
                        Some(best) => best.max(pass),
                        None => pass,
                    }
                };
                i32::from(n) * grade
            })
            .sum();
        total / to_i32(live.len()).max(1)
    }
}

/// The eats the bot weighs: all but a pair eaten while holding a pair
///
/// That eat keeps one copy in hand beside a meld it could have finished
/// instead, as 車馬炮炮 eating a 炮 into 炮炮 and keeping 車馬炮.  Eating
/// into the meld keeps the pair, which still waits on the last copy.
// ponytail: left out since the rules allowed it, so the bots play on as
// before; A/B before letting them weigh it.
fn weighed(options: &ClaimOptions, hand: Hand, card: Card) -> impl Iterator<Item = Meld> + '_ {
    let held = hand.count(card);
    options
        .eats
        .iter()
        .copied()
        .filter(move |meld| !(matches!(meld, Meld::Pair(_)) && held == 2))
}

/// 將士象, 車馬炮 or soldiers: the cards that meld together
const fn family(rank: Rank) -> usize {
    match rank {
        Rank::General | Rank::Advisor | Rank::Elephant => 0,
        Rank::Chariot | Rank::Horse | Rank::Cannon => 1,
        Rank::Soldier => 2,
    }
}

/// What the loose cards of `layout` promise: [`Terms::own`],
/// [`Terms::kept`] and [`Terms::lonely`], which tell hands of the same melds
/// apart, and the half-胡 they may yet bring
///
/// A loose card is one of a 搭子 when the hand holds a second card of its
/// meld and a third is `live`, not yet seen.  It is then kept at the 胡
/// of the meld it would be eaten into (`eaten`, by [`family`]) for each live
/// card that would finish it, up to [`COPIES`], and promises half that 胡:
/// the other half is its partner's.  So a 搭子 is kept, soldiers before
/// 將士象 before 車馬炮, and the one with more cards left to come before the
/// one with fewer.
///
/// A card that goes with nothing is lonely by as much as a 搭子 with every
/// finishing card left is kept, so the dearest goes first, before it can
/// finish another seat's hand.  Either way each live copy of the card,
/// which would pair it, counts as its own.
///
/// The second card may be a lone general or one of a pair — 車車 馬 still
/// eats a 炮 — but not one of three or four alike, which are locked and
/// never eat; nor does a card finish the meld when the hand holds three of
/// it, since the fourth can only come as a kong.  士象 without their general
/// are the poorest 搭子: only the seat's own draw brings a general and no
/// seat ever discards one, so they are graded as if a single card were left
/// to finish them, and a general is worth `general` alone, so the 士象 add
/// only the rest of the meld.
fn prospects(
    hand: Hand,
    loose: Hand,
    free: Hand,
    live: Hand,
    eaten: [i32; 3],
    general: i32,
) -> [i32; 4] {
    loose
        .iter()
        .map(|card| {
            let kin = family(card.rank);
            // The cards of its meld: the ranks of its family in its colour,
            // itself among them, or the soldiers of the other colours
            let kins: [Card; 3] = std::array::from_fn(|i| {
                if card.rank == Rank::Soldier {
                    Card::from_index((card.index() + 7 * (i + 1)) % 28)
                } else {
                    Card::new(card.color, Rank::ALL[3 * kin + i])
                }
            });
            let mate = |other: Card| other != card && hand.count(other) < 3;
            let finishers: i32 = kins
                .into_iter()
                .filter(|&third| {
                    mate(third)
                        && kins
                            .into_iter()
                            .any(|other| other != third && mate(other) && free.contains(other))
                })
                .map(|third| i32::from(live.count(third)))
                .sum();
            let own = i32::from(live.count(card));
            if finishers == 0 {
                [own, 0, COPIES * eaten[kin], 0]
            } else if kin == 0 && !hand.contains(Card::new(card.color, Rank::General)) {
                let worth = eaten[kin] - general;
                [own, worth, 0, worth]
            } else {
                [own, finishers.min(COPIES) * eaten[kin], 0, eaten[kin]]
            }
        })
        .fold([0; 4], |sum, card| {
            std::array::from_fn(|i| sum[i] + card[i])
        })
}

/// `hand` less the melds of three cards or more of `layout`: the cards a
/// loose one may still meld with
fn free(hand: Hand, layout: &Layout) -> Hand {
    layout
        .melds
        .iter()
        .filter(|meld| meld.size() >= 3)
        .fold(hand, |rest, meld| rest - meld.cards())
}

/// What each meld is worth beyond a general for every card in it
fn surplus(values: Values) -> Values {
    let over = |value: u32, cards: u32| value.saturating_sub(cards * values.single);
    Values {
        single: 0,
        pair: over(values.pair, 2),
        triplet: over(values.triplet, 3),
        quad: over(values.quad, 4),
        court: over(values.court, 3),
        field: over(values.field, 3),
        three_soldiers: over(values.three_soldiers, 3),
        four_soldiers: over(values.four_soldiers, 4),
    }
}

/// Whether `view` has [`EARLY`] draws left or more
const fn is_early(view: &View<'_>) -> bool {
    view.pile_len().saturating_sub(view.rules().dead()) >= EARLY
}

/// Card counts and 胡 are far below `i32::MAX`.
fn to_i32(n: impl TryInto<i32>) -> i32 {
    n.try_into().unwrap_or(i32::MAX / 4)
}

impl HeuristicBot {
    /// The answers to the offer, best first, each with its grade: the first
    /// is the bot's own choice
    ///
    /// A grade is a priority and has no unit.  A 胡 the hand holds counts 32
    /// in it, but the other terms are weights, so a difference of 32 is not
    /// a 胡 won or lost: grades only order the moves.  An answer that leaves
    /// the hand dead grades near −32000.
    pub fn claims(&mut self, view: &View<'_>, options: &ClaimOptions) -> Vec<(Claim, i32)> {
        let need = self.start(view);
        let hand = view.hand();
        let offer = view.offer().expect("claims answer an offer");
        let card = offer.card;
        // A drawn general cannot be passed.
        let pass = (!options.forced()).then(|| {
            let pass = self.value(hand, need);
            // Passing brings the next seat a draw; a claim must beat that
            // too.
            if view.seat() == offer.source.next(view.rules().players) {
                (self.draw(hand, need, pass), Claim::Pass)
            } else {
                (pass, Claim::Pass)
            }
        });
        let melds = options
            .pong
            .then_some((Meld::Triplet(card), Claim::Pong))
            .into_iter()
            .chain(weighed(options, hand, card).map(|meld| (meld, Claim::Eat(meld))))
            .filter(|&(meld, _)| pass.is_none() || !self.lowers(view, meld))
            .collect::<Vec<_>>();
        let mut graded: Vec<(i32, Claim)> = pass
            .into_iter()
            .chain(
                melds
                    .into_iter()
                    .map(|(meld, claim)| (self.take(hand, meld, card, need), claim)),
            )
            .collect();
        // Stable: the earlier of equals stays first, passing before claiming.
        graded.sort_by_key(|&(grade, _)| std::cmp::Reverse(grade));
        graded
            .into_iter()
            .map(|(grade, claim)| (claim, grade))
            .collect()
    }

    /// Whether eating `meld` is a pair that drops the hand's [`ceiling`],
    /// with no generals from outside, from where it was to below the
    /// threshold or to no layout at all
    fn lowers(&self, view: &View<'_>, meld: Meld) -> bool {
        let Meld::Pair(card) = meld else {
            return false;
        };
        let (hand, exposed) = (view.hand(), view.exposed(view.seat()));
        let eaten = [exposed, &[meld]].concat();
        let after = ceiling(&self.rules, &eaten, hand.without(card), self.live, 0);
        after < ceiling(&self.rules, exposed, hand, self.live, 0)
            && after.is_none_or(|hu| hu < self.threshold)
    }

    /// The legal discards, best first, each with its grade as for
    /// [`claims`](Self::claims): the first is the bot's own choice
    ///
    /// With 17 draws left or more, a discard that drops the hand's
    /// [`ceiling`], with no generals from outside, below the threshold or to
    /// no layout at all comes after every discard that keeps it there,
    /// whatever their grades.
    pub fn discards(&mut self, view: &View<'_>) -> Vec<(Card, i32)> {
        let need = self.start(view);
        let hand = view.hand();
        let early = is_early(view);
        let mut graded: Vec<(bool, i32, Card)> = discardable(hand, view.locked())
            .distinct()
            .map(|(card, _)| {
                let rest = hand.without(card);
                (
                    early && self.keeps(rest, need),
                    self.value(rest, need),
                    card,
                )
            })
            .collect();
        // Stable, and the later of equals goes first.
        graded.reverse();
        graded.sort_by_key(|&(keeps, grade, _)| std::cmp::Reverse((keeps, grade)));
        graded
            .into_iter()
            .map(|(_, grade, card)| (card, grade))
            .collect()
    }

    /// Whether `hand` can still reach `need` beside the seat's melds with
    /// no general from outside: its [`ceiling`] is at the threshold or above
    // The tables are the ones `reach` reads for the grade, so this is a
    // lookup.
    fn keeps(&mut self, hand: Hand, need: i32) -> bool {
        self.reach
            .get(self.shown, hand, self.live, 0)
            .is_some_and(|hu| to_i32(hu) >= need)
    }
}

impl HeuristicBot {
    /// The [`Terms`] of the grade `hand` would get in `view`'s seat, or
    /// `None` when it is dead: too poor to reach the threshold however the
    /// cards fall
    ///
    /// `hand` is the seat's own or what a discard would leave of it.
    pub fn terms(&mut self, view: &View<'_>, hand: Hand) -> Option<Terms> {
        let need = self.start(view);
        self.terms_of(hand, need)
    }
}

impl HeuristicBot {
    /// The seat's shanten once it has answered, when that is `limit` or less:
    /// how many claims its hand is from waiting
    ///
    /// 0 is a hand that wins on some card not yet seen (聽牌).  A hand comes
    /// one nearer by claiming a card and discarding, since nothing else
    /// changes it; the cards are the ones the seat has not seen and the 胡
    /// must reach the threshold, so a hand of melds too poor to win is not
    /// waiting.  With a decision pending it is the least the seat can leave
    /// itself: over the discards, or over passing and every claim of the
    /// offer with every discard after it, so a hand that an eat would leave
    /// waiting counts as waiting.  `None` is a hand further off than
    /// `limit`, or dead.
    ///
    /// It is not a term of the grade: the bot plays the same with or
    /// without it.
    // ponytail: a search `limit` claims deep: at 2 it took 46 ms on average
    // and 2 s at worst.  Fine for a gate asked once a decision; a term of
    // the grade would need it memoized.  Counting melds and 搭子 is exact
    // for a hand that already holds its 胡 and too low for a third of the
    // rest, so it only prunes here, in its plainest form.
    pub fn shanten(&mut self, view: &View<'_>, limit: u32) -> Option<u32> {
        let need = self.start(view);
        let live = self.live;
        answers(view, self.exposed)
            .into_iter()
            .filter_map(|(hand, gain)| self.away(hand, need - gain, live, limit))
            .min()
    }

    /// How many claims `hand` is from winning on one of `live`, when
    /// `limit` or fewer
    fn away(&mut self, hand: Hand, need: i32, live: Hand, limit: u32) -> Option<u32> {
        // A claim melds two cards of the hand at most beyond those already
        // in a meld and sheds one more, and the winning card melds two.
        let laid = self.laid(hand);
        let loose = laid.layouts[1].1.len();
        if loose > 2 + 3 * limit as usize || self.dead(hand, &laid, need) {
            return None;
        }
        if loose <= 2
            && live
                .distinct()
                .any(|(card, _)| self.win(hand, card, need).is_some())
        {
            return Some(0);
        }
        let mut best = None;
        // What a further claim must come within to beat `best`.
        let mut limit = limit;
        for (rest, gain, card) in steps(hand, live, self.exposed) {
            if limit == 0 {
                break;
            }
            if let Some(n) = self.away(rest, need - gain, live.without(card), limit - 1) {
                best = Some(n + 1);
                limit = n;
            }
        }
        best
    }
}

/// Every hand the seat can leave itself by the decision pending, each with
/// the 胡 of the meld it exposes on the way: its discards, or passing and
/// every claim of the offer with every discard after it
fn answers(view: &View<'_>, exposed: Values) -> Vec<(Hand, i32)> {
    let hand = view.hand();
    if view.phase() == Phase::Discard(view.seat()) {
        return discardable(hand, view.locked())
            .distinct()
            .map(|(card, _)| (hand.without(card), 0))
            .collect();
    }
    let options = view.claim_options();
    let pass = (!options.forced()).then_some((hand, 0));
    let Some(offer) = view.offer() else {
        return vec![(hand, 0)];
    };
    let melds = options
        .pong
        .then_some(Meld::Triplet(offer.card))
        .into_iter()
        .chain(options.eats);
    pass.into_iter()
        .chain(taken(hand, offer.card, melds, exposed))
        .collect()
}

/// Every way `hand` claims `card` into one of `melds` and discards: the hand
/// left and the 胡 of the meld exposed
fn taken(
    hand: Hand,
    card: Card,
    melds: impl IntoIterator<Item = Meld>,
    exposed: Values,
) -> Vec<(Hand, i32)> {
    let mut taken = Vec::new();
    for meld in melds {
        let rest = hand - meld.cards().without(card);
        let gain = to_i32(exposed.score(&meld));
        taken.extend(
            discardable(rest, Some(card))
                .distinct()
                .map(|(discard, _)| (rest.without(discard), gain)),
        );
    }
    taken
}

/// Every way `hand` claims one of `live` and discards: the hand left, the 胡
/// of the meld exposed and the card claimed
fn steps(hand: Hand, live: Hand, exposed: Values) -> Vec<(Hand, i32, Card)> {
    let mut steps = Vec::new();
    for (card, _) in live.distinct() {
        let melds = if hand.count(card) == 3 {
            vec![Meld::Quad(card)]
        } else {
            let options = options(hand, card, true);
            options
                .pong
                .then_some(Meld::Triplet(card))
                .into_iter()
                .chain(options.eats)
                .collect()
        };
        steps.extend(
            taken(hand, card, melds, exposed)
                .into_iter()
                .map(|(rest, gain)| (rest, gain, card)),
        );
    }
    steps
}

impl Strategy for HeuristicBot {
    fn claim(&mut self, view: &View<'_>, options: &ClaimOptions) -> Claim {
        self.claims(view, options)[0].0
    }

    fn discard(&mut self, view: &View<'_>) -> Card {
        self.discards(view)[0].0
    }

    fn name(&self) -> &str {
        "greedy"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The weights by stage are for the table they were measured at alone.
    #[test]
    fn weights_by_table() {
        let new = Rules::new();
        for (pile, stage) in [(31, 0), (23, 0), (22, 1), (14, 1), (13, 2), (0, 2)] {
            assert_eq!(weights(&new, pile), STAGES[stage]);
        }
        let three = Rules { players: 3, ..new };
        let based = Rules {
            base: Some(1),
            ..new
        };
        let flower = Rules {
            flower: true,
            ..new
        };
        for rules in [three, Rules::eight(), based, flower] {
            assert_eq!(weights(&rules, 10), FLAT);
        }
    }

    #[test]
    fn dead_hands() {
        let mut bot = HeuristicBot::new(&Rules::new());
        // (hand, the most it is sure of)
        for (hand, most) in [
            ("帥.帥..", 3),        // two generals and a third to win on
            ("帥仕...", 3),        // the advisor goes when a general comes
            ("帥仕相...", 4),      // three more generals beat 將士象 and one
            ("帥兵兵兵...", 5),    // a triplet is worth no more than generals
            ("帥兵.兵.卒.卒", 7),  // soldiers of four colours are
            ("帥兵兵兵兵...", 10), // and a concealed quad
        ] {
            let hand: Hand = hand.parse().unwrap();
            let laid = bot.laid(hand);
            assert!(!bot.dead(hand, &laid, most), "{hand} can make {most}");
            assert!(
                bot.dead(hand, &laid, most + 1),
                "{hand} cannot make {}",
                most + 1
            );
        }
    }

    #[test]
    fn waits() {
        let mut bot = HeuristicBot::new(&Rules::eight());
        let hand: Hand = "帥兵.帥帥仕俥炮兵.象象包包卒.將".parse().unwrap();
        let seen = "相相相仕仕.兵俥傌.馬馬將士士士.包包車車車將士包";
        bot.live = Hand::FULL - hand - seen.parse().unwrap();
        let mut value = |card: &str| bot.value(hand.without(card.parse().unwrap()), 7);
        // Shedding the 仕 waits on three 傌; the 俥 or the 炮, on nothing.
        assert!(value("黃仕") > value("黃俥"));
        assert!(value("黃仕") > value("黃炮"));
    }

    #[test]
    fn draws() {
        let mut bot = HeuristicBot::new(&Rules::new());
        let hand: Hand = "兵傌.兵..".parse().unwrap();
        let mut draw = |seen: &str, need| {
            bot.live = Hand::FULL - hand - seen.parse().unwrap();
            let pass = bot.value(hand, need);
            bot.draw(hand, need, pass) - pass
        };
        // A third soldier, a 兵 or a 傌 to pair: the draw is worth having.
        let open = draw("...", 0);
        assert!(open > 0);
        // Less so once the soldiers that would finish the meld are out,
        let pairs = draw("..卒卒卒卒.卒卒卒卒", 0);
        assert!(pairs < open);
        // and less again with nothing left to pair.
        assert!(draw("兵兵兵傌傌傌.兵兵兵.卒卒卒卒.卒卒卒卒", 0) < pairs);
    }

    #[test]
    fn keeps_the_ceiling() {
        // 紅兵 黃兵 綠卒 車馬 beside fifteen cards worth 5 胡: ten takes a
        // white 卒 for four colours and the 車 paired (`ceiling`'s tests)
        let mut bot = HeuristicBot::new(&Rules::new());
        let hand: Hand = "兵.兵.卒.車馬".parse().unwrap();
        bot.shown = 15;
        bot.live = Hand::FULL - hand;
        assert!(bot.keeps(hand, 5));
        assert!(!bot.keeps(hand, 6));
        bot.live -= "...卒卒卒卒".parse::<Hand>().unwrap();
        assert!(!bot.keeps(hand, 5));
    }

    /// No discard that drops the ceiling below the threshold comes before
    /// one that keeps it early in the round, and each kind is in the order of
    /// its grades; later the grades alone order them.  In every position of a
    /// few rounds of play.
    #[cfg(feature = "rand")]
    #[test]
    fn discards_keep_the_ceiling() {
        use crate::{Round, Step, Table};
        use rand::SeedableRng as _;
        let rules = Rules::new();
        let mut bot = HeuristicBot::new(&rules);
        let mut mixed = 0;
        for seed in 0..20 {
            let mut rng = rand::rngs::SmallRng::seed_from_u64(seed);
            let round = Round::deal(rules, Seat::ALL[0], &mut rng);
            let seats = Seat::ALL.map(|_| Some(Box::new(bot.clone()) as Box<dyn Strategy>));
            let mut table = Table::new(round, seats);
            while let Ok(Step::Acted(_)) = table.step() {
                let Phase::Discard(seat) = table.round().phase() else {
                    continue;
                };
                let view = View::new(table.round(), seat);
                let hand = view.hand();
                let ranked = bot.discards(&view);
                if !is_early(&view) {
                    assert!(
                        ranked.windows(2).all(|pair| pair[0].1 >= pair[1].1),
                        "{hand}: {ranked:?}"
                    );
                    continue;
                }
                let need = bot.start(&view);
                let keeps: Vec<bool> = ranked
                    .iter()
                    .map(|&(card, _)| bot.keeps(hand.without(card), need))
                    .collect();
                for (i, pair) in ranked.windows(2).enumerate() {
                    assert!(keeps[i] >= keeps[i + 1], "{hand}: {ranked:?}");
                    assert!(
                        keeps[i] != keeps[i + 1] || pair[0].1 >= pair[1].1,
                        "{hand}: {ranked:?}"
                    );
                }
                mixed += usize::from(keeps.first() != keeps.last());
            }
        }
        assert!(mixed > 0, "no position had both kinds of discard");
    }

    /// [`HeuristicBot::away`] without its shortcuts
    fn search(
        bot: &mut HeuristicBot,
        hand: Hand,
        need: i32,
        live: Hand,
        limit: u32,
    ) -> Option<u32> {
        if live
            .distinct()
            .any(|(card, _)| bot.win(hand, card, need).is_some())
        {
            return Some(0);
        }
        if limit == 0 {
            return None;
        }
        steps(hand, live, bot.exposed)
            .into_iter()
            .filter_map(|(rest, gain, card)| {
                search(bot, rest, need - gain, live.without(card), limit - 1)
            })
            .min()
            .map(|n| n + 1)
    }

    /// The shortcuts of the shanten — the loose cards it gives up on, the
    /// dead hands, the bound that tightens — never change the answer, in
    /// every position of a few rounds of play.
    #[cfg(feature = "rand")]
    #[test]
    fn shanten() {
        use crate::{Round, Step, Table};
        use rand::SeedableRng as _;
        let rules = Rules::new();
        let deal = |seed| {
            let mut bot = HeuristicBot::new(&rules);
            let mut seen = [0; 3];
            let mut rng = rand::rngs::SmallRng::seed_from_u64(seed);
            let round = Round::deal(rules, Seat::ALL[0], &mut rng);
            let seats = Seat::ALL.map(|_| Some(Box::new(bot.clone()) as Box<dyn Strategy>));
            let mut table = Table::new(round, seats);
            while let Ok(Step::Acted(seat)) = table.step() {
                let view = View::new(table.round(), seat);
                let need = bot.start(&view);
                let (hand, live) = (view.hand(), bot.live);
                // Two claims deep is dear without the shortcuts.
                let limit = if hand.len() < 12 { 2 } else { 1 };
                let slow = answers(&view, bot.exposed)
                    .into_iter()
                    .filter_map(|(hand, gain)| search(&mut bot, hand, need - gain, live, limit))
                    .min();
                assert_eq!(bot.shanten(&view, limit), slow, "{hand} needing {need}");
                if let Some(n) = slow {
                    seen[n as usize] += 1;
                }
            }
            seen
        };
        let seen = std::thread::scope(|scope| {
            let deals: Vec<_> = (0..3).map(|seed| scope.spawn(move || deal(seed))).collect();
            deals.into_iter().fold([0; 3], |a, deal| {
                let b = deal.join().expect("a deal panicked");
                std::array::from_fn(|i| a[i] + b[i])
            })
        });
        assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
    }

    /// A hand's layouts are its blocks' side by side, and it wins on the
    /// cards its blocks say: as the solvers lay the whole hand out
    #[test]
    fn blocks_lay_a_hand_out() {
        crate::rules::variants().iter().for_each(blocks_lay_out);
    }

    fn blocks_lay_out(rules: &Rules) {
        let mut bot = HeuristicBot::new(rules);
        let mut solvers = COSTS.map(|cost| rules.solver(rules.concealed, Some(cost)));
        let mut over = rules.solver(surplus(rules.concealed), Some(0));
        // xorshift64, so that the test needs no `rand`
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        let mut below = |n: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state % n as u64) as usize
        };
        let mut waiting = 0;
        for i in 0..1500 {
            // Every other hand from ten cards only, where melds are thick
            let mut cards: Vec<Card> = Hand::FULL.iter().collect();
            if i % 2 == 1 {
                let start = below(28);
                cards.retain(|card| (card.index() + start) % 28 < 10);
            }
            let hand: Hand = (0..=below(21))
                .map(|_| cards.swap_remove(below(cards.len())))
                .collect();
            let laid = bot.laid(hand);
            assert_eq!(laid.surplus, over.layout(hand).unwrap().score, "{hand}");
            for (solver, got) in solvers.iter_mut().zip(laid.layouts) {
                let layout = solver.layout(hand).unwrap();
                assert_eq!(
                    got,
                    (layout.score, layout.loose, free(hand, &layout)),
                    "{hand}"
                );
            }
            let wins = bot.wins(hand);
            for card in Card::ALL {
                let want = rules
                    .winning(hand, card)
                    .into_iter()
                    .filter_map(|meld| {
                        let layout = solvers[1].layout(hand - meld.cards().without(card))?;
                        let hu = to_i32(rules.exposed.score(&meld)) + layout.score;
                        layout.loose.is_empty().then_some(hu)
                    })
                    .max();
                assert_eq!(wins[card.index()], want, "{hand} on {card}");
                waiting += usize::from(want.is_some());
            }
        }
        assert!(waiting > 100, "only {waiting} waits");
    }

    #[test]
    fn loose_cards() {
        let rules = Rules::new();
        let bot = HeuristicBot::new(&rules);
        let mut solver = Solver::new(rules.concealed, Some(1)).locked();
        let mut prospects = |hand: &str, seen: &str| {
            let hand: Hand = hand.parse().unwrap();
            let live = Hand::FULL - hand - seen.parse().unwrap();
            let layout = solver.layout(hand).unwrap();
            let free = free(hand, &layout);
            let [own, kept, lonely, hope] =
                super::prospects(hand, layout.loose, free, live, bot.eaten, bot.general);
            (OWN * own + kept - lonely, hope)
        };
        // (hand, its grade, the half-胡 it hopes for) with nothing else seen
        for (hand, grade, hope) in [
            ("俥傌...", 20, 2),        // a 搭子: four 炮 and three copies each
            ("俥俥傌...", 10, 1),      // one of a pair still eats
            ("俥俥俥傌...", 2, 0),     // three alike are locked
            ("俥俥傌炮炮炮...", 2, 0), // and so is the 炮 this would eat
            ("兵兵..卒.", 18, 3),      // soldiers work the same way
            ("兵兵兵..卒.", -6, 0),
            ("帥仕...", 14, 2), // a general is company
            ("仕相...", 14, 2), // 士象 beg for theirs, below 車馬
            ("仕...", -2, 0),   // alone, the dearer card goes first
            ("傌...", 2, 0),
            ("兵...", -6, 0),
        ] {
            assert_eq!(prospects(hand, "..."), (grade, hope), "{hand}");
        }
        // A 搭子 fades with its finishing cards and dies with the last.
        assert_eq!(prospects("俥傌...", "炮炮..."), (16, 2));
        assert_eq!(prospects("俥傌...", "炮炮炮炮..."), (4, 0));
        // A copy seen is one fewer to pair with.
        assert_eq!(prospects("傌...", "傌傌..."), (-2, 0));
    }
}
