# Dynamic programming for the single-player expectation: design

Written 2026-11-18, base `7034b41`.  This document takes over route 3 of
`doc/stronger-bot.md`: the core is a dynamic programming that reckons how
many points a hand is still worth, switched on only when the hand is short;
applications hang on it one by one, each with its own gate.  The core of
batch 1 is in `src/expect.rs`; the costs below are estimates except where
marked "measured".

## The questions to answer

With 10 concealed cards or fewer, `MonteCarloBot` searches with 128 samples
at 0.9 seconds a decision and beats `HeuristicBot` by +0.070 ± 0.026 points
a deal (`research/gated-monte-carlo.md`).  In the same range a hand can
reach only a few hundred to a few thousand sub-hands
(`research/dp-nodes.md`).  For a dynamic programming that works through all
of them:

1. How many milliseconds does a decision take?
2. Does it beat `HeuristicBot`?  If so, how does it compare with +0.070?
3. Where else can what the core computes be used?

## Progress

Each batch is about one session.  Update this table when a batch is done.

| Batch | Output | Changes play | Gate | Status |
| --- | --- | --- | --- | --- |
| 0 | This document | No | None | Done |
| 1 | The core: graph, sweep, tests, timing | No, and zero deals that part must be measured | All tests pass; 10 cards average within 50 ms | Done: 14 ms |
| 2 | The table model's four constants, measured from self-play | No | The predicted win rate matches the actual (see "Calibration") | Done: high, explained by h |
| 3 | `ExpectBot`, a 10-card gate, A/B | Candidate | Commit only on a win | Done: win, +0.076 |
| 4 | Applications, see the table below | Each its own | Batch 3 is a win | In progress: B done, win, +0.047; C's hint changed to `ExpectBot`, marking points inside the gate; D, the desktop opened to 14 cards, win, +0.132; D2 stopped; D3, a gate of 19, not run: 290,000 deals put at 80 hours; D4, the web opened to 15 cards at four and 10 胡, win, +0.141; D5, the web opened to 16 cards, win, +0.018, not shipped: the web is the mobile client and stays at 15 |

Batch 1's 50 ms was declared beforehand: the census takes 11 ms at 10 cards,
and a core more than five times slower would mean the cost estimates below
are wrong and must be understood before going on.

Batch 1 measured (`research/dp-nodes.md`, "The graph of one decision", 200
rounds, seed 2): for a discard decision that leaves 10 cards, one shared
graph built from every card that may be discarded takes 13.0 ms to build and
0.9 ms to sweep; 12 cards take 52 ms and 13 cards 132 ms.  The gate is
passed, so measuring the four constants can begin.  `ab/run.sh 200000` (seed
base 1794971744, control `7d3157a`) reads 0 deals that part: no bot calls
this module.

Batch 2 measured (`research/outlook.md`, `HeuristicBot` self-play, constants
over 10,000 rounds at seed 20, calibration over 10,000 rounds at seed 21): h
and the public cards a draw both change a lot with the pile (h 0.018 to
0.12, the cards 3.2 to 1.3), so both became tables by draws left; e 0.277,
L −12.3, generals (將帥) 0.216.  The predicted win rate is high in nine bins
of ten, 0.382 against 0.291 overall, and its shape is monotonic.  Changing
one constant at a time (seed 23), h × 1.5 brings the whole to 0.306 against
0.290 and the four low bins inside their intervals, while e and the cards
each move it only a little: the bias has a direction and h explains it, so
the gate is passed.  `Outlook::default()` is still the measured values; the
multiplier of h is a question for batch 3.  `ab/run.sh 200000` (seed base
1794984588, control `c0aea83`) reads 0 deals that part.

Batch 3 measured (control `b920a26`, `RESHUFFLE=8`, 100,000 deals each,
declared under "A"): the measured h is +0.071 ± 0.008 points a deal, 95% CI
[+0.055, +0.087], 7,526 deals part; h × 1.5 is +0.076 ± 0.008,
[+0.060, +0.093], 7,631 deals part.  Both are wins; they differ by 0.005,
and the standard error of the difference is near 0.011, so it is within the
error.  As declared, the one with the higher point estimate is used: the h
of `ExpectBot::new` is the measured one × 1.5 (`END_SCALE`).  That is as
large as the gated Monte Carlo's +0.070 ± 0.026, yet a decision takes a
dozen or so milliseconds against 0.9 seconds.

## The model

### Why single-player is tractable

A drawn card does not enter the hand: it is turned face up for everyone, and
goes to the discards if nobody wants it.  The concealed cards change only on
an eat, a pong or a kong, by three or four fewer each time (counting the
card then discarded).  So from my seat a round is a string of public cards,
and to each I have only three responses: win (compulsory), take it and
discard a card, or pass.

The concealed cards plus the exposed cards always number 20 (21 when it is
my turn to discard), so the state needs only two things:

**State s = (the concealed cards, the total 胡 of the exposed melds)**

The same concealed cards can be reached through different melds with
different 胡, so the concealed cards alone are not enough; the count of
exposed cards follows from the count of concealed ones and need not be kept.
These are the nodes that `examples/nodes.rs` takes a census of.

### What I can do with each public card

| Where the card comes from | Win, kong, pong | Eat |
| --- | --- | --- |
| My draw | Yes | Yes; a general must be eaten |
| The previous seat's draw | Yes | Only if the previous seat does not eat it; not a general |
| The previous seat's discard | Yes | Yes; nobody discards a general |
| The other two seats' draws and discards | Yes | No |

Winning and konging are compulsory, and `Round::resolve` deals with them
before anyone is asked.  Nobody contests a pong: there are only four of a
card.  An eat is overridden by another seat's pong, and the previous seat
eats its own draw first.

### The recursion

t is how many public cards are still to come this round, and V(s, t) how
many points this state is worth:

**V(s, t) = h · L + (1 − h) · Σ p(c) · [e(c) · the best response when I may eat + (1 − e(c)) · the best response when I may not]**

**V(s, 0) = 0**

- **p(c)** is the probability that the next public card is c: the copies of
  c in `live` over the total of `live`.  `live` is the cards I have not
  seen, reckoned as in `HeuristicBot::start` and fixed at the root.
- **e(c)** is the probability that the card comes to me to eat.  A general
  can be eaten only when I draw it myself, which is another value.
- **h** is the probability that another seat ends the round before this card
  appears, and **L** the points I then pay (negative).  Both may vary with t
  and with the other seats' counts of concealed cards.
- **The response**, in order:
  1. I can win: 3 × the 胡, and it ends there.  The test is that of
     `Round::win`.
  2. I hold three of it: kong, compulsory.
  3. Otherwise the maximum over passing, ponging and (when I may eat) every
     way of eating.  A general I draw myself cannot be passed.
  4. Which card to discard after taking it is a maximum too:
     max V(s′ − d, t − 1), where d may be neither the card just taken nor a
     general (`discardable`).  Having no card to discard is a 相公,
     −3 × the threshold.
  5. Passing is V(s, t − 1).
- **Pruning.**  States whose `ceiling(generals = 1)` falls short of the
  threshold are not expanded but all merged into one node D that "will not
  win any more": D(t) = h · L + (1 − h) · D(t − 1).

The payoff follows `Game::settle`: when I win, each of the three seats pays
me my 胡; when another seat wins, I pay its 胡, whoever dealt in; an
exhausted round is 0.  So the unit is points, the same thing the A/B
measures.

### The graph is built only once

Every edge uses up exactly one public card, so V(·, t) looks only at
V(·, t − 1):

1. **Build the graph**, once a decision.  Breadth first from the roots,
   numbering the nodes and storing the edges in flat arrays:
   node → (card c, the points of a win or a kong) → the children by pong,
   the children by eat.  A child is the state after taking the card and
   discarding one.
2. **Sweep**, t from 1 to T.  Each pass walks the whole edge array once with
   nothing but additions, multiplications and maxima, two arrays as long as
   the node count taking turns as t and t − 1.

The dear part is building the graph (`ceiling`, `locked_completions`, the
hash table), and that is what the census measured.  The sweep is
edges × T floating-point operations, with T a few dozen at most:

| Concealed cards | Nodes (measured) | Edges (measured) | Build (measured, census) | Sweep, T = 25 (an estimate) |
| ---: | ---: | ---: | ---: | ---: |
| 10 | 6 × 10² | 1.5 × 10⁴ | 11 ms | 4 × 10⁵ operations |
| 12 | 2.0 × 10³ | 5.8 × 10⁴ | 41 ms | 1.5 × 10⁶ operations |
| 13 | 5.4 × 10³ | 2.1 × 10⁵ | 114 ms | 5 × 10⁶ operations |
| 20 | 7.0 × 10⁵ | 5.8 × 10⁷ | 22 s | Unaffordable |

So what `research/dp-nodes.md` calls "the chances left are a multiplier of
about 60" multiplies only the sweep, not the build.  Batch 1 measured it:
the sweep is 6% to 9% of the build.

### The root

The root uses the actual position, not the model: `ClaimOptions` already
says whether I may eat or pong this card, and `View::locked` which card may
not be discarded.

- **Discarding:** each card d that may be discarded is worth V(hand − d, T).
- **Eating and ponging:** passing is V(hand, T); each eat or pong is worth
  the value of the best discard after it.
- **T** is reckoned from the pile: the draws left are
  `pile_len − Rules::dead()`, and the public cards of each segment (a draw
  and the discards before it) are added up from the table, less the card
  being decided on.

### The table model: four constants

Everything about the other seats is folded in here.  All of it is measured
from `HeuristicBot` self-play on fixed seeds, never tuned on the deals of an
A/B; the tool that measures is an example, and the numbers go into
`research/`.

| Constant | Meaning | First version | Measured (batch 2) |
| --- | --- | --- | --- |
| h | The probability, before each public card, that another seat ends the round | A table in segments by draws left | A table, 0.018 to 0.12 |
| L | The points I pay when another seat wins | One number: the mean 胡 of the other seats' wins, negated | −12.3 |
| e | The probability that a public card comes to me to eat | Two numbers: generals, the rest | 0.216, 0.277 |
| Public cards a draw | The conversion to T | One number | Also became a table, 3.2 to 1.3 |

`research/safe-cards.md` measured that the other seats' counts of concealed
cards spread the chance of being won on two hundredfold, so the dimension h
should gain next is the fewest concealed cards another seat holds
(`View::concealed_len`).  The first version leaves it out: before it is
added, calibration numbers must say that this is where the model is off.

### Known approximations

- **`live` is fixed at the root.**  A card can be wanted more times than it
  has copies left, and the cards the other seats take are not deducted from
  the probabilities.  Putting `live` in the state would multiply the nodes
  by several orders of magnitude.
- **The other seats' discards are taken as uniform.**  Drawn cards really
  are uniform to me; discarded cards are what the other seats do not want,
  skewed towards cards they have no use for.
- **Turn order is flattened.**  e is an average; in fact after I eat or pong
  the next card is the next seat's draw, and two cards go by before one I
  may eat.  The exact way is to put "whose card is next" into the time
  dimension, which makes the sweep four times as dear and leaves the build
  as it is.  Probed 2026-12-02 (`research/turn-order.md`): the predictions
  show no period-4 swing in draws left, so it stays flattened.
- **My discards have no consequences.**  A discard may deal in, or may be
  eaten or ponged and so add public cards.  The danger of dealing in did not
  make the bot stronger in two experiments (`stronger-bot.md`, route 1), and
  the first version leaves it out.
- **Pruning at `generals = 1`.**  A hand that needs two generals from
  outside to reach the threshold is taken as never winning.
- **This round only.**  That the winner deals the next round is not counted.

Each of these is a candidate for an A/B of its own later, not work for the
first version.

## Calibration

The model has four constants and six approximations, and an A/B will only
say "won" or "did not win", not where it is wrong.  So batch 2 also measures
something that needs no A/B:

- At every decision point of self-play with 10 concealed cards or fewer,
  record the chance to win the DP predicts (the same sweep, with the payoff
  changed to 1 for a win and 0 otherwise) and whether the hand won in the
  end.
- Split them into ten bins by predicted value, and compare each bin's
  predicted and actual win rates.

The gate: all ten bins lie inside their own 95% intervals, or the bias runs
one way and one constant can explain it.  If the bias is large and has no
direction, fix the model first and do not run batch 3.

The predicted chance is reckoned by the DP's own play, while the hands
measured are `HeuristicBot`'s, so the actual values will be a little lower;
what to look at is the shape, not the absolute values.

## The shape of the code

One module, `src/expect.rs`.  `Outlook`, `Graph` and `Payoff` were written
in batch 1; `ExpectBot` is still a proposal:

```rust
/// The table as one seat models it: h and the public cards a draw, both by
/// draws left, L, and e for the rest and for generals
pub struct Outlook {
    pub end: Vec<f64>, pub cards: Vec<f64>, pub loss: f64, pub eat: f64, pub general: f64,
}
impl Default for Outlook { /* measured, research/outlook.md */ }

/// The hands a chain of claims can reach from the roots of one decision,
/// each a settled hand and its exposed 胡, and the edges between them
pub struct Graph { /* nodes, flat edges */ }

impl Graph {
    pub fn new(rules: &Rules, live: Hand, roots: &[(Hand, u32)], prune: Prune) -> Self;
    pub fn roots(&self) -> &[usize];

    /// The value of every node with `draws` draws left, under `payoff`:
    /// points for the bot, 1 for a win to get its probability
    pub fn values(&self, outlook: &Outlook, draws: usize, payoff: Payoff) -> Vec<f64>;
}

/// Plays by `Graph` with `cards` concealed cards or fewer, greedily before
pub struct ExpectBot { /* HeuristicBot, Outlook, cards */ }

impl ExpectBot {
    pub fn claims(&mut self, view: &View<'_>, options: &ClaimOptions) -> Vec<(Claim, f64)>;
    pub fn discards(&mut self, view: &View<'_>) -> Vec<(Card, f64)>;
}
impl Strategy for ExpectBot { /* the first of each */ }
```

- Batch 2 measured the public cards a draw falling with the pile from 3.2 to
  1.3, so like h they became a table in `Outlook`; `values` takes the draws
  left and lays out each card's h itself.
- `Prune` has two fields: how many generals from outside the ceiling uses
  (`None` does not prune), and the four ways of pruning discards from
  `research/dp-nodes.md` (`Discards`).  The default is 1 general and no
  pruning of discards: the 10-card gate has no need to prune, and pruning
  costs about 0.02 points a decision.
- `claims` and `discards` take the shape of `HeuristicBot`'s functions of
  the same names, the best first, so the web page's hint works by swapping
  one type, and the unit of its numbers goes from grade to points.
- The gate follows the first condition of `MonteCarloBot::gated`: the count
  of concealed cards after the discard.  Past the gate it returns
  `HeuristicBot`'s choice.
- The census in `examples/nodes.rs` now uses `Graph::new`, so the same code
  counts the nodes and builds the graph.
- A `Graph` is not reused across decisions.  The graph of the last decision
  holds most of this decision's nodes, but `live` has changed, and both the
  pruning and the probabilities must be redone; a build takes only a dozen
  or so milliseconds, so it is not worth it.

### Tests

The tests in `src/expect.rs`, batch 1:

- **A hand that can be worked out.**  Waiting on one card, with k copies in
  `live` out of n in all and h = 0: V = 3 × 胡 × (1 − (1 − k∕n)ᵗ).
- **Against brute force.**  Hands of 6 cards or fewer, expanded straight
  from the recursion with no graph, the eats and pongs decided by `options`
  of `round.rs`; the two agree within 10⁻⁹ (the additions come in another
  order, so not bit for bit).
- **Monotonic.**  With h = 0, no triplet and no general eaten, the chance to
  win does not fall as t grows, and lies between 0 and 1.  "V does not fall
  when `live` has one more wanted card" was removed: one more wanted card
  also lowers the probability of the other cards, so it is no theorem.
- **Pruning is lossless.**  When the ceiling takes the count of all the
  generals in `live`, the chance to win is the same pruned and unpruned.
  Generals must not be eaten for this: `live` is fixed at the root, so one
  general can be eaten several times, and the ceiling counts it once.
- **Legal**, batch 3.  One `ExpectBot` seated in the four-player rounds of
  `tests/round.rs` plays them out without breaking a rule.

## Applications

The core gives two things: how many points each choice is worth, and the
values of the same graph under other payoffs (the chance to win, the
expected 胡).  Each item below is an application with its own gate; any that
changes how a bot plays must run the A/B by the iron rules of `CLAUDE.md`,
with the deal count and the seed base fixed before the run.

| | Application | What it uses of the core | Changes play | Condition to start | Status |
| --- | --- | --- | --- | --- | --- |
| A | `ExpectBot`, a 10-card gate | The points of a choice | Candidate | Batch 2 passes | Done: win (batch 3) |
| B | The desktop app's opponents changed to `ExpectBot` | A | Yes | A is a win | Done: win (batch 4) |
| C | The web page's hint and opponents | A, compiled to wasm | Yes | A is a win; timing in wasm | Not started |
| D | The desktop's gate opened to 14 cards | A | Candidate | A is a win | Done: win, +0.132 |
| D2 | 15 to 17 cards, with `Discards::Live` in the graph | A, `Prune` | Candidate | D is a win | Stopped: too slow, no need to measure whether it wins |
| D3 | The desktop's gate opened to 19 cards, nothing pruned | A, "What a bot keeps" | Candidate | D is a win | Not run: the trial put 290,000 deals at 80 hours, over the 72 declared |
| D4 | The web's gate opened to 15 cards | A, "What a bot keeps", in wasm | Candidate | C's timing in wasm | Done: win, +0.141 |
| D5 | The web's gate opened to 16 cards | A, the shared groups, in wasm | Candidate | D4 is a win | Done: win, +0.018; not shipped, every client stays at 15 |
| E | The hint shows the chance to win and the expected 胡 | Other payoffs | No | Batch 2's calibration passes | Not started |
| F | The two items left of batch 4 of `hu-ceiling.md` | A | Candidate | A is a win | Done: `dead` win, +0.066; the discard rule insufficient data, early in the round only a win, +0.007; both wins shipped 2026-12-16 |
| G | The socket for opponent inference | p(c) and h replaced by inferred ones | Candidate | Route 1 has an inference to plug in | Not started |
| H | Monte Carlo's playouts and leaves | The points of a choice | Candidate | A is a win | The DP as the leaf: loss, −0.067 (`eval.md`, "Items 2 to 6"), most of it in claims passed; closed 2026-12-18, the dearer playout policy not designed |
| I | Labels for long hands, to train an eval past the gate | The values of nodes | No | D is a win | Design: [`eval.md`](eval.md) |
| J | The next deal: a win, a loss and an exhausted pile pay g of the place they leave | A, `research/dealer.md` | Candidate | D4 is a win | Done: insufficient data, −0.009 ± 0.008; the bots stay |

### A: `ExpectBot` against `HeuristicBot`

Batch 3.  The candidate in `ab/src/main.rs` becomes `ExpectBot` with a
10-card gate.  Its decisions take milliseconds, so it uses the default
`RESHUFFLE=8`; the gated Monte Carlo could only use `RESHUFFLE=0`, with a
standard error of 0.026 over 40,000 deals.  The control is the
`HeuristicBot` of `main` HEAD.  The deal count is fixed once batch 1's
timing is in, and the run starts only after it is written here.

Batch 3's declaration (2026-11-18, written down before the run): control
`b920a26`, `RESHUFFLE=8`, a 10-card gate, two arms of 100,000 deals each.
Two versions of h are measured, each an experiment of its own:

- **Arm 1: the measured h** (`EXPECT=1`), seed base 1794988309.
- **Arm 2: h × 1.5** (`EXPECT=1.5`), seed base 1795088309.

The deal count comes from a trial run: 400 deals (seed base 1, not counted)
took 5 seconds with 8% parting and a standard error of 0.18, so 100,000
deals take about 20 minutes with a standard error near 0.011.  Each arm's
verdict is read by the iron rules on its own, and the better of the two arms
is not taken as the verdict; when both are wins, the one with the higher
point estimate is used, with a note of whether the difference between them
is within the error.

How to read it:

- **Win:** commit, and B to I may start.  The point estimate is compared
  with +0.070, but the two intervals will most likely overlap, so neither
  can be called the stronger.
- **Loss:** first trace the deals that moved the most, then check against
  the calibration's bias.  A loss with an accurate calibration means the
  problem is the single-player assumption itself, and B to H all stop.
- **Insufficient data:** add deals; they are cheap.

### B: the desktop app's opponents

`Core::new` in `web/src/lib.rs` gives the opponents
`MonteCarloBot::gated(10, None)` when `searching`.  Once A is a win they
become `ExpectBot`: each searched decision falls from 0.9 seconds to tens of
milliseconds.  What it replaces is another bot that beats `HeuristicBot`, so
an A/B of `ExpectBot` against the gated Monte Carlo is recorded as well
(`RESHUFFLE=0`, since every move on the control's side is a search); on
insufficient data `ExpectBot` is chosen for its speed, and `CHANGELOG.md`
states that it has not been shown to be stronger.

Batch 4's declaration (2026-11-18, written down before the run): control
`e123ba4`, `RESHUFFLE=0`, a 10-card gate on both sides.  Seat 1 is a
128-sample `MonteCarloBot` on the control's side (`BASELINE_SAMPLES=128`)
and `ExpectBot::new` on the candidate's (`EXPECT=1.5`); the other three
seats are all `HeuristicBot`.  100,000 deals, seed base 1794990944.

The deal count comes from a trial run: 800 deals (seed base 1, not counted)
took 3 minutes and 30 CPU minutes, with 36 deals parting and a standard
error of 0.197, so the standard error of 100,000 deals is near 0.018; with
an A/B of `../pons` also running on the machine, about 4 hours.

How to read it: on a win or insufficient data, the desktop app's opponents
become `ExpectBot` (`web/src/lib.rs` is already changed and tested, and is
committed only once the verdict is in); on insufficient data, state as above
that it has not been shown to be stronger.  On a loss, first trace the deals
that moved the most, and the opponents stay on Monte Carlo.

Batch 4's result: 4,336 of the 100,000 deals part, and seat 1's win rate is
24.51% for the control and 24.61% for the candidate; candidate minus control
is +0.047 ± 0.019 points a deal, 95% confidence interval [+0.011, +0.084], a
win.  The desktop app's opponents are now `ExpectBot`, at 14 ms a searched
decision instead of 0.9 seconds.

### C: the web page

The web page stayed on `HeuristicBot` because the gated Monte Carlo takes
0.9 seconds even natively.  If `ExpectBot` takes a dozen or so milliseconds
natively, wasm being several times slower is still within one frame.  The
condition is A's win plus an actual timing in wasm; the hint is the bot, so
A's A/B is the hint's A/B as well.

C's timing (2026-11-18, `examples/expect_time.rs`): seat 1 is
`ExpectBot::new` and the other three `HeuristicBot`, and each of its
`claims` and `discards` is timed, the very call the hint would make.  It is
single-threaded, so the same code compiles to `wasm32-wasip1` and runs under
node's WASI with `research/wasi.mjs`; node's wasm engine is Chrome's V8.
Native is `-Ctarget-cpu=native`; wasm has no SIMD turned on, like the build
of `web/`.  2,000 rounds, seed base 1000; `SmallRng` is another generator on
32 bits, so the two sides deal different cards and have different decision
counts.  The unit is milliseconds:

| | Decisions | Mean | p50 | p95 | p99 | Max |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Native, 10 cards or fewer | 1,679 | 3.75 | 1.60 | 15.6 | 29.5 | 64.0 |
| wasm, 10 cards or fewer | 1,628 | 6.62 | 3.03 | 25.4 | 47.8 | 84.4 |
| Native, more than 10 cards | 14,375 | 1.38 | 0.27 | 5.63 | 9.17 | 76.4 |
| wasm, more than 10 cards | 14,604 | 2.35 | 0.46 | 9.82 | 15.7 | 255 |

wasm is about 1.7 times slower than native.  Inside the gate the mean is
6.6 ms, within one frame (16.7 ms); the p95 is 25 ms and the slowest 84 ms,
more than a frame but all within 0.1 seconds.  With more than 10 cards it
goes by `HeuristicBot`'s grades, that is, the present hint, whose slowest
255 ms is a cost already there, not one `ExpectBot` brings in.  The timing
condition is passed.

Read 2026-12-01: **the web's gate past 10 cards, timed in wasm**
(`web-gate-time`, `expect_time 300 1000 17` at `c188481`, which has "What a
bot keeps", for `wasm32-wasip1` under node, pueue alone, `nice -n19`, 304
seconds).  Every count up to 17 plays the exact DP; in milliseconds:

| Cards | Decisions | Mean | p50 | p95 | p99 | Max |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 11 | 156 | 3.10 | 1.93 | 10.3 | 22.9 | 31.7 |
| 12 | 148 | 6.58 | 4.43 | 21.6 | 32.0 | 38.1 |
| 13 | 129 | 15.1 | 9.84 | 51.7 | 85.8 | 111 |
| 14 | 288 | 45.8 | 26.8 | 150 | 270 | 580 |
| 15 | 193 | 84.4 | 52.2 | 266 | 597 | 754 |
| 16 | 127 | 211 | 116 | 752 | 1,302 | 1,343 |
| 17 | 438 | 556 | 372 | 1,647 | 3,182 | 6,750 |

wasm is now about 1.4 times native (D3's run: 31.4 ms at 14 cards, 60.9 at
15).  The mean over every decision inside a gate, the 249 of 10 cards or
fewer included, is 17.3 ms at a gate of 14, about a frame, 28.4 at 15,
46.4 at 16 and 176 at 17.  By the top row the desktop's gate of 14 took
when D opened it natively, 186 ms on average and 1.4 seconds at the
slowest, the web could take 15 cards (84 and 0.75), and 16 at that line
(211 and 1.3); 17 is past it.  The process peaked at 1.7 GB resident;
wasm32 caps memory at 4 GB.  Nothing is declared: a web gate is its own
A/B.

### D: a wider gate

The 10-card gate lets through 9.7% of the decisions.  The build takes 41 ms
at 12 cards and 114 ms at 13, which an A/B can still run.  Each card count
is a separate A/B, its control the `main` of the time.

D's timing (2026-11-18, `expect_time 300 1000 14`, native, in milliseconds):
a 14-card gate lets through 39% of the decisions (976/2,477), at a mean of
76 ms inside the gate.

| Cards | Decisions | Mean | p50 | p95 | p99 | Max |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 11 | 136 | 20.2 | 11.8 | 69.9 | 121 | 195 |
| 12 | 144 | 35.4 | 22.1 | 123 | 174 | 186 |
| 13 | 148 | 96.6 | 53.9 | 325 | 555 | 647 |
| 14 | 277 | 186 | 108 | 650 | 980 | 1,410 |

14 cards take 1.4 seconds at the slowest and on average a fifth of the gated
Monte Carlo (0.9 seconds), which the desktop can afford; wasm is another 1.7
times slower, so the web page stays at 10 cards.

D's declaration (2026-11-18, written down before the run): the desktop's
gate opened from 10 cards to 14, one experiment.  Control `e1d0c7d`,
`RESHUFFLE=8`.  Seat 1 is the control's own `ExpectBot::new` on the
control's side (a 10-card gate, `BASELINE_EXPECT=1`) and the same bot with a
14-card gate on the candidate's (`EXPECT=1.5 GATE_CARDS=14`); the other
three seats are all `HeuristicBot`.  100,000 deals, seed base 1795214506:
the clock plus 200,000, to stay clear of the deals batches 3 and 4 used.

The deal count comes from a trial run: 400 deals (seed base 1, not counted)
took 1 minute with 31% parting and a standard error of 0.260, so 100,000
deals take about 3.5 hours with a standard error near 0.016.

How to read it: on a win, the desktop's opponents and hint open to 14 cards
(`gate` in `web/src/lib.rs` is already changed and tested, and is committed
only once the verdict is in); on insufficient data or a loss, the desktop
stays at 10 cards, and on a loss the deals that moved the most are traced
first.

D's result: 27,472 of the 100,000 deals part, and seat 1's win rate is
24.63% for the control and 24.98% for the candidate; candidate minus control
is +0.132 ± 0.014 points a deal, 95% confidence interval [+0.105, +0.159], a
win.  The desktop's opponents and hint open to 14 cards; the web page stays
at 10.  10 cards against `HeuristicBot` is +0.076, so the stretch from 11 to
14 cards gives more than the one of 10 cards or fewer.

### D2: 15 to 17 cards, with melds and live 搭子 left whole in the graph

Stopped, for speed, not for whether it wins.

Past 14 cards it is too dear unpruned (1.6 seconds for a hand of 17,
`research/dp-nodes.md`), so a second gate was tried: for decisions with more
than 14 cards and up to 17, the nodes in the graph try only the discards of
`Discards::Live`, that is, they break up neither the cards that both layouts
take as melds nor a 搭子 whose awaited cards are still live.  The root is
not pruned: every discard and every eat or pong of the move at hand is still
reckoned, so the bot may still break them up now, and only assumes that it
will not later.

Timing (2026-11-19, native, 300 rounds, seed base 1000, in milliseconds):
the two gates together let through 71% of the decisions (1,746/2,452), at a
mean of 196 ms inside the gates.

| Cards | Pruning | Decisions | Mean | p50 | p95 | p99 | Max |
| ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 14 | None | 254 | 172 | 106 | 569 | 954 | 1,360 |
| 15 | `Live` | 229 | 110 | 59.9 | 346 | 859 | 1,030 |
| 16 | `Live` | 92 | 211 | 123 | 725 | 1,497 | 1,497 |
| 17 | `Live` | 451 | 513 | 282 | 1,733 | 3,445 | 6,539 |

At 17 cards 1% of the decisions take more than 3.4 seconds, and the slowest
6.5 seconds.  That is too slow on the desktop, so there is no need to know
whether it wins: the A/B against the 14-card gate was declared at 20,000
deals (a trial run of 400 deals had 43% parting and 6.8 CPU seconds a deal,
6 times D's), was stopped soon after it started, printed no number, and has
no verdict.

The code was not kept.  To reproduce it: when `ExpectBot::values` builds the
graph, a hand past the gate uses
`Prune { discards: Discards::Live, ..Prune::default() }` instead.

### D3: the desktop's gate opened to 19 cards

Declared 2026-12-01, before any deal of it is played.  Not queued yet.

"What a bot keeps" made the exact graph several times cheaper, so the gate
that D2 could not afford is asked again, this time with nothing pruned: the
DP with 19 concealed cards or fewer, and the graph one claim deep with the
tables at its leaves only at 20.

Timing (2026-12-01, `expect_time 100 1000 19`, native, the binary of "What a
bot keeps", single-threaded beside a queued A/B, so rough; in milliseconds).
Past this gate the example plays as `HeuristicBot`, not by the graph:

| Cards | Decisions | Mean | p50 | p95 | p99 | Max |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| All | 820 | 143 | 8.52 | 737 | 1,807 | 3,531 |
| 19 or fewer | 645 | 182 | 27.1 | 870 | 1,990 | 3,531 |
| 14 | 79 | 28.0 | 14.0 | 126 | 185 | 185 |
| 15 | 90 | 66.6 | 45.6 | 233 | 324 | 324 |
| 16 | 28 | 140 | 76.0 | 503 | 945 | 945 |
| 17 | 152 | 428 | 281 | 1,548 | 2,007 | 2,255 |
| 18 | 61 | 524 | 370 | 1,308 | 3,531 | 3,531 |
| 19 | 5 | 1,438 | 1,232 | 3,132 | 3,132 | 3,132 |

The process peaked at 3.0 GB.  A gate of 20 is not a candidate: 10 rounds
of `expect_time 10 1000 20` averaged 642 ms over all 88 decisions, took 12.6
seconds at the slowest and peaked at 3.9 GB.

Read 2026-12-01 (`exact-time`, pueue alone, `expect_time 300 1000 20` at
the same binary plus the fix to the empty row, `nice -n19`, 1,947 seconds).
**A gate of 20 stays out, and 19 cards cost more than the five decisions
above showed.**  Every count up to 20 plays the exact DP here:

| Cards | Decisions | Mean | p50 | p95 | p99 | Max |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| All | 2,432 | 800 | 68.0 | 4,201 | 9,883 | 26,011 |
| 14 | 240 | 31.4 | 16.8 | 119 | 186 | 258 |
| 15 | 229 | 60.9 | 39.7 | 204 | 298 | 334 |
| 16 | 110 | 160 | 85.2 | 576 | 938 | 1,502 |
| 17 | 427 | 383 | 250 | 1,166 | 2,044 | 2,656 |
| 18 | 200 | 612 | 376 | 1,899 | 3,258 | 4,214 |
| 19 | 26 | 2,061 | 1,227 | 6,857 | 8,721 | 8,721 |
| 20 | 480 | 3,259 | 2,322 | 9,914 | 18,896 | 26,011 |

The process peaked at 5.9 GB resident, 8.0 GB of footprint, on the graphs
of 20 cards.  Up to 18 cards the rows agree with the run above; at 19 the
slowest move is 8.7 seconds, not 3.1, over 26 decisions.  A gate of 19
would then have a slowest move 6 times D's 1.4 seconds and above the 6.5
that stopped D2; that is weighed with the trial's peak and, if it runs, the
verdict.

No timing gate is set.  The mean inside the gate, 182 ms, is D's 186 ms of
14 cards; the slowest move, 3.5 seconds, is 2.5 times D's 1.4 and half of
the 6.5 that stopped D2.  Whether that is worth shipping is asked only if
the run is a win.

**The prize is small by the model's own count.**  The loss table of
`eval.md` batch 3 has what the graph that ships gives up against the exact
values: Σ N · R̂ over 15 to 19 cards, k = 2 to 17 and k = 1 at 18 and 19, is
0.034 points a round, and ρ = 0.132 / 0.271 makes that **+0.017 points a
deal**.  Batch 4 of `eval.md` came in at three quarters of its prediction.
The labels behind that table prune the discards at 18 cards or more
(`Loose`), which this candidate does not, so the 18 and 19 rows are not its
exact values.

Declaration:

- **Table:** four players at 10 胡, no 底.  Every other table keeps its
  gate of 14 whatever this reads: each was measured with it.
- **Candidate:** `EXPECT=new GATE_CARDS=19 SHALLOW=17`, the bot that ships
  with its gate at 19.
- **Control:** `BASELINE_EXPECT=new BASELINE_GATE=14 BASELINE_SHALLOW=17`,
  the bot that ships, from the commit that carries this declaration.  The
  other three seats are `HeuristicBot`.
- **`RESHUFFLE=8`,** as D.  The seed base is the clock when the run starts.
- **The deal count is fixed by a trial run, before the counted run starts.**
  The trial is 400 deals at seed base 1, not counted, through the queue
  like any run, under `/usr/bin/time -l`.  It reads the CPU seconds a deal,
  the share of deals that part, the standard error and the peak memory.
  The counted run then has the fewest deals, in whole tens of thousands,
  that bring the standard error to 0.007 by the trial's, so that +0.017 is
  2.4 standard errors.  That count is written here before the run is
  queued.
- **If that count is more than 72 hours of the machine, the run is not
  queued,** and that is written here instead: the experiment cannot answer
  at a cost worth paying.  For scale, D's 100,000 deals had a standard error
  of 0.014 with 27% parting, which would put 0.007 at 400,000 deals.
- **Memory.**  `ab/` runs one thread a core, and a graph at 18 or 19 cards
  can hold gigabytes.  If the trial's peak is more than 12 GB of this
  machine's 16, `ab/` first gets a cap on its threads, checked at zero
  deals that part, and the trial is run again under it.

How to read it: on a win, the timing above is weighed against the gain
before `gate` in `web/src/lib.rs` goes to 19; on insufficient data or a
loss the desktop stays at 14, and on a loss the deals that moved the most
are traced first.

Read 2026-12-01.  **The counted run is not queued: by the trial it needs
290,000 deals, some 80 hours of the machine, over the 72 declared.**  The
trial (`gate-19-trial`, control `c188481`, seed base 1, pueue alone with
every core, `nice -n19`) played its 400 deals in 405 seconds, 1.0 a deal,
and 2,899 CPU seconds, 7.2 a deal.  It parted on 145, 36% against D's 27%
(among them a mean of −0.522, a standard deviation of 16.07 within a deal
and 2.39 between), −0.189 ± 0.186 points a deal, 95% CI [−0.553, +0.175],
not counted.  A standard error of 0.007 then takes 400 × (0.186 /
0.007)² = 282,000 deals, so 290,000: 80 hours by the trial's wall clock,
and 58 even if all ten cores were busy throughout, which the trial
managed only at 7.2.  The peak was 6.1 GB resident, 6.9 GB of footprint,
under the 12 that would have capped `ab/`'s threads.  The desktop stays
at 14; the gate is not asked again unless the prize or the cost changes,
and with them the slowest move of 8.7 seconds at 19 cards (above).

### D4: the web's gate opened to 15 cards

Declared 2026-12-01, before any deal of it is played.

The web plays the exact DP with 10 concealed cards or fewer and the graph
one claim deep beyond.  C's wasm timing of 2026-12-01 puts a gate of 15 at
28.4 ms on average over every gated decision, about two frames, and 754 ms
at the slowest, under the 1.1 seconds the shallow graph already takes on
the web at 20 cards (`eval.md`, batch 4, timed before "What a bot keeps").
A gate of 16 would raise the slowest move to 1.3 seconds, so 15 is the
widest gate that leaves the web's slowest move where it is.

**The prize.**  By the loss table of `eval.md` batch 3, the graph one claim
deep gives up these points a decision against the exact values, which the
DP gives up none of:

| Cards | N | R̂ (D = 16, k = 1) | N · R̂ |
| ---: | ---: | ---: | ---: |
| 11 | 0.502 | 0.009 | 0.0045 |
| 12 | 0.460 | 0.062 | 0.0285 |
| 13 | 0.520 | 0.025 | 0.0130 |
| 14 | 0.902 | 0.022 | 0.0198 |
| 15 | 0.774 | 0.022 | 0.0170 |
| Sum | | | 0.0829 |

ρ = 0.132 / 0.271 makes that **+0.040 points a deal**.  The web's batch 4
came in at 0.56 of its prediction (+0.191 against +0.340), which would make
it +0.023.

Declaration:

- **Table:** four players at 10 胡, no 底.  Every other table keeps the
  web's gate of 10 whatever this reads; each is its own run, declared one
  at a time, only after a win here.
- **Candidate:** `EXPECT=new GATE_CARDS=15 SHALLOW=0`, the web's bot with
  its gate at 15.
- **Control:** `BASELINE_EXPECT=new BASELINE_GATE=10 BASELINE_SHALLOW=0`,
  the web's bot as it ships, from the commit that carries this
  declaration.  The other three seats are `HeuristicBot`.
- **`RESHUFFLE=8`.**  The seed base is the clock when the run starts.
- **The deal count is fixed by a trial run, before the counted run
  starts.**  The trial is 400 deals at seed base 1, not counted, through
  the queue like any run.  It reads the wall clock a deal, the share of
  deals that part and the standard error.  The counted run then has the
  fewest deals, in whole tens of thousands, that bring the standard error
  to 0.009 by the trial's, so that +0.023 is 2.5 standard errors.  That
  count is written here before the run is queued.
- **If that count is more than 72 hours of the machine, the run is not
  queued,** and that is written here instead.

How to read it: on a win, `bot` in `web/src/lib.rs` gates at 15 for this
table only, the shallow graph's slowest move in wasm is timed again first,
and the other tables are declared one at a time; on insufficient data or a
loss the web stays at 10, and on a loss the deals that moved the most are
traced first.

Trial read 2026-12-01: **the counted run is 200,000 deals.**  The trial
(`web-gate-15-trial`, control `787329a`, seed base 1, pueue alone with
every core, `nice -n19`) played its 400 deals in about 16 seconds, 0.04 a
deal.  It parted on 148, 37% (among them a mean of −0.220, a standard
deviation of 17.42 within a deal and 2.28 between deals), for −0.081 ±
0.199 points a deal.  A standard error of 0.009 by that takes
400 × (0.199 / 0.009)² ≈ 195,600 deals, so 200,000, some 2¼ hours of the
machine, under the 72 declared.

D4's result (`web-gate-15`, control `425cec5`, seed base 1796124988,
200,000 deals, pueue alone, `nice -n19`, 2½ hours): 69,313 deals part, 35%
(among them a mean of +0.407, a standard deviation of 17.36 within a deal
and 4.47 between deals), and seat 1 wins 25.65% against the control's
25.30%; candidate minus control is **+0.141 ± 0.010 points a deal, 95% CI
[+0.121, +0.161], a win**, six times the +0.023 predicted and 3.5 times
the +0.040 the loss table gives.  The other tables stay at 10 until each
is declared and run.

Read 2026-12-01 (`web-time-15`, `expect_time 300 1000 15 0` at `e52f2e0`
for `wasm32-wasip1` under node, pueue alone, `nice -n19`, 39 seconds): the
web's bot at a gate of 15, timed in wasm as D4's "How to read it" requires
before the gate ships, plays the exact DP at 15 cards or fewer and the graph
one claim deep past it, among three `HeuristicBot`s (times below in
milliseconds).  The declaration put a gate of 15 at 754 ms at the slowest,
"under the 1.1 seconds the shallow graph already takes on the web at 20
cards", timed before "What a bot keeps".  Re-timed, the shallow graph's
slowest move is 20 ms, not 1.1 s (the web at its gate of 10 had a slowest
move of 21 ms after "What a bot keeps": `expect_time 2000 1000 10 0`).  The
premise that 15 "leaves the web's slowest move where it is" no longer holds:
the slowest move rises from about 21 ms to 531 ms, and the mean over every
decision from 0.73 ms (the gate of 10) to 14.1 ms.  **The gate of 15 won,
+0.141, but raises the web's slowest move from about 0.02 s to 0.53 s; D4's
declaration did not say what to do then, so whether the web ships it is left
to the maintainer.**  Nothing changes in `web/src/lib.rs` until then.

| Cards | Decisions | Mean | p50 | p95 | p99 | Max |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| 15 or fewer | 1,227 | 26.6 | 6.73 | 111 | 243 | 531 |
| 14 | 287 | 43.6 | 28.1 | 150 | 196 | 459 |
| 15 | 224 | 73.1 | 48.2 | 240 | 417 | 531 |
| over 15 | 1,186 | 1.12 | 0.93 | 2.50 | 4.54 | 20.1 |
| 20 | 450 | 1.65 | 1.41 | 3.42 | 5.49 | 20.1 |

On 2026-12-01 the maintainer decided that if the web's gate goes to 15, the
desktop's goes from 14 to 15 at every table with no A/B of its own (predicted
+0.002, too small to measure), because the desktop, the slower UI, must not
gate below the web; its slowest move was to be timed first.  Read 2026-12-01:
pueue task `desktop-time-15` (`expect_time 300 1000 15 17` at `e52f2e0`,
native release, alone, `nice -n19`, 35 s) timed the desktop's bot (DP to 15
cards, a graph one claim deep to 17) among three `HeuristicBot`s.  Over every
decision: mean 12.4 ms, slowest 338 ms.  Inside the gate (1,205 decisions):
mean 21.2 ms, p99 217 ms, slowest 338 ms (at 15 cards; 15-card mean 60.3 ms);
past it, slowest 31 ms.  At its present gate of 14, the desktop took 7.06 ms
on average and 0.26 s at the slowest (`expect_time 300 1000 14 17`, after
"What a bot keeps").  A gate of 15 would thus raise its slowest move from
0.26 s to 0.34 s.  It waits on the web's decision, since it follows the web.

Shipped 2026-12-01 on the maintainer's call, the slower move accepted: the
web at 15 at this table only, and the desktop from 14 to 15 at every table.
The other web tables stay at 10, each its own run.

### D5: the web's gate opened to 16 cards

Declared 2026-12-02, before any deal of it is played.

D4 opened the web's gate from 10 to 15 cards at four players at 10 胡 and
won +0.141 ± 0.010 points a deal, 3.5 times the +0.040 the loss table gave.
So the loss table is pessimistic about what the exact DP takes back from the
graph one claim deep, and the next card count is asked.  Since then repeated
claim groups are shared in the graph (`bb73339`), which made the desktop's
slowest native move at a gate of 15 fall from 338 ms to 222 ms; it has not
been timed in wasm.  One card wider is 16, not 17: in C's wasm timing of
2026-12-01 (before the sharing) the slowest move at 17 cards was 6.75 seconds,
against 1.34 seconds at 16 and 0.75 at 15.

**The prize.**  By the loss table of `eval.md` batch 3, at 16 cards the
graph one claim deep gives up R̂ points a decision over N decisions a round:

| Cards | N | R̂ (D = 16, k = 1) | N · R̂ |
| ---: | ---: | ---: | ---: |
| 16 | 0.420 | 0.024 | 0.0101 |

ρ = 0.132 / 0.271 makes that **+0.005 points a deal**.  D4 came in at 3.5
times its loss-table figure, which would make it +0.017.  Decisions at 16
cards are the scarcest of 15 to 17, so the prize is small either way; the
count below is sized for +0.017.

Declaration:

- **Table:** four players at 10 胡, no 底, no 點花: the only table where the
  web's gate is 15.  Every other table keeps its gate whatever this reads.
- **Candidate:** `EXPECT=new GATE_CARDS=16 SHALLOW=0`, the web's bot with
  its gate at 16.
- **Control:** `BASELINE_EXPECT=new BASELINE_GATE=15 BASELINE_SHALLOW=0`,
  the web's bot as it ships at this table, from the commit that carries this
  declaration.  The other three seats are `HeuristicBot`.
- **Score:** the plain score of the deal.  J's score with g is not used
  here; `NEXT_DEAL` and `DEAL` stay unset.
- **`RESHUFFLE=8`.**  The seed base is the clock when the run starts.
- **Deal count:** fixed by a trial run before the counted run starts: 400
  deals at seed base 1, not counted, through the queue (`web-gate-16-trial`).
  It reads the wall clock a deal, the share of deals that part and the
  standard error.  The counted run has the fewest deals, in whole tens of
  thousands, that bring the standard error to 0.007 by the trial's, so that
  +0.017 is 2.4 standard errors.  That count is written here before the run
  is queued.  If that count is more than 72 hours of the machine, the run is
  not queued, and that is written here instead.
- **Timing:** the web's bot at a gate of 16 is timed in wasm at this commit
  (`web-time-16`: `expect_time 300 1000 16 0` for `wasm32-wasip1` under
  node, alone in the queue) and its table written here.  It gates nothing in
  the run.

How to read it: on a win, nothing ships by itself.  The win and the slowest
move in wasm are put to the maintainer, as D4's were, and `bot` in
`web/src/lib.rs` goes to 16 at this table only on that call.  The desktop
must not gate below the web, so it would follow from 15 to 16 at every table
on the same call, its slowest move timed first.  On insufficient data or a
loss the web stays at 15; on a loss the deals that moved the most are traced
first.

Trial read 2026-12-02: **the counted run is 140,000 deals.**  The trial
(`web-gate-16-trial`, control `88f09fa`, seed base 1, pueue alone with
every core, `nice -n19`) played its 400 deals in about 29 seconds, 0.07 a
deal.  It parted on 22, 5.5% (among them a mean of −1.051, a standard
deviation of 18.50 within a deal and 8.89 between deals), for −0.058 ±
0.127 points a deal.  A standard error of 0.007 by that takes
400 × (0.127 / 0.007)² ≈ 131,700 deals, so 140,000, some 3 hours of the
machine, under the 72 declared.  Twenty-two deals make that standard error
a rough one; the count stands as declared.

Read 2026-12-02 (`web-time-16`, `expect_time 300 1000 16 0` at `4b12eeb`
for `wasm32-wasip1` under node, pueue alone, `nice -n19`, 42 seconds): the
web's bot at a gate of 16, which plays the exact DP at 16 cards or fewer and
the graph one claim deep past it, among three `HeuristicBot`s (times in
milliseconds).  Over every decision the mean is 15.4 ms and the slowest
783 ms, at 16 cards; the gate of 15 as it ships had a slowest move of
531 ms before repeated claim groups were shared (`web-time-15`, D4), and
the 15-card row here, after the sharing, tops out at 321 ms.  **A gate of
16 would make the web's slowest move about 0.78 s.**

| Cards | Decisions | Mean | p50 | p95 | p99 | Max |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 or fewer | 1,333 | 27.0 | 6.46 | 116 | 287 | 783 |
| 14 | 289 | 28.7 | 19.5 | 94.5 | 129 | 279 |
| 15 | 224 | 48.0 | 33.1 | 145 | 245 | 321 |
| 16 | 110 | 131 | 80.7 | 485 | 764 | 783 |
| over 16 | 1,076 | 1.16 | 0.96 | 2.54 | 4.50 | 19.9 |
| 20 | 450 | 1.63 | 1.39 | 3.44 | 5.23 | 19.9 |

D5's result (`web-gate-16`, control `4b12eeb`, seed base 1796147027, 140,000
deals, `RESHUFFLE=8`, pueue alone, `nice -n19`, 2¼ hours): 8,565 deals part,
6.1% (among them a mean of +0.292, a standard deviation of 18.60 within a deal
and 4.17 between deals), and seat 1 wins 25.67% against the control's 25.63%;
candidate minus control is **+0.018 ± 0.005 points a deal, 95% CI [+0.008,
+0.028], a win**, against the +0.017 the run was sized for and 3.6 times
the +0.005 the loss table gives (D4 came in at 3.5 times its loss-table
figure).  As declared, nothing ships by itself.  **Whether the web goes to
16 at this table, at a slowest move of about 0.78 s in wasm, is left to the
maintainer; nothing changes in `web/src/lib.rs` until then.**  The desktop's
slowest move at a gate of 16 has not been timed yet; it would be timed
before the desktop follows.

Decided 2026-12-02 on the maintainer's call: **the web stays at a gate of 15
at this table (four players at 10 胡); D5's win of +0.018 ± 0.005 points a
deal is not shipped on the web.**  The page in `web/` is also the mobile
client: the 0.78 s slowest move was timed under node on an Apple M4, and the
hint runs synchronously on the page's main thread, so on a phone it is a
frozen page for several times as long; no phone has been timed.  Lowering the
web to 14 was considered and declined: the slowest 14-card move in the table
above is 279 ms against 321 ms at 15 cards, so it would shorten the worst move
by about 13% and give up the 15-card part of D4's win.  From here on,
experiments with a gate of 16 cards or more are for the desktop (`tauri/`,
native code), which no longer follows the web to 16; a wider desktop gate is
its own declared A/B with the desktop's bot (DP to the gate, a graph one claim
deep to 17 cards), since D5 measured the web's bot.  The rule that the desktop
must not gate below the web still holds, and a desktop gate of 16 or more
satisfies it.  The desktop's timing at a gate of 16 (`desktop-time-16`) is
still queued and will be read below when it finishes.

Read 2026-12-02: pueue task `desktop-time-16` (`expect_time 300 1000 16 17` at
`a454347`, native release, alone in the queue, `nice -n19`, 36 s) timed the
desktop's bot with its gate at 16 (the DP at 16 cards or fewer, past it the
graph, two claims deep to 17 cards) among three `HeuristicBot`s.  Over every
decision (2,444): mean 12.2 ms, slowest 833 ms.  At the gate of 15 as it ships
the same figures are 9.01 ms and 222 ms (`dedup-time` at `bb73339`).  Inside
the gate (1,325 decisions): mean 19.8 ms, p99 195 ms.  The 16-card row: 112
decisions, mean 78.6 ms, p99 464 ms, slowest 833 ms.  The 15-card row of the
same run: mean 40.2 ms, slowest 219 ms.  So a decision at 16 cards costs about
twice one at 15 on average, and the desktop's slowest move would rise from
0.22 s to 0.83 s, 3.75 times.

Decided 2026-12-02 on the maintainer's call: **every client stays at a gate of
15, both the web and the desktop, and no experiment with a gate of 16 cards or
more is declared for either client.**  This replaces the paragraph above that
left such gates to the desktop.  The reasons: the step from 15 to 16 about
doubles the cost, which is not tolerable, and it buys less than the step from
14 to 15 did.  On the second point, the loss table in the prize sections of D4
and D5 above gives N · R̂ of 0.0101 points a round at 16 cards against 0.0170
at 15; D5's measured +0.018 points a deal is the web's bot, and the desktop's
bot at 16 was never run through an A/B.  Unchanged: the other web tables stay
at a gate of 10, each its own run.

### J: the next deal

Declared 2026-12-01, before any deal of it is played.

The winner of a round deals the next, and an exhausted pile or a 相公
leaves the dealer where it is (`Game::settle`).  `research/dealer.md`
measured what that is worth: a seat's place after the dealer is a Markov
chain, and from four `HeuristicBot`s over 400,000 rounds (`probe-dealer`,
seed 1807000000) its differential value g by place (0 = the dealer) and
L, the mean of g over the other seats' wins weighted by how often each
place wins, are:

| Place j | g(j) | L(j) |
| ---: | ---: | ---: |
| 0 | +3.423 | −1.218 |
| 1 | +0.316 | −0.960 |
| 2 | −1.493 | −1.104 |
| 3 | −2.246 | −1.281 |

The desktop's bots gave the same within error.

**The change.**  The DP now scores a round alone: a win pays the 胡 times
the seats that pay, another seat's win `Outlook::loss`, a 相公 the foul,
an exhausted pile 0.  At the seat's place j in this round, it instead
pays a win g(0) more, another seat's win L(j) more, an exhausted pile
g(j) in place of 0 and a 相公 g(j) more.  Inside the gate only: past it
the shallow graph's leaves are read from `Eval` tables learnt without g,
so the shallow graph is left alone.  The four g and four L are constants
written into the code, measured at this table only.

**The A/B's score.**  `ab/` scores each deal through a fresh
`Game::settle` and sees no next deal, so a bot that gives up points this
round for the deal would read as a loss by construction.  Under the
declared score, each arm's seat 1 is scored the deal's points plus g of
its place in the next deal minus g of its place in this one (the same in
both arms, so it changes no difference).  The plain score is printed
beside it for the same deals; the verdict is on the score with g.
Changing the A/B's score was the maintainer's call, made 2026-12-01.

**The prize.**  No prediction.  The loss table of `eval.md` has no column
for g, and g is under a tenth of what a win pays (about 36 points at
12 胡 from three seats); the trial's mean is not a prediction either.

Declaration:

- **Table:** four players at 10 胡, no 底, no 點花, the table g was
  measured at.  No other table until a win here and its own g.
- **Candidate:** the web's bot as it ships at this table
  (`EXPECT=new GATE_CARDS=15 SHALLOW=0`), paying g inside its gate.
- **Control:** the same bot from `main` HEAD when the run is queued,
  which pays no g
  (`BASELINE_EXPECT=new BASELINE_GATE=15 BASELINE_SHALLOW=0`).  The other
  three seats are `HeuristicBot`.
- **Score:** the deal plus g of the next place, as above, in both arms.
- **`RESHUFFLE=8`.**  The seed base is the clock when the run starts.
- **The deal count is fixed by a trial:** 400 deals at seed base 1, not
  counted, through the queue.  The counted run has the fewest deals, in
  whole tens of thousands, that bring the standard error to 0.010 by the
  trial's; that count is written here before the run is queued.
- **If that count is more than 72 hours of the machine, the run is not
  queued,** and that is written here instead.

How to read it: on a win, `ExpectBot` pays g at this table on the web and
the desktop, and whether the page needs a "last game" setting, which
would set g to 0 for a round with none after it, is asked then; on
insufficient data or a loss the bots stay as they are, and on a loss the
deals that moved the most are traced first.

Trial read 2026-12-02: **the counted run is 100,000 deals.**  The trial
(`j-trial`, candidate `88f09fa`, control `e38f1c5`, seed base 1, pueue
alone with every core, `nice -n19`) played its 400 deals in about 17
seconds, 0.04 a deal.  It parted on 45, 11% (among them a mean of −0.902
with g, a standard deviation of 20.68 within a deal and 5.37 between
deals); seat 1 won 22.47% against the control's 22.75%.  With g it read
−0.101 ± 0.151 points a deal, the plain score −0.093 ± 0.140.  A standard
error of 0.010 by that takes 400 × (0.151 / 0.010)² ≈ 91,200 deals, so
100,000, some 1¼ hours of the machine, under the 72 declared.  The control
stays `e38f1c5`, the code without g, as in the trial.

J's result (`j-next-deal`, candidate `88f09fa`, control `e38f1c5`, seed base
1796143229, 100,000 deals, `RESHUFFLE=8`, pueue alone, `nice -n19`,
63 minutes): 10,104 deals part, 10% (among them a mean of −0.088 with g, a
standard deviation of 18.46 within a deal and 5.30 between deals), and seat 1
wins 25.72% against the control's 25.73%; candidate minus control on the
score with g is **−0.009 ± 0.008 points a deal, 95% CI [−0.025, +0.008],
insufficient data**, with the plain score at −0.008 ± 0.008 points a deal and
the standard error at 0.008, under the 0.010 the run was sized for.  As
declared, the bots stay as they are: no bot on the web or the desktop pays g,
and `ExpectBot::dealing` stays in the crate, off by default and used by no
bot that ships.  The "last game" setting is not asked, and no other table is
declared for J.

### E: the chance to win and the expected 胡

Holding the play A chose fixed, sweep once more with the payoff changed to 1
for a win, and the chance to win comes out; change it to the 胡, and the
expected 胡.  This changes no play and only gives the hint two more numbers,
but it needs batch 2's calibration first: showing a probability that is off
is worse than showing none.  It is also the first thing in the book that can
be drawn as a chart: how a hand's value changes with the cards left.

### F: the uses left for the ceiling

The two items of batch 4 of `hu-ceiling.md` not yet done, "do not discard
the card that drops the ceiling below the threshold" and `dead`, are both
special cases of the DP inside the gate: such a child is just D.  Once A is
a win, these two need doing only past the gate, each on its own.

### G: opponent inference

In the model the other seats appear only in p(c), h and e.  Once route 1
infers whether the cards I want are still there, it plugs in by replacing
the uniform p(c) with the inferred one; the other seats' progress plugs into
h.  The core need not change, and `Outlook` gains a few fields.

### H: Monte Carlo

Two ways to plug in, both still only ideas: the playout policy changes from
`HeuristicBot` to `ExpectBot`; or a playout stops once it reaches 10
concealed cards or fewer and takes the DP's value as its result.  The former
makes each playout tens of times dearer; the latter is cheap.

### I: labels

Route 4 needs a great many labels of how many points a position is worth.
Inside the gate the DP's values have no sampling noise and can label short
hands; a hand of 20 cards still needs Monte Carlo.

Added 2026-11-19.  The graph of a long hand is unaffordable online but can
be built offline (1.6 seconds at 17 cards, 5 seconds at 20 with the discards
pruned), so the labels of long hands can come from the DP too.  The design
that trains an eval of microseconds on them and expands only a layer or two
past the gate is in [`eval.md`](eval.md).

### Adding an application

Add a row to the table above and then a section that says four things: which
output of the core it uses, whether it changes play, the condition to start,
and how to measure it.  When the core has to give another kind of output,
first see whether it can be written as another payoff (`Payoff`); if so the
core need not change.

## What a bot keeps

Added 2026-11-30.  A `Graph` is still built afresh for each decision, but
most of the work of building one, and of `HeuristicBot`'s grades, either does
not depend on `live` or depends on it a block at a time.  Cards meld only
within nine blocks, each colour's 將士象 and 車馬炮 and the soldiers, so:

- **Layouts.**  A hand's layout is its blocks' layouts side by side, and a
  block holds one of 125 sets of cards (the soldiers 625).  `HeuristicBot`
  keeps, for each, its two layouts, its surplus and the 胡 it wins with on
  each of its cards; an `ExpectBot`'s graphs keep its exact 胡, its wins and
  the claims of each card.  A table has 1,625 slots, each filled once.
- **The ceiling.**  `reach` lays the nine blocks side by side.  A block's
  table follows from its cards held and live.  Equal tables are kept once,
  and so is the table of each two laid side by side, so a hand that differs
  from an earlier one in one block reuses the rest.  The memo is flushed at
  65,536 tables; 100 rounds leave some 4,000.

Nothing kept depends on the round or the seat, so a bot sits through a game
(`web/` and `tauri/` keep theirs from round to round, and `ab/` one control
`HeuristicBot` a thread) and plays as one that has just sat down:
`a_bot_that_stays_plays_as_a_new_one`.  The memos' maps hash with a multiply
a word (`ceiling::Mix`) and are only ever looked up, so their order shows
nowhere.

Timing, release builds on one machine, before (`d2aeff1`) and after:

| | Before | After |
| --- | ---: | ---: |
| Desktop's bot, native: `expect_time 300 1000 14 17`, ms a decision | 62.1 | 7.06 |
| p95 | 230 | 27.0 |
| slowest | 1,400 | 260 |
| at 14 cards, the gate | 180 | 32.8 |
| Web's bot, wasm under V8: `expect_time 2000 1000 10 0`, ms a decision | 18.0 | 0.73 |
| p95 | 54.6 | 2.00 |
| slowest | 1,100 | 21 |
| `HeuristicBot` self-play: `arena 3000 0 77`, CPU seconds | 213.7 | 10.2 |
| Desktop's bot self-play: `BOT=desktop arena 40`, CPU seconds | 127.3 | 11.8 |

The first two "before" columns are `eval.md`'s of 2026-11-19; the same day
as "after" 100 and 500 of their rounds came to 67.2 and 17.7 ms.  The two
self-play runs print the same games before and after, to the byte.  What it
costs is memory: a desktop bot among three `HeuristicBot`s holds some 40 MB
live between them after 3,000 decisions, and the web's five bots peak at
77 MB over 1,000 rounds where they took 16.

Read 2026-12-01.  **Play is as it was: no deal parts in any of the fifteen
runs** (`memo-zero`, `target/memo/zero.sh`, declared 2026-11-30 before its
data), the tree with the memos against `d2aeff1`, `RESHUFFLE=8`, clock
seed bases.  The web's and the desktop's bots are `EXPECT=new` on both
sides at their gates and depths.

| Bot | Table | Deals | Seed base | Part |
| --- | --- | ---: | ---: | ---: |
| `HeuristicBot` | Four, 10 胡 | 20,000 | 1796043587 | 0 |
| `HeuristicBot` | Three, 10 胡 | 5,000 | 1796043809 | 0 |
| `HeuristicBot` | Two, 10 胡 | 5,000 | 1796043856 | 0 |
| `HeuristicBot` | Four, 8 胡 | 5,000 | 1796043893 | 0 |
| Web's `ExpectBot` | Four, 10 胡 | 2,000 | 1796043944 | 0 |
| Web's `ExpectBot` | Three, 10 胡 | 2,000 | 1796044013 | 0 |
| Web's `ExpectBot` | Two, 10 胡 | 2,000 | 1796044086 | 0 |
| Web's `ExpectBot` | Four, 8 胡 | 2,000 | 1796044161 | 0 |
| Web's `ExpectBot` | Two, 8 胡 | 2,000 | 1796044234 | 0 |
| Web's `ExpectBot` | Four, 10 胡, 底 1 | 2,000 | 1796044308 | 0 |
| Web's `ExpectBot` | Two, 10 胡, 底 1 | 2,000 | 1796044379 | 0 |
| Desktop's `ExpectBot` | Four, 10 胡 | 500 | 1796044458 | 0 |
| Desktop's `ExpectBot` | Four, 10 胡, 底 1 | 500 | 1796044536 | 0 |
| Desktop's `ExpectBot` | Two, 8 胡 | 500 | 1796044615 | 0 |
| `MonteCarloBot` (`RESHUFFLE=0 SAMPLES=16 GATE_CARDS=10`) | Four, 10 胡 | 300 | 1796044709 | 0 differ |

The fifteen took 19 minutes, the control still without the memos.

## Non-goals

- **Hands of 20 cards.**  7 × 10⁵ nodes and 22 seconds, measured.  Past the
  gate it is `HeuristicBot`.
- **Putting `live` or the turn order in the state.**  Not in the first
  version; only once calibration or an A/B shows it is the bottleneck.
- **Reusing a `Graph` across decisions.**  See above.  What does not hang
  on `live` as a whole is kept: "What a bot keeps".
- **A multiplayer game tree.**  This is the single-player expectation; the
  other seats are four constants.

## Open questions

- ~~Is the sweep really cheaper than the build?~~  Yes, more than ten times
  (batch 1).
- ~~Are four constants enough?  Which one does the calibration's bias fall
  on?~~  The predictions are high throughout, and h × 1.5 takes up most of
  it (batch 2).  Why h measures low, or which approximation it is making up
  for, is not yet known; h split by the fewest concealed cards another seat
  holds is the first thing to try.
- ~~Does `ExpectBot` use the measured h, or h × 1.5?~~  Both win, and they
  differ within the error; h × 1.5 is used (batch 3).
- ~~Are no sampling noise and optimal play from then on worth more than
  Monte Carlo's +0.070?~~  As large: +0.076 ± 0.008 against +0.070 ± 0.026,
  the intervals overlap, and neither can be called the stronger; the
  single-player assumption did not eat it up (batch 3).  The two head to
  head was to follow a win of application B, which lost, so it is not run.
- At how many cards should the gate open?  (Application D)
- How far off is taking the other seats' discards as uniform?  This is the
  first problem for opponent inference.  (Application G)
