//! A bot that samples the hidden cards and plays every choice out.

use crate::round::{Claim, ClaimOptions, Event, Phase, Round, RoundError};
use crate::{Game, HeuristicBot, Rules, Seat, Strategy, View};
use rand::Rng;
use susik::{Card, Hand};

/// How many standard errors a choice must beat the greedy one by.
// ponytail: one knob, set by paired play at 128 samples (the same deals with
// and without the bot): 1 gained more than 2, and more than 0, which trusts
// the uniform deals over the greedy grade.
const CONFIDENCE: f64 = 1.0;

/// How many choices are played out: the greedy one and the next by the
/// greedy grade.
// ponytail: a fixed shortlist.  Playing every choice out found little more
// at three times the cost.
const CANDIDATES: usize = 3;

/// A Monte Carlo bot: deals the cards it cannot see at random, plays the
/// greedy choice and the next best by [`HeuristicBot`]'s grade to the end
/// of the round with greedy bots in every seat, and leaves the greedy
/// choice only for one that scores better on average by more than the
/// samples' noise
///
/// Every choice is tried against the same sampled deals, so luck of the deal
/// cancels between them.  A decision costs `samples` playouts per choice.
// ponytail: flat sampling with the deals uniform over the unseen cards (see
// `View::determinize`) and the round's own score as the payoff.  Next steps,
// in order of expected gain: spend the samples where the means are close
// (UCB), weigh deals by what the other seats did.
#[derive(Debug, Clone)]
pub struct MonteCarloBot<R> {
    rng: R,
    samples: usize,
    policy: HeuristicBot,
    /// The most concealed cards the bot searches with
    cards: usize,
    /// The shanten within which it searches whatever the cards
    shanten: Option<u32>,
    /// What a sampled deal's weight is multiplied by for each decision of
    /// another seat that the greedy bot would have made otherwise
    fit: Option<f64>,
}

impl<R: Rng> MonteCarloBot<R> {
    /// A bot for `rules` that plays `samples` deals out per decision
    #[must_use]
    pub fn new(rules: &Rules, samples: usize, rng: R) -> Self {
        Self {
            rng,
            samples,
            policy: HeuristicBot::new(rules),
            cards: usize::MAX,
            shanten: None,
            fit: None,
        }
    }

    /// The same bot reading the play so far: a sampled deal counts for
    /// `fit` to the power of the decisions of the other seats that
    /// [`HeuristicBot`] would have made otherwise with the hands dealt, and
    /// for nothing if a seat would have won or konged where it did not
    ///
    /// Nothing drawn enters a hand, so the cards that left a hand are
    /// public and a hand dealt now is a hand dealt at the start: the whole
    /// round replays from it.  At 1 every deal that could have happened
    /// counts alike; towards 0 only the deals the greedy bot would have
    /// played to the letter count, and few of those are ever dealt
    /// (`doc/opponents.md`, batch 4).  For a table of four.
    #[must_use]
    pub const fn fitted(mut self, fit: f64) -> Self {
        self.fit = Some(fit);
        self
    }

    /// The same bot searching only late: with `cards` concealed cards or
    /// fewer once it has discarded, or within `shanten` claims of waiting
    /// ([`HeuristicBot::shanten`]) if given.  Elsewhere it plays the greedy
    /// choice.
    ///
    /// A decision on a full hand costs several times one on a short hand:
    /// the playouts are longer and each step of them dearer.
    #[must_use]
    pub const fn gated(mut self, cards: usize, shanten: Option<u32>) -> Self {
        self.cards = cards;
        self.shanten = shanten;
        self
    }

    /// Whether the gate of [`gated`](Self::gated) lets `view` be searched
    fn open(&mut self, view: &View<'_>) -> bool {
        let discarding = matches!(view.phase(), Phase::Discard(_));
        view.hand().len() - usize::from(discarding) <= self.cards
            || self
                .shanten
                .is_some_and(|limit| self.policy.shanten(view, limit).is_some())
    }

    /// The first action, unless the sampled deals say another one scores
    /// better by [`CONFIDENCE`] standard errors; then the best such
    fn choose<A: Copy>(
        &mut self,
        view: &View<'_>,
        actions: &[A],
        act: impl Fn(&mut Round, A) -> Result<(), RoundError>,
    ) -> A {
        if actions.len() < 2 || self.samples < 2 || !self.open(view) {
            return actions[0];
        }
        if let Some(fit) = self.fit {
            return self.choose_fitted(view, actions, act, fit);
        }
        // Sums of each action's gain over the first, and of its square.
        let mut gains = vec![(0.0_f64, 0.0_f64); actions.len()];
        for _ in 0..self.samples {
            let world = view.determinize(&mut self.rng);
            let mut scores = actions.iter().map(|&action| {
                let mut round = world.clone();
                act(&mut round, action).expect("the round offered this action");
                f64::from(playout(&mut self.policy, round, view.seat()))
            });
            let base = scores.next().expect("two actions or more");
            for (gain, score) in gains[1..].iter_mut().zip(scores) {
                gain.0 += score - base;
                gain.1 += (score - base).powi(2);
            }
        }
        let n = self.samples as f64;
        let mut best = (0.0, actions[0]);
        for (&(sum, squares), &action) in gains.iter().zip(actions) {
            let error = ((squares - sum * sum / n) / (n - 1.0) * n).sqrt();
            if sum > best.0 && sum > CONFIDENCE * error {
                best = (sum, action);
            }
        }
        best.1
    }
}

impl<R: Rng> MonteCarloBot<R> {
    /// [`choose`](Self::choose) with each sampled deal weighed by
    /// [`misfits`]: the gains' weighted mean against its standard error
    fn choose_fitted<A: Copy>(
        &mut self,
        view: &View<'_>,
        actions: &[A],
        act: impl Fn(&mut Round, A) -> Result<(), RoundError>,
        fit: f64,
    ) -> A {
        // Each deal's weight, and each action's gain over the first on it.
        let mut weights = Vec::with_capacity(self.samples);
        let mut gains = vec![Vec::with_capacity(self.samples); actions.len() - 1];
        for _ in 0..self.samples {
            let world = view.determinize(&mut self.rng);
            let Some(misfits) = misfits(&world, view.seat(), &mut self.policy) else {
                continue;
            };
            weights.push(fit.powi(i32::try_from(misfits).unwrap_or(i32::MAX)));
            let mut scores = actions.iter().map(|&action| {
                let mut round = world.clone();
                act(&mut round, action).expect("the round offered this action");
                f64::from(playout(&mut self.policy, round, view.seat()))
            });
            let base = scores.next().expect("two actions or more");
            for (gain, score) in gains.iter_mut().zip(scores) {
                gain.push(score - base);
            }
        }
        let total: f64 = weights.iter().sum();
        let squares: f64 = weights.iter().map(|w| w * w).sum();
        // The deals the weights are worth: one deal says nothing of noise.
        let worth = total * total / squares;
        if worth.is_nan() || worth <= 1.0 {
            return actions[0];
        }
        let mut best = (0.0, actions[0]);
        for (gain, &action) in gains.iter().zip(&actions[1..]) {
            let dot = |f: &dyn Fn(f64) -> f64| -> f64 {
                weights.iter().zip(gain).map(|(w, &g)| w * f(g)).sum()
            };
            let mean = dot(&|g| g) / total;
            let spread: f64 = weights
                .iter()
                .zip(gain)
                .map(|(w, g)| (w * (g - mean)).powi(2))
                .sum();
            let error = (spread * worth / (worth - 1.0)).sqrt() / total;
            if mean > best.0 && mean > CONFIDENCE * error {
                best = (mean, action);
            }
        }
        best.1
    }
}

/// How many decisions of the seats other than `me` [`HeuristicBot`] would
/// have made otherwise, had `world`'s hands been dealt: `None` if the round
/// could not have gone as it did, a seat winning or konging where it did
/// not
///
/// The hands dealt are the hands held and the cards that left them, all of
/// them public.  The round is dealt again from those and every seat does
/// what it did; the greedy bot is asked at each decision of another seat.
// ponytail: an eat that a pong took back is not in the events, so a seat
// that would have eaten under a pong counts as fitting; and the answers to
// the offer still open are not read.
fn misfits(world: &Round, me: Seat, policy: &mut HeuristicBot) -> Option<u32> {
    let (rules, dealer, events) = (*world.rules(), world.dealer(), world.events());
    let mut dealt = Seat::ALL.map(|seat| world.hand(seat));
    let mut draws = Vec::new();
    for (i, &event) in events.iter().enumerate() {
        match event {
            Event::Draw { card, .. } => draws.push(card),
            // A rejected draw is logged as its drawer's discard too.
            Event::Discard { seat, card }
                if !(i > 0 && events[i - 1] == (Event::Draw { seat, card })) =>
            {
                dealt[seat.index()].insert(card);
            }
            Event::Eat { seat, meld, card } => {
                dealt[seat.index()] += meld.cards().without(card);
            }
            Event::Pong { seat, card } => dealt[seat.index()].extend([card; 2]),
            Event::Kong { seat, card } => dealt[seat.index()].extend([card; 3]),
            _ => {}
        }
    }
    // Cards come off the end: the dealer's twenty, each seat's after, the
    // dealer's last, then the draws as they came.
    let rest = dealt.iter().fold(Hand::FULL, |rest, &hand| rest - hand);
    let mut pile: Vec<Card> = draws
        .iter()
        .fold(rest, |rest, &c| rest.without(c))
        .iter()
        .collect();
    pile.extend(draws.iter().rev());
    let mut first = dealt[dealer.index()].iter();
    pile.extend(first.next());
    for i in (1..rules.players).rev() {
        pile.extend(dealt[dealer.advance(i, rules.players).index()].iter());
    }
    pile.extend(first);
    let mut round = Round::from_pile(rules, dealer, pile).ok()?;
    let mut misfits = 0;
    loop {
        let seen = round.events().len();
        if seen > events.len() || round.events() != &events[..seen] {
            return None;
        }
        let Some(&next) = events.get(seen) else {
            return Some(misfits);
        };
        match round.phase() {
            Phase::Finished => return None,
            Phase::Claim(seat) => {
                let did = match next {
                    Event::Eat { seat: s, meld, .. } if s == seat => Claim::Eat(meld),
                    Event::Pong { seat: s, .. } if s == seat => Claim::Pong,
                    _ => Claim::Pass,
                };
                if seat != me {
                    let options = round.claim_options(seat);
                    let would = policy.claim(&View::new(&round, seat), &options);
                    let taken_back =
                        matches!(would, Claim::Eat(_)) && matches!(next, Event::Pong { .. });
                    misfits += u32::from(would != did && !taken_back);
                }
                round.claim(seat, did).ok()?;
            }
            Phase::Discard(seat) => {
                let Event::Discard { seat: s, card } = next else {
                    return None;
                };
                if s != seat {
                    return None;
                }
                if seat != me {
                    misfits += u32::from(policy.discard(&View::new(&round, seat)) != card);
                }
                round.discard(seat, card).ok()?;
            }
        }
    }
}

/// Play `round` out with `policy` in every seat; what `seat` scores
fn playout(policy: &mut HeuristicBot, mut round: Round, seat: Seat) -> i32 {
    loop {
        match round.phase() {
            Phase::Claim(s) => {
                let options = round.claim_options(s);
                let claim = policy.claim(&View::new(&round, s), &options);
                round.claim(s, claim)
            }
            Phase::Discard(s) => {
                let card = policy.discard(&View::new(&round, s));
                round.discard(s, card)
            }
            Phase::Finished => break,
        }
        .expect("the greedy bot acts legally");
    }
    let mut game = Game::new(*round.rules(), round.dealer());
    game.settle(round.result().expect("the round is finished"));
    game.scores()[seat.index()]
}

impl<R: Rng> Strategy for MonteCarloBot<R> {
    fn claim(&mut self, view: &View<'_>, options: &ClaimOptions) -> Claim {
        let seat = view.seat();
        let mut actions: Vec<_> = self
            .policy
            .claims(view, options)
            .into_iter()
            .map(|(action, _)| action)
            .collect();
        actions.truncate(CANDIDATES);
        self.choose(view, &actions, |round, claim| round.claim(seat, claim))
    }

    fn discard(&mut self, view: &View<'_>) -> Card {
        let seat = view.seat();
        let mut actions: Vec<_> = self
            .policy
            .discards(view)
            .into_iter()
            .map(|(action, _)| action)
            .collect();
        actions.truncate(CANDIDATES);
        self.choose(view, &actions, |round, card| round.discard(seat, card))
    }

    fn name(&self) -> &str {
        "monte carlo"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Step, Table};
    use rand::SeedableRng as _;
    use rand::rngs::SmallRng;

    /// With the hands as they are, greedy bots in every other seat fit
    /// every decision they made, at every decision of the round; and a
    /// fitted bot plays a round out.
    #[test]
    fn the_hands_as_they_are_fit_greedy_play() {
        let rules = Rules::new();
        for seed in 0..12 {
            let mut round = Round::deal(
                rules,
                Seat::ALL[seed % 4],
                &mut SmallRng::seed_from_u64(seed as u64),
            );
            let mut greedy = HeuristicBot::new(&rules);
            let mut judge = HeuristicBot::new(&rules);
            let me = Seat::ALL[1];
            let mut asked = 0;
            while let Phase::Claim(seat) | Phase::Discard(seat) = round.phase() {
                if seat == me {
                    assert_eq!(misfits(&round, me, &mut judge), Some(0), "seed {seed}");
                    asked += 1;
                }
                if let Phase::Claim(_) = round.phase() {
                    let options = round.claim_options(seat);
                    let claim = greedy.claim(&View::new(&round, seat), &options);
                    round.claim(seat, claim).unwrap();
                } else {
                    let card = greedy.discard(&View::new(&round, seat));
                    round.discard(seat, card).unwrap();
                }
            }
            assert!(asked > 0 || round.events().len() < 3, "seed {seed}");
        }
        let mut rng = SmallRng::seed_from_u64(2);
        let round = Round::deal(rules, Seat::ALL[0], &mut rng);
        let mut seats =
            Seat::ALL.map(|_| Some(Box::new(HeuristicBot::new(&rules)) as Box<dyn Strategy>));
        seats[1] = Some(Box::new(MonteCarloBot::new(&rules, 6, rng).fitted(0.5)));
        let mut table = Table::new(round, seats);
        assert_eq!(table.run(), Ok(Step::Finished));
    }

    /// A sampled round against greedy bots runs to its end without an
    /// illegal action, whatever the sampled deals made of the claim queue.
    #[test]
    fn plays_a_round() {
        let rules = Rules::new();
        let mut rng = SmallRng::seed_from_u64(1);
        let round = Round::deal(rules, Seat::ALL[0], &mut rng);
        let mut seats =
            Seat::ALL.map(|_| Some(Box::new(HeuristicBot::new(&rules)) as Box<dyn Strategy>));
        seats[1] = Some(Box::new(MonteCarloBot::new(&rules, 2, rng)));
        let mut table = Table::new(round, seats);
        assert_eq!(table.run(), Ok(Step::Finished));
    }
}
