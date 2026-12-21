//! One deal, from the cards going out to a win or an exhausted pile.
//!
//! Every card that leaves a hand or the pile is public — a discard, and a
//! draw, which is turned face up as it is taken — and every public card is
//! an [`Offer`] that the table resolves in a fixed order:
//!
//! 1. A win (胡) outranks everything.  Whoever can lay out all 21 cards for
//!    the threshold takes the card at once; a drawer's own win comes first,
//!    then the seats in turn order.  Winning is compulsory.
//! 2. The fourth card of a concealed triplet must be konged (槓); the kong
//!    is applied for the seat without asking.
//! 3. Then the seats are asked in turn order, the drawer first: anyone
//!    holding a pair may pong (碰); the drawer and the next player may
//!    eat (吃) the card into a 將士象, 車馬炮, a colour set of soldiers, or
//!    a pair.  A pong beats an eat, and among equal claims the earlier seat
//!    wins.  A concealed triplet is never split for a claim, nor for a
//!    win unless the rules let it be ([`Rules::belly`]), and the card just
//!    claimed cannot be discarded in the same turn.
//! 4. Unclaimed, the card joins the discard pile and the next player
//!    draws.
//!
//! Nothing drawn ever enters a hand: only dealt cards are concealed.
//!
//! Generals (將帥) stand apart: each is a meld by itself, so a drawn general
//! that nobody wins on or kongs must be eaten by its drawer — laid down
//! alone, or as 將士象 with the 士象 from the hand, asked only when both
//! are possible.  A general is never ponged or eaten into a pair, and may
//! not be discarded.  A seat left with nothing to discard — only by drawing a
//! general or by a forced kong, since no such claim is allowed — is a 相公:
//! the round ends and they pay; see [`RoundResult::foul`].
//!
//! The state machine is runtime-checked: actions return [`RoundError`]
//! instead of panicking, and [`Phase`] says whose decision is pending.  The
//! round shows every hand and the pile through its accessors; bots and
//! user interfaces keep their own information hygiene (see [`View`]).
//!
//! [`View`]: crate::View

use crate::{Rules, Seat};
use std::collections::VecDeque;
use susik::{Card, Hand, Meld, Rank, locked_completions};
use thiserror::Error;

/// Whose decision the round waits for
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Phase {
    /// This seat may claim the offered card, or pass unless
    /// [`ClaimOptions::forced`]
    Claim(Seat),
    /// This seat must discard
    Discard(Seat),
    /// The round is over; see [`Round::result`]
    Finished,
}

/// A public card being resolved
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Offer {
    /// The card
    pub card: Card,
    /// Who drew or discarded it
    pub source: Seat,
    /// Drawn from the pile (face up) rather than discarded from a hand
    pub drawn: bool,
}

/// A seat's answer to an offer
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Claim {
    /// Decline; not allowed when [`ClaimOptions::forced`]
    Pass,
    /// Pong with a pair from the hand
    Pong,
    /// Eat into this meld, one of [`ClaimOptions::eats`]
    Eat(Meld),
}

/// What a seat may do with the offered card
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ClaimOptions {
    /// Whether a pong is possible
    pub pong: bool,
    /// The melds the card may be eaten into
    pub eats: Vec<Meld>,
    /// Claims the cards allow but the rules do not, because they would
    /// leave the seat nothing to discard (相公); shown so a user interface
    /// can say why
    pub blocked: Vec<Claim>,
}

impl ClaimOptions {
    /// Whether the seat has nothing to consider, allowed or blocked
    #[must_use]
    pub fn is_empty(&self) -> bool {
        !self.pong && self.eats.is_empty() && self.blocked.is_empty()
    }

    /// Whether the seat must claim: it drew a general, which is eaten alone
    /// or into 將士象 but never passed
    #[must_use]
    pub fn forced(&self) -> bool {
        self.eats.iter().any(|meld| matches!(meld, Meld::Single(_)))
    }
}

/// Something that happened, in order; see [`Round::events`]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Event {
    /// A card was drawn face up from the pile
    Draw {
        /// Who drew
        seat: Seat,
        /// The card
        card: Card,
    },
    /// A card was discarded, from the hand or as a rejected draw
    Discard {
        /// Who discarded
        seat: Seat,
        /// The card
        card: Card,
    },
    /// A card was eaten; a drawn general eaten alone is a [`Meld::Single`]
    Eat {
        /// Who ate
        seat: Seat,
        /// The meld formed
        meld: Meld,
        /// The card eaten
        card: Card,
    },
    /// A card was ponged
    Pong {
        /// Who ponged
        seat: Seat,
        /// The card
        card: Card,
    },
    /// A card was konged
    Kong {
        /// Who konged
        seat: Seat,
        /// The card
        card: Card,
    },
    /// A seat won
    Win {
        /// Who won
        seat: Seat,
        /// With how many 胡
        hu: u32,
    },
    /// A seat was left with nothing to discard (相公)
    Foul {
        /// Who fouled
        seat: Seat,
    },
    /// The pile ran down to the dead cards
    Exhausted,
}

/// How a round ended
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct RoundResult {
    /// The winner, or `None` for an exhausted pile or a foul
    pub winner: Option<Seat>,
    /// The seat left with nothing to discard (相公), who pays
    /// [`Rules::foul`] to each other seat
    pub foul: Option<Seat>,
    /// The winner's 胡
    pub hu: u32,
    /// The winner's full layout: exposed melds, then the meld of the winning
    /// card, then the concealed melds
    pub layout: Vec<Meld>,
    /// The card that completed the hand; `None` when the dealer won on the
    /// deal (天胡)
    pub winning_card: Option<Card>,
    /// Who put the winning card on the table, if not the winner: the
    /// discarder, or another seat's draw
    pub from: Option<Seat>,
    /// The 點花: the top card of the pile, turned where it lies at a win
    /// under [`Rules::flower`]
    pub flower: Option<Card>,
}

impl RoundResult {
    /// 花胡: the cards of the winner's layout like the 點花, each paid as
    /// one 胡 more; three at most, the 點花 being the fourth
    #[must_use]
    pub fn flower_hu(&self) -> u32 {
        self.flower.map_or(0, |flower| {
            let cards = self.layout.iter().map(|meld| meld.cards().count(flower));
            cards.map(u32::from).sum()
        })
    }
}

/// An action the round rejected; the round is unchanged
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RoundError {
    /// The seat's decision is not what the round waits for
    #[error("not this seat's turn for that action")]
    WrongPhase,
    /// The claim is not among the seat's options
    #[error("that claim is not available")]
    NotAllowed,
    /// The card is not in the hand
    #[error("{0} is not in the hand")]
    NotInHand(Card),
    /// The card was just claimed and cannot be discarded this turn
    #[error("{0} was just claimed and cannot be discarded now")]
    Locked(Card),
    /// Generals cannot be discarded
    #[error("{0} is a general and cannot be discarded")]
    General(Card),
}

/// The cards of `hand` that may be discarded when `locked` was just claimed
///
/// Everything but `locked` and the generals.
#[must_use]
pub fn discardable(hand: Hand, locked: Option<Card>) -> Hand {
    /// Every count of a general: the first card of each colour
    const GENERALS: u128 = 0xF | 0xF << 28 | 0xF << 56 | 0xF << 84;
    let locked = locked.map_or(0, |card| 0xF << (4 * card.index()));
    Hand::from_bits_retain(hand.to_bits() & !GENERALS & !locked)
}

/// What a seat holding `hand` may do with `card`, which it may eat only as
/// an `eater`: its drawer, or the next seat unless it is a general
pub(crate) fn options(hand: Hand, card: Card, eater: bool) -> ClaimOptions {
    let n = hand.count(card);
    let eats = if eater {
        locked_completions(hand, card)
            .into_iter()
            .filter(|meld| match meld {
                // Holding a pair, one may still eat into a pair rather
                // than pong, keeping the third copy; generals stay
                // singles, which outscore a pair.
                Meld::Pair(_) => card.rank != Rank::General,
                Meld::Court(_) | Meld::Field(_) | Meld::Soldiers(_) => true,
                // `completions` lists a single only for a general.
                Meld::Single(_) => true,
                Meld::Triplet(_) | Meld::Quad(_) => false,
            })
            .collect()
    } else {
        Vec::new()
    };
    // A claim must leave a card to discard other than the locked one
    // and the generals; a hand fully melded below the threshold has no
    // legal claim.  A general eaten alone is compulsory and exempt.
    let leaves_discard = |meld: &Meld| {
        (hand - meld.cards().without(card))
            .distinct()
            .any(|(c, _)| c != card && c.rank != Rank::General)
    };
    let pong = n == 2 && card.rank != Rank::General;
    let can_pong = pong && leaves_discard(&Meld::Triplet(card));
    let (eats, blocked): (Vec<Meld>, Vec<Meld>) = eats
        .into_iter()
        .partition(|meld| matches!(meld, Meld::Single(_)) || leaves_discard(meld));
    ClaimOptions {
        pong: can_pong,
        eats,
        blocked: (pong && !can_pong)
            .then_some(Claim::Pong)
            .into_iter()
            .chain(blocked.into_iter().map(Claim::Eat))
            .collect(),
    }
}

/// The pile handed to [`Round::from_pile`] was not the full deck, or the
/// table not 2 to [`Seat::COUNT`] players with the dealer among them
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq, Hash)]
#[error("a deal needs all 112 cards, 2 to 4 players and a dealer among them")]
pub struct DealError;

/// One deal of 十胡
///
/// With the `serde` feature a round is saved and restored whole, every hand
/// and the pile with it: it is the table's record, not something to send a
/// player.  Reading one back checks its form and not the invariants of a
/// round, so read only what this crate wrote.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Round {
    rules: Rules,
    dealer: Seat,
    hands: [Hand; Seat::COUNT],
    exposed: [Vec<Meld>; Seat::COUNT],
    pile: Vec<Card>,
    discards: Vec<(Seat, Card)>,
    events: Vec<Event>,
    phase: Phase,
    offer: Option<Offer>,
    queue: VecDeque<Seat>,
    eat: Option<(Seat, Meld)>,
    locked: Option<Card>,
    result: Option<RoundResult>,
}

impl Round {
    /// Deal from a pile holding the whole deck in draw order
    ///
    /// Cards come off the end: twenty to the dealer, twenty to each seat
    /// after at the table of [`Rules::players`], one more to the dealer, who then discards first — unless the
    /// deal already lays out for the threshold (天胡), in which case the
    /// round is finished at once.
    ///
    /// # Errors
    ///
    /// When `pile` is not a permutation of the 112-card deck, or
    /// [`Rules::players`] is not 2 to [`Seat::COUNT`] or `dealer` not among
    /// them.
    pub fn from_pile(rules: Rules, dealer: Seat, mut pile: Vec<Card>) -> Result<Self, DealError> {
        let players = rules.players;
        if !(2..=Seat::COUNT).contains(&players)
            || dealer.index() >= players
            || pile.len() != 112
            || pile.iter().copied().collect::<Hand>() != Hand::FULL
        {
            return Err(DealError);
        }
        let mut hands = [Hand::EMPTY; Seat::COUNT];
        for i in 0..players {
            let hand = &mut hands[dealer.advance(i, players).index()];
            for _ in 0..20 {
                hand.insert(pile.pop().expect("112 cards suffice"));
            }
        }
        hands[dealer.index()].insert(pile.pop().expect("112 cards suffice"));

        let mut round = Self {
            rules,
            dealer,
            hands,
            exposed: Default::default(),
            pile,
            discards: Vec::new(),
            events: Vec::new(),
            phase: Phase::Discard(dealer),
            offer: None,
            queue: VecDeque::new(),
            eat: None,
            locked: None,
            result: None,
        };
        if let Some(layout) = rules
            .solver(rules.concealed, None)
            .layout(hands[dealer.index()])
            && let Ok(hu) = u32::try_from(layout.score)
            && hu >= rules.threshold
        {
            round.finish(Some(dealer), None, hu, layout.melds, None, None);
        }
        Ok(round)
    }

    /// Deal from a shuffled deck
    #[cfg(feature = "rand")]
    #[must_use]
    pub fn deal(rules: Rules, dealer: Seat, rng: &mut (impl rand::Rng + ?Sized)) -> Self {
        Self::from_pile(rules, dealer, susik::shuffle(rng))
            .expect("a shuffled deck is the full deck")
    }

    /// The rules in force
    #[must_use]
    #[inline]
    pub const fn rules(&self) -> &Rules {
        &self.rules
    }

    /// Who dealt
    #[must_use]
    #[inline]
    pub const fn dealer(&self) -> Seat {
        self.dealer
    }

    /// Whose decision is pending
    #[must_use]
    #[inline]
    pub const fn phase(&self) -> Phase {
        self.phase
    }

    /// The public card being resolved, during a [`Phase::Claim`]
    #[must_use]
    #[inline]
    pub const fn offer(&self) -> Option<Offer> {
        self.offer
    }

    /// A seat's concealed cards
    #[must_use]
    #[inline]
    pub const fn hand(&self, seat: Seat) -> Hand {
        self.hands[seat.index()]
    }

    /// A seat's exposed melds, in the order they were formed
    #[must_use]
    #[inline]
    pub fn exposed(&self, seat: Seat) -> &[Meld] {
        &self.exposed[seat.index()]
    }

    /// Unclaimed public cards, oldest first, with who put each down
    #[must_use]
    #[inline]
    pub fn discards(&self) -> &[(Seat, Card)] {
        &self.discards
    }

    /// Cards left in the pile, dead cards included
    #[must_use]
    #[inline]
    pub const fn pile_len(&self) -> usize {
        self.pile.len()
    }

    /// Everything that has happened, oldest first
    #[must_use]
    #[inline]
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// The card just claimed by the seat about to discard, which they may
    /// not discard
    #[must_use]
    #[inline]
    pub const fn locked(&self) -> Option<Card> {
        self.locked
    }

    /// How the round ended, once [`Phase::Finished`]
    #[must_use]
    #[inline]
    pub const fn result(&self) -> Option<&RoundResult> {
        self.result.as_ref()
    }

    /// What `seat` may do now; empty unless the round waits on their claim
    #[must_use]
    pub fn claim_options(&self, seat: Seat) -> ClaimOptions {
        match (self.phase, self.offer) {
            (Phase::Claim(s), Some(offer)) if s == seat => self.options_for(offer, seat),
            _ => ClaimOptions::default(),
        }
    }

    /// Answer the offer
    ///
    /// # Errors
    ///
    /// [`RoundError::WrongPhase`] unless the round waits on this seat's
    /// claim; [`RoundError::NotAllowed`] if the claim is not among
    /// [`Round::claim_options`].
    pub fn claim(&mut self, seat: Seat, claim: Claim) -> Result<(), RoundError> {
        if self.phase != Phase::Claim(seat) {
            return Err(RoundError::WrongPhase);
        }
        let offer = self.offer.expect("a claim phase resolves an offer");
        let options = self.options_for(offer, seat);
        match claim {
            Claim::Pass => {
                if options.forced() {
                    return Err(RoundError::NotAllowed);
                }
                self.queue.pop_front();
            }
            Claim::Pong => {
                if !options.pong {
                    return Err(RoundError::NotAllowed);
                }
                let event = Event::Pong {
                    seat,
                    card: offer.card,
                };
                self.take(seat, Meld::Triplet(offer.card), offer.card, event);
                return Ok(());
            }
            Claim::Eat(meld) => {
                if !options.eats.contains(&meld) {
                    return Err(RoundError::NotAllowed);
                }
                self.queue.pop_front();
                // The queue runs in priority order, so the first eat staked
                // is the one that stands if no pong beats it.
                if self.eat.is_none() {
                    self.eat = Some((seat, meld));
                }
            }
        }
        self.advance();
        Ok(())
    }

    /// Discard a card from the hand
    ///
    /// # Errors
    ///
    /// [`RoundError::WrongPhase`] unless the round waits on this seat's
    /// discard; [`RoundError::Locked`] for the card just claimed;
    /// [`RoundError::NotInHand`] for a card the seat does not hold;
    /// [`RoundError::General`] for a general.
    pub fn discard(&mut self, seat: Seat, card: Card) -> Result<(), RoundError> {
        if self.phase != Phase::Discard(seat) {
            return Err(RoundError::WrongPhase);
        }
        if self.locked == Some(card) {
            return Err(RoundError::Locked(card));
        }
        if card.rank == Rank::General && self.hands[seat.index()].contains(card) {
            return Err(RoundError::General(card));
        }
        if !self.hands[seat.index()].remove(card) {
            return Err(RoundError::NotInHand(card));
        }
        self.locked = None;
        self.events.push(Event::Discard { seat, card });
        self.resolve(card, seat, false);
        Ok(())
    }

    /// The round with the cards `seat` cannot see — the other hands and the
    /// pile — dealt afresh; see [`View::determinize`](crate::View::determinize)
    #[cfg(feature = "rand")]
    pub(crate) fn determinize(&self, seat: Seat, rng: &mut (impl rand::Rng + ?Sized)) -> Self {
        use rand::seq::SliceRandom as _;

        // A staked eat was declared aloud: its cards stay with the eater.
        let held = |other: Seat| match (self.eat, self.offer) {
            (Some((eater, meld)), Some(offer)) if eater == other => {
                meld.cards().without(offer.card)
            }
            _ => Hand::EMPTY,
        };
        let others = Seat::ALL.into_iter().filter(|&other| other != seat);
        let mut unseen: Vec<Card> = others
            .clone()
            .flat_map(|other| (self.hands[other.index()] - held(other)).iter())
            .chain(self.pile.iter().copied())
            .collect();
        unseen.shuffle(rng);
        let mut round = self.clone();
        for other in others {
            let mut hand = held(other);
            let n = self.hands[other.index()].len() - hand.len();
            hand.extend(unseen.drain(..n));
            round.hands[other.index()] = hand;
        }
        round.pile = unseen;
        // Who is asked after `seat` depends on the hands just dealt.
        if let (Phase::Claim(_), Some(offer)) = (round.phase, round.offer) {
            let later: Vec<Seat> = Self::order(round.rules.players, offer)
                .skip_while(|&other| other != seat)
                .skip(1)
                .filter(|&other| !round.options_for(offer, other).is_empty())
                .collect();
            round.queue.truncate(1);
            round.queue.extend(later);
        }
        round
    }

    /// What `seat` sees at another engine's table, for the `away` example:
    /// its hand, the public cards, and a pile of `pile_len`
    ///
    /// It is a position to look at through a [`View`](crate::View), not a
    /// round to play: the other hands are empty, the pile's cards are no
    /// cards of the deck, and nothing happened ([`Round::events`]).  The
    /// round waits on `seat`: its claim with an `offer`, its discard
    /// without.
    #[expect(clippy::too_many_arguments, reason = "a position has that many parts")]
    #[doc(hidden)]
    #[must_use]
    pub fn seen(
        rules: Rules,
        dealer: Seat,
        seat: Seat,
        hand: Hand,
        exposed: [Vec<Meld>; Seat::COUNT],
        discards: Vec<(Seat, Card)>,
        pile_len: usize,
        offer: Option<Offer>,
    ) -> Self {
        let mut hands = [Hand::EMPTY; Seat::COUNT];
        hands[seat.index()] = hand;
        Self {
            rules,
            dealer,
            hands,
            exposed,
            pile: vec![Card::ALL[0]; pile_len],
            discards,
            events: Vec::new(),
            phase: offer.map_or(Phase::Discard(seat), |_| Phase::Claim(seat)),
            offer,
            queue: VecDeque::new(),
            eat: None,
            locked: None,
            result: None,
        }
    }

    /// The cards left in the pile, for [`View::peek`](crate::View::peek)
    #[cfg(feature = "peek")]
    pub(crate) fn pile_mut(&mut self) -> &mut [Card] {
        &mut self.pile
    }

    /// The seats of a table of `players` a public card is offered to, in
    /// priority order
    fn order(players: usize, offer: Offer) -> impl Iterator<Item = Seat> {
        let (start, n) = if offer.drawn {
            (offer.source, players)
        } else {
            (offer.source.next(players), players - 1)
        };
        (0..n).map(move |i| start.advance(i, players))
    }

    fn options_for(&self, offer: Offer, seat: Seat) -> ClaimOptions {
        let card = offer.card;
        let drawer = offer.drawn && seat == offer.source;
        // Only its drawer eats a general.
        let eater =
            drawer || (seat == offer.source.next(self.rules.players) && card.rank != Rank::General);
        options(self.hands[seat.index()], card, eater)
    }

    /// The 胡 and the best winning layout of `hand` plus `card` beside
    /// `seat`'s exposed melds, if it reaches the threshold: what `card` wins
    /// at, drawn or discarded.  `hand` is `seat`'s concealed cards, or what
    /// they would be after a discard.
    #[must_use]
    pub fn win(&self, seat: Seat, hand: Hand, card: Card) -> Option<(u32, Vec<Meld>)> {
        let exposed = &self.exposed[seat.index()];
        let base: u32 = exposed.iter().map(|m| self.rules.exposed.score(m)).sum();
        let mut solver = self.rules.solver(self.rules.concealed, None);
        let mut best: Option<(u32, Vec<Meld>)> = None;
        for meld in self.rules.winning(hand, card) {
            let Some(layout) = solver.layout(hand - meld.cards().without(card)) else {
                continue;
            };
            let hu =
                base + self.rules.exposed.score(&meld) + u32::try_from(layout.score).unwrap_or(0);
            if hu >= self.rules.threshold && best.as_ref().is_none_or(|(b, _)| hu > *b) {
                let mut melds = exposed.clone();
                melds.push(meld);
                melds.extend(layout.melds);
                best = Some((hu, melds));
            }
        }
        best
    }

    /// Put a public card on the table and resolve who gets it.
    fn resolve(&mut self, card: Card, source: Seat, drawn: bool) {
        let offer = Offer {
            card,
            source,
            drawn,
        };
        self.offer = Some(offer);
        for seat in Self::order(self.rules.players, offer) {
            if let Some((hu, layout)) = self.win(seat, self.hands[seat.index()], card) {
                let from = (!(drawn && seat == source)).then_some(source);
                self.finish(Some(seat), None, hu, layout, Some(card), from);
                return;
            }
        }
        for seat in Self::order(self.rules.players, offer) {
            if self.hands[seat.index()].count(card) == 3 {
                self.take(seat, Meld::Quad(card), card, Event::Kong { seat, card });
                return;
            }
        }
        // A drawn general is its drawer's and never enters the hand: with
        // no 士象 to choose it is eaten alone at once, otherwise the queue
        // below asks the drawer, who cannot pass.
        if card.rank == Rank::General
            && let [meld] = self.options_for(offer, source).eats[..]
        {
            let event = Event::Eat {
                seat: source,
                meld,
                card,
            };
            self.take(source, meld, card, event);
            return;
        }
        self.queue = Self::order(self.rules.players, offer)
            .filter(|&seat| !self.options_for(offer, seat).is_empty())
            .collect();
        self.eat = None;
        self.advance();
    }

    /// Move the rest of `meld` out of `seat`'s hand, expose it with the
    /// claimed `card`, record `event`, and hand `seat` the discard.
    fn take(&mut self, seat: Seat, meld: Meld, card: Card, event: Event) {
        self.hands[seat.index()] -= meld.cards().without(card);
        self.exposed[seat.index()].push(meld);
        self.offer = None;
        self.queue.clear();
        self.eat = None;
        self.events.push(event);
        self.turn(seat, Some(card));
    }

    /// Hand `seat` the discard, or end the round on their foul when they
    /// have nothing to discard.
    fn turn(&mut self, seat: Seat, locked: Option<Card>) {
        if discardable(self.hands[seat.index()], locked).is_empty() {
            self.finish(None, Some(seat), 0, Vec::new(), None, None);
        } else {
            self.locked = locked;
            self.phase = Phase::Discard(seat);
        }
    }

    /// Ask the next claimant, or settle the offer when none remain.
    fn advance(&mut self) {
        let offer = self.offer.expect("an offer is being resolved");
        while let Some(&seat) = self.queue.front() {
            // Once an eat is staked only a pong can beat it.
            if self.eat.is_some() && !self.options_for(offer, seat).pong {
                self.queue.pop_front();
                continue;
            }
            self.phase = Phase::Claim(seat);
            return;
        }
        if let Some((seat, meld)) = self.eat.take() {
            let event = Event::Eat {
                seat,
                meld,
                card: offer.card,
            };
            self.take(seat, meld, offer.card, event);
            return;
        }
        // Unclaimed: the card settles on the discard pile as its source's
        // discard, and the next player draws.
        self.offer = None;
        if offer.drawn {
            self.events.push(Event::Discard {
                seat: offer.source,
                card: offer.card,
            });
        }
        self.discards.push((offer.source, offer.card));
        self.draw(offer.source.next(self.rules.players));
    }

    fn draw(&mut self, seat: Seat) {
        if self.pile.len() <= self.rules.dead() {
            self.finish(None, None, 0, Vec::new(), None, None);
            return;
        }
        let card = self.pile.pop().expect("more than the dead cards remain");
        self.events.push(Event::Draw { seat, card });
        self.resolve(card, seat, true);
    }

    fn finish(
        &mut self,
        winner: Option<Seat>,
        foul: Option<Seat>,
        hu: u32,
        layout: Vec<Meld>,
        winning_card: Option<Card>,
        from: Option<Seat>,
    ) {
        self.events.push(match (winner, foul) {
            (Some(seat), _) => Event::Win { seat, hu },
            (None, Some(seat)) => Event::Foul { seat },
            (None, None) => Event::Exhausted,
        });
        // ponytail: an empty pile, only at `dead_tail` 0, turns no 點花;
        // Board Game Arena takes the round's first discard then.
        let flower = self.pile.last().copied();
        self.result = Some(RoundResult {
            winner,
            foul,
            hu,
            layout,
            winning_card,
            from,
            flower: flower.filter(|_| winner.is_some() && self.rules.flower),
        });
        self.offer = None;
        self.queue.clear();
        self.eat = None;
        self.locked = None;
        self.phase = Phase::Finished;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Game;

    /// A seat holding only generals that draws another has nothing to
    /// discard: the round ends and they pay ten to each other seat.
    #[test]
    fn stranded_generals_foul() {
        let rules = Rules::new();
        let mut round = Round::from_pile(rules, Seat::ALL[0], Hand::FULL.iter().collect()).unwrap();
        round.hands = [Hand::EMPTY; Seat::COUNT];
        round.hands[1] = "帥.帥..".parse().unwrap();
        round.resolve("綠將".parse().unwrap(), Seat::ALL[1], true);

        assert_eq!(round.phase(), Phase::Finished);
        // Eaten alone without asking, onto the table.
        assert_eq!(round.exposed[1], [Meld::Single("綠將".parse().unwrap())]);
        assert_eq!(round.hands[1].len(), 2);
        assert_eq!(
            round.events().last(),
            Some(&Event::Foul { seat: Seat::ALL[1] })
        );
        let result = round.result().unwrap();
        assert_eq!((result.winner, result.foul), (None, Some(Seat::ALL[1])));

        let mut game = Game::new(rules, Seat::ALL[0]);
        game.settle(result);
        assert_eq!(game.scores(), [10, -30, 10, 10]);
        assert_eq!(game.dealer(), Seat::ALL[0]);
    }
}
