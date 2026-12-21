# The eval beyond the gate: a shallow DP with values at the leaves: design

Written 2026-11-19, base `b22f1f0`.  This document takes over application I
of `doc/expectation.md` (labels for long hands) and route 4 of
`doc/stronger-bot.md` (distilling into a fast model), with the teacher changed
from Monte Carlo to the single-player dynamic programming.  No code is written
yet; the costs below are estimates except where marked "measured".

## The questions to answer

`ExpectBot`'s gate is 14 cards on the desktop and 10 on the web.  The 14-card
gate lets through only 39% of the decisions (measured, `expectation.md`
application D); 15 to 17 cards are 31% and 18 or more 29%, and that 60% is
played as `HeuristicBot`.  The exact graph is too dear there: 1.6 seconds at
17 cards, 22 seconds at 20 (measured, `research/dp-nodes.md`).

The proposal has the shape of a chess engine: the graph is expanded only one
or two levels, and a leaf's value comes from an eval that takes about a
microsecond.  The eval's unit is points, and what it learns is the value of
the exact DP.

1. How many points do `HeuristicBot`'s choices at 15 to 20 cards give up by
   the exact values?  This is the upper bound on the prize.
2. How accurately can the eval learn the exact values?
3. With one or two levels added, how far is the choice from the exact one,
   and how many milliseconds does a decision take?
4. Does it beat the `ExpectBot` that plays as `HeuristicBot` beyond the gate?

## Progress

Each batch is about one session.  Update this table when a batch is done.

| Batch | Output | Changes play | Gate | Status |
| --- | --- | --- | --- | --- |
| 0 | This document | No | None | Done |
| 1 | The prize: how many points `HeuristicBot` gives up by the exact values at each card count; the calibration of long hands | No | A predicted gain at 15 to 20 cards of 0.05 points a deal or more | Done: +0.35 ± 0.07; the win rate of long hands is underestimated by 24% |
| 2 | The framework: a depth limit on the graph, the leaves' curves, a census by depth, the sensitivity to leaf error | No, to be measured at zero deals that part | Depth 1 within 100 milliseconds on average at 20 cards | Done: 29 milliseconds; web k = 1, desktop k = 2 up to 17 cards; k = 1 tolerates σ 2, bias ±1, λ 0.5 |
| 3 | Labels, pattern tables, the offline loss table | No | A predicted gain on new rounds of 0.05 points a deal or more, with the bias inside the range batch 2 sets | Done: D = 16, web +0.34 ± 0.06, desktop +0.27 ± 0.06; k = 1 bias −0.03, slope 0.97, residual 0.65 |
| 4 | The shallow graph beyond the gate, one A/B each for the web and the desktop | Candidate | Commit only on a win | Done: web +0.19 ± 0.05, desktop +0.20 ± 0.05, both wins |
| 5 | Applications, see the table below | Each its own | One win in batch 4 | May start; A is done with batch 4, D for two players (web +0.45 ± 0.04, desktop +0.15 ± 0.04, both wins) |
| | Tables of two and three: fall back to `HeuristicBot` when the cards swept exceed the length of the table | Yes | Commit only on a win | Done: zero deals part at a table of four; +10.4 to +11.3 at tables of two and three, all wins |

0.05 points a deal is the lower edge of the improvements this repo can
measure: batch 3 of `hu-ceiling.md` is +0.053, and the standard error of a
reshuffled A/B of 100,000 deals is about 0.014.

## Shape

### The shallow graph

The recursion is that of `expectation.md`, unchanged.  The roots are every
hand the decision at hand can leave (discarding a card, or claiming and then
discarding one).  A node k claims from a root is not expanded and is a
**leaf**: when the sweep reaches step t, its value is read from the eval's
curve V̂(hand, exposed 胡, t).

- **k = 0** is a pure eval bot: the hand each choice leaves is valued
  directly, at a cost of the same order as `HeuristicBot`'s.
- **k = 1, 2** look one or two claims further.
- **The ceiling pruning stays.**  A hand that cannot reach the threshold is
  still merged into the "will not win" node, whose value is exact, so the
  eval need not learn dead hands.
- **Nothing changes inside the gate.**  With the hand inside the gate the
  full graph is built as before.

The costs follow from the edge counts of `dp-nodes.md` (at 20 cards about 83
edges a node and 31 microseconds a node, at 17 cards about 60 edges):

| k | Leaves (an estimate) | A decision (an estimate) | Where it is affordable |
| ---: | ---: | --- | --- |
| 0 | 10 to 60, the roots themselves | within 0.1 milliseconds | the web, playouts |
| 1 | 10² to 10³ | a few milliseconds | the web |
| 2 | 10⁴ to 10⁵ | 0.1 to 0.5 seconds | the desktop |

The same kind of estimate for route 3 was two to three orders of magnitude
low, so batch 2 takes a census first.

### Three differences from a chess engine

- **A level is a claim, not a card.**  A pass stays in the same node with t
  one less.  So a leaf needs a whole curve over t, t at most 45 (a table of
  four starts with 25 draws; the cards of each segment of
  `Outlook::default()` added up).
- **It is an expectation, not minimax.**  The other seats are still
  `Outlook`'s four constants.
- **The eval's bias does not cancel.**  In chess every line runs to a leaf,
  so an eval that is high across the board changes no choice.  Here a path
  that has not used up its k claims runs to the exhausted round and takes an
  exact 0; one that has takes the eval.  If the eval is b points high, the
  bot claims b points' worth more.  The fitted weights of
  `research/fitted-weights.md` lost exactly between eating and not eating.
  So the eval's absolute value must be calibrated, and at every t.

### The eval: pattern tables of the blocks

Cards form melds only within nine blocks (`blocks` in `src/ceiling.rs`): a
將士象 block and a 車馬炮 block for each of the four colours, and one block
of soldiers.  A block's **pattern** is, for each kind of card, (how many in
hand, how many in `live`); the two sum to at most 4, so 15 values per kind
of card.  Symmetric patterns are merged into one:

| Block | How many | Symmetry | Patterns |
| --- | ---: | --- | ---: |
| 車馬炮 | 4, sharing one table | the three kinds of card interchange | 680 |
| 將士象 | 4, sharing one table | 士 and 象 interchange | 1,800 |
| Soldiers | 1 | the four colours interchange | 3,060 |

The model has the shape of NNUE, and is much smaller:

- **One D-dimensional vector per pattern**, 5,540 in all.  The exposed 胡
  (one per 胡) and the total count of `live` (one per 8 cards) have a vector
  each as well.
- **The accumulator** a is the sum of the nine blocks' vectors and these two
  global vectors.
- **The output** is V̂(t) = w(t) · relu(a) + b(t), one set for each t from 1
  to 45; V̂(0) is fixed at 0, as in the recursion.

"Counting melds, 搭子 and lone cards" is a special case of it: D = 1, with
each pattern's number filled in by hand.  Here the data fill them in, and D
is swept from 1 to 16.  Nine table lookups and 45 inner products come to
about a microsecond a leaf (an estimate); the D = 16 table is 355 KB, about
90 KB quantised to 8 bits.

The symmetry is a property of the game, not an assumption of the model: the
four colours score alike, and 士 and 象, or 車, 馬 and 炮, have the same
standing in their melds.  Batch 3 verifies it with the exact DP: interchange
the colours or the kinds of card of the hand and `live` as in the table
above, and the roots' values do not change.

Whatever the eval cannot see is fixed at training: `Rules` (10 胡) and
`Outlook` (h × 1.5).  Change either and the tables must be retrained.  Two
players have tables of their own at 10 and at 8 胡 ("Tables for two and
three players").  Four players' 8 胡 has none yet and uses the 10-胡 tables
beyond the gate; measured, and it cannot be told better from worse ("8 胡:
the 10-胡 tables beyond the gate").

### Labels

One sweep of an exact graph makes the value of every node at every t a
label, with no sampling noise.  Route 2 fitted the score of a round, whose
standard deviation is 30 (`fitted-weights.md`).

- **Sample from the distribution the eval is actually asked about.**  A leaf
  is a hand one or two levels below a real decision point, so each graph
  gives only the nodes within three levels of a root, not the deep short
  hands that make up most of the graph.
- **The graphs of long hands are built offline.**  At 17 cards or fewer
  nothing is pruned; at 18 cards or more the graph uses `Discards::Loose`
  inside (about 5 seconds at 20 cards, measured) and the roots are not
  pruned.  At 13 cards or fewer `Loose` makes 3% of the decisions choose
  wrongly and costs 0.010 points a decision (measured); its cost at 18 cards
  or more has not been measured.
- **The labels do not go into the repo.**  What goes in is the example that
  makes them, the seed and the trained tables.

## Batch 1: the prize

No new core is written; the existing `ExpectBot` is used.  Seat 1 plays as
the desktop's present bot (a 14-card gate) and the other three seats are
`HeuristicBot`, the same table as the A/B's.  For each of seat 1's decisions,
the value of every choice is also computed from the graph of "Labels" above,
and these are recorded:

- **R(n):** how many points `HeuristicBot`'s first choice gives up against
  the best choice, averaged by the number n of concealed cards after the
  decision.  Claims and discards both count.
- **N(n):** how many decisions of n cards a round has.
- **Calibration:** the same graph is swept once more with `Payoff::Win`, and
  the predicted win rate is set, by card count, against whether this seat
  actually won.  The calibration of `research/outlook.md` only goes to 10
  cards.

The exchange rate comes from application D: opening the gate from 10 cards
to 14 is +0.132 points a deal, and the matching quantity in the model is
Σ N(n) · R(n), n from 11 to 14.  The ratio of the two is ρ.

**Predicted gain = ρ · Σ N(n) · R(n), n from 15 to 20.**

Gate: a predicted gain of 0.05 points a deal or more.  Short of that it
stops here, is written up in `research/`, and the bot is not changed.  The
calibration is only reported: if the predicted win rate is off by far more
at 15 cards or more than at 10 or fewer, go back to `expectation.md` and fix
the model first, and do not go on.

The round count and the seed are fixed before the run.  A few rounds are
tried for time and memory before the count is fixed: the 20-card graph
unpruned has 1.2 × 10⁸ edges (measured), which is why `Loose` is used at 18
cards or more, and the thread count depends on memory too.

Batch 1's declaration (2026-11-19, written before the run, base `9794936`):
`examples/regret.rs`, `regret 1000 1795400000`, 1,000 rounds, seed base
1795400000, clear of the seed ranges `ab/` and `expectation.md` have used.
Cards are counted the way the gate counts them: those in hand when answering
an offer, and those left after the discard when discarding.

The round count is set by a trial run: 100 rounds (seed base 1, not counted)
took 8 minutes on 10 threads, 35 CPU seconds a round and 2.6 GB at most; the
predicted gain at 15 to 20 cards was 0.23 ± 0.10.  The floor of the standard
error is application D's 0.014 / 0.132 = 11%; at 1,000 rounds the relative
errors of the two Σ N · R fall to 11% and 6%, and more rounds would save
little; about 80 minutes.

### Batch 1 results

`regret 1000 1795400000`: 7,944 decisions, 4,469 seconds (10 threads).  R is
the points given up per decision, N the decisions per round, and "Off" the
share where `HeuristicBot`'s first choice is not the best:

| Cards | Decisions | N | R | Off | Max | N · R | Predicted win | Actual win | 95% CI |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| 20 | 1,623 | 1.623 | 0.203 | 21.7% | 5.06 | 0.330 | 0.156 | 0.226 | [0.206, 0.246] |
| 19 | 147 | 0.147 | 0.231 | 21.1% | 6.37 | 0.034 | 0.143 | 0.177 | [0.124, 0.247] |
| 18 | 588 | 0.588 | 0.191 | 22.1% | 8.61 | 0.112 | 0.187 | 0.248 | [0.215, 0.285] |
| 17 | 1,464 | 1.464 | 0.137 | 20.1% | 10.29 | 0.201 | 0.161 | 0.223 | [0.203, 0.245] |
| 16 | 423 | 0.423 | 0.056 | 10.4% | 1.93 | 0.024 | 0.211 | 0.243 | [0.205, 0.287] |
| 15 | 655 | 0.655 | 0.112 | 15.7% | 9.35 | 0.073 | 0.205 | 0.221 | [0.191, 0.255] |
| 14 | 861 | 0.861 | 0.088 | 14.2% | 5.99 | 0.076 | 0.202 | 0.229 | [0.202, 0.258] |
| 13 | 407 | 0.407 | 0.110 | 12.3% | 5.81 | 0.045 | 0.263 | 0.258 | [0.218, 0.303] |
| 12 | 485 | 0.485 | 0.244 | 12.2% | 15.33 | 0.119 | 0.249 | 0.243 | [0.207, 0.283] |
| 11 | 436 | 0.436 | 0.125 | 11.7% | 7.00 | 0.055 | 0.248 | 0.243 | [0.205, 0.286] |
| 10 or fewer | 855 | 0.855 | 0.124 | 7.9% | 17.74 | 0.106 | 0.312 | 0.282 | |

By band; the standard errors are per round, and the error of the predicted
gain includes application D's 0.014 and the covariance of the two sums:

| Cards | Σ N · R | Standard error | Predicted gain | Standard error |
| --- | ---: | ---: | ---: | ---: |
| 11 to 14 | 0.293 | 0.043 | 0.132 (application D) | 0.014 |
| 15 to 20 | 0.773 | 0.047 | **0.348** | 0.067 |
| 15 to 17 | 0.298 | 0.026 | 0.134 | 0.027 |
| 18 to 20 | 0.476 | 0.037 | 0.214 | 0.043 |
| 10 or fewer | 0.106 | 0.031 | 0.048 | 0.016 |

- **The gate is passed:** 15 to 20 cards predict +0.35 ± 0.07 points a
  round, against a gate of 0.05.  15 to 17 cards alone are as large as
  application D; 18 to 20 cards are more, because 20-card decisions are the
  most numerous and `HeuristicBot` is not the best there one time in five.
- **The exchange rate checks out once.**  The same ρ gives +0.048 ± 0.016
  for 10 cards or fewer, and what was actually measured is `ExpectBot`
  against `HeuristicBot` at +0.076 ± 0.008 (`expectation.md` batch 3), 1.6
  standard errors apart.  The direction is an underestimate, so 0.35 is on
  the conservative side.
- **R has a heavy tail.**  Each row's maximum is 30 to 100 times its mean,
  and most of Σ N · R comes from a few large mistakes; the standard error of
  N · R is computed per round and already includes this.

Calibration, merged by band:

| Cards | Decisions | Predicted win | Actual win | Predicted / actual |
| --- | ---: | ---: | ---: | ---: |
| 10 or fewer | 855 | 0.312 | 0.282 | 1.11 |
| 11 to 14 | 2,189 | 0.233 | 0.240 | 0.97 |
| 15 to 17 | 2,542 | 0.181 | 0.226 | 0.80 |
| 18 to 20 | 2,358 | 0.163 | 0.228 | 0.71 |

- **The bias of long hands runs the other way: an underestimate.**  10 cards
  or fewer are overestimated by 11% and 15 or more underestimated by 24%,
  about twice the size and the opposite direction, which is not "off by far
  more", so the work goes on as declared; but this is a systematic bias, not
  noise.
- **18 cards or more are underestimated further** (0.71 against 0.80), and
  the graphs at 18 cards or more have their discards pruned: `Loose` makes
  the DP assume it will play worse later.  h × 1.5 was tuned on positions of
  10 cards or fewer, and applied to the 46 cards of a whole round it may
  fine too heavily; that is the other candidate.  Neither has been measured.
- Decisions of the same round are correlated, so the intervals are too
  narrow.
- What it means for the eval: the eval learns the DP's value, and learns
  this bias with it.  The leaves and the exact 0 of an exhausted round are
  in the same model, so what moves the claims is the eval's bias against the
  DP (batch 2's sensitivity), not the DP's against reality.  Application C
  (the hint showing the chance to win) has not passed calibration at 15
  cards or more, and the model must be fixed first.

## Batch 2: the framework

- **`Prune` gains a depth limit.**  The breadth-first build records how many
  claims each node is from a root, and those at the limit are not expanded.
- **`Graph::values` takes the leaves' curves.**  With no leaves it is
  bit-identical to what it is now.
- **Census.**  `examples/nodes.rs`, on decisions of 15 to 20 cards, builds
  once each for k = 0, 1, 2: nodes, leaves, and the milliseconds to build
  and to sweep.
- **Sensitivity.**  On decisions of 11 to 14 cards, the leaves at k = 0, 1,
  2 read the exact value plus an error, and the measure is how many points
  the chosen root gives up by the exact values.  Two kinds of error: noise
  independent at each leaf (standard deviation 0.25, 0.5, 1, 2 points), and
  a bias common to all leaves (±0.5, ±1 points).  A real eval's errors are
  correlated between similar hands, so the independent-noise column is the
  pessimistic one.

The output is two numbers that batch 3's gate needs: the k each platform can
afford, and how much error and bias the eval may have at that k while the
loss per decision stays within half of `HeuristicBot`'s R(n).

Gate: `ab/run.sh` reads 0 deals that part (no bot uses the depth limit).  If
depth 1 averages over 100 milliseconds at 20 cards, the estimate above is
wrong again and only k = 0 is usable; find out why before going on.

Batch 2's declaration (2026-11-19, written before the run, base `93b2d7b`):

- **Census:** `nodes 200 1795500000 20 0 k`, once each for k = 0, 1, 2, run
  in turn, single-threaded, with nothing else running.  As in `dp-nodes.md`
  it is every discard of four `HeuristicBot`s in self-play; all discards are
  tried (`Discards::All`).  The sweep reads 0 at the leaves, and the eval's
  time is not included.
- **Sensitivity:** `examples/leaves.rs`, `leaves 2000 1795600000`, 2,000
  rounds, the same table as batch 1 (seat 1 is the `ExpectBot` with a
  14-card gate).  The error is the same shift at every t ≥ 1 (a hand is
  misjudged, and misjudged consistently), and V̂(0) is still 0.  Two things
  were seen in the trial run and added to the design before the run:
  - **Independent noise is not pessimistic at k ≥ 1.**  A root has hundreds
    of leaves below it, and independent noise cancels in the weighted
    average; an error that misjudges similar hands together does not.  So
    the k ≥ 1 column is optimistic, and only the k = 0 column is the
    pessimistic one meant above.
  - **One more kind of error: scale.**  V̂ = λ V, λ = 0.8, 0.5, is what an
    underfitted eval shrinking towards 0 looks like; a common bias at k = 0
    only acts against pruned roots, and a scale is different.
- Trial run of 100 rounds (seed base 1, not counted): 228 decisions, 13
  seconds (10 threads); 9, 265 and 1,408 leaves a decision on average at
  k = 0, 1, 2.
- **Zero deals part:** `SEED_BASE=1795700000 ab/run.sh 20000`, control
  `93b2d7b`, after the two above have finished.

### Batch 2 results

**Census** (`nodes 200 1795500000 20 0 k`, 2,875 discards, native,
single-threaded).  Averages per decision; the time is the milliseconds to
build and sweep:

| Cards | Decisions | k = 0 leaves | ms | k = 1 leaves | ms | Most nodes | k = 2 leaves | ms | Most nodes |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 20 | 200 | 13 | 0.42 | 1,350 | 29.1 | 3,633 | 27,031 | 509 | 113,859 |
| 19 | 51 | 13 | 0.22 | 1,209 | 17.2 | 2,237 | 20,968 | 313 | 54,409 |
| 18 | 205 | 12 | 0.23 | 951 | 14.9 | 2,141 | 13,345 | 218 | 45,694 |
| 17 | 529 | 11 | 0.18 | 758 | 10.7 | 1,940 | 9,420 | 144 | 36,169 |
| 16 | 155 | 11 | 0.16 | 665 | 8.3 | 1,701 | 6,980 | 96 | 28,493 |
| 15 | 255 | 10 | 0.15 | 509 | 6.5 | 1,371 | 4,399 | 64 | 20,550 |
| 14 | 385 | 9 | 0.11 | 374 | 4.3 | 1,066 | 2,621 | 36 | 11,058 |
| 11 | 244 | 7 | 0.07 | 161 | 1.6 | 536 | 572 | 7.7 | 3,787 |

- **The gate is passed:** depth 1 averages 29 milliseconds at 20 cards,
  against a gate of 100.  The estimate above, "1 is 10² to 10³ leaves, a few
  milliseconds", was right this time; so was 0.1 to 0.5 seconds for k = 2,
  with 20 cards at the upper edge.
- **Building the graph is 98%.**  The sweep is 0.2 milliseconds at k = 1 and
  12 milliseconds at k = 2; the time goes to the `reach` of each new node.
  With the eval estimated at a microsecond a leaf, k = 1 adds another 1.4
  milliseconds and k = 2 another 27 (20 cards).
- **Desktop:** k = 2 averages 144 milliseconds up to 17 cards, within the
  186 milliseconds of 14 cards; from 18 cards it is 218, 313 and 509
  milliseconds, over.  So the desktop has **k = 2 at 15 to 17 cards and
  k = 1 from 18**.
- **Web:** wasm is 1.7 times slower (`expectation.md` application C), so
  k = 1 averages about 50 milliseconds at 20 cards; the move with the most
  nodes comes to about 130 milliseconds by its node count, and p95 is below
  the slowest, so p95 is very likely within 0.1 seconds, to be measured in
  batch 4 as in application C.  The web has **k = 1 at 11 to 20 cards**.
- The census has discards only; a claim has a few more roots and a somewhat
  larger graph.

**Sensitivity** (`leaves 2000 1795600000`, 4,653 decisions, 245 seconds, 10
threads).  Points given up per decision by the exact values; "Off" is the
share chosen wrongly, and the standard error is per decision.  With every
error at 0 all three depths choose the best, which the program asserts:

| k | Independent noise | Common bias | Scale | 11 | 12 | 13 | 14 | All | Off | Standard error |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 0.25 | | | 0.018 | 0.018 | 0.017 | 0.024 | 0.020 | 12.8% | 0.001 |
| 0 | 0.5 | | | 0.039 | 0.041 | 0.049 | 0.055 | 0.048 | 18.1% | 0.002 |
| 0 | 1 | | | 0.084 | 0.098 | 0.110 | 0.119 | 0.105 | 23.1% | 0.005 |
| 0 | 2 | | | 0.206 | 0.256 | 0.258 | 0.262 | 0.249 | 28.7% | 0.010 |
| 0 | | −1 | | 0.006 | 0.014 | 0.007 | 0.013 | 0.011 | 2.0% | 0.001 |
| 0 | | −0.5 | | 0.002 | 0.003 | 0.002 | 0.003 | 0.003 | 0.9% | 0.000 |
| 0 | | +0.5, +1 | 0.8, 0.5 | 0 | 0 | 0 | 0 | 0 | 0% | 0 |
| 1 | 0.25 | | | 0.000 | 0.001 | 0.001 | 0.001 | 0.001 | 2.7% | 0.000 |
| 1 | 0.5 | | | 0.001 | 0.003 | 0.003 | 0.003 | 0.003 | 4.9% | 0.000 |
| 1 | 1 | | | 0.006 | 0.007 | 0.008 | 0.011 | 0.008 | 7.9% | 0.001 |
| 1 | 2 | | | 0.017 | 0.023 | 0.024 | 0.029 | 0.024 | 11.7% | 0.002 |
| 1 | | ±0.5, ±1 | | ≤ 0.001 | ≤ 0.001 | ≤ 0.001 | ≤ 0.001 | ≤ 0.001 | ≤ 1.0% | |
| 1 | | | 0.8 | 0.002 | 0.001 | 0.001 | 0.002 | 0.002 | 1.3% | 0.001 |
| 1 | | | 0.5 | 0.019 | 0.017 | 0.011 | 0.013 | 0.015 | 3.5% | 0.002 |
| 2 | 2 | | | 0.001 | 0.001 | 0.003 | 0.005 | 0.003 | 4.0% | 0.000 |
| 2 | | ±0.5, ±1 | | ≤ 0.001 | 0 | ≤ 0.001 | ≤ 0.001 | ≤ 0.001 | ≤ 0.5% | |
| 2 | | | 0.5 | 0.004 | 0.005 | 0.004 | 0.012 | 0.007 | 3.3% | 0.001 |

The smaller noises and the 0.8 scale at k = 2 are all around 0.001 and are
omitted.  The yardstick is half of `HeuristicBot`'s R(n) from batch 1:
0.063, 0.122, 0.055 and 0.044 at 11 to 14 cards.

- **The common bias has almost no effect, contrary to the worry of "Shape"
  above.**  From any root, while cards are plentiful almost every path
  claims once more and reaches a leaf, so a bias shifts all the roots alike.
  A choice goes wrong only at k = 0, with the bias low, when one root is a
  dead hand the ceiling pruned (whose value is exact); a high bias never
  changed a choice at k = 0.  "If the eval is b points high, the bot claims
  b points' worth more" does not hold, because both sides of eating or not
  eating run to leaves.
- **What k = 0 fears is independent noise.**  σ = 0.5 gives up 0.055 at 14
  cards, over half of R(14), 0.044; σ = 0.25 passes at every card count.  So
  k = 0 needs a leaf error σ **within 0.4 points** (interpolated).
- **k = 1 passes for every error tried:** at most 0.029 for σ = 2 (14 cards)
  and at most 0.019 for λ = 0.5.  Independent noise is optimistic here (see
  the declaration), but a scale is an error correlated throughout, and it
  passes too.
- **k = 2 is another three to eight times smaller than k = 1.**

The two numbers for batch 3:

| Platform | k | Leaf error σ | Common bias | Scale λ |
| --- | --- | --- | --- | --- |
| Web | 1 | within 2 points | within ±1 point | 0.5 or more |
| Desktop | 2 at 15 to 17 cards, 1 from 18 | as above | as above | as above |

So batch 3's bias gate is: the mean of V̂ − V by (cards, t) within ±1 point,
the slope of the regression of V̂ on V 0.5 or more, and the standard
deviation of the residual within 2 points.  The tolerance of k = 1 for σ
comes from independent noise cancelling, so the condition on the residual is
looser than the other two; batch 3's loss table measures R̂(n) directly, and
that governs.

- **Zero deals part:** `ab/run.sh 20000` against `93b2d7b` (seed base
  1795700000, `RESHUFFLE=8`) reads 0 deals that part.

## Batch 3: labels, pattern tables, the offline loss

- **Labels.**  Batch 1's example gains an output: the nine pattern indices,
  the exposed 胡, the count of `live`, and the value at each t.
- **Training.**  One example, hand-written gradient descent, no added
  dependency, a fixed seed.  The loss is the squared error at each t.  One
  training each for D = 1, 4, 16.
- **Inference.**  `src/eval.rs`: the pattern indices, the lookups, the
  curve.  The tables are compiled into the binary.
- **Loss table.**  On rounds the training has not seen, for each card count
  and each k: how many points the chosen root gives up by the exact values,
  R̂(n), and the mean of V̂ − V by (cards, t), which is the bias.

Gates, both to be passed, with the k batch 2 fixed for each platform:

- ρ · Σ N(n) · (R(n) − R̂(n)) is 0.05 points a deal or more.  n runs from
  11 to 20 on the web and from 15 to 20 on the desktop.
- The bias is inside the range batch 2's sensitivity sets.

Failing that, try these in order, each rerunning the same loss table: add a
hidden layer; give the accumulator `ceiling` minus the threshold as well
(already computed when the graph is built); give it the knapsack's "fewest
outside cards still short of the threshold" as well.  If all three fail,
stop, and the eval does not go into a bot.

Tests:

Batch 3's declaration (2026-11-19, written before the run, base `7f0d5f1`):
the three modes of `examples/eval.rs`, the same table as batch 1, with the
exact graph built for each of seat 1's decisions at 11 to 20 cards (`Loose`
from 18).

- **Labels:** `eval label 2000 1795800000`, 2,000 rounds.  Each graph gives
  all its roots, and at most 64 nodes each (sampled uniformly) of those one
  and two claims from a root; each node records the values for t = 1 to
  min(T, 46).  T is at most 45 at a table of four, so the row t = 46 never
  has a label and stays at its initial value; see "Two and three players".
- **Training:** `eval train labels eval 20 1 4 16`.  Adam, the learning rate
  3 × 10⁻³ falling linearly to a tenth, 20 epochs, 256 nodes a batch, the
  seed of the initial values 1795800000 + D; rounds whose number leaves 9
  when divided by 10 are held out for validation.  Of the three D, the table
  with the smallest validation RMSE is **the table judged**, fixed before
  the loss table.
- **Loss table:** `eval loss 500 1795900000 eval-1.bin eval-4.bin eval-16.bin`,
  500 rounds, all three tables reported, the gate reading only the table
  judged.  The shallow graph uses `Prune::default()` (all discards tried)
  plus the depth limit; `HeuristicBot`'s R is measured on the same
  decisions, and ρ uses the Σ N · R of 11 to 14 cards from the same run.
  The bias counts only leaves that are in the exact graph too; a cell needs
  at least 1,000 values to count towards "the worst cell".
- **Remedies:** on a failure, in the order above, each retrained on the same
  labels, with a new seed base for the loss table: 1796000000, 1796100000,
  1796200000.
- **Zero deals part:** `SEED_BASE=1796300000 ab/run.sh 20000`, control
  `7f0d5f1`, after all the above have finished.

Trial runs (seed bases 1 and 100, not counted): labelling takes 28 CPU
seconds a round and 3.4 GB at most; the loss table 47 CPU seconds a round; a
lookup 0.2 microseconds.  A table trained on 30 rounds of labels chose worse
than `HeuristicBot` on 20 rounds, and D = 16 overfitted (training RMSE 1.16,
validation 2.8), so the labels take 2,000 rounds.

- **Symmetry.**  After interchanging colours, 士 and 象, or 車, 馬 and 炮,
  the pattern indices do not change; under the same interchanges the root
  values of the exact DP do not change either.
- **Indices.**  The indices of each of the three tables fill 0 to the
  pattern count minus one, and no two patterns that are not symmetric
  collide.
- **Unchanged with no leaves.**  With the depth limit greater than the
  graph's depth, the values are bit-identical to those with no limit.
- **Legal.**  In the four-player game of `tests/round.rs`, one seat is given
  a bot that uses the shallow graph, and it plays through without an illegal
  move.  This one moves with the bot to batch 4: no bot uses the tables in
  batch 3.

### Batch 3 results

**Labels:** `eval label 2000 1795800000`: 14,397 graphs, 1,951,898 nodes,
66,895,056 values, 8,466 seconds (10 threads), a file of 326 MB.

**Training:** `eval train labels eval 20 1 4 16`, within 30 seconds for each
D.  On the 206,004 validation nodes, the RMSE of the mean value at each t is
3.37:

| D | Training RMSE | Validation RMSE | Roots | One claim | Two claims |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 2.21 | 2.21 | 1.92 | 2.12 | 2.36 |
| 4 | 0.84 | 0.99 | 1.03 | 0.99 | 0.99 |
| 16 | 0.52 | **0.78** | 0.82 | 0.77 | 0.79 |

The table judged is D = 16, compiled into the binary (`src/eval-16.bin`,
f32, 359 KB, `Eval::default`).

**Loss table** (`eval loss 500 1795900000`, 3,664 decisions, 2,266 seconds,
10 threads; a lookup averages 0.26 microseconds over the three tables).  R
is `HeuristicBot`'s first choice and R̂ the shallow graph's choice, both in
points given up per decision by the exact values:

| Cards | Decisions | N | R | D = 16 k = 0 | k = 1 | k = 2 | D = 4 k = 1 | D = 1 k = 1 |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 20 | 795 | 1.590 | 0.185 | 0.051 | 0.033 | 0.021 | 0.039 | 0.080 |
| 19 | 58 | 0.116 | 0.108 | 0.059 | 0.050 | 0.002 | 0.075 | 0.181 |
| 18 | 300 | 0.600 | 0.127 | 0.054 | 0.018 | 0.017 | 0.033 | 0.061 |
| 17 | 722 | 1.444 | 0.098 | 0.092 | 0.032 | 0.008 | 0.049 | 0.123 |
| 16 | 210 | 0.420 | 0.073 | 0.045 | 0.024 | 0.003 | 0.013 | 0.106 |
| 15 | 387 | 0.774 | 0.103 | 0.115 | 0.022 | 0.006 | 0.040 | 0.126 |
| 14 | 451 | 0.902 | 0.080 | 0.047 | 0.022 | 0.012 | 0.024 | 0.143 |
| 13 | 260 | 0.520 | 0.115 | 0.184 | 0.025 | 0.002 | 0.019 | 0.146 |
| 12 | 230 | 0.460 | 0.156 | 0.151 | 0.062 | 0.015 | 0.106 | 0.104 |
| 11 | 251 | 0.502 | 0.135 | 0.073 | 0.009 | 0.001 | 0.021 | 0.123 |

The Σ N · R of 11 to 14 cards is 0.271 ± 0.044 (0.293 in batch 1), and ρ
uses this run's.  Predicted gain, the error including application D's 0.014
and the covariance:

| D | Web: k = 1 at 11 to 20 cards | Desktop: k = 2 at 15 to 17 cards, k = 1 from 18 |
| ---: | ---: | ---: |
| 1 | 0.042 ± 0.047 | 0.147 ± 0.040 |
| 4 | 0.301 ± 0.053 | 0.245 ± 0.055 |
| 16 | **0.340 ± 0.058** | **0.267 ± 0.058** |

The leaves against the exact curves (leaves that are in the exact graph too,
one value per t):

| D | k | Values | V̂ − V | Slope | Residual | RMSE | Worst cell |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 0 | 1.5 × 10⁶ | −0.063 | 0.940 | 0.789 | 0.817 | −0.27 |
| 16 | 1 | 8.7 × 10⁷ | −0.025 | 0.965 | 0.652 | 0.661 | +0.22 |
| 16 | 2 | 1.0 × 10⁹ | −0.019 | 0.975 | 0.599 | 0.604 | −0.43 |
| 4 | 1 | 8.7 × 10⁷ | −0.055 | 0.954 | 0.836 | 0.850 | −0.65 |
| 1 | 1 | 8.7 × 10⁷ | −0.060 | 0.854 | 1.676 | 1.738 | −1.62 |

- **Both gates are passed, on both platforms.**  Web +0.34 and desktop
  +0.27, against a gate of 0.05; the bias, slope and residual at k = 1 are
  −0.03, 0.97 and 0.65, against a range of ±1, 0.5 and 2.  None of the three
  remedies need be tried.
- **The shallow graph takes back most of the prize.**  The web's R̂ is under
  half of R at every card count; added up over 11 to 20 cards, Σ N · R̂ is
  0.21 and Σ N · R is 0.91; the desktop's k = 2 leaves only 0.003 to 0.008
  at 15 to 17 cards.  The web's +0.34 is larger than the desktop's because
  11 to 14 cards count in it too.
- **k = 0 is not enough.**  Its residual is 0.79, and batch 2 says k = 0
  needs within 0.4; its R̂ is larger than R at 13 and 15 cards.  The web uses
  k = 1, as batch 2 says.
- **Nine added vectors can learn the threshold, with D at 4 or more.**
  D = 1 takes back only a little at k = 1 (+0.04 ± 0.05, insufficient data).
- **The cells of the bias are almost all within ±0.1.**  The exceptions are
  0 to 1 cards at k = 2 (−0.4 to −12), with fewer than 1,000 values, which
  do not count; they are hands that have eaten down to a few cards and wait
  on one card, and are scarce in the training data too.
- The predicted gain comes from the same ρ, and inherits batch 1's
  calibration and the approximation of the exchange rate; the real answer is
  batch 4's A/B.
- **Zero deals part:** `ab/run.sh 20000` against `7f0d5f1` (seed base
  1796300000, `RESHUFFLE=8`) reads 0 deals that part.

## Batch 4: A/B

By the iron rules of `CLAUDE.md`, two independent experiments, each with its
deal count and seed base written into this document before the run:

| | Candidate | Control |
| --- | --- | --- |
| Web | 10-card gate, a graph k deep beyond it | `ExpectBot`, 10-card gate |
| Desktop | 14-card gate, a graph k deep beyond it | `ExpectBot`, 14-card gate |

The other three seats are all `HeuristicBot`.  With a decision in the order
of milliseconds, `RESHUFFLE=8` is used.

The timing conditions are those of `expectation.md` applications C and D:
the web's wasm p95 within 0.1 seconds; the desktop's mean no more than the
present 186 milliseconds of 14 cards.

How to read it:

- **win:** commit.  The hint marks points beyond the gate too, no longer a
  grade without a unit.
- **loss:** first trace the deals that moved the most, then compare with
  batch 3's bias.  If the bias is accurate and it still loses, the problem
  is the single-player model's approximation on long hands; go back to batch
  1's calibration.
- **insufficient data:** add deals.

Code: `ExpectBot::shallow(eval, deep)`: beyond the gate a graph two deep up
to `deep` cards and one deep past that, the leaves reading
`Eval::default()`; cards are counted the way the gate counts them.  The web
has `deep` = 0 (one deep at all of 11 to 20 cards), the desktop 17.  `ab/`
gains two switches: `SHALLOW` is the candidate's `deep`, and `BASELINE_GATE`
the gate of the `ExpectBot` on the control's side.

Timing (2026-11-19, `examples/expect_time.rs` with one more argument,
`deep`; seed base 1000, in milliseconds):

| Cards | Desktop: `expect_time 300 1000 14 17`, native | | | wasm: `expect_time 2000 1000 10 0` | | |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| | Decisions | Mean | p95 | Decisions | Mean | p95 |
| All | 2,442 | 62.1 | 230 | 16,189 | 18.0 | 54.6 |
| 14 | 242 | 180 | 581 | 1,700 | 8.1 | 16.9 |
| 15 | 245 | 50.9 | 137 | 1,528 | 10.2 | 21.1 |
| 16 | 120 | 68.8 | 209 | 805 | 13.5 | 27.9 |
| 17 | 405 | 127 | 302 | 2,639 | 19.1 | 39.4 |
| 18 | 216 | 16.8 | 42.7 | 1,404 | 24.4 | 54.8 |
| 19 | 31 | 17.8 | 38.8 | 230 | 29.3 | 56.0 |
| 20 | 461 | 27.9 | 57.2 | 3,031 | 44.8 | 101 |

- **The desktop passes:** the mean at each card count from 15 to 20 is
  within the 180 milliseconds of 14 cards, the most being 127 at 17 cards;
  the slowest move is 853 milliseconds, against 1.4 seconds inside the gate.
- **The web passes, but narrowly:** p95 over all decisions is 55
  milliseconds, within 0.1 seconds; p95 at 20 cards alone is 101
  milliseconds, and the slowest move is 1.1 seconds (the slowest
  `HeuristicBot` hint is 255 milliseconds).

Batch 4's declaration (2026-11-19, written before the run, base `5c3cc24`,
which is the control too):

- **Web:** `EXPECT=1.5 GATE_CARDS=10 SHALLOW=0 BASELINE_EXPECT=1
  SEED_BASE=1795055385 ab/run.sh 30000`, 30,000 deals, `RESHUFFLE=8`.
- **Desktop:** `EXPECT=1.5 GATE_CARDS=14 SHALLOW=17 BASELINE_EXPECT=1
  BASELINE_GATE=14 SEED_BASE=1795155385 ab/run.sh 20000`, 20,000 deals,
  `RESHUFFLE=8`, after the web's run has finished.
- Trial run of 400 deals (seed base 1, not counted): web 1 minute, 83% part,
  standard error 0.363; desktop 6.8 minutes, 76% part, standard error 0.331.
  So the web's 30,000 deals take about 80 minutes with a standard error of
  about 0.042, and the desktop's 20,000 deals about 5.7 hours and about
  0.047; the +0.34 and +0.27 batch 3 predicts are seven and six standard
  errors.

### Batch 4 results

| | Deals | Part | Seat 1 win rate (control → candidate) | Candidate minus control | 95% CI | Verdict |
| --- | ---: | ---: | --- | ---: | --- | --- |
| Web | 30,000 | 25,146 | 24.44% → 25.09% | +0.191 ± 0.046 | [+0.100, +0.281] | win |
| Desktop | 20,000 | 15,243 | 24.57% → 25.23% | +0.204 ± 0.052 | [+0.102, +0.306] | win |

- **Both are wins.**  The web's hint now uses a graph one deep beyond the
  gate; the desktop's opponents and hint use two deep at 15 to 17 cards and
  one deep from 18.  The hint marks points at every move.
- **Less was gained than predicted.**  Batch 3 predicted web +0.34 ± 0.06
  and desktop +0.27 ± 0.06; the measurements are 2.0 and 0.9 combined
  standard errors lower.  The prediction goes by the DP's values, and batch
  1's calibration says the DP underestimates the win rate of long hands by
  24%, so part of the prize counted by it is not real.
- The web's and the desktop's gains are each relative to its own control
  (gates of 10 and 14 cards), and the two cannot be added.

## Two and three players: where the tables do not reach

Batches 1 to 4 are all at a table of four, which starts with 25 draws, and
the graph sweeps 45 public cards.  A table of two starts with 65 draws (174
cards) and a table of three with 45 (113 cards); `5c3cc24` opened these two
tables, and the bots were not measured again.

**Symptom (2026-11-19):** at the start of a round at a table of two, the
shallow graph would rather break a concealed triplet than discard a lone
card, the opposite of both `HeuristicBot` and the exact DP.  The same hand
of 21 cards with only the draws changed, a graph one deep:

| draws | Cards swept | First choice | Its value | Rank of red 炮 (the concealed triplet) |
| ---: | ---: | --- | ---: | ---: |
| 25 | 45 | white 象 | −5.60 | 15 |
| 26 | 48 | white 象 | −3.65 | 11 |
| 27 | 51 | white 象 | −2.45 | 7 |
| 28 | 55 | red 炮 | −1.70 | 1 |
| 30 to 65 | 61 to 174 | red 炮 | −1.27 to −1.17 | 1 |

**Cause:** `eval::CARDS` is 46, and the labels only go to t = 45.  The
weights of the row t = 46 are the initial values (|w| = 0.23, about 11 in
the other rows; bias 0), so every leaf's value at t = 46 is about 0, where
at t = 45 it is about −5 to −7.  Sweeping more than 46 cards, `Graph::sweep`
goes on using the last cell of the curve, and the more ways a hand has to
claim, the better it looks.  It is read from 26 draws (a pile of 32 cards),
and this hand flips at 28 draws.

**Two fixes tried that were not enough** (a table of two, trial runs of 400
deals each, seed base 1, not counted; the control is the `ExpectBot` that
uses `HeuristicBot` beyond the gate):

- Cutting t = 46 and holding at t = 45: −2.83 ± 0.31.  The leaves stop at
  the 45-card value while the roots' clock runs on, so every claim looks
  like a loss and the bot passes them all.
- Sweeping only 46 cards, as if that were all that is left: −2.11 ± 0.29
  (−0.24 ± 0.31 at a table of three).  The clocks agree, but `Outlook` and
  the labels are both a table of four's.

**The fix:** cut the row never learnt (`CARDS` = 45), and play as
`HeuristicBot` beyond the gate when the cards swept exceed `CARDS`.  A table
of four never exceeds it; at a table of two with 25 draws left the hand is
almost always inside the gate already (a trial run of 1,000 deals against
the control above has 0 deals that part, and 2 at a table of three).  The DP
inside the gate does not lose to `HeuristicBot` at tables of two and three
(trial runs of 1,000 deals: +0.07 ± 0.04, +0.16 ± 0.07) and is left alone.

`ab/` gains two switches: `PLAYERS` is the size of the table, and
`BASELINE_SHALLOW` the `deep` of the control's side.

Declaration (2026-11-19, written before the run; control `3ddb8f3`,
`RESHUFFLE=8`, the other seats all `HeuristicBot`).  The web is `EXPECT=1.5
GATE_CARDS=10 SHALLOW=0 BASELINE_EXPECT=1 BASELINE_SHALLOW=0`, the desktop
`EXPECT=1.5 GATE_CARDS=14 SHALLOW=17 BASELINE_EXPECT=1 BASELINE_GATE=14
BASELINE_SHALLOW=17`:

| | `PLAYERS` | Deals | seed base | Expected |
| --- | ---: | ---: | ---: | --- |
| Web | 4 | 20,000 | 1795094000 | 0 deals part |
| Desktop | 4 | 2,000 | 1795114000 | 0 deals part |
| Web | 2 | 2,000 | 1795124000 | win |
| Web | 3 | 2,000 | 1795134000 | win |
| Desktop | 2 | 500 | 1795144000 | win |
| Desktop | 3 | 500 | 1795154000 | win |

Trial runs (seed base 1, not counted): the version with t = 46 cut, against
`3ddb8f3`, is +8.38 ± 0.32 over 400 deals at a table of two and +9.85 ± 0.48
at a table of three; so the standard error of 2,000 deals is about 0.15 to
0.2, and of the desktop's 500 deals about 0.3.  The six runs take about 90
minutes in all.

### Results

| | `PLAYERS` | Deals | Part | Seat 1 win rate (control → candidate) | Candidate minus control | 95% CI | Verdict |
| --- | ---: | ---: | ---: | --- | ---: | --- | --- |
| Web | 4 | 20,000 | 0 | 24.99% → 24.99% | 0 | | zero deals part |
| Desktop | 4 | 2,000 | 0 | 25.95% → 25.95% | 0 | | zero deals part |
| Web | 2 | 2,000 | 1,960 | 3.95% → 51.10% | +11.342 ± 0.157 | [+11.035, +11.649] | win |
| Web | 3 | 2,000 | 1,947 | 2.98% → 33.52% | +11.099 ± 0.230 | [+10.648, +11.550] | win |
| Desktop | 2 | 500 | 488 | 9.12% → 51.95% | +10.367 ± 0.296 | [+9.786, +10.948] | win |
| Desktop | 3 | 500 | 485 | 4.95% → 34.00% | +10.554 ± 0.431 | [+9.709, +11.398] | win |

- **All six are as expected.**  Play at a table of four has not changed; the
  control at tables of two and three hardly ever wins (3% to 9%), and the
  candidate returns to the win rate that table should have (a half at a
  table of two, a third at a table of three).
- **The hint at tables of two and three is `HeuristicBot`'s grade, not
  points, while the pile is still long.**  Points need that table's
  `Outlook` (`examples/outlook.rs`) and labels first, and the tables
  lengthened to 174 cards; the two fixes above say that forcing it through
  the four-player tables loses.  Not done yet.
- **Added 2026-11-21: there is an `Outlook`, and one more condition.**  The
  tables for two and three players have been measured
  (`research/outlook.md`, "Tables of two and three").  By them a round is 81
  public cards (two players) and 64 (three players), not the 174 worked out
  from the four-player table, so these are the two numbers a small table's
  tables must be lengthened to.  A small table's table has fewer public
  cards for each card drawn, and looking only at "the cards swept do not
  exceed `CARDS`" would have the shallow graph use the four-player `Eval`
  with 41 draws still left, measured to lose 5.8 points a split; so
  `ExpectBot::depth` also requires that the draws left do not exceed
  `eval::DRAWS` (25).  With `Outlook::default` the two conditions are the
  same thing.
- **Added again 2026-11-21: the pile of a small table is cut to 25 cards,
  and what this section describes no longer happens.**  The dead cards are
  now 6 plus the 20 of each empty seat (`Rules::dead`, `variants.md`, "The
  dead cards of a small table"), so tables of two and three start with 25
  draws as well, the cards swept do not exceed `CARDS`, and the shallow
  graph is usable from the first move.  The two conditions of `depth` stay,
  and what they stop is rules that set `dead_tail` short; the numbers above
  were all measured before the change.  The leaf values are still the
  four-player labels, and the A/B of this play at a small table is in
  `research/outlook.md`, "Empty seats' hands are dead".

## Tables for two and three players

2026-11-21, base `07d5602` (the revision with the rule change, not on a
branch).  The same thing as D of "Applications", with the size of the table
as its object.

**Why.**  Since the dead cards changed, a small table uses the shallow graph
from the first move, and the leaves are the four-player `Eval`.  The A/Bs
against "playing as `HeuristicBot` beyond the gate" (M and N of
`research/outlook.md`, "Empty seats' hands are dead", web settings): a table
of three +0.216 ± 0.051, a win; a table of two −0.184 ± 0.045, a loss.
Cutting the pile to 25 cards only aligned how many cards a round draws; each
player still gets more of the draws than at a table of four (twice as many
at a table of two), and the cards that can be eaten go from 0.28 to 0.42 and
0.74; the leaf values are labelled under the four-player `Outlook`, which at
a small table is the wrong table.

Declaration (2026-11-21, written before the run).  The method is batch 3's,
with only the table and the `Outlook` changed: `examples/eval.rs` takes
`PLAYERS` and `EXPECT`, seat 1 plays by that table's `Outlook::new` times
`EXPECT`, and the graph computes its values by it too; `ab/` takes `EVAL`,
and the candidate's leaves read the table in the file.

- **Labels:** `PLAYERS=2 EXPECT=1.3 eval label 2000 1799800000` and
  `PLAYERS=3 EXPECT=1.4 eval label 2000 1799900000`, 2,000 rounds each.  The
  multipliers are those `research/outlook.md` calibrated under the new
  rules.  By that table's own table, the public cards of a round are 36.8 at
  a table of two and 41.6 at a table of three (45.9 at a table of four), all
  within `CARDS` (45); the rows beyond have no labels, and the graph does
  not sweep that far either.
- **Training:** `eval train labels eval 20 1 4 16`, the settings of batch 3.
  Of the three D, the table with the smallest validation RMSE is the table
  judged.
- **Loss table:** `eval loss 300 1800000000` (two players) and `1800100000`
  (three players), with the same `PLAYERS` and `EXPECT`, 300 rounds each
  (500 rounds in batch 3; the time is kept for the A/B).  A report only,
  with no gate: the verdict is the A/B's.
- **A/B:** control `07d5602`, `RESHUFFLE=8`, 10 胡, the other seats all
  `HeuristicBot`.  The candidate is that table's `Outlook` times its
  multiplier, that table's `Eval`, and the shallow graph on as the setting
  has it.  The control is the play that table should now be compared with:
  at a table of two the `ExpectBot` that plays as `HeuristicBot` beyond the
  gate (M says it is better than the four-player `Eval`), at a table of
  three the four-player `Eval` (N says it is the better).  The desktop
  settings have no numbers like M and N, and their control is the state of
  things after the rule change, that is the four-player `Eval`.

  | | Players | Setting | Candidate | Control | Deals | seed base |
  | --- | ---: | --- | --- | --- | ---: | ---: |
  | W | 2 | Web | `EXPECT=1.3 GATE_CARDS=10 SHALLOW=0 EVAL=…` | `BASELINE_EXPECT=1` | 10,000 | 1800200000 |
  | X | 3 | Web | `EXPECT=1.4 GATE_CARDS=10 SHALLOW=0 EVAL=…` | `BASELINE_EXPECT=1 BASELINE_SHALLOW=0` | 40,000 | 1800300000 |
  | Y | 2 | Desktop | `EXPECT=1.3 GATE_CARDS=14 SHALLOW=17 EVAL=…` | `BASELINE_EXPECT=1 BASELINE_GATE=14 BASELINE_SHALLOW=17` | 4,000 | 1800400000 |
  | Z | 3 | Desktop | `EXPECT=1.4 GATE_CARDS=14 SHALLOW=17 EVAL=…` | as Y | 6,000 | 1800500000 |

- **Each verdict is its own.**  win: that table at that setting uses that
  table's `Outlook` and `Eval`, and the table is compiled into the binary.
  loss: first trace the deals that moved the most.  Straddling 0:
  insufficient data, and that setting stays with the control's play; the web
  setting at a table of two is then a fall back to `HeuristicBot` beyond the
  gate, which needs one more condition and a run with zero deals that part.
- **The deal counts** follow the trial runs of `research/outlook.md`: the
  standard error is about 0.043 for W, about 0.017 for X, about 0.043 for Y
  and about 0.047 for Z.  X compares two `Eval`s, whose difference may be
  small, hence its larger count.
- **Time:** a trial run of the labelling over 40 rounds (seed base 1, not
  counted) took 38 CPU seconds a round and 2.8 GB at most at a table of two,
  46 CPU seconds and 3.5 GB at a table of three, so the two labelling runs
  take about 4.7 hours; the A/Bs about 3.7 hours.
- **The size of the tables.**  One D = 16 table is 359 KB, and the web's
  wasm is now 620 KB.  Compiling both in adds 720 KB; whether to quantise is
  decided after a win.

### Results at two players

**Labels:** 16,752 graphs, 2,293,823 nodes, 64,923,580 values, 11,109
seconds (the trial run estimated 2.1 hours; it took 3.1 hours), a file of
329 MB.

**Training:** within a minute for each D.  On the 235,344 validation nodes,
the RMSE of the mean value at each t is 2.17 (3.37 at a table of four):

| D | Training RMSE | Validation RMSE | Roots | One claim | Two claims |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.96 | 1.05 | 1.03 | 1.05 | 1.06 |
| 4 | 0.49 | 0.65 | 0.75 | 0.66 | 0.61 |
| 16 | 0.28 | **0.53** | 0.68 | 0.55 | 0.47 |

The table judged is D = 16 (`target/eval-2-16.bin`).

**Loss table** (`PLAYERS=2 EXPECT=1.3 eval loss 300 1800000000`, 2,614
decisions, 3,329 seconds).  The columns are those of batch 3; "Four" is the
four-player table (`src/eval-16.bin`), and the rest are the two-player
tables:

| Cards | Decisions | N | R | Four k = 1 | Four k = 2 | D = 16 k = 0 | k = 1 | k = 2 | D = 4 k = 1 | D = 1 k = 1 |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 20 | 566 | 1.887 | 0.096 | 0.035 | 0.035 | 0.019 | 0.014 | 0.016 | 0.018 | 0.042 |
| 19 | 44 | 0.147 | 0.079 | 0.032 | 0.042 | 0.021 | 0.008 | 0.006 | 0.007 | 0.014 |
| 18 | 242 | 0.807 | 0.073 | 0.051 | 0.055 | 0.016 | 0.011 | 0.017 | 0.023 | 0.045 |
| 17 | 428 | 1.427 | 0.070 | 0.044 | 0.048 | 0.023 | 0.011 | 0.006 | 0.031 | 0.042 |
| 16 | 165 | 0.550 | 0.101 | 0.161 | 0.057 | 0.085 | 0.063 | 0.005 | 0.078 | 0.100 |
| 15 | 236 | 0.787 | 0.048 | 0.064 | 0.088 | 0.073 | 0.025 | 0.009 | 0.046 | 0.077 |
| 14 | 337 | 1.123 | 0.086 | 0.176 | 0.099 | 0.030 | 0.027 | 0.007 | 0.038 | 0.090 |
| 13 | 174 | 0.580 | 0.065 | 0.259 | 0.109 | 0.084 | 0.022 | 0.006 | 0.053 | 0.090 |
| 12 | 195 | 0.650 | 0.115 | 0.172 | 0.090 | 0.085 | 0.019 | 0.003 | 0.008 | 0.089 |
| 11 | 227 | 0.757 | 0.104 | 0.092 | 0.033 | 0.061 | 0.013 | 0.001 | 0.017 | 0.047 |

Predicted gain (the Σ N · R of 11 to 14 cards is 0.287 ± 0.047, converted to
0.132 ± 0.014 points):

| Table | Web: k = 1 at 11 to 20 cards | Desktop: k = 2 at 15 to 17 cards, k = 1 from 18 |
| --- | ---: | ---: |
| Four players, D = 16 | −0.051 ± 0.062 | 0.075 ± 0.028 |
| Two players, D = 1 | 0.087 ± 0.032 | 0.105 ± 0.027 |
| Two players, D = 4 | 0.214 ± 0.035 | 0.161 ± 0.035 |
| Two players, D = 16 | **0.257 ± 0.040** | **0.179 ± 0.038** |

The leaves against the exact curves:

| Table | k | Values | V̂ − V | Slope | Residual | RMSE | Worst cell |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Four players, D = 16 | 1 | 5.3 × 10⁷ | −3.060 | 1.164 | 1.141 | 3.287 | −4.51 |
| Two players, D = 16 | 0 | 9.5 × 10⁵ | −0.036 | 0.987 | 0.397 | 0.400 | −0.22 |
| Two players, D = 16 | 1 | 5.3 × 10⁷ | −0.017 | 0.991 | 0.326 | 0.327 | −0.11 |
| Two players, D = 16 | 2 | 6.1 × 10⁸ | −0.004 | 0.990 | 0.297 | 0.298 | −0.09 |
| Two players, D = 4 | 1 | 5.3 × 10⁷ | −0.006 | 0.980 | 0.486 | 0.488 | +0.22 |
| Two players, D = 1 | 1 | 5.3 × 10⁷ | −0.020 | 0.955 | 0.803 | 0.809 | −0.89 |

- **The four-player table underestimates every leaf by 3 points at a table
  of two.**  The bias is −3.06, and the more public cards the lower (−2.0 at
  1 to 5 cards, −4.5 at 31 cards or more).  The loss table predicts
  −0.05 ± 0.06 for it at the web settings, and M measured −0.184 ± 0.045.
  An explanation that fits but has not been verified separately: the wins
  inside the graph are exact values and not underestimated, while the leaves
  are all 3 points low, so the shallow graph leans towards the branch that
  can win right now.
- **The two-player table has no such bias:** at k = 1 it is −0.02, slope
  0.99, residual 0.33, more accurate than the four-player table at a table
  of four (−0.03, 0.97, 0.65).

**A/B W** (web settings, against `07d5602` playing as `HeuristicBot` beyond
the gate):

| | Deals | Part | Seat 1 win rate (control → candidate) | Candidate minus control | 95% CI | Verdict |
| --- | ---: | ---: | --- | ---: | --- | --- |
| W | 10,000 | 8,541 | 48.26% → 50.28% | +0.375 ± 0.042 | [+0.293, +0.457] | win |

seed base 1800200000, 2,805 seconds.  The loss table predicted
+0.257 ± 0.040.

**A/B Y** (desktop settings, against the four-player `Outlook` and `Eval` of
`07d5602`):

| | Deals | Part | Seat 1 win rate (control → candidate) | Candidate minus control | 95% CI | Verdict |
| --- | ---: | ---: | --- | ---: | --- | --- |
| Y | 4,000 | 2,910 | 50.29% → 51.55% | +0.320 ± 0.056 | [+0.210, +0.431] | win |

seed base 1800400000, 7,766 seconds (run alongside the three-player
labelling).

**Both settings are wins at a table of two**: a table of two uses its own
`Outlook` (times 1.3) and its own `Eval`.

### Results at three players

**Labels:** 15,456 graphs, 2,083,337 nodes, 65,506,421 values, 14,502
seconds (the last three hours alongside the two-player loss table and A/Bs),
a file of 325 MB.

**Training:** on the 199,336 validation nodes, the RMSE of the mean value at
each t is 2.90:

| D | Training RMSE | Validation RMSE | Roots | One claim | Two claims |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1.58 | 1.70 | 1.52 | 1.65 | 1.77 |
| 4 | 0.77 | 0.95 | 0.93 | 0.96 | 0.96 |
| 16 | 0.41 | **0.80** | 0.72 | 0.81 | 0.80 |

The table judged is D = 16 (`target/eval-3-16.bin`).

**Loss table** (`PLAYERS=3 EXPECT=1.4 eval loss 300 1800100000`, 2,293
decisions, 1,555 seconds):

| Cards | Decisions | N | R | Four k = 1 | Four k = 2 | D = 16 k = 0 | k = 1 | k = 2 | D = 4 k = 1 | D = 1 k = 1 |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 20 | 498 | 1.660 | 0.170 | 0.025 | 0.021 | 0.031 | 0.012 | 0.012 | 0.023 | 0.067 |
| 19 | 54 | 0.180 | 0.050 | 0.028 | 0.009 | 0.097 | 0.003 | 0.005 | 0.016 | 0.114 |
| 18 | 228 | 0.760 | 0.125 | 0.032 | 0.020 | 0.046 | 0.024 | 0.016 | 0.036 | 0.045 |
| 17 | 385 | 1.283 | 0.118 | 0.023 | 0.016 | 0.031 | 0.011 | 0.008 | 0.015 | 0.052 |
| 16 | 168 | 0.560 | 0.088 | 0.008 | 0.003 | 0.068 | 0.004 | 0.010 | 0.038 | 0.078 |
| 15 | 230 | 0.767 | 0.131 | 0.063 | 0.048 | 0.113 | 0.034 | 0.027 | 0.057 | 0.130 |
| 14 | 265 | 0.883 | 0.133 | 0.060 | 0.003 | 0.026 | 0.030 | 0.005 | 0.054 | 0.109 |
| 13 | 160 | 0.533 | 0.083 | 0.015 | 0.001 | 0.099 | 0.034 | 0.001 | 0.039 | 0.074 |
| 12 | 154 | 0.513 | 0.078 | 0.074 | 0.008 | 0.051 | 0.012 | 0.003 | 0.039 | 0.079 |
| 11 | 151 | 0.503 | 0.133 | 0.023 | 0.001 | 0.069 | 0.005 | 0.003 | 0.008 | 0.090 |

Predicted gain (the Σ N · R of 11 to 14 cards is 0.268 ± 0.055):

| Table | Web: k = 1 at 11 to 20 cards | Desktop: k = 2 at 15 to 17 cards, k = 1 from 18 |
| --- | ---: | ---: |
| Four players, D = 16 | 0.341 ± 0.068 | 0.275 ± 0.071 |
| Three players, D = 1 | 0.176 ± 0.047 | 0.181 ± 0.054 |
| Three players, D = 4 | 0.350 ± 0.069 | 0.279 ± 0.072 |
| Three players, D = 16 | **0.404 ± 0.078** | **0.301 ± 0.076** |

The leaves against the exact curves:

| Table | k | Values | V̂ − V | Slope | Residual | RMSE | Worst cell |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Four players, D = 16 | 1 | 5.3 × 10⁷ | −0.960 | 1.019 | 0.771 | 1.233 | −1.62 |
| Three players, D = 16 | 0 | 9.3 × 10⁵ | −0.018 | 0.969 | 0.614 | 0.622 | −0.21 |
| Three players, D = 16 | 1 | 5.3 × 10⁷ | −0.003 | 0.983 | 0.492 | 0.495 | +0.17 |
| Three players, D = 16 | 2 | 6.0 × 10⁸ | −0.000 | 0.986 | 0.436 | 0.438 | −0.20 |
| Three players, D = 4 | 1 | 5.3 × 10⁷ | −0.023 | 0.966 | 0.725 | 0.732 | +0.19 |
| Three players, D = 1 | 1 | 5.3 × 10⁷ | −0.065 | 0.905 | 1.313 | 1.343 | −0.93 |

The four-player table underestimates by 1 point at a table of three (3
points at a table of two), with a slope of 1.02; its loss in choosing cards
is about the same as the three-player table's own (predicted gains of 0.34
against 0.40, error 0.07).

**A/B X, Z** (against the four-player `Outlook` and `Eval` of `07d5602`):

| | Setting | Deals | Part | Seat 1 win rate (control → candidate) | Candidate minus control | 95% CI | Verdict |
| --- | --- | ---: | ---: | --- | ---: | --- | --- |
| X | Web | 40,000 | 26,168 | 33.22% → 33.13% | −0.021 ± 0.025 | [−0.070, +0.028] | insufficient data |
| Z | Desktop | 6,000 | 3,525 | 34.46% → 34.22% | −0.095 ± 0.061 | [−0.215, +0.025] | insufficient data |

seed bases 1800300000 (6,138 seconds) and 1800500000 (5,177 seconds).

**Both settings straddle 0 at a table of three, and play is left alone**: a
table of three goes on using the four-player `Outlook` (times 1.5) and the
four-player `Eval`, and the three-player table is not compiled into the
binary.  This is not "as good": X's interval admits −0.07 to +0.03, and Z's
−0.22 to +0.03.  The candidate changed two things at once (`Outlook` and
`Eval`), and these two runs cannot tell which of them failed to help.

### 8 胡 at two players

What won at a table of two is 10 胡.  `Outlook::new` does not look at the
threshold at a table of two, and the two-player `Eval` is labelled at 10 胡
as well; 8 胡 at a table of two now (`07d5602`) uses the four-player 10-胡
`Outlook` and `Eval`.  Whether to change 8 胡 along with it cannot rest on
inference alone.

Declaration (2026-11-22, written before the run; control `07d5602`,
`RESHUFFLE=8`, `PLAYERS=2 THRESHOLD=8`, the other seat `HeuristicBot`).  The
candidate is the two-player 10-胡 `Outlook` times 1.3 and the two-player
`Eval`; the control is the present play:

| | Setting | Candidate | Control | Deals | seed base |
| --- | --- | --- | --- | ---: | ---: |
| W8 | Web | `EXPECT=1.3 GATE_CARDS=10 SHALLOW=0 EVAL=…` | `BASELINE_EXPECT=1 BASELINE_SHALLOW=0` | 10,000 | 1800600000 |
| Y8 | Desktop | `EXPECT=1.3 GATE_CARDS=14 SHALLOW=17 EVAL=…` | `BASELINE_EXPECT=1 BASELINE_GATE=14 BASELINE_SHALLOW=17` | 4,000 | 1800700000 |

Verdict: if both runs are wins, a table of two uses its own tables whatever
the threshold.  Otherwise 8 胡 at a table of two stays with the present play
(`ExpectBot::new` and the place that picks the table look at the threshold
as well), and a loss first has the deals that moved the most traced.

| | Deals | Part | Seat 1 win rate (control → candidate) | Candidate minus control | 95% CI | Verdict |
| --- | ---: | ---: | --- | ---: | --- | --- |
| W8 | 10,000 | 7,776 | 48.15% → 49.19% | +0.302 ± 0.040 | [+0.224, +0.380] | win |
| Y8 | 4,000 | 2,849 | 50.47% → 50.34% | +0.048 ± 0.056 | [−0.061, +0.158] | insufficient data |

1,951 seconds and 4,893 seconds.  **Not both runs are wins, so 8 胡 at a
table of two keeps the four-player 10-胡 tables as before.**  The web
setting alone is a win and goes unused: the declaration tied the two
settings together, and the rule for the verdict is not changed once the data
are in.  To use it, `bot()` in `web/src/lib.rs` would have to pick the table
by its own setting, with a separate declaration and a separate measurement.

### An `Eval` for two players at 8 胡

2026-11-24, control `1433f27`.  W8 and Y8 above read leaves labelled at 10
胡, where a hand 2 胡 short of winning is taken for one 4 胡 short.  This is
application D at the table of two: an `Outlook` measured at 8 胡 and an
`Eval` labelled under it.

**The `Outlook`** (measured before the declaration; it changes no play:
`ExpectBot::new` reads `Outlook::new` only at two players and 10 胡).
`PLAYERS=2 THRESHOLD=8 outlook 10000 280`, `HeuristicBot` self-play; within
the gate, beside two players at 10 胡:

| Inside the gate | Two players, 8 胡 | Two players, 10 胡 |
| --- | ---: | ---: |
| h (per card) | 0.0694 | 0.0544 |
| L | −11.32 | −12.11 |
| e | 0.7269 | 0.7442 |
| A general is the seat's own draw | 0.4796 | 0.4688 |
| Public cards a draw (not split by the gate) | 1.791 | 1.711 |

The tables are `END_2_8` and `CARDS_2_8` in `src/expect.rs`, picked by
`Outlook::new` at two players and 8 胡.  Calibration with one constant
changed, `PLAYERS=2 THRESHOLD=8 outlook 0 282 10000` (seed 283, 12,527
decisions, actual win rate 0.480): the measured table predicts 0.541 and
h × 1.5 predicts 0.445, so the bias of the win rate vanishes at a multiplier
of 1.32.  **1.3** is taken, read off seed 283 only, as at 10 胡.

Declaration (2026-11-24, written before the runs; everything queued through
pueue from one frozen copy of the working tree).  The method is that of
"Tables for two and three players", with `examples/eval.rs` taking
`THRESHOLD` as well:

- **Labels:** `PLAYERS=2 THRESHOLD=8 EXPECT=1.3 eval label 2000 1801600000`,
  2,000 rounds.  A trial run of 20 rounds (seed base 1, not counted) took 40
  CPU seconds a round, so about 3 hours.
- **Training:** `eval train labels eval 20 1 4 16`.  The A/Bs are queued
  before the training is seen, so the table judged is fixed here as D = 16,
  which had the smallest validation RMSE of the three every time before;
  the other two are reported.
- **Loss table:** not run.  The verdict is the A/B's.
- **Zero deals part:** `PLAYERS=2 THRESHOLD=8 EXPECT=new GATE_CARDS=10
  SHALLOW=0 BASELINE_EXPECT=1 BASELINE_SHALLOW=0`, 2,000 deals, seed base
  1801900000: the new arm of `Outlook::new` must not move the shipped bot.
- **A/B:** control `1433f27`, `RESHUFFLE=8`, `PLAYERS=2 THRESHOLD=8`, the
  other seat `HeuristicBot`.  The candidate is the 8-胡 `Outlook` times 1.3
  and the new table; the control is the present play, the four-player 10-胡
  `Outlook` and `Eval`, the same play W8 and Y8 had for a control:

  | | Setting | Candidate | Control | Deals | seed base |
  | --- | --- | --- | --- | ---: | ---: |
  | W8′ | Web | `EXPECT=1.3 GATE_CARDS=10 SHALLOW=0 EVAL=…` | `BASELINE_EXPECT=1 BASELINE_SHALLOW=0` | 10,000 | 1801700000 |
  | Y8′ | Desktop | `EXPECT=1.3 GATE_CARDS=14 SHALLOW=17 EVAL=…` | `BASELINE_EXPECT=1 BASELINE_GATE=14 BASELINE_SHALLOW=17` | 8,000 | 1801800000 |

- **Each verdict is its own**, as for W to Z.  win: that setting at two
  players and 8 胡 plays by the 8-胡 `Outlook` times 1.3 and the new table,
  `bot()` in `web/src/lib.rs` choosing by its setting if only one wins.
  loss: first trace the deals that moved the most.  Straddling 0:
  insufficient data, and that setting keeps the present play.
- **Against the two-player 10-胡 tables the comparison is indirect.**  W8
  and Y8 measured them against the same play: +0.302 ± 0.040 and
  +0.048 ± 0.056.  A win of W8′ no larger than W8's does not show that the
  new table beats the one already in the binary, and which of the two to
  wire in for the web is then a choice between 359 KB of wasm and nothing
  measured.
- **The deal counts:** W8's 10,000 deals had a standard error of 0.040 in
  1,951 seconds; Y8's 4,000 had 0.056 in 4,893 seconds, so 8,000 deals are
  put at 0.040 and about 2.7 hours.

**Zero deals part** (2026-11-24, 124 seconds): 0 of 2,000 deals part, seat
1 winning 47.60% on both sides.  The shipped bot at two players and 8 胡
has not moved.

**Labels:** 15,981 graphs, 2,251,661 nodes, 63,420,368 values, 17,207
seconds (the trial run estimated 3 hours; it took 4.8), a file of 321 MB.

**Training:** within half a minute for each D.  On the 229,812 validation
nodes, the RMSE of the mean value at each t is 1.74 (2.17 at 10 胡):

| D | Training RMSE | Validation RMSE | Roots | One claim | Two claims |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.83 | 0.87 | 0.82 | 0.86 | 0.89 |
| 4 | 0.33 | 0.47 | 0.48 | 0.47 | 0.46 |
| 16 | 0.17 | **0.40** | 0.39 | 0.41 | 0.39 |

The table judged is D = 16 (`target/eval-2-8/eval-16.bin`), as declared, and
it has the smallest validation RMSE again.  Its validation RMSE is 0.392
after the second epoch and 0.397 after the twentieth while the training
RMSE falls from 0.228 to 0.172: the 18 epochs after the second fit the
training nodes only.  The bias on the validation nodes is −0.03, −0.03 and
−0.02 points at roots, one claim and two.

**A/B W8′, Y8′** (against the four-player 10-胡 `Outlook` and `Eval` of
`1433f27`):

| | Setting | Deals | Part | Seat 1 win rate (control → candidate) | Candidate minus control | 95% CI | Verdict |
| --- | --- | ---: | ---: | --- | ---: | --- | --- |
| W8′ | Web | 10,000 | 7,858 | 47.68% → 50.05% | +0.445 ± 0.040 | [+0.367, +0.522] | win |
| Y8′ | Desktop | 8,000 | 5,504 | 50.06% → 50.90% | +0.154 ± 0.037 | [+0.081, +0.226] | win |

seed bases 1801700000 (2,771 seconds) and 1801800000 (12,536 seconds; the
declaration put it at 2.7 hours and it took 3.5).

**Both settings are wins: two players at 8 胡 play by the 8-胡 `Outlook`
(times 1.3) and the 8-胡 `Eval`** on the web and on the desktop, so `bot()`
in `web/src/lib.rs` does not have to look at its setting.

Against the two-player 10-胡 tables the comparison stays indirect: other
deals, the same control play.  W8′ is larger than W8 by 0.143 ± 0.057 and
Y8′ than Y8 by 0.106 ± 0.067.  Neither difference was declared as a test.
W8′ is not "no larger than W8's", so the choice the declaration left open
for that case does not arise.

### Wired into the code

- **`Eval::of(&Rules)`**: two players at 10 胡 is `src/eval-16-2.bin`
  (which is `target/eval-2-16.bin`, 359 KB), two players at 8 胡
  `src/eval-16-2-8.bin` (which is `target/eval-2-8/eval-16.bin`, 359 KB),
  and the rest is `Eval::default`.  The three-player table is not compiled
  into the binary.  Since 2026-11-27 four players at 10 胡 with a 底 of 1
  are `src/eval-16-base.bin`, learnt under that 底 (`variants.md`, "An
  `Eval` labelled under a 底", where its runs are).
- **`ExpectBot::new`**: two players at 10 and at 8 胡 use `Outlook::new`
  times 1.3, and the rest is `Outlook::default` times `END_SCALE` as before.
- **`bot()` in `web/src/lib.rs`** uses `Eval::of(rules)`, shared by the web
  page and the desktop app.  The wasm went from 620 KB to 982 KB (782 KB
  gzipped) with the 10-胡 table of two, to 1,344 KB (1,116 KB gzipped)
  with the 8-胡 one, and to 1,709 KB (1,452 KB gzipped) with four
  players' table under a 底 of 1 (`variants.md`, `tsap-oo-wasm-size`).
- **Rows 37 to 45 of the two-player 10-胡 table have no labels** (their
  biases are still the initial 0), nor have rows 36 to 45 of the 8-胡 one:
  the two-player `Outlook` counts only up to 36 public cards a round at 10
  胡 and 35 at 8, and `ExpectBot::new` never reads those rows.  Pairing
  either table with another `Outlook` would read them.
- **`EXPECT=new` in `ab/`** is the shipped bot: the `Outlook` of
  `ExpectBot::new` and the table of `Eval::of`.  `BASELINE_EXPECT=new` is
  the control's: without it `BASELINE_SHALLOW` reads the control's
  `Eval::default` at every table.

**Zero deals part** (control `07d5602`, `RESHUFFLE=8`, candidate
`EXPECT=new`, control `BASELINE_EXPECT=1` with the same gate and
`BASELINE_SHALLOW`).  Play at the other tables has not moved:

| Setting | Table | Deals | seed base | Part |
| --- | --- | ---: | ---: | ---: |
| Web | four players, 10 胡 | 2,000 | 1800800000 | 0 |
| Web | three players, 10 胡 | 2,000 | 1800900000 | 0 |
| Web | two players, 8 胡 | 2,000 | 1801000000 | 0 |
| Web | four players, 8 胡 | 2,000 | 1801100000 | 0 |
| Web | three players, 8 胡 | 2,000 | 1801200000 | 0 |
| Desktop | four players, 10 胡 | 500 | 1801300000 | 0 |
| Desktop | three players, 10 胡 | 500 | 1801400000 | 0 |
| Desktop | two players, 8 胡 | 500 | 1801500000 | 0 |

What is wired in for two players at 10 胡 is the very bot W measured: W's
first 1,000 deals (seed base 1800200000) were run once with `EXPECT=new` and
once with `EXPECT=1.3 EVAL=target/eval-2-16.bin`, and the output is the same
word for word (836 deals part, +0.232 ± 0.133).  Only tests and comments
have been touched since.

**Zero deals part, with two players at 8 胡 wired in** (2026-11-24, control
`1433f27`, `RESHUFFLE=8`, candidate `EXPECT=new`, control `BASELINE_EXPECT=1`
with the same gate and `BASELINE_SHALLOW`; at two players and 10 胡
`BASELINE_EXPECT=new`, the control's own table of two).  Deal counts as
above, set before the runs; play at the other tables has not moved:

| Setting | Table | Deals | seed base | Part |
| --- | --- | ---: | ---: | ---: |
| Web | four players, 10 胡 | 2,000 | 1802000000 | 0 |
| Web | three players, 10 胡 | 2,000 | 1802100000 | 0 |
| Web | two players, 10 胡 | 2,000 | 1802200000 | 0 |
| Web | four players, 8 胡 | 2,000 | 1802300000 | 0 |
| Web | three players, 8 胡 | 2,000 | 1802400000 | 0 |
| Desktop | four players, 10 胡 | 500 | 1802500000 | 0 |
| Desktop | three players, 10 胡 | 500 | 1802600000 | 0 |
| Desktop | two players, 10 胡 | 500 | 1802700000 | 0 |

What is wired in for two players at 8 胡 is the very bot W8′ measured: W8′'s
first 1,000 deals (seed base 1801700000) were run once with `EXPECT=new` and
once with `EXPECT=1.3 EVAL=target/eval-2-8/eval-16.bin`, both from the frozen
copy of the wired tree, and the output is the same word for word (796 deals
part, +0.505 ± 0.125).  Only docs and one doc comment have been touched
since.  The desktop setting was not replayed: it differs from the web's by
the gate and the depth alone, which `ab/` sets the same way on either run.

### The table of two against the bot that ships

Declared 2026-11-27, before any data, base `7f0c316`.  The last of "Open
questions": the `Outlook` of two players is measured from `HeuristicBot`
self-play, and at a table of two the opponent a player meets, and the hint
advises against, is `ExpectBot` with the tables learnt under that
`Outlook`.  It beats `HeuristicBot` there by +0.405 ± 0.042 points a deal
on the web's setting and +0.615 ± 0.067 on the desktop's (`opponents.md`,
the H runs), so it should end rounds sooner: h higher, L and e not known.

**Batch 0, the tool.**  `examples/outlook.rs` takes `BOT`: `web` or
`desktop` seats that client's opponent in every seat, as `bot()` in
`web/src/lib.rs` builds it, and unset is `HeuristicBot` as before.  Only
the example changes, so no play moves and no run of zero deals is owed.

**Batch 1, the measurement,** two players at 10 胡, one pueue task a bot
(`outlook-2-web`, `outlook-2-desktop`; `target/outlook-2/queue.sh`).  The
seeds and the round counts are those of `research/outlook.md`, "Empty
seats' hands are dead", so the deals are the ones `END_2` and `CARDS_2`
were measured on:

- `PLAYERS=2 BOT=… outlook 10000 210`: h, L, e and the cards a draw of the
  bot's own play, and the new tables calibrated on seed 211.
- `PLAYERS=2 BOT=… outlook 0 212 10000`: the tables in the code, and with
  h × 1.5, calibrated against the bot's own play on seed 213.  That is the
  bias of the values the hint shows today beside this opponent, and where
  it vanishes is the multiplier that would replace 1.3.

No play changes.  **How it is read,** each bot its own: h within the gate
or e a tenth or more away from the table in the code (0.0544 and 0.7442)
opens batch 2 for that client; less closes the question for it, and the
numbers go into `research/outlook.md`.  The desktop's bot is put at 0.07
seconds a play, about two hours for its task (an estimate); the web's
takes minutes.

**Batch 2, not designed until batch 1 is read.**  What it would take: the
new tables in `src/expect.rs` and their multiplier, labels and an `Eval`
under them, and `ab/` with the other seats settable, since against
`HeuristicBot`, as `ab/` seats it, a table measured against `ExpectBot`
has nothing to show.  One limit is known beforehand: the bot would play by
an `Outlook` measured from its own earlier play, which moves when the bot
does.  One round of that is taken, not its fixed point.  Tables of two
learnt under a 底 (`variants.md`, "A 底 at the tables of two and three")
would be relabelled with the rest.

**Batch 1, the web: closed.**  `outlook-2-web` (2026-11-28): h 0.0568 and
e 0.7372 inside the gate, 4% and 1% off the code's, so batch 2 is not
designed for the web.  The numbers, and a multiplier of 1.40 where the
bias vanishes against this opponent, are in `research/outlook.md`,
"Against the bot that ships".

**Batch 1, the desktop: closed.**  `outlook-2-desktop` (2026-11-28): h
0.0576 and e 0.7365 inside the gate, 6% and 1% off the code's, and a
multiplier of 1.43 where the bias vanishes.  Batch 2 is designed for
neither client: the `Outlook` of two stands as measured from
`HeuristicBot`.

## 8 胡: the 10-胡 tables beyond the gate

"Shape" says that until 8 胡 has tables of its own, it is `HeuristicBot`
beyond the gate as before.  The code is not so: `bot()` in `web/src/lib.rs`
does not look at the threshold, and `ExpectBot::depth` only stops on the
count of public cards, so since batch 4 a table of four at 8 胡 plays the
shallow graph on the 10-胡 tables beyond the gate.  This play has not been
measured.  The wins inside the graph and the ceiling pruning go by the
threshold of `Rules` and are right; the leaf values are 10 胡's, and a hand 2
胡 short of winning is taken for one 4 胡 short.

`ab/` gains one switch: `THRESHOLD` is the threshold on both sides, 10 by
default.

Declaration (2026-11-20, written before the run; control `09eb4c4`,
`RESHUFFLE=8`, `THRESHOLD=8`, a table of four, the other seats all
`HeuristicBot`).  The candidate is the present play, and the control the
`ExpectBot` with the same gate that plays as `HeuristicBot` beyond it:

| | Setting | Deals | seed base |
| --- | --- | ---: | ---: |
| Web | `EXPECT=1.5 GATE_CARDS=10 SHALLOW=0 BASELINE_EXPECT=1` | 10,000 | 1795200000 |
| Desktop | `EXPECT=1.5 GATE_CARDS=14 SHALLOW=17 BASELINE_EXPECT=1 BASELINE_GATE=14` | 20,000 | 1795300000 |

- Each verdict is its own.  loss: that setting falls back to `HeuristicBot`
  beyond the gate when the threshold is not 10 (one more condition in
  `depth`, as for tables of two and three), and the zero-part run is made
  again.  win: the play stays, and that sentence of "Shape" is changed.
  Straddling 0: insufficient data, play is left alone, and it is written
  down.
- Trial run of 400 deals (seed base 1, not counted): web 56 seconds, 84%
  part, −0.798 ± 0.341; desktop 6 minutes, 78% part, −0.113 ± 0.344.  So the
  web's 10,000 deals take about 24 minutes with a standard error of about
  0.07, and the desktop's 20,000 deals about 5 hours and about 0.05.

### Results

| | Deals | Part | Seat 1 win rate (control → candidate) | Candidate minus control | 95% CI | Verdict |
| --- | ---: | ---: | --- | ---: | --- | --- |
| Web | 10,000 | 8,278 | 24.45% → 24.43% | +0.006 ± 0.074 | [−0.138, +0.151] | insufficient data |
| Desktop | 20,000 | 15,330 | 24.96% → 25.14% | +0.080 ± 0.049 | [−0.015, +0.175] | insufficient data |

- **Both settings straddle 0, and play is left alone.**  A table of four at
  8 胡 goes on playing the shallow graph on the 10-胡 tables beyond the
  gate.  This is not "no loss": the web's interval admits −0.14, and the
  desktop's −0.02.
- **The minus signs of the trial run did not recur.**  The −0.798 ± 0.341 of
  400 deals (web) is +0.006 at 10,000 deals; the desktop's −0.113 became
  +0.080.
- **Compared with 10 胡, no benefit of the tables was measured at 8 胡.**
  The same settings at 10 胡 are +0.191 ± 0.046 (web) and +0.204 ± 0.052
  (desktop), both wins.  8 胡's own tables (application D) are still a
  candidate.
- If the desktop really is +0.08, telling it apart with 80% confidence would
  take about 60,000 deals in all, 15 hours (an estimate); not scheduled.

## Shape of the code

All still proposals.

```rust
pub struct Prune {
    pub generals: Option<usize>,
    pub discards: Discards,
    /// A node this many claims from a root is a leaf; `None` expands all
    pub depth: Option<u32>,
}

/// The pattern tables: what a hand is worth by its nine blocks
pub struct Eval { /* tables */ }

impl Eval {
    /// The value in points of (`hand`, `base`) with each count of public
    /// cards to come, from 0
    pub fn curve(&self, hand: Hand, base: u32, live: Hand) -> Vec<f64>;
}

impl Graph {
    pub fn leaves(&self) -> &[usize];
    pub fn values(&self, outlook: &Outlook, draws: usize, payoff: Payoff, leaves: &[Vec<f64>]) -> Vec<f64>;
}

impl ExpectBot {
    /// The same bot playing beyond its gate by a graph `depth` claims deep
    pub fn shallow(self, depth: u32, eval: Eval) -> Self;
}
```

- **No separate bot type.**  `ExpectBot` is now "exact inside the gate,
  `HeuristicBot` beyond", and one more field makes it "shallow beyond".
  k = 0 is the pure eval bot.  Choices of equal value keep `HeuristicBot`'s
  order as before.
- **A child differs from its parent in at most two blocks** (the block of
  the claim and the block of the discard), so the accumulator can be updated
  incrementally.  Not in the first version; do it once the eval is measured
  to be the bottleneck.

## Applications

After batch 4 has one win.  Those that change play each run their own A/B.

| | Application | Changes play | Condition to start |
| --- | --- | --- | --- |
| A | The hint marks points throughout | No, with batch 4 (done) | Batch 4 is a win |
| B | k = 0 for Monte Carlo's playouts and leaves (`expectation.md` application H) | No: the exact DP as the leaf is a loss, −0.067 ± 0.027, closed 2026-12-18 ("Items 2 to 6") | Batch 4 is a win |
| C | The hint shows the chance to win: one more output of the same table, labelled with `Payoff::Win` | No | Batch 1's calibration passes |
| D | Tables for 8 胡 | Two players: done, both settings wins.  Four players: candidate | The web is to give 8 胡 the same opponents |
| E | Opponent inference: `live` replaced by inferred counts, the pattern key unchanged | Candidate | Route 1 has an inference to plug in |
| F | The web two claims deep to 17 cards past the gate (see below) | Yes: a win, shipped | The gate is closed at 15 (`expectation.md`, D5) |
| G | Two claims deep to 20 cards, the desktop's bot at four players at 10 胡 (see below) | Yes: a win, shipped; on the web on the maintainer's call | Queued behind F on the maintainer's call |
| H | The web two claims deep to 17 cards at tables of two and three at 10 胡 (see below) | Yes: wins at both, shipped on the maintainer's call | The same |
| I | Three claims deep at 16 to 18 cards, the desktop's bot at four players at 10 胡 (see below) | Yes: a win over the bot before G, +0.060 ± 0.005; not shipped, J and the maintainer's call follow | Queued behind G on the maintainer's suggestion |
| J | Three claims deep at 16 and 17 cards, where it costs what the gate's DP costs, both clients' bot at four players at 10 胡 (see below) | Yes: a win, +0.034 ± 0.005; shipped on the desktop 2026-12-05, web unchanged | Queued behind I, to run on I's win; I won |
| K | Three claims deep at 18 cards on top of the shipped desktop bot, four players at 10 胡 (see below) | Yes: a win over the shipped desktop bot, +0.016 ± 0.006; shipped on the desktop 2026-12-05 | Maintainer asked on J's win; desktop only (web turned down three deep at 17 on timing) |
| L | A budget past the gate: whole layers deeper while the layers expanded weigh the budget or less, to fit one time limit on both sides of the gate (see below) | Yes on the web: a win, +0.080 ± 0.009; shipped on the web 2026-12-07; on the desktop a win too, +0.041 ± 0.007, shipped 2026-12-08; the knob left off parts on 0 deals | The maintainer's ask of 2026-12-05, after K |
| M | The web's budget at tables of two and three players at 10 胡 (see below) | Yes: wins at both at a budget of 5,000,000, +0.078 ± 0.014 at two players and +0.150 ± 0.015 at three; shipped on the web 2026-12-09 | L's win on the web |
| N | The desktop's budget at tables of two and three players at 10 胡 (see below) | Yes at two players: a win, +0.075 ± 0.009 at a budget of 8,000,000, shipped on the desktop 2026-12-09; three players' run (180,000 deals) is read on its own | M's wins on the web |
| P | The web's budget at four players at 8 胡 (see below) | Yes: a win, +0.167 ± 0.015 at a budget of 5,000,000 (slowest move 320 ms); shipped on the web 2026-12-11 | The maintainer's ask of 2026-12-11, after N |
| Q | The desktop's budget at four players at 8 胡 (see below) | Yes: a win, +0.092 ± 0.011 at a budget of 8,000,000 (slowest move 441 ms); shipped on the desktop 2026-12-13 | The maintainer's ask of 2026-12-11, after P shipped |
| R | The desktop's budget at three players at 8 胡 (see below) | Yes: a win, +0.060 ± 0.011 at a budget of 8,000,000 (slowest move 434 ms); shipped on the desktop 2026-12-14 | The maintainer's ask of 2026-12-13, after Q shipped |
| S | The web's budget at three players at 8 胡 (see below) | Yes: a win, +0.168 ± 0.014 at a budget of 5,000,000 (slowest move 361 ms); shipped on the web 2026-12-14 | The maintainer's ask of 2026-12-13, with R |
| V | The desktop's budget at two players at 8 胡 (see below) | Yes: a win, +0.060 ± 0.010 at a budget of 8,000,000 (slowest move 466 ms); shipped on the desktop 2026-12-15 | The maintainer's ask of 2026-12-13, after R and S were declared |

### F: the web two claims deep to 17 cards

Declared 2026-12-02, before any deal of it is played.

The gate (the most concealed cards at which the bot plays the exact DP) is 15
on every client by the maintainer's call of 2026-12-02 (`expectation.md`,
D5).  Past it the web plays a graph one claim deep at 16 to 20 cards
(`deep` = 0), and the desktop two deep at 16 and 17 cards and one deep from
18 (`deep` = 17).  Batch 2 set those depths by costs measured before "What a
bot keeps" and the shared claim groups (`expectation.md`;
`research/dp-nodes.md`, "Groups that repeat") made a build several times
cheaper.  On both clients the slowest move is now the 15-card DP, so depth
past the gate can be bought without lengthening the slowest move.  With the
gate closed at 15, precision past it is the lever left.

**Timing.**  Read 2026-12-02: pueue task `depth-time`,
`expect_time 300 1000 15 <deep>` at `a7961ee`, alone in the queue,
`nice -n19`, native release and `wasm32-wasip1` under node, on an Apple M4;
the bot among three `HeuristicBot`s; milliseconds:

| Client | Past the gate | Mean, 16 cards or more | Slowest, 16 or more | Mean, every decision | Slowest, every decision |
| --- | --- | ---: | ---: | ---: | ---: |
| Web, wasm | `deep` = 0, as it ships | 1.11 | 20.0 | 9.59 | 332 |
| Web, wasm | `deep` = 17 | 5.36 | 51.1 | 11.9 | 326 |
| Web, wasm | `deep` = 20 | 18.1 | 161 | 17.9 | 327 |
| Desktop, native | `deep` = 17, as it ships | 3.22 | 27.3 | 8.60 | 212 |
| Desktop, native | `deep` = 20 | 12.1 | 87.0 | 13.2 | 232 |

In every row the slowest move is a 15-card decision inside the gate; only the
mean rises.  In wasm at `deep` = 17 the 16-card decisions average 7.01 ms
(slowest 25.7 ms) and the 17-card ones 10.9 ms (slowest 51.1 ms).  At
`deep` = 20 in wasm the 20-card decisions, the opening discards and the
commonest decision of a round, average 29.2 ms and take 161 ms at the
slowest; the page is also the mobile client and these are an M4's figures, so
that candidate costs phones the most.

**The prize.**  By the loss table of batch 3 (D = 16), what one claim deep
gives up against the exact values that two deep does not:

| Cards | N | R̂, k = 1 | R̂, k = 2 | N · (difference) |
| ---: | ---: | ---: | ---: | ---: |
| 16 | 0.420 | 0.024 | 0.003 | 0.0088 |
| 17 | 1.444 | 0.032 | 0.008 | 0.0347 |
| 18 | 0.600 | 0.018 | 0.017 | 0.0006 |
| 19 | 0.116 | 0.050 | 0.002 | 0.0056 |
| 20 | 1.590 | 0.033 | 0.021 | 0.0191 |

16 and 17 cards sum to 0.0435 points a round, and ρ = 0.132 / 0.271 makes
that **+0.021 points a deal** for the web two deep to 17 cards.  All of 16 to
20 cards sum to 0.0688 points a round, +0.034 points a deal, for the web two
deep to 20; 18 to 20 cards sum to 0.0253 points a round, +0.012 points a
deal, for the desktop going from `deep` = 17 to 20.  For scale, the same
table gave a gate of 16 on the web +0.005 points a deal, and D5 measured it
at +0.018 ± 0.005.  At 16 cards two deep leaves 0.003 points a decision of
the 0.024 a gate of 16 takes back, for 7 ms on average in wasm against the
131 ms of the exact DP there.  The table's predictions have missed both ways:
batch 4 came in at 0.56 (web) and 0.76 (desktop) of its figures, D4 and D5 at
3.5 and 3.6 times theirs; the 19-card row rests on 58 decisions.

Only one candidate is declared here: the web two deep to 17 cards.  It is the
play the desktop already has at 16 and 17 cards with the same tables
(`Eval::default`), so it is one number in `bot` of `web/src/lib.rs`.  The web
two deep to 20 cards and the desktop two deep to 20 cards are not declared;
each is its own run, declared only after a win here.

Declaration:

- **Table:** four players at 10 胡, no 底, no 點花: the only table where the
  web's gate is 15.  Every other web table keeps `deep` = 0 whatever this
  reads.
- **Candidate:** `EXPECT=new GATE_CARDS=15 SHALLOW=17`, the web's bot two
  claims deep at 16 and 17 cards.
- **Control:** `BASELINE_EXPECT=new BASELINE_GATE=15 BASELINE_SHALLOW=0`,
  the web's bot as it ships at this table, from `main` HEAD when the run is
  queued (`a7961ee` now; no code differs between the arms, only `deep`).  The
  other three seats are `HeuristicBot`.
- **Score:** the plain score of the deal; `NEXT_DEAL` and `DEAL` stay unset.
- **`RESHUFFLE=8`.**  The seed base is the clock when the run starts.
- **Deal count:** fixed by a trial run before the counted run starts: 400
  deals at seed base 1, not counted, through the queue (`web-deep-17-trial`).
  It reads the wall clock a deal, the share of deals that part and the
  standard error.  The counted run (`web-deep-17`) has the fewest deals, in
  whole tens of thousands, that bring the standard error to 0.008 by the
  trial's, so that +0.021 is 2.6 standard errors.  That count is written here
  before the run is queued.  If that count is more than 72 hours of the
  machine, the run is not queued, and that is written here instead.
- **Timing:** the table above; it gates nothing in the run.

How to read it: on a win, `bot` in `web/src/lib.rs` goes to `(15, 17)` at
this table, and the web's bot there is then the desktop's; the web's other
tables keep `deep` = 0, each its own run, and the two candidates of two deep
to 20 cards may then be declared.  On insufficient data or a loss the web
stays one claim deep; on a loss the deals that moved the most are traced
first.

Trial read 2026-12-02: **the counted run is 160,000 deals.**  The trial
(`web-deep-17-trial`, control `a7961ee`, seed base 1, pueue alone with every
core, `nice -n19`) played its 400 deals in about 33 seconds, its build
included, 0.08 a deal.  It parted on 70, 17.5% (among them a mean of −0.605,
a standard deviation of 17.30 within a deal and 4.53 between deals), for
−0.106 ± 0.159 points a deal, not counted.  A standard error of 0.008 by that
takes 400 × (0.159 / 0.008)² ≈ 158,000 deals, so 160,000, some 3½ hours of
the machine, under the 72 declared.

Read 2026-12-02 (`web-deep-17`, control `a7961ee`, 160,000 deals, seed base
1796160825, `RESHUFFLE=8`): 31,184 deals part, 19.5%, and among them the mean
is +0.207, with a standard deviation of 18.40 within a deal and 3.61 between
deals.  Seat 1 wins 25.86% against the control's 25.78%.  **Candidate minus
control: +0.040 ± 0.008 points a deal, 95% CI [+0.024, +0.056], a win**, 1.9
times the table's +0.021.  So `bot` in `web/src/lib.rs` goes to `(15, 17)` at
four players at 10 胡 with no 底 or 點花, and the web's bot there is the
desktop's.  The web's other tables keep `(10, 0)` until H is called.

### G: two claims deep to 20 cards

Declared 2026-12-02, before any deal of it is played.

On the maintainer's call of the same day, follow-ups to F are queued behind
it without waiting for its verdict, replacing F's "declared only after a win
here".  One run answers for both clients.  At four players at 10 胡 the
candidate of F, gate 15 and `deep` = 17, is the desktop's bot as it ships.
So two deep to 20 cards against two deep to 17 is the desktop's next step,
and the web's too if F wins.

**The prize.**  The 18 to 20 rows of F's table sum to 0.0253 points a round,
**+0.012 points a deal**.  It is the smallest prize of the three runs and its
decisions cost the most.

**Timing.**  From F's table, the desktop's mean over every decision goes from
8.60 to 13.2 ms and its slowest move past the gate from 27.3 to 87.0 ms; the
slowest move of all stays a 15-card decision.  In wasm the mean goes from
11.9 to 17.9 ms, and the 20-card decisions average 29.2 ms and take 161 ms at
the slowest, on an M4.

Declaration:

- **Table:** four players at 10 胡, no 底, no 點花.  Every other table keeps
  `deep` = 17 on the desktop whatever this reads: each was measured with it.
- **Candidate:** `EXPECT=new GATE_CARDS=15 SHALLOW=20`.
- **Control:** `BASELINE_EXPECT=new BASELINE_GATE=15 BASELINE_SHALLOW=17`,
  the desktop's bot as it ships at this table, from `main` HEAD when the run
  is queued; no code differs between the arms, only `deep`.  The other three
  seats are `HeuristicBot`.
- **Score:** the plain score of the deal; `NEXT_DEAL` and `DEAL` stay unset.
- **`RESHUFFLE=8`.**  The seed base is the clock when the run starts.
- **Deal count:** fixed by a trial of 400 deals at seed base 1, not counted,
  through the queue (`deep-20-trial`).  The counted run (`deep-20`) has the
  fewest deals, in whole tens of thousands, that bring the standard error to
  0.005 by the trial's, so that +0.012 is 2.4 standard errors.  That count is
  written here before the run is queued.  If that count is more than 72 hours
  of the machine, the run is not queued, and that is written here instead.

How to read it: on a win, the desktop's `bot` in `web/src/lib.rs` goes to
`deep` = 20 at this table.  The web goes to 20 there only if F has won too,
and then only on the maintainer's call: it lands on the opening discards, and
the page is the mobile client.  On insufficient data or a loss both stay; on
a loss the deals that moved the most are traced first.

Trial read 2026-12-02: **the counted run is 460,000 deals.**  The trial
(`deep-20-trial`, control `fef3207`, seed base 1, alone on the machine with
every core, the run of F paused meanwhile, `nice -n19`) played its 400 deals
in about 55 seconds, its build included, 0.14 a deal.  It parted on 89, 22%
(among them a mean of −0.386, a standard deviation of 16.18 within a deal and
4.34 between deals), for −0.086 ± 0.169 points a deal, not counted.
A standard error of 0.005 by that takes 400 × (0.169 / 0.005)² ≈ 457,000
deals, so 460,000, some 18 hours of the machine, under the 72 declared.  It is
queued last, behind F and the two runs of H.

Read 2026-12-03 (`deep-20`, control `fef3207`, 460,000 deals, seed base
1796174469, `RESHUFFLE=8`): 94,898 deals part, 20.6%, and among them the mean
is +0.253, with a standard deviation of 19.09 within a deal and 3.30 between
deals.  Seat 1 wins 25.93% against the control's 25.82%.  **Candidate minus
control: +0.052 ± 0.005 points a deal, 95% CI [+0.042, +0.062], a win**, 4.3
times the loss table's +0.012.  So the desktop's `bot` in `web/src/lib.rs`
goes to `(15, 20)` at four players at 10 胡 with no 底 or 點花, every other
desktop table keeps `(15, 17)`, and `examples/outlook.rs` mirrors it under
`BOT=desktop`.

The web's bot at that table stays at `(15, 17)`: F has won, so the web going
to 20 there is the maintainer's call, not yet made.  In wasm on an M4 the
20-card decisions (the opening discards, the commonest decision of a round)
average 29.2 ms and take 161 ms at the slowest, and the mean over every
decision goes from 11.9 to 17.9 ms; the page is also the mobile client.
Experiment I (three claims deep at 16 to 18 cards, pueue `three-deep`) is
still in flight and is measured against `deep` = 17; as I declared, two deep
to 20 together with three deep to 18 is a bot neither run measured and would
be its own run.

Called 2026-12-03 by the maintainer, on the timing above ("ship the web to 20
too"): `bot` in `web/src/lib.rs` goes to `(15, 20)` at four players at 10 胡
with no 底 or 點花, and `examples/outlook.rs` mirrors it under `BOT=web`.  The
web's bot there is again the desktop's.  No new run was needed: at that table
it was the desktop's since F, so the run above already measured this bot
against the one the web shipped.  The timing figures above are an M4's, and
the page is also the mobile client.  The web's other tables keep `(10, 17)` at
two and three players at 10 胡 with no 底 or 點花, and `(10, 0)` elsewhere.

### H: the web two claims deep to 17 cards at tables of two and three

Declared 2026-12-02, before any deal of it is played.

Every web table but four players at 10 胡 gates at 10 and plays one claim
deep at 11 to 20 cards (`bot` in `web/src/lib.rs`: `(10, 0)`).  Two runs are
declared, one a table, at the two tables whose loss tables have a k = 2
column: two players at 10 胡 and three players at 10 胡, both with no 底
and no 點花.

**Depth before the gate.**  By the loss table of batch 3 (four players), at
11 to 15 cards one claim deep gives up 0.0829 points a round against the
exact DP (the table under D4 of `expectation.md`), and two deep 0.0238.  So
two deep takes back 0.059 of the 0.083 a gate of 15 takes back, 71%, at a
slowest move of about 51 ms in wasm (F's timing at 17 cards, the largest
graph two deep to 17) against the 332 ms of the 15-card DP.  D4 measured the
gate of 15 at 3.5 times the table's figure, so the share is the table's, not
a measurement.  A gate of 15 at these tables stays its own run, later,
against whatever ships then.

**The prize at two players.**  By the two-player tables that ship there
(D = 16), from "Results at two players":

| Cards | N | R̂, k = 1 | R̂, k = 2 | N · (difference) |
| ---: | ---: | ---: | ---: | ---: |
| 11 | 0.757 | 0.013 | 0.001 | 0.0091 |
| 12 | 0.650 | 0.019 | 0.003 | 0.0104 |
| 13 | 0.580 | 0.022 | 0.006 | 0.0093 |
| 14 | 1.123 | 0.027 | 0.007 | 0.0225 |
| 15 | 0.787 | 0.025 | 0.009 | 0.0126 |
| 16 | 0.550 | 0.063 | 0.005 | 0.0319 |
| 17 | 1.427 | 0.011 | 0.006 | 0.0071 |

The sum is 0.1029 points a round, and ρ = 0.132 / 0.287 makes that **+0.047
points a deal**.  A/B W at this table came in at 1.46 times its loss-table
figure (+0.375 against +0.257).

**The prize at three players.**  Three players at 10 胡 play by the
four-player tables, so the columns are "Four k = 1" and "Four k = 2" of
"Results at three players":

| Cards | N | R̂, k = 1 | R̂, k = 2 | N · (difference) |
| ---: | ---: | ---: | ---: | ---: |
| 11 | 0.503 | 0.023 | 0.001 | 0.0111 |
| 12 | 0.513 | 0.074 | 0.008 | 0.0339 |
| 13 | 0.533 | 0.015 | 0.001 | 0.0075 |
| 14 | 0.883 | 0.060 | 0.003 | 0.0503 |
| 15 | 0.767 | 0.063 | 0.048 | 0.0115 |
| 16 | 0.560 | 0.008 | 0.003 | 0.0028 |
| 17 | 1.283 | 0.023 | 0.016 | 0.0090 |

The sum is 0.1260 points a round, and ρ = 0.132 / 0.268 makes that **+0.062
points a deal**.  This one is rough: that loss table took its exact values
under three players' own `Outlook` (`EXPECT=1.4`), not the one
`ExpectBot::new` ships at a table of three.

Declaration:

- **Tables:** two players at 10 胡 (`PLAYERS=2`) and three players at 10 胡
  (`PLAYERS=3`), no 底, no 點花, each its own run with its own verdict.
  Every other web table keeps `(10, 0)` whatever these read; the 8-胡 tables
  and those under a 底 have no k = 2 column to predict from and are not
  declared.
- **Candidate:** `EXPECT=new GATE_CARDS=10 SHALLOW=17`, the web's bot two
  claims deep at 11 to 17 cards.
- **Control:** `BASELINE_EXPECT=new BASELINE_GATE=10 BASELINE_SHALLOW=0`, the
  web's bot as it ships at that table, from `main` HEAD when the run is
  queued; no code differs between the arms, only `deep`.  Every other seat is
  `HeuristicBot`.
- **Score:** the plain score of the deal.
- **`RESHUFFLE=8`.**  The seed base is the clock when each run starts.
- **Deal counts:** each fixed by its own trial of 400 deals at seed base 1,
  not counted, through the queue (`web-deep-17-2-trial`,
  `web-deep-17-3-trial`).  The counted runs (`web-deep-17-2`, `web-deep-17-3`)
  have the fewest deals, in whole tens of thousands, that bring the standard
  error to 0.015 at two players and 0.020 at three by the trial's, so that
  each prize is 3.1 standard errors.  The counts are written here before the
  runs are queued.  A run whose count is more than 72 hours of the machine is
  not queued, and that is written here instead.
- **Timing:** `expect_time 300 1000 10 17` against `expect_time 300 1000 10 0`
  for `wasm32-wasip1` under node (`web-time-10-17`), at four players, the
  only table the example plays, read with the trials.  It gates nothing in
  the runs.

How to read it: on a win at a table, nothing ships by itself.  These tables
gate at 10 so that a decision fits a frame or so, and two deep raises their
slowest move; the win and the timing are put to the maintainer, as D4's were,
and `bot` goes to `(10, 17)` at that table on that call.  On insufficient
data or a loss that table stays one claim deep; on a loss the deals that
moved the most are traced first.

Trials read 2026-12-02: **each counted run is 40,000 deals.**  Both trials
(control `fef3207`, seed base 1, alone on the machine with every core, the run
of F paused meanwhile, `nice -n19`) took about 11 seconds each with the build,
0.03 a deal.  The two-player trial (`web-deep-17-2-trial`) parted on 167, 42%
(among them a mean of +0.331, a standard deviation of 9.24 within a deal and
3.23 between deals), seat 1 winning 53.84% against the control's 53.22%, for
+0.138 ± 0.148 points a deal, not counted.  A standard error of 0.015 by that
takes 400 × (0.148 / 0.015)² ≈ 38,900 deals, so 40,000.  The three-player
trial (`web-deep-17-3-trial`) parted on 170, 43% (among them a mean of +0.237,
a standard deviation of 15.03 within a deal and 2.21 between deals), seat 1
winning 31.72% against 31.25%, for +0.101 ± 0.187 points a deal, not counted.
A standard error of 0.020 by that takes 400 × (0.187 / 0.020)² ≈ 35,000 deals,
so 40,000.  Each is some 20 minutes of the machine, under the 72 declared.

Timing read 2026-12-02 (`web-time-10-17`, `expect_time 300 1000 10 <deep>` at
`fef3207` for `wasm32-wasip1` under node, alone on the machine, `nice -n19`,
on an Apple M4, four players at 10 胡; milliseconds):

| Past the gate of 10 | Decisions | Mean | p50 | p95 | p99 | Max |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `deep` = 0, as it ships | 2,433 | 0.74 | 0.51 | 2.00 | 3.84 | 20.9 |
| `deep` = 17 | 2,401 | 3.68 | 1.61 | 14.7 | 24.2 | 52.6 |

**Two deep to 17 cards would raise the slowest move at a web table gated at 10
from about 21 ms to about 53 ms, and the mean from 0.74 to 3.68 ms.**  p95
stays under a frame (16.7 ms), and these are an M4's figures.

Read 2026-12-02 at two players (`web-deep-17-2`, control `fef3207`, 40,000
deals, seed base 1796173270, `RESHUFFLE=8`): 15,848 deals part, 39.6%, and
among them the mean is +0.205, with a standard deviation of 9.50 within a
deal and 1.87 between deals.  Seat 1 wins 51.14% against the control's
50.74%.  **Candidate minus control: +0.081 ± 0.012 points a deal, 95% CI
[+0.058, +0.105], a win**, 1.7 times the table's +0.047.  Not shipped: the
table of two stays at `(10, 0)` until the maintainer's call on the timing
above.

Read 2026-12-02 at three players (`web-deep-17-3`, control `fef3207`, 40,000
deals, seed base 1796173874, `RESHUFFLE=8`): 17,591 deals part, 44.0%, and
among them the mean is +0.239, with a standard deviation of 14.78 within a
deal and 2.95 between deals.  Seat 1 wins 34.15% against the control's
33.78%.  **Candidate minus control: +0.105 ± 0.020 points a deal, 95% CI
[+0.066, +0.144], a win**, 1.7 times the table's rough +0.062.  Not shipped:
the table of three stays at `(10, 0)` until the maintainer's call, the same
one as the table of two's.

Called 2026-12-02 by the maintainer, on the timing above ("still fast
enough"): `bot` in `web/src/lib.rs` goes to `(10, 17)` at both tables.  The
web's 8-胡 tables and those under a 底 or with 點花 keep `(10, 0)`.

### I: three claims deep at 16 to 18 cards

Declared 2026-12-02, before any deal of it is counted.

The maintainer suggested more depth on the desktop just above the gate, at 16
to 18 cards.  As it ships, the desktop's bot gates at 15, plays two claims
deep at 16 and 17 cards and one deep from 18; G, in flight, asks about two
deep at 18 to 20.  The depth was hard-coded to two or one.
`ExpectBot::deeper(cards)` now makes the graph three claims deep with that
many concealed cards or fewer past the gate.  It is off by default; `ab/`
takes it as `DEEPER` and `expect_time` as a fifth argument.

**The prize, a ceiling only.**  The loss table of batch 3 has no k = 3
column.  What bounds the prize is what the depth in place still gives up
against the exact values (F's table; the desktop is one deep at 18 cards):

| Cards | N | Depth in place | R̂ | N · R̂ |
| ---: | ---: | --- | ---: | ---: |
| 16 | 0.420 | k = 2 | 0.003 | 0.0013 |
| 17 | 1.444 | k = 2 | 0.008 | 0.0116 |
| 18 | 0.600 | k = 1 | 0.018 | 0.0108 |

The three rows sum to 0.0237 points a round, and ρ = 0.132 / 0.271 makes that
**+0.012 points a deal**.  That is what the exact values would take back, so
three deep takes a part of it; for scale, F and H came in at 1.9 and 1.7
times the table's figures.  There are two doubts, both at 18 cards, which
hold nearly half the ceiling: by the same table two deep takes back only
0.0006 there (R̂ from 0.018 to 0.017), so what is left at 18 may not be
depth's to take; and the labels at 18 cards or more come from graphs with
pruned discards.  Without the 18-card row the ceiling is 0.0129 points a
round, +0.006 a deal, below what this harness reads in a run of days; so a
single candidate, three deep to 18, is declared.

**Timing.**  Read 2026-12-02: pueue task `three-deep-time`,
`expect_time 300 1000 15 17` against `expect_time 300 1000 15 17 18`, the
working tree on `6343351` with the knob, native release on an Apple M4,
`nice -n19`, the run of G paused meanwhile; Spotlight was indexing the new
worktree on other cores during it, and the example is single-threaded.
Milliseconds:

| Cards | Decisions | As it ships: mean | p95 | slowest | Three deep to 18: mean | p95 | slowest |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 109 / 106 | 3.94 | 9.01 | 16.8 | 20.6 | 56.9 | 127 |
| 17 | 416 / 430 | 7.31 | 17.0 | 28.1 | 42.3 | 123 | 248 |
| 18 | 209 / 207 | 0.58 | 1.08 | 1.85 | 59.7 | 191 | 371 |
| 15, the gate's DP | 243 / 245 | 41.3 | 139 | 218 | 40.0 | 140 | 235 |
| Every decision | 2,433 / 2,434 | 8.87 | 42.4 | 218 | 20.6 | 89.8 | 371 |

Three deep at 16 cards stays under the slowest move, the 15-card DP.  At 17
it is level with it (248 ms against 218 and 235 in the two runs).  At 18 it
becomes the slowest move, **371 ms**, 1.7 times the 218 ms of the DP, and the
mean over every decision goes from 8.87 to **20.6 ms**, 2.3 times.  Unlike F,
G and H, this depth is not bought under the slowest move.  For scale, the
gate of 16 the maintainer turned down cost the desktop 12.2 ms on average and
0.83 s at the slowest (`expectation.md`, D5), for a win measured at
+0.018 ± 0.005 on the web's bot.

Declaration:

- **Table:** four players at 10 胡, no 底, no 點花.  Every other table keeps
  its depth whatever this reads.
- **Candidate:** `EXPECT=new GATE_CARDS=15 SHALLOW=17 DEEPER=18`: three
  claims deep at 16 to 18 cards, one deep at 19 and 20.
- **Control:** `BASELINE_EXPECT=new BASELINE_GATE=15 BASELINE_SHALLOW=17`,
  the desktop's bot as it ships at this table, from `main` HEAD when the run
  is queued, `6343351`; the arms differ only in `deeper`.  The other three
  seats are `HeuristicBot`.
- **Score:** the plain score of the deal; `NEXT_DEAL` and `DEAL` stay unset.
- **`RESHUFFLE=8`.**  The seed base is the clock when the run starts.
- **Deal count:** the counted run (`three-deep`) is **540,000 deals**.  The
  trial (`three-deep-trial`, control `6343351`, seed base 1, alone on the
  machine with every core, the run of G paused meanwhile, `nice -n19`) played
  its 400 deals in 83 seconds, its build included, 0.21 a deal.  It parted on
  109, 27% (among them a mean of +0.412, a standard deviation of 15.87 within
  a deal and 4.21 between deals), seat 1 winning 22.72% against the control's
  22.53%, for +0.112 ± 0.183 points a deal, not counted.  A standard error of
  0.005, so that the ceiling of +0.012 is 2.4 standard errors, takes
  400 × (0.183 / 0.005)² ≈ 536,000 deals, so 540,000, some 31 hours of the
  machine, under the 72 hours that F's declaration caps a run at.  Queued
  behind G.
- **The knob left off:** `deeper-zero`, 20,000 deals, the candidate
  `EXPECT=new GATE_CARDS=15 SHALLOW=17` with no `DEEPER` against the same
  control, must read 0 deals that part; it is queued ahead of the counted run.

How to read it: on a win nothing ships by itself; three deep at 18 cards
lengthens the slowest move, so the win and the timing are put to the
maintainer, as H's were.  If G has won by then, two deep to 20 together with
three deep to 18 is a bot neither run measured, and it is its own run before
it ships.  On insufficient data or a loss the desktop stays as it is; on a
loss the deals that moved the most are traced first.  With a standard error
of 0.005 a gain under about 0.010 reads as insufficient data, and the whole
ceiling is +0.012, so that reading is likely unless three deep beats the
table as F and H did; it would not mean "no gain".

Read 2026-12-03 (`deeper-zero`, control `6343351`, 20,000 deals, seed base
1796227389, `RESHUFFLE=8`): **0 deals part**; seat 1 wins 26.02% in both arms,
and candidate minus control is +0.000 ± 0.000.  So `ExpectBot::deeper` left
off leaves play alone, as declared.  The counted run `three-deep` (540,000
deals) started behind it and is in flight.

Read 2026-12-03 (`three-deep`, control `6343351`, 540,000 deals, seed base
1796228140, `RESHUFFLE=8`; 22.6 hours, not the 31 estimated): 138,749 deals
part, 25.7%, and among them the mean is +0.232, with a standard deviation of
18.27 within a deal and 3.22 between deals.  Seat 1 wins 25.85% against the
control's 25.72%.  **Candidate minus control: +0.060 ± 0.005 points a deal,
95% CI [+0.050, +0.069], a win**, 5.0 times the +0.012 this section called a
ceiling.  The loss table's figure is not a ceiling in practice; F, H and G
also beat their table figures, by 1.9, 1.7 and 4.3 times.

Nothing ships from this, as declared, for two reasons.  First, the control,
(gate, deep) = (15, 17), is no longer the bot that ships: G won and both
clients now ship (15, 20) at this table (four players, 10 胡, no 底 or 點花).
G measured +0.052 ± 0.005 against the same kind of control, and both G and I
deepen the 18-card decisions (G from one deep to two, I from one deep to
three), so the two gains overlap and must not be added; what three deep adds
on top of the shipped bot is not measured by this run.  Second, timing: three
deep at 18 cards makes the slowest desktop move 371 ms against the 15-card
DP's 218 ms, and the mean over every decision goes from 8.87 to 20.6 ms.

J (`three-deep-17`, 290,000 deals), which was queued to play only on I's win,
started by itself at 22:51 on 2026-12-03 and is read in its own section; it
measures three deep at 16 and 17 cards on top of the shipped (15, 20).  Three deep at 18
cards on top of the shipped bot (`SHALLOW=20 DEEPER=18` against
`BASELINE_SHALLOW=20`) is a run not yet declared, and is the maintainer's
call, weighing the 371 ms.

### J: three claims deep at 16 and 17 cards, what the gate's DP costs

Declared 2026-12-03, before any deal of it is counted.

The maintainer asked on 2026-12-03 whether to go deeper so that a decision
costs roughly the same on both sides of the gate.  Since G, both clients
(desktop and web) ship gate 15 and two claims deep at 16 to 20 cards at four
players at 10 胡 with no 底 or 點花.  As it ships, a 15-card decision (the
exact DP) averages 40.7 ms native and a 16-card one 4.14 ms: a tenth.

**Timing.**  Read 2026-12-03: pueue task `level-time`, at `3661fe0`,
`expect_time 300 1000 15 20` (two deep at 16 to 20, as it ships) against
`expect_time 300 1000 15 20 20` (three deep at 16 to 20), native release and
`wasm32-wasip1` under node, Apple M4, `nice -n19`, the run of I paused
meanwhile.  Milliseconds; Decisions is two-deep run / three-deep run.

Desktop, native:

| Cards | Decisions | Two deep: mean | p95 | slowest | Three deep: mean | p95 | slowest |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 111 / 111 | 4.14 | 9.31 | 17.0 | 23.0 | 69.1 | 127 |
| 17 | 418 / 439 | 7.23 | 16.9 | 28.4 | 41.8 | 125 | 237 |
| 18 | 195 / 194 | 9.38 | 24.0 | 36.9 | 59.6 | 193 | 363 |
| 19 | 28 / 25 | 12.8 | 26.5 | 48.3 | 142 | 485 | 496 |
| 20 | 470 / 472 | 19.5 | 52.3 | 80.7 | 170 | 507 | 1,025 |
| 15, the gate's DP | 238 / 244 | 40.7 | 140 | 218 | 39.6 | 139 | 218 |

Web, wasm:

| Cards | Decisions | Two deep: mean | p95 | slowest | Three deep: mean | p95 | slowest |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 116 / 129 | 7.76 | 17.9 | 26.2 | 31.1 | 85.2 | 167 |
| 17 | 427 / 420 | 11.0 | 24.6 | 52.2 | 60.4 | 160 | 422 |
| 18 | 178 / 192 | 13.4 | 32.7 | 63.6 | 83.3 | 234 | 540 |
| 19 | 25 / 28 | 20.3 | 46.7 | 72.2 | 134 | 414 | 830 |
| 20 | 467 / 450 | 29.7 | 74.9 | 162 | 248 | 614 | 1,412 |
| 15, the gate's DP | 215 / 206 | 49.4 | 157 | 332 | 53.8 | 161 | 328 |

Against the 15-card DP, three deep runs at 0.57 times the native mean at 16
cards, 1.03 at 17, 1.46 at 18, 3.5 at 19 and 4.2 at 20; native slowest is
0.58, 1.09, 1.66, 2.3 and 4.7 times.  In wasm the mean is 0.58, 1.12, 1.55,
2.5 and 4.6 times and the slowest 0.51, 1.29, 1.65, 2.5 and 4.3 times.  So
parity with the gate is three deep at 16 and 17 cards and nothing more: 17
is level with the DP, 16 at a bit over half, and from 18 three deep
overshoots.  Two deep at 18 to 20 uses 0.23 to 0.48 of the DP's mean
natively, so no whole depth lands on parity there; they stay two deep.  Four
deep at 16 is not tried: `deeper` is three deep only, and at 16 cards two
deep leaves only 0.0013 points a round to take (below).  The 16 to 18 rows
agree with I's timing table.

Computed from the rows above (not timed as one run), the candidate moves the
mean over every decision from 13.2 to about **20 ms** native and 18.1 to
about **28 ms** in wasm; the slowest move goes from 218 to **237 ms** native
(level) and 332 to **422 ms** in wasm, where a 17-card decision becomes the
slowest move.  These are an M4's; the page is also the mobile client.

**The prize, a ceiling only.**  As in I, batch 3's loss table has no k = 3
column; what bounds the prize is what two deep still gives up against exact
values:

| Cards | N | R̂, k = 2 | N · R̂ |
| ---: | ---: | ---: | ---: |
| 16 | 0.420 | 0.003 | 0.0013 |
| 17 | 1.444 | 0.008 | 0.0116 |

The two rows sum to 0.0129 points a round, and ρ = 0.132 / 0.271 makes that
**+0.006 points a deal**, the figure I called below what the harness reads
in a run of days.  For scale, F, H and G came in at 1.9, 1.7 and 4.3 times
their tables' figures.

**Relation to I.**  I (in flight, pueue `three-deep`, 540,000 deals)
measures three deep at 16 to 18 against two deep to 17, the bot before G
shipped.  I said two deep to 20 with three deep on top is a bot neither run
measured and its own run; J is that run, cut to the cards where timing is at
parity.  Three deep at 18 on top of two deep to 20 (`SHALLOW=20 DEEPER=18`)
stays its own run if the maintainer wants it after I.

Declaration:

- **Table:** four players at 10 胡, no 底, no 點花.  Every other table keeps
  its depth whatever this reads.
- **Candidate:** `EXPECT=new GATE_CARDS=15 SHALLOW=20 DEEPER=17`: three
  claims deep at 16 and 17 cards, two deep at 18 to 20.
- **Control:** `BASELINE_EXPECT=new BASELINE_GATE=15 BASELINE_SHALLOW=20`,
  the bot both clients ship at this table, from `main` HEAD when queued,
  `3661fe0`; the arms differ only in `deeper`.  The other three seats are
  `HeuristicBot`.
- **Score:** the plain score of the deal; `NEXT_DEAL` and `DEAL` stay unset.
- **`RESHUFFLE=8`.**  The seed base is the clock when the run starts.
- **Deal count:** fixed before the trial as the fewest deals, in whole tens
  of thousands, that bring the standard error to 0.005 (the resolution of G
  and I), capped at 72 hours of the machine.  The counted run
  (`three-deep-17`) is **290,000 deals**.  The trial (`three-deep-17-trial`,
  control `3661fe0`, seed base 1, every core, the run of I paused meanwhile,
  `nice -n19`) played its 400 deals in 61 seconds, its build included, 0.15
  a deal.  It parted on 66, 16.5% (among them a mean of +0.748, a standard
  deviation of 14.49 within a deal and 4.14 between deals), seat 1 winning
  21.62% against the control's 21.38%, for +0.123 ± 0.134 points a deal, not
  counted.  400 × (0.134 / 0.005)² ≈ 287,000, so 290,000, some 12 hours of
  the machine.
- **Queueing:** queued behind I and only on I's win (`AFTER` in
  `ab/queue.sh`).  I asks nearly the same question with the 18-card row
  added, at the same standard error, so if three deep at 16 to 18 does not
  read a win there, 16 and 17 alone are not expected to here.  If I does not
  win, the counted run is not played, that is written here, and whether to
  run it anyway (or at more deals) is put to the maintainer.
- **The knob left off:** already measured as `deeper-zero` under I, where 0
  of 20,000 deals part.

How to read it: with a standard error of 0.005 a gain under about 0.010
reads as insufficient data, and the ceiling is +0.006, so a win needs three
deep to beat the table about twofold, as F, H and G did; insufficient data
would not mean "no gain".  On a win nothing ships by itself: the win and the
timing above go to the maintainer, and on their call `bot` in
`web/src/lib.rs` gets `.deeper(17)` at this table, on the desktop, the web
or both.  On insufficient data or a loss both clients stay as they are; on a
loss the deals that moved the most are traced first.

Read 2026-12-05 (`three-deep-17`, control `3661fe0`, 290,000 deals, seed base
1796309500, `RESHUFFLE=8`; 9.2 hours, not the 12 estimated): 45,385 deals
part, 15.7%, and among them the mean is +0.220, with a standard deviation of
18.35 within a deal and 3.34 between deals.  Seat 1 wins 25.91% against the
control's 25.83%.  **Candidate minus control: +0.034 ± 0.005 points a deal,
95% CI [+0.024, +0.045], a win**, 5.7 times the table's +0.006; I beat its
figure 5.0 times.  Unlike I's, this control is the bot that ships, so the
gain is what three deep at 16 and 17 cards adds on top of it.

Nothing ships from this by itself, as declared.  The call is the
maintainer's, against the timing above: the slowest move goes from 218 to
237 ms native and from 332 to 422 ms in wasm on an M4, and the mean over
every decision from 13.2 to about 20 ms native and from 18.1 to about 28 ms
in wasm; the page is also the mobile client, where the hint blocks the main
thread.  Three deep at 18 cards on top of the shipped bot stays undeclared
and their call as well.

Shipped on the desktop 2026-12-05, on the maintainer's call: `bot` in
`web/src/lib.rs` now calls `ExpectBot::deeper(17)` at four players at 10 胡
with no 底 or 點花 when `search` is on, which covers the three opponents and
the hint in the Tauri window.  Every other table, and the web at every table,
is unchanged.  On the desktop the bot runs on an engine thread, the slowest
move stays level (218 ms to 237 ms), and the mean over every decision goes
from 13.2 to about 20 ms (computed from the per-card timing rows, not timed
as one run); on the web a 17-card decision would become the slowest move at
332 ms to 422 ms as wasm on an Apple M4, and the page is also the mobile
client, where the hint blocks the main thread.

### K: three claims deep at 18 cards, desktop only

Declared 2026-12-05, before any deal of it is counted.

The maintainer asked on 2026-12-05, on J's win, for three claims deep at 18
cards on top of the shipped bot.  The same day J shipped on the desktop
only: at four players at 10 胡 with no 底 or 點花, the desktop's bot is
gate 15, three claims deep at 16 and 17 cards, and two deep at 18 to 20.
The web stays two deep at 16 to 20, having turned down three deep at 17 on
timing, so K is a desktop question and the web is not a candidate.

**Timing.**  From J's native timing table (Apple M4), an 18-card decision
runs 9.38 ms on average two deep (p95 24.0, slowest 36.9 ms) and 59.6 ms
three deep (p95 193, slowest 363 ms), against the 15-card DP's 40.7 ms mean
and 218 ms slowest.  Three deep at 18 is 1.46 times the DP's mean and 1.66
times its slowest; unlike J, this depth is not at parity with the gate.  An
18-card decision becomes the desktop's slowest move, **363 ms** against
237 ms as it ships (I's own timing run read 371 ms).  Computed from the
18-card rows and I's 2,433 decisions in 300 rounds (not timed as one run),
the mean over every decision goes from about 20 ms to about **24 ms**.

**The prize, a ceiling only.**  As in I and J, batch 3's loss table has no
k = 3 column; what bounds the prize is what two deep still gives up against
exact values:

| Cards | N | R̂, k = 2 | N · R̂ |
| ---: | ---: | ---: | ---: |
| 18 | 0.600 | 0.017 | 0.0102 |

At 0.0102 points a round, ρ = 0.132 / 0.271 makes that **+0.005 points a
deal**.  Two doubts from I still stand: by the same table two deep took
back only 0.0006 at 18 (R̂ from 0.018 to 0.017), so what is left there may
not be depth's to take, and labels at 18 cards or more come from graphs
with pruned discards.  For scale, F, H, G, I and J beat their table figures
1.9, 1.7, 4.3, 5.0 and 5.7 times.

**Relation to I and J.**  I measured three deep at 16 to 18 against the
pre-G bot (15, 17) for +0.060 ± 0.005; J measured the 16 and 17 part on the
shipped bot for +0.034 ± 0.005.  K is the remaining piece, 18 alone, on the
bot that now ships; the gains overlapped G's at 18, so they cannot be
subtracted to get K.

Declaration:

- **Table:** four players at 10 胡, no 底, no 點花.  Every other table
  keeps its depth whatever this reads.
- **Candidate:** `EXPECT=new GATE_CARDS=15 SHALLOW=20 DEEPER=18`: three
  claims deep at 16 to 18 cards, two deep at 19 and 20.
- **Control:** `BASELINE_EXPECT=new BASELINE_GATE=15 BASELINE_SHALLOW=20
  BASELINE_DEEPER=17`, the desktop's bot as it ships at this table, from
  `main` HEAD when queued (its SHA is in the log and the read); the arms
  differ only at 18 cards.  `BASELINE_DEEPER` is new in `ab/` for this run.
  The other three seats are `HeuristicBot`.
- **Score:** the plain score of the deal; `NEXT_DEAL` and `DEAL` stay unset.
- **`RESHUFFLE=8`.**  The seed base is the clock when the run starts.
- **Deal count:** fixed before the trial by the same rule as J: the fewest
  deals, in whole tens of thousands, that bring the standard error to 0.005,
  capped at 72 hours of the machine.  The counted run (pueue `three-deep-18`)
  is **90,000 deals**.  The trial (`three-deep-18-trial`, control `955047a`,
  seed base 1, alone on the machine, `nice -n19`) played 400 deals in 54
  seconds, its build included, 0.14 a deal.  It parted on 28, 7.0% (among
  them a mean of +0.281, a standard deviation of 14.31 within a deal and
  2.42 between deals), seat 1 winning 22.66% against the control's 22.53%,
  for +0.020 ± 0.073 points a deal, not counted.  400 × (0.073 / 0.005)² ≈
  85,000, so 90,000, some 3.4 hours of the machine; only 28 deals parted,
  so the trial's standard error is itself rough, and the count stands as
  declared whatever the run's own standard error turns out to be.
- **The knob's zero check:** read 2026-12-05 (`three-deep-18-zero`,
  candidate `DEEPER=17` against the control with `BASELINE_DEEPER=17`,
  control `955047a`, 2,000 deals, seed base 1796456041, `RESHUFFLE=8`): 0
  deals part, +0.000 ± 0.000.  So `BASELINE_DEEPER` gives the control the
  candidate's `deeper`, and the two arms of K differ only at 18 cards.

How to read it: with a standard error of 0.005 a gain under about 0.010
reads as insufficient data, and the ceiling is +0.005, so a win needs three
deep to beat the table about twofold, as every run so far did; insufficient
data would not mean "no gain".  On a win nothing ships by itself: the win
and the 363 ms go to the maintainer, and on their call the desktop's
`deeper(17)` in `bot` of `web/src/lib.rs` becomes `deeper(18)`.  On
insufficient data or a loss the desktop stays as it is; on a loss the deals
that moved the most are traced first.

Read 2026-12-05 (`three-deep-18`, control `955047a`, 90,000 deals, seed base
1796456479, `RESHUFFLE=8`; 3.2 hours, not the 3.4 estimated): 6,211 deals
part, 6.9%, and among them the mean is +0.229, with a standard deviation of
17.84 within a deal and 2.44 between deals.  Seat 1 wins 26.24% against the
control's 26.20%.  **Candidate minus control: +0.016 ± 0.006 points a deal,
95% CI [+0.004, +0.027], a win**, 3.2 times the table's +0.005; J beat its
figure 5.7 times.  The standard error came out 0.006, not the 0.005 aimed at,
and the deal count stood as declared.  With candidate `SHALLOW=20 DEEPER=18`
against control `BASELINE_DEEPER=17` at four players at 10 胡, the arms
differ only at 18 cards, so this is what three claims deep at 18 cards adds
on top of the shipped desktop bot: the smallest of the depth gains (J was
+0.034 ± 0.005), and the CI's lower end is near zero.

Nothing ships from this by itself, as declared.  The call is the
maintainer's, against the timing above: the slowest desktop move goes from
237 to 363 ms (native, Apple M4), and the mean over every decision from about
20 to about 24 ms.  On their call `deeper(17)` in `bot` of `web/src/lib.rs`
becomes `deeper(18)` for the desktop; the web is not a candidate.

Shipped on the desktop 2026-12-05, on the maintainer's call, after K's win:
`bot` in `web/src/lib.rs` now calls `ExpectBot::deeper(18)` (was 17) at four
players at 10 胡 with no 底 or 點花 when `search` is on, which covers the
three opponents and the hint in the Tauri window.  There the desktop plays
three claims deep at 16 to 18 cards, two deep at 19 and 20, past its gate
of 15.  Every other table, and the web at every table, is unchanged; at this
table the web stays two deep at 16 to 20 cards.  On the desktop (native, Apple M4; the bot
runs on an engine thread), an 18-card decision becomes the slowest move
(237 ms to 363 ms), and the mean over every decision goes from about 20 to
about 24 ms (computed from the per-card timing rows, not timed as one run).

### L: a budget past the gate, one time limit on both sides of it

Declared 2026-12-05, before any deal of it is counted.

The maintainer said on 2026-12-05 that the player does not see the gate, so
one time limit holds on both sides of it.  It is to be a reasonable time on a
relatively old client (for the web an iPhone 11 or an iPhone 15, for the
desktop a machine about half as fast as this M4), and since the graph past the
gate is light beside the DP, it should dig deeper within that limit.

**The time limit.**  The slowest move takes at most 1 second on the reference
client.  For the desktop the reference client is half the speed of this M4, so
the limit is 500 ms natively on the M4.  For the web it is an iPhone 11 (A13,
2019), chosen over the iPhone 15 because it is the older of the two.  On
Geekbench 6 single-core, an iPhone 11 scores about 1,700, an iPhone 15 (A16)
about 2,570, and the M4 about 3,700.  An iPhone 11 is therefore about 0.46 of
this M4, the same "half an M4" as the desktop's reference, and the limit is
1 s / 2.2 = 455 ms as wasm under node on the M4.  With the iPhone 15 (about
0.69 of the M4) the limit would be about 690 ms.  These are ratios of a CPU
benchmark, not timings of the page on a phone; a phone runs Safari's
JavaScriptCore where node runs V8, and no phone has been timed.

One second is the limit because it separates what ships from what the
maintainer turned down, on both clients.  What ships: the web's slowest move,
the 15-card DP at 332 ms in wasm, is about 0.73 s on the reference client; the
desktop's, three deep at 18 cards at 363 ms native, is about 0.73 s.  What was
turned down: a gate of 16 was 0.78 s in wasm and 0.83 s native on the M4,
about 1.7 s on either reference client (`expectation.md`, D5).

**Confirmed and frozen.**  On 2026-12-05, after this section was declared, the
maintainer confirmed both reference clients: the iPhone 11 for the web (over
the iPhone 15) and half the speed of this M4 for the desktop (a third and a
quarter were also weighed); the limits of 455 ms as wasm and 500 ms natively
on the M4 therefore stand, and the two queued runs are unchanged.  The same
day the maintainer asked for the decisions to be recorded and the
specification frozen: the limit of 1 second, the two reference clients, the
two budgets and the two deal counts are fixed as written here; a change to any
of them is a new declaration, and the limit is also among the iron rules of
`CLAUDE.md`.

**Why a depth by card count leaves the limit unused.**  A fixed depth at a
card count is set by its rare largest graph: in J's native table three deep at
20 cards averages 170 ms and takes 1,025 ms at the slowest, and across the
rows the slowest move is 4 to 6 times the mean.  So the typical decision uses
a small part of the limit: past the gate, as it ships, the desktop averaged
31 ms of its 500 in a scan of 60 rounds and the web 20 ms of its 455 in one
of 100.  By card count alone the limit would allow only
three deep at 16 and 17 cards on the web (422 ms in wasm; J measured it,
+0.034 ± 0.005) and nothing more on the desktop (three deep at 19 cards was
496 ms at the slowest over only 25 decisions, and 1,025 ms at 20).

**The change.**  `Prune::budget`, set through `ExpectBot::budget(n)`, is off
(0) by default; `ab/` takes it as `BUDGET` for the candidate and `expect_time`
as a sixth argument.  The graph is built breadth first, so its nodes come in
layers: the nodes the same number of claims from a root.  (A layer's hands are
not all one size: a general eaten alone costs the hand one card, a meld
three.)  A layer weighs the sum, over its nodes, of the square of each node's
count of cards; a node's cost to expand goes by its claims times its discards.
`shallow` and `deeper` still fix a depth by card count, which is now a floor.
Past it, one more whole layer is expanded for as long as all the layers
expanded so far, the floor's included, weigh the budget or less together.
Whole layers only: every leaf of a graph is the same depth, as in every graph
measured so far.

If the claims run out before the budget does, no leaf is left and the values
are the exact DP's, at any card count.  The gate itself stays at 15: with 15
cards or fewer the graph is whole whatever the budget; past it a hand is
solved exactly only when its whole graph fits the budget.  The doubling of the
slowest move at a gate of 16, which the maintainer turned down, does not come
back, since the slowest move is what the budget bounds.  The budget counts
nodes, not time, so play is the same on every machine and an A/B replays.

Two things were tried on the way.  First, the weight: over the 255 decisions
past the gate in 60 rounds, the time a decision took per unit of the last
layer expanded spread least for the sum of squares (slowest over median 2.3)
against the sum of cards (2.9) and the plain count of nodes (4.3).  Second, a
budget on each layer by itself, rather than on all together: at 4,000,000 over
100 rounds the desktop's mean past the gate was 151 ms and its slowest move
818 ms, because a graph of many layers, each under the budget, costs many
budgets; the budget on all the layers together replaced it.

**Timing.**  Read 2026-12-05, 300 rounds at seed base 1000, Apple M4; the two
runs side by side on separate cores, not through pueue, nothing else running.
Milliseconds.

Desktop, native: `expect_time 300 1000 15 20 18 8000000`

| Cards | Decisions | Mean | p50 | p95 | p99 | Slowest |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Every decision | 2,430 | 82.6 | 43.1 | 266 | 339 | 442 |
| Over 15 | 1,228 | 149 | 142 | 307 | 364 | 442 |
| 15, the gate's DP | 246 | 43.5 | 27.1 | 154 | 208 | 232 |
| 16 | 111 | 90.9 | 60.2 | 246 | 315 | 328 |
| 17 | 433 | 156 | 161 | 307 | 345 | 380 |
| 18 | 189 | 161 | 156 | 314 | 379 | 389 |
| 19 | 25 | 141 | 131 | 263 | 267 | 267 |
| 20 | 470 | 151 | 137 | 321 | 395 | 442 |

Web, wasm under node: `expect_time 300 1000 15 20 0 5000000`

| Cards | Decisions | Mean | p50 | p95 | p99 | Slowest |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Every decision | 2,406 | 73.9 | 46.0 | 223 | 286 | 377 |
| Over 15 | 1,223 | 127 | 126 | 251 | 305 | 377 |
| 15, the gate's DP | 208 | 57.1 | 37.4 | 183 | 309 | 362 |
| 16 | 134 | 90.5 | 71.6 | 220 | 261 | 298 |
| 17 | 422 | 140 | 147 | 239 | 289 | 377 |
| 18 | 190 | 135 | 135 | 256 | 315 | 321 |
| 19 | 28 | 117 | 112 | 218 | 268 | 268 |
| 20 | 449 | 122 | 107 | 268 | 317 | 333 |

The budgets, 8,000,000 for the desktop and 5,000,000 for the web, were picked
from scans of 100 rounds (slowest move: desktop 389 ms at 6,000,000 and 619 ms
at 12,000,000; web 266 ms at 3,000,000, 395 ms at 5,000,000 and 570 ms at
7,000,000) as the round figure that keeps the slowest move under the limit
with a margin.  On the desktop the slowest move is 442 ms, under 500, about
0.88 s on the reference client; as it ships it is 363 ms.  On the web it is
377 ms, under 455, about 0.83 s on an iPhone 11 by the ratio above; as it
ships it is 332 ms, and in this run the 15-card DP alone reached 362 ms.  The
cost is the mean, not the slowest move: over every decision the desktop goes
from about 24 ms to 82.6 ms and the web from 18.1 ms to 73.9 ms.  Past the
gate the slowest move is now about 3 times the mean (442 against 149; 377
against 127), where the depths that ship had it 8 times (247 against 31) and
7 times (131 against 20) in the scans above.

**The prize.**  No figure: batch 3's loss table has no column for a depth that
varies by hand.  For scale, the depth gains so far at this table are I
+0.060 ± 0.005, J +0.034 ± 0.005, K +0.016 ± 0.006, and the exact DP at 16
cards on the web's bot +0.018 ± 0.005 (`expectation.md`, D5).  The web's
candidate reaches J's three deep at 16 and 17 cards, which the web does not
ship, wherever its budget allows; the desktop's sits on top of J and K.

Declaration:

- **Table:** four players at 10 胡, no 底, no 點花.  Every other table keeps
  its depth whatever this reads; the budgets were timed at this table only.
- **Desktop run** (pueue `budget-desktop`): candidate
  `EXPECT=new GATE_CARDS=15 SHALLOW=20 DEEPER=18 BUDGET=8000000`; control
  `BASELINE_EXPECT=new BASELINE_GATE=15 BASELINE_SHALLOW=20
  BASELINE_DEEPER=18`, the desktop's bot as it ships, from `main` HEAD,
  `b973ac3`.
- **Web run** (pueue `budget-web`): candidate
  `EXPECT=new GATE_CARDS=15 SHALLOW=20 BUDGET=5000000`; control
  `BASELINE_EXPECT=new BASELINE_GATE=15 BASELINE_SHALLOW=20`, the web's bot as
  it ships, from the same commit.
- In both, the arms differ only in the budget, the other three seats are
  `HeuristicBot`, the score is the plain score of the deal (`NEXT_DEAL` and
  `DEAL` unset), `RESHUFFLE=8`, and the seed base is the clock when the run
  starts.
- **Deal counts**, fixed from trials of 400 deals at seed base 1, not counted,
  control `b973ac3`, each alone on the machine through the queue, `nice -n19`.
  Each run is sized so that the smallest gain of its kind measured so far is
  clear of zero, and capped at 36 hours of the machine, 72 for the two.
  - Web: **200,000 deals**.  The trial (`budget-web-trial`) played its 400
    deals in 135 seconds, its build included, 0.34 a deal.  It parted on 100,
    25% (among them a mean of +0.379, a standard deviation of 14.19 within a
    deal and 3.55 between deals), seat 1 winning 22.25% against the control's
    21.97%, for +0.095 ± 0.153 points a deal, not counted.  The gain to clear
    is J's +0.034, which this candidate holds wherever its budget reaches
    three deep; a standard error of 0.007 puts it at 4.9 standard errors and
    takes 400 × (0.153 / 0.007)² ≈ 191,000 deals, so 200,000, some 19 hours.
  - Desktop: **230,000 deals**.  The trial (`budget-desktop-trial`) played its
    400 deals in 218 seconds, its build included, 0.55 a deal.  It parted on
    83, 21% (among them a mean of −0.357, a standard deviation of 15.71 within
    a deal and 5.14 between deals), seat 1 winning 21.91% against the
    control's 21.97%, for −0.074 ± 0.172 points a deal, not counted.  The gain
    to clear is K's +0.016; the standard error of 0.005 that J and K aimed at
    would take 400 × (0.172 / 0.005)² ≈ 473,000 deals, some 72 hours, so the
    cap binds: 36 hours play about 237,000 deals, so 230,000, for a standard
    error near 0.007, at which +0.016 is 2.2 standard errors.
  - The web's run is queued first.
- **The knob left off:** read 2026-12-05 (`budget-zero`, the desktop's bot
  with no `BUDGET` against the same control settings, control `b973ac3`, 2,000
  deals, seed base 1796482393, `RESHUFFLE=8`): 0 deals part, +0.000 ± 0.000.
  So `ExpectBot::budget` left off changes no play.

How to read it: each run is read on its own.  With a standard error near 0.007
a gain under about 0.014 reads as insufficient data, which would not mean "no
gain"; on the desktop that is likely unless the budget beats K's gain.  On a
win, `bot` in `web/src/lib.rs` gets `.budget(8_000_000)` when `search` is on
(the desktop) or `.budget(5_000_000)` when it is off (the web), at this table
only, committed when the maintainer asks; the time limit is the maintainer's
rule, so the timing is not a separate call, but a different reference client
or limit (an iPhone 15, say) would mean another budget and its own run.  On
insufficient data or a loss that client stays as it is; on a loss the deals
that moved the most are traced first.  Whatever the web's run reads, J's win
stands for three deep at 16 and 17 cards on the web: at 422 ms in wasm, about
0.93 s on the reference client, it is inside the limit, and whether the web
takes it if the budget does not win is put to the maintainer.  Other tables
are their own runs, each after a win here.

Read 2026-12-07, the web's run (`budget-web`, control `b973ac3`, 200,000
deals, seed base 1796483291, `RESHUFFLE=8`; 16.9 hours, not the 19 estimated):
59,567 deals part, 29.8%, and among them the mean is +0.268, with a standard
deviation of 18.47 within a deal and 3.30 between deals.  Seat 1 wins 26.18%
against the control's 26.00%.  **Candidate minus control: +0.080 ± 0.009
points a deal, 95% CI [+0.062, +0.097], a win**, about 2.4 times J's +0.034
(the gain to clear, as declared), and about 9 standard errors from zero.
The standard error came out 0.009, not the 0.007 aimed at (the trial that
sized the run parted on only 100 deals), and the deal count stood as
declared.  With candidate `EXPECT=new GATE_CARDS=15 SHALLOW=20 BUDGET=5000000`
against control `BASELINE_EXPECT=new BASELINE_GATE=15 BASELINE_SHALLOW=20` at
four players at 10 胡, no 底, no 點花, the arms differ only in the budget,
so this is what a budget of 5,000,000 adds on top of the web's bot as it
ships (two claims deep at 16 to 20 cards): the largest of the depth gains
read at this table (I +0.060 ± 0.005, J +0.034 ± 0.005, K +0.016 ± 0.006),
though those had other controls.  The candidate reaches J's three deep at 16
and 17 cards wherever its budget allows, and this run does not split J's
share from what the budget adds beyond it.  The desktop's run
(`budget-desktop`, 230,000 deals) started 2026-12-06 when this one ended, is
in flight, and is read on its own.

Nothing ships from this by itself, as declared.  The call is the maintainer's,
against the timing in the tables above (wasm under node, Apple M4): the
slowest move goes from 332 to 377 ms, under the 455 ms limit (about 0.83 s on
an iPhone 11 by the benchmark ratio, no phone timed), and the mean over every
decision from 18.1 to 73.9 ms.  On their call `bot` in `web/src/lib.rs` gets
`.budget(5_000_000)` when `search` is off (the web), at this table only.  The
question the declaration kept in reserve, whether the web takes J's three
deep at 16 and 17 cards if the budget does not win, does not arise.

Shipped on the web 2026-12-07, on the maintainer's call, after L's win there:
`bot` in `web/src/lib.rs` now calls `ExpectBot::budget(5_000_000)` (was 0,
off) at four players at 10 胡 with no 底 or 點花 when `search` is off,
which is the web's hint only (the web's opponents are `HeuristicBot`s).
There, past its gate of 15, the web's hint plays a graph at least two claims
deep at 16 to 20 cards, as before, and whole layers deeper for as long as the
layers expanded weigh 5,000,000 or less together; a hand whose claims run out
inside the budget is solved exactly.  Timed as wasm under node on an Apple M4
over 300 rounds (`expect_time 300 1000 15 20 0 5000000`), the slowest move
goes from 332 ms to 377 ms, under the 455 ms limit (about 0.83 s on an
iPhone 11 by the Geekbench ratio; no phone has been timed); the mean over
every decision goes from 18.1 ms to 73.9 ms, and past the gate the mean is
127 ms (the page is also the mobile client, where the hint blocks the main
thread).  Every other table on the web, and the desktop at every table, is
unchanged.  The desktop's own run (pueue `budget-desktop`, budget 8,000,000,
230,000 deals) was read 2026-12-08, a win (below); until the maintainer
asks, the desktop keeps three claims deep at 16 to 18 cards and two deep at
19 and 20.

Read 2026-12-08, the desktop's run (`budget-desktop`, control `b973ac3`,
230,000 deals, seed base 1796544291, `RESHUFFLE=8`; 28.9 hours, not the 36
estimated): 55,740 deals part, 24.2%, and among them the mean is +0.170, with
a standard deviation of 18.25 within a deal and 3.10 between deals.  Seat 1
wins 26.20% against the control's 26.10%.  **Candidate minus control: +0.041
± 0.007 points a deal, 95% CI [+0.027, +0.056], a win**, about 2.6 times K's
+0.016 (the gain to clear, as declared) and about 6 standard errors from zero;
the standard error came out at the 0.007 aimed at.  The arms are candidate
`EXPECT=new GATE_CARDS=15 SHALLOW=20 DEEPER=18 BUDGET=8000000` against control
`BASELINE_EXPECT=new BASELINE_GATE=15 BASELINE_SHALLOW=20 BASELINE_DEEPER=18`,
four players at 10 胡, no 底, no 點花.  Because the arms differ only in the
budget, this is what a budget of 8,000,000 adds on top of the desktop's bot as
it ships (three claims deep at 16 to 18 cards, two deep at 19 and 20).  That
is about half the web's +0.080; the desktop's control was already deeper, so
less was left to gain.

Nothing ships from this by itself, as declared.  The call is the maintainer's,
against the timing in the tables above (native, Apple M4): the slowest move
goes from 363 to 442 ms, under the desktop's 500 ms limit; the mean over every
decision goes from about 24 to 82.6 ms.  On their call, `bot` in
`web/src/lib.rs` gets `.budget(8_000_000)` when `search` is on (the desktop),
at this table only.

Shipped on the desktop 2026-12-08, on the maintainer's call, after L's win
there: `bot` in `web/src/lib.rs` now calls `ExpectBot::budget(8_000_000)`
(was 0, off) at four players at 10 胡 with no 底 or 點花 when `search` is
on, which is the desktop's three opponents and its hint in the Tauri window.
There, past the gate of 15, they play a graph three claims deep at 16 to 18
cards and two deep at 19 and 20, as before, and whole layers deeper for as
long as the layers expanded weigh 8,000,000 or less together; a hand whose
claims run out inside the budget is solved exactly.  Timed natively on an
Apple M4 (`expect_time 300 1000 15 20 18 8000000`), the slowest move rose
from 363 ms to 442 ms, under the 500 ms limit (1 second on a machine half
this M4), and the mean over every decision from about 24 ms to 82.6 ms.
Every other desktop table is unchanged.  The web keeps its 5,000,000.

### M: the web's budget at tables of two and three

Declared 2026-12-07, before any deal of it is played or timed.

Section L declared that other tables are their own runs, each after a win.
L's run on the web won at four players at 10 胡 (+0.080 ± 0.009) and shipped
there on 2026-12-07 with a budget of 5,000,000.  M is the web's tables of two
and of three players at 10 胡, no 底, no 點花.  It does not wait on the
desktop's run of L (`budget-desktop`, in flight), which is another client.

Today these tables play `(10, 17)` in `bot` (`web/src/lib.rs`): the exact DP
with 10 cards or fewer, a graph two claims deep at 11 to 17 cards (section H)
and one claim deep at 18 to 20.  The gate stays at 10 at these tables.  With
a budget, the depths by card count stay as a floor; past it whole layers are
expanded for as long as the layers expanded weigh the budget or less
together, and a hand whose claims run out inside the budget is solved
exactly.  With a gate of 10 that reaches hands of 11 to 15 cards too, the
ones a gate of 15 solves at four players, where opening the gate from 10 to
15 was +0.141 ± 0.010 (`expectation.md`, D4).  There is no figure for the
prize: the loss tables have no column for a depth that varies by hand.  For
scale, H's gains at these tables were +0.081 ± 0.012 at two players and
+0.105 ± 0.020 at three.

This declaration covers the timing and the trials.  The counted runs are
declared here, with their budgets and deal counts, once those are read and
before the runs are queued, as H's were.

Declaration:

- **Tool change:** `expect_time` takes a seventh argument, the table's size
  (default 4), at 10 胡, the leaves read from that table's `Eval::of`.  At
  four players it plays as before.  It is a measuring tool; no bot's code
  changes, and L already read the knob left off as 0 deals parting.
- **Timing:** as wasm under node (`wasm32-wasip1`),
  `expect_time 300 1000 10 17 0 <budget> <players>`, for 2 and 3 players,
  each at budget 0 (as it ships), 3,000,000, 5,000,000 and 8,000,000: eight
  timings, one after another, alone on the machine through the queue,
  `nice -n19`, on the Apple M4.  The limit is L's: a slowest move of 455 ms
  as wasm on the M4, 1 second on an iPhone 11.
- **Choosing the budget:** each table on its own: the largest of the three
  whose slowest move over the 300 rounds is under 455 ms with a margin, as
  L's was picked (377 ms at four players).  If none fits, that table has no
  candidate.  If 8,000,000 fits with room to spare, a larger budget is another
  scan, declared then.
- **Trials:** 400 deals at seed base 1, not counted, at each table for each
  of the three budgets, so that whichever is picked has its trial.  Candidate
  `PLAYERS=<n> EXPECT=new GATE_CARDS=10 SHALLOW=17 BUDGET=<b>`; control
  `BASELINE_EXPECT=new BASELINE_GATE=10 BASELINE_SHALLOW=17`, the web's bot
  as it ships at that table, from `main` HEAD, `3742823`.  The arms differ
  only in the budget.  The other seats are `HeuristicBot`, the score is the
  plain score of the deal, `RESHUFFLE=8`.
- **Counted runs, to come:** one a table at its chosen budget, the arms as in
  the trial, the seed base the clock at its start.  Its deal count is the
  fewest, in whole tens of thousands, that brings the standard error to 0.015
  by its trial, about a fifth of L's +0.080 at four players; capped at 36
  hours of the machine a run, as L's were.
- **Queue:** one pueue task, `web-budget-small`, from one frozen copy of the
  working tree (`target/budget-small/batch.sh`): the eight timings, then the
  six trials.  It is queued behind `budget-desktop`.

How to read it: a win ships nothing by itself.  The call is the maintainer's
against the timing, as at four players, where the mean over every decision
went from 18.1 ms to 73.9 ms; the page is also the mobile client, where the
hint blocks the main thread.  On insufficient data or a loss that table stays
as it is; on a loss the deals that moved the most are traced first.

Read 2026-12-08, the timings and the trials (`web-budget-small`, control
`3742823`; 38 minutes in all).  None of it is counted.  The timings are wasm
under node on the Apple M4, `expect_time 300 1000 10 17 0 <budget> <players>`,
seed base 1000, 300 rounds, times in ms over every decision, against the limit
of 455 ms:

| Players | Budget | Mean | p99 | Slowest |
| ---: | ---: | ---: | ---: | ---: |
| 2 | 0 (as it ships) | 3.54 | 24.09 | 41.66 |
| 2 | 3,000,000 | 37.59 | 148.50 | 208.07 |
| 2 | 5,000,000 | 59.11 | 232.91 | 319.92 |
| 2 | 8,000,000 | 89.25 | 381.31 | 563.63 |
| 3 | 0 (as it ships) | 3.33 | 23.25 | 42.59 |
| 3 | 3,000,000 | 41.85 | 162.24 | 246.26 |
| 3 | 5,000,000 | 66.23 | 266.90 | 364.77 |
| 3 | 8,000,000 | 99.77 | 426.06 | 534.13 |

8,000,000 breaks the limit at both tables (564 and 534 ms).  5,000,000 is the
largest that fits, at 320 ms at two players and 365 ms at three, about 0.70 s
and 0.79 s on an iPhone 11 by the benchmark ratio (no phone timed), both with
more margin than the 377 ms that shipped at four players.  I therefore take a
budget of 5,000,000 at both tables, which is also the web's budget at four.
The cost is in the mean: from about 3.5 ms to 59 ms at two players and from
3.3 to 66 ms at three, on a page that is also the mobile client.

The trials are 400 deals each at seed base 1, `RESHUFFLE=8`, not counted,
every one straddling 0 as a trial of 400 must:

| Players | Budget | Deals that part | Candidate minus control |
| ---: | ---: | ---: | ---: |
| 2 | 3,000,000 | 212 | −0.013 ± 0.153 |
| 2 | 5,000,000 | 228 | +0.075 ± 0.149 |
| 2 | 8,000,000 | 236 | +0.098 ± 0.151 |
| 3 | 3,000,000 | 228 | +0.091 ± 0.227 |
| 3 | 5,000,000 | 239 | +0.176 ± 0.232 |
| 3 | 8,000,000 | 244 | +0.279 ± 0.236 |

Declared 2026-12-08, before any deal of them is played: **the counted runs.**

- `web-budget-2`: two players, candidate
  `PLAYERS=2 EXPECT=new GATE_CARDS=10 SHALLOW=17 BUDGET=5000000`, control
  `BASELINE_EXPECT=new BASELINE_GATE=10 BASELINE_SHALLOW=17`,
  **40,000 deals**.  The trial's standard error of 0.149 at 400 deals takes
  400 × (0.149 / 0.015)² ≈ 39,500 deals to reach 0.015.
- `web-budget-3`: three players, the same with `PLAYERS=3`, **100,000 deals**.
  400 × (0.232 / 0.015)² ≈ 95,700.
- Both: `RESHUFFLE=8`, the seed base the clock at each start, the other seats
  `HeuristicBot`, the plain score of the deal, queued through `ab/queue.sh`,
  two's first, behind `eight-base-desktop-2`.  The control is `main` HEAD when
  they are queued, the commit of this declaration, whose bots play as
  `3742823`'s do (only docs, a comment and the harness have changed since).
- Time: the trials were not timed one by one.  The whole task, eight timings
  and six trials of 400 deals, took 38 minutes, so a deal costs under 0.94
  seconds even if the timings had taken none of it; that bounds the runs at
  about 10 hours and 26 hours, inside the cap of 36 hours each.
- Reading: as declared above.  Each run is read on its own; a win ships
  nothing by itself, and at a standard error of 0.015 a gain under about 0.03
  reads as insufficient data, which is not "no gain".

Read 2026-12-09, the web's two-player run (`web-budget-2`, control `7785706`,
40,000 deals declared before the data, seed base 1796690830, `RESHUFFLE=8`;
3.6 hours on another machine, Linux x86_64 with 16 cores, against the M4's
estimated bound of about 10 hours): 22,396 deals part, 56.0%, and among them
the mean is +0.140, with a standard deviation of 9.67 within a deal and 1.42
between deals.  Seat 1 wins 50.91% against the control's 50.52%.  **Candidate
minus control: +0.078 ± 0.014 points a deal, 95% CI [+0.051, +0.106], a win**,
between 5 and 6 standard errors from zero; the standard error aimed at was
0.015.  The score does not depend on the machine: the budget counts node
weight, not time.  The arms are candidate
`PLAYERS=2 EXPECT=new GATE_CARDS=10 SHALLOW=17 BUDGET=5000000` against control
`BASELINE_EXPECT=new BASELINE_GATE=10 BASELINE_SHALLOW=17`, two players at
10 胡, no 底, no 點花.  Because the arms differ only in the budget, this is
what a budget of 5,000,000 adds on top of the web's bot as it ships at this
table (exact DP at 10 cards or fewer, two claims deep at 11 to 17, one deep
at 18 to 20).  For scale, H's gain at this table was +0.081 ± 0.012 against
its own, earlier control; L's on the web at four players was +0.080 ± 0.009.

Nothing ships from this by itself, as declared.  The call is the maintainer's,
against the timing in the table above (wasm under node on an Apple M4): the
slowest move goes from 41.66 to 319.92 ms, under the 455 ms limit (about
0.70 s on an iPhone 11 by the benchmark ratio, no phone timed); the mean over
every decision goes from 3.54 to 59.11 ms.  The page is also the mobile
client, where the hint blocks the main thread.  On their call, `bot` in
`web/src/lib.rs` gets `.budget(5_000_000)` at this table when `search` is off
(the web).  The three-player run, `web-budget-3`, is read on its own.

Read 2026-12-09, the three-player run (`web-budget-3`, control `7785706`,
100,000 deals declared before the data, seed base 1796698820, `RESHUFFLE=8`,
on the Apple M4; 13.6 hours against an estimated bound of about 26 hours):
59,773 deals part, 59.8%; among them the mean is +0.252, standard deviation
15.50 within a deal and 2.40 between deals.  Seat 1 wins 34.35% against the
control's 33.88%.  **Candidate minus control: +0.150 ± 0.015 points a deal,
95% CI [+0.122, +0.179], a win**, about 10 standard errors from zero; the
standard error came out at the 0.015 aimed at.  The arms are candidate
`PLAYERS=3 EXPECT=new GATE_CARDS=10 SHALLOW=17 BUDGET=5000000` against control
`BASELINE_EXPECT=new BASELINE_GATE=10 BASELINE_SHALLOW=17`, three players at
10 胡, no 底, no 點花.  Because the arms differ only in the budget, this is
what a budget of 5,000,000 adds on top of the web's bot as it ships at this
table (exact DP at 10 cards or fewer, two claims deep at 11 to 17, one deep
at 18 to 20).  For scale, that is about twice the +0.078 ± 0.014 of
`web-budget-2` at two players above; H's gain at this table was +0.105 ± 0.020
against its own, earlier control, and L's on the web at four players was
+0.080 ± 0.009.

Nothing ships from this by itself, as declared.  The call is the maintainer's,
against the timing in the table above (wasm under node, Apple M4): the slowest
move goes from 42.59 to 364.77 ms, under the 455 ms limit (about 0.79 s on an
iPhone 11 by the benchmark ratio, no phone timed); the mean over every
decision goes from 3.33 to 66.23 ms, and the page is also the mobile client,
where the hint blocks the main thread.  On their call, `bot` in
`web/src/lib.rs` gets `.budget(5_000_000)` at this table when `search` is off
(the web).  With this, both of M's runs are read and both are wins.

Shipped on the web 2026-12-09, on the maintainer's call, after M's wins at
both tables: `bot` in `web/src/lib.rs` now calls
`ExpectBot::budget(5_000_000)` (was 0, off; the same budget as the web's at
four players) at two and three players at 10 胡 with no 底 or 點花 when
`search` is off, which is the web's hint only (the web's opponents are
`HeuristicBot`s).  The gate stays at 10 at these tables.  Past it the hint
plays a graph two claims deep at 11 to 17 cards and one deep at 18 to 20, as
before, and whole layers deeper for as long as the layers expanded weigh
5,000,000 or less together; a hand whose claims run out inside the budget is
solved exactly.  The A/B gains are +0.078 ± 0.014 points a deal at two
players and +0.150 ± 0.015 at three.  Timed as wasm under node on an Apple M4
over 300 rounds (`expect_time 300 1000 10 17 0 5000000 <players>`), the
slowest move goes from 41.66 to 319.92 ms at two players and 42.59 to 364.77
ms at three, under the 455 ms limit (about 0.70 and 0.79 s on an iPhone 11 by
the Geekbench ratio; no phone has been timed); the mean over every decision
goes from 3.54 to 59.11 ms and 3.33 to 66.23 ms (the page is also the mobile
client, where the hint blocks the main thread).  Every other table on the web,
and the desktop at every table, is unchanged.

### N: the desktop's budget at tables of two and three

Declared 2026-12-09, after the timing below and before any deal of it is
played.

Section L declared that other tables are their own runs.  L won on the
desktop at four players at 10 胡 (+0.041 ± 0.007, budget 8,000,000), and M
won on the web at two (+0.078 ± 0.014) and three (+0.150 ± 0.015) players
with a budget of 5,000,000; all have shipped.  N is the desktop's tables of
two and of three players at 10 胡, no 底, no 點花.

Today the desktop plays `(15, 17)` there in `bot` (`web/src/lib.rs`): the
exact DP at 15 cards or fewer, a graph two claims deep at 16 and 17 cards,
and one claim deep at 18 to 20, with no budget.  On the desktop this bot is
the opponents as well as the hint.  The gate stays at 15.  With a budget,
those depths stay as a floor; past it whole layers are expanded for as long
as the layers expanded weigh the budget or less together, and a hand whose
claims run out inside the budget is solved exactly.  There is no figure for
the prize.  M's gains do not carry over: the web's gate at these tables is
10, so M's budget also reached hands of 11 to 15 cards, which the desktop
already solves exactly.  N's reaches only 16 to 20 cards.

Timing, read 2026-12-09 (pueue `desktop-budget-small-time`, at commit
`369fb66`, native on the Apple M4, alone through the queue, `nice -n19`, 20
minutes for all eight): `expect_time 300 1000 15 17 0 <budget> <players>`,
300 rounds, seed base 1000, ms over every decision.  The limit is L's for the
desktop: a slowest move of 500 ms natively on the M4, 1 second on a machine
half as fast.

| Players |          Budget |   Mean |    p99 | Slowest |
|--------:|----------------:|-------:|-------:|--------:|
|       2 | 0 (as it ships) |   7.38 |  83.46 |  360.41 |
|       2 |       5,000,000 |  43.58 | 180.31 |  371.93 |
|       2 |       8,000,000 |  66.12 | 280.45 |  380.19 |
|       2 |      12,000,000 |  92.29 | 417.18 |  582.10 |
|       3 | 0 (as it ships) |   9.38 | 111.42 |  305.33 |
|       3 |       5,000,000 |  51.04 | 210.95 |  320.77 |
|       3 |       8,000,000 |  75.63 | 316.76 |  437.23 |
|       3 |      12,000,000 | 105.33 | 472.03 |  634.33 |

12,000,000 breaks the limit at both tables; 8,000,000 is the largest of those
timed that fits, 380 ms at two and 437 ms at three, about 0.76 s and 0.87 s
on the reference client, and is the desktop's budget at four players (442 ms).
Nothing between 8,000,000 and 12,000,000 was timed.  The maintainer chose
8,000,000 for both tables on 2026-12-09.  The cost is in the mean: 7.38 to
66.12 ms at two, 9.38 to 75.63 ms at three.

This declaration covers the trials.  The counted runs' deal counts are
declared here once the trials are read and before those runs are queued.

Declaration:

- **Arms:** candidate
  `PLAYERS=<n> EXPECT=new GATE_CARDS=15 SHALLOW=17 BUDGET=8000000`; control
  `BASELINE_EXPECT=new BASELINE_GATE=15 BASELINE_SHALLOW=17`, the desktop's
  bot as it ships at that table, from `main` HEAD, `369fb66`.  The arms
  differ only in the budget.  The other seats are `HeuristicBot`, the score
  is the plain score of the deal, `RESHUFFLE=8`.
- **Trials:** 400 deals at seed base 1, not counted, one at each table, pueue
  `desktop-budget-2-trial` and `desktop-budget-3-trial`, queued through
  `ab/queue.sh`, two's first.  They give the standard error and the time a
  deal, nothing else; they do not change the budget.
- **Counted runs, to come:** one a table, the arms as in the trial, the seed
  base the clock at its start.  Its deal count is the fewest, in whole tens
  of thousands, that brings the standard error to 0.010 by its trial, about a
  quarter of L's +0.041 on the desktop at four players; capped at 36 hours of
  the machine a run by the trial's time a deal, as L's were.  Finer than M's
  0.015 because the gain may be smaller here.

How to read it: each table on its own; a CI above 0 is a win.  A win ships
nothing by itself: the call is the maintainer's.  On their call `bot` gets
`.budget(8_000_000)` at that table when `search` is on.  At a standard error
of 0.010 a gain under about 0.02 reads as insufficient data, which is not
"no gain".  On insufficient data or a loss the table stays as it is; on a
loss the deals that moved the most are traced first.  The web is not touched.

Read 2026-12-09, the trials (pueue `desktop-budget-2-trial` and
`desktop-budget-3-trial`, control `369fb66`, 400 deals each at seed base 1,
`RESHUFFLE=8`, on the Apple M4, builds included in the times):

| Players | Deals that part | Candidate minus control | Seconds |
| ------: | --------------: | ----------------------: | ------: |
|       2 |             193 |          +0.114 ± 0.123 |     246 |
|       3 |             200 |          +0.223 ± 0.210 |     253 |

None of it is counted; both straddle 0, as a trial of 400 is expected to.

Declared 2026-12-09, before any deal of them is played: **the counted runs.**

- `desktop-budget-2`: two players, candidate
  `PLAYERS=2 EXPECT=new GATE_CARDS=15 SHALLOW=17 BUDGET=8000000`, control
  `BASELINE_EXPECT=new BASELINE_GATE=15 BASELINE_SHALLOW=17`,
  **70,000 deals**.  400 × (0.123 / 0.010)² ≈ 60,500, rounded up to whole
  tens of thousands.  At 0.62 seconds a deal, about 12 hours on the M4.

- `desktop-budget-3`: three players, the same with `PLAYERS=3`,
  **180,000 deals**.  400 × (0.210 / 0.010)² ≈ 176,400.  At 0.63 seconds a
  deal, about 32 hours on the M4.

- Both: inside the cap of 36 hours a run; `RESHUFFLE=8`, seed base the clock
  at each start, other seats `HeuristicBot`, plain score of the deal, to be
  queued through `ab/queue.sh`, two's first.  Control is `main` HEAD when
  they are queued, whose bots must play as `369fb66`'s do.

- Queued 2026-12-09 on the maintainer's word, pueue `desktop-budget-2` then
  `desktop-budget-3`, control `c5d09dd`, which differs from `369fb66` only in
  this document.

- Reading: as declared above, each run on its own.

Read 2026-12-09, the desktop's two-player run (pueue `desktop-budget-2`,
control `c5d09dd`, which plays as `369fb66` and differs from it only in this
document, 70,000 deals declared before the data, seed base 1796756191,
`RESHUFFLE=8`; 13.3 hours on the Apple M4 through the queue at `nice -n19`,
against an estimate of about 12): 33,333 of 70,000 deals part, 47.6%, and among
them the mean is +0.157, with a standard deviation of 9.53 within a deal and
1.29 between deals.  Seat 1 wins 51.27% against the control's 50.91%.
**Candidate minus control: +0.075 ± 0.009 points a deal, 95% CI [+0.056,
+0.093], a win**, about 8 standard errors from zero; the standard error aimed
at was 0.010.  The arms are candidate `PLAYERS=2 EXPECT=new GATE_CARDS=15
SHALLOW=17 BUDGET=8000000` against control `BASELINE_EXPECT=new
BASELINE_GATE=15 BASELINE_SHALLOW=17`, two players at 10 胡, no 底, no 點花,
with `HeuristicBot` in the other seat.  Because the arms differ only in the
budget, this is what a budget of 8,000,000 adds on top of the desktop's bot as
it ships at this table (exact DP at 15 cards or fewer, two claims deep at 16
and 17, one deep at 18 to 20).  For scale, M's gain on the web at this table
was +0.078 ± 0.014 with a budget of 5,000,000 and a gate of 10, and L's on the
desktop at four players was +0.041 ± 0.007.  The declaration said M's gains
need not carry over because the desktop already solves 11 to 15 cards exactly;
the gain here is about the same size as M's anyway.

Nothing ships from this by itself, as declared.  The call is the maintainer's,
against the timing in the table above (native on the Apple M4): the slowest
move goes from 360.41 to 380.19 ms, under the 500 ms limit (about 0.76 s on the
reference client, a machine half as fast); p99 goes from 83.46 to 280.45 ms;
the mean over every decision goes from 7.38 to 66.12 ms.  On the desktop this
bot is the opponents as well as the hint.  On their call, `bot` in
`web/src/lib.rs` gets `.budget(8_000_000)` at this table when `search` is on
(the desktop).  The web is not touched.  The three-player run,
`desktop-budget-3` (180,000 deals), is in flight and is read on its own.

Shipped on the desktop 2026-12-09, on the maintainer's call, after N's win at
two players: `bot` in `web/src/lib.rs` now calls
`ExpectBot::budget(8_000_000)` (was 0, off; the same budget as the desktop's
at four players) at two players at 10 胡 with no 底 or 點花 when `search` is
on, which is the desktop, where this bot is the opponents as well as the
hint.  The gate stays at 15.  Past it the bot plays a graph two claims deep
at 16 and 17 cards and one deep at 18 to 20, as before, and whole layers
deeper for as long as the layers expanded weigh 8,000,000 or less together; a
hand whose claims run out inside the budget is solved exactly.  The A/B gain
is +0.075 ± 0.009 points a deal (95% CI [+0.056, +0.093], a win; seat 1 wins
51.27% against 50.91%, 33,333 of 70,000 deals parting).  Timed natively on an
Apple M4 over 300 rounds (`expect_time 300 1000 15 17 0 8000000 2`), the
slowest move goes from 360.41 to 380.19 ms, under the 500 ms limit (about
0.76 s on the reference client, a machine half as fast as the M4), p99 from
83.46 to 280.45 ms, and the mean over every decision from 7.38 to 66.12 ms.
The three-player run was still in flight, so the desktop at three players is
unchanged and waits for its own run (pueue `desktop-budget-3`, 180,000
deals).  Every other table on the desktop, and the web at every table, is
unchanged.

Read 2026-12-11, the desktop's three-player run (pueue `desktop-budget-3`,
control `c5d09dd`, which plays as `369fb66` and differs from it only in this
document, 180,000 deals declared before the data, seed base 1796803912,
`RESHUFFLE=8`; 33.1 hours on the Apple M4 through the queue at `nice -n19`,
against an estimate of about 32): 88,967 of 180,000 deals part, 49.4%, and
among them the mean is +0.262, with a standard deviation of 15.60 within a deal
and 2.19 between deals.  Seat 1 wins 34.37% against the control's 33.97%.
**Candidate minus control: +0.130 ± 0.010 points a deal, 95% CI [+0.110,
+0.149], a win**, about 13 standard errors from zero; the standard error came
out at the 0.010 aimed at.  The arms are candidate `PLAYERS=3 EXPECT=new
GATE_CARDS=15 SHALLOW=17 BUDGET=8000000` against control `BASELINE_EXPECT=new
BASELINE_GATE=15 BASELINE_SHALLOW=17`, three players at 10 胡, no 底,
no 點花, with `HeuristicBot` in the other seats.  Because the arms differ only
in the budget, this is what a budget of 8,000,000 adds on top of the desktop's
bot as it ships at this table (exact DP at 15 cards or fewer, two claims deep
at 16 and 17, one deep at 18 to 20).  For scale, N's two-player run above was
+0.075 ± 0.009, M's gain on the web at three players was +0.150 ± 0.015
(budget 5,000,000, gate 10), and L's on the desktop at four players was
+0.041 ± 0.007.  As at two players, the gain is close to M's although the
desktop already solves 11 to 15 cards exactly.

Nothing ships from this by itself, as declared.  The call is the maintainer's,
against the timing in the table above (native on the Apple M4): the slowest
move goes from 305.33 to 437.23 ms, under the 500 ms limit (about 0.87 s on
the reference client, a machine half as fast), p99 from 111.42 to 316.76 ms,
and the mean over every decision from 9.38 to 75.63 ms.  On their call, `bot`
in `web/src/lib.rs` gets `.budget(8_000_000)` at three players too when
`search` is on (the desktop), as it already has at two and four.  The web is
not touched.  This closes N's runs.

Shipped on the desktop 2026-12-11, on the maintainer's call, after N's win at
three players: `bot` in `web/src/lib.rs` now calls
`ExpectBot::budget(8_000_000)` (was 0, off; the same budget as the desktop's
at four and two players) at three players at 10 胡 with no 底 or 點花 when
`search` is on, which is the desktop, where this bot is the opponents as well
as the hint.  The gate stays at 15.  Past it the bot plays a graph two claims
deep at 16 and 17 cards and one deep at 18 to 20, as before, and whole layers
deeper for as long as the layers expanded weigh 8,000,000 or less together; a
hand whose claims run out inside the budget is solved exactly.  The A/B gain
is +0.130 ± 0.010 points a deal (95% CI [+0.110, +0.149], a win; seat 1 wins
34.37% against 33.97%, 88,967 of 180,000 deals parting).  Timed natively on an
Apple M4 over 300 rounds (`expect_time 300 1000 15 17 0 8000000 3`), the
slowest move goes from 305.33 to 437.23 ms, under the 500 ms limit (about
0.87 s on the reference client, a machine half as fast as the M4), p99 from
111.42 to 316.76 ms, and the mean over every decision from 9.38 to 75.63 ms.
With this the desktop has the budget at every table of 10 胡 with no 底 or
點花 (four, three and two players), and N is closed.  The desktop's other
tables (8 胡, 底, 點花) and the web at every table are unchanged.

### O: the lower tier natively, for the desktop's calibration

Agreed with the maintainer 2026-12-09, not built yet: the desktop is to time
itself at launch and choose one of two tiers, both already A/B'd, never a
scaled budget.  The upper tier is the desktop's bot, `bot(rules, true)` in
`web/src/lib.rs`, on a machine at least half as fast as the Apple M4.  The
lower tier is the web's parameters, `bot(rules, false)`, run natively.  No
user-facing knobs.  This section is only the timing that says how slow a
machine the lower tier carries inside the 1 second limit on the slowest move.

Timing, read 2026-12-11: pueue `calibrate-time` at commit `0fb0a56`, native
release build on the Apple M4, alone through the queue:
`expect_time 300 1000 <gate> <deep> 0 5000000 <players>` (300 rounds, seed
base 1000, 10 胡, ms over every decision).

| Players | Gate | Deep | Decisions |  Mean |    p99 | Slowest |
| ------: | ---: | ---: | --------: | ----: | -----: | ------: |
|       4 |   15 |   20 |      2448 | 52.33 | 214.36 |  273.80 |
|       3 |   10 |   17 |      2510 | 51.71 | 215.19 |  264.88 |
|       2 |   10 |   17 |      2856 | 44.56 | 186.85 |  253.51 |

The slowest move is 274 ms at worst, so the lower tier keeps the 1 second
limit on a machine down to about 0.27 of the M4 natively.  Below that nothing
measured fits; what such a machine gets is not decided.  As wasm under node
the same parameters took 377, 365 and 320 ms (L, M), so native is about 0.7
of the wasm time at four and three players and about 0.8 at two.

The task's first pass is discarded.  Its two-player run read a slowest move
of 597.48 ms because a commit and a worktree removal ran beside it; its
four- and three-player runs read 266.71 and 257.42 ms.  The task was
restarted in place with the machine quiet, and the table is the second pass.

Nothing changes play; no A/B is owed by this timing.  The calibration, once
built, owes `ab/run.sh` reading zero deals that part.

Built 2026-12-11: at launch the desktop client times the machine on the engine
thread while the window opens, so the window does not wait (about 70 ms on an
Apple M4), and picks one of two A/B-verdicted tiers for the three opponents and
the hint, with no scaled budget and no user setting.  The probe runs the lower
tier's bot on one fixed decision (the hint for the dealer's first discard of 21
cards at four players, seed 2, on a fresh game) three times and takes the
fastest.  On the Apple M4 in a release build it takes 22.8 ms (five readings
between 22.7 and 23.0 ms), stored as `M4` in `tauri/src/main.rs` and re-timed
with `cargo test --release -- --nocapture probe` in `tauri/` after any change
to the bot behind it.  At or below twice `M4` (45.6 ms), the client picks the
upper tier, `bot(rules, true)` in `web/src/lib.rs`, as before: at least half an
Apple M4, the reference under which every slowest move of that bot stays within
1 second, so nothing changes in play on such machines.  Above that it picks the
lower tier, `bot(rules, false)` run natively with searching `ExpectBot`
opponents (the web seats `HeuristicBot`s), whose slowest native move is 274 ms
on the M4, keeping the 1 second limit down to about 0.27 of the M4.  The API
adds `full` to `WebGame::searching(seed, settings, full)`; `WebGame::new` and
the web are unchanged.  One tier holds for the launch, so a seed replays within
a launch, and the choice is written as one line to standard error (probe time,
`M4`, chosen bot).  Accepted limits: nothing is remembered between launches, so
a machine at the border may change tier from one launch to the next; throttling
after launch is not seen; a debug build is slower than the release build `M4`
was timed in and may pick the lower tier.  The harness reads zero deals that
part (pueue `calibration-zero`, control `ac3ba4b`, 2,000 deals declared before
the data, seed base 1796924394, `RESHUFFLE=8`: 0 part), as it must: `ab/`
measures the engine crate, which this change does not touch, so the reading
says only that; the tiers themselves are the bots of L, M and N.

### P: the web's budget at four players at 8 胡

Declared 2026-12-11, before any deal of it is played or timed.

The maintainer asked for this on 2026-12-11 ("Go with item 1, 8 胡 at four
players on the web").  The budget (`ExpectBot::budget`, section L) is on in
`bot` (`web/src/lib.rs`) only at 10 胡 with no 底 and no 點花: 5,000,000 on
the web at four, three and two players (L, M), 8,000,000 on the desktop
(L, N).  Section L said that other tables are their own runs.  Every 8 胡
table and every table under a 底 or 點花 has a budget of 0 on both clients.
P is one table on one client: the web, four players, 8 胡, no 底, no 點花.

Today that table plays `(10, 0)` in `bot`: the exact DP with 10 cards or
fewer, and past that gate a graph one claim deep at 11 to 20 cards, its
leaves read from `Eval::of`, which at this table is four's 8-胡 table
(`src/eval-16-8.bin`), under `ExpectBot::new`'s 8-胡 `Outlook` (wired in for
the web 2026-12-01, `doc/variants.md`, "Tables for four and three players at
8 胡").  It has neither H's depth (two deep to 17) nor the gate of 15 and
depth of 20 the web has at four players at 10 胡.  With a budget, the depths
by card count stay as a floor; past them whole layers are expanded while the
layers expanded weigh the budget or less together, and a hand whose claims
run out inside the budget is solved exactly.  With a gate of 10 that reaches
hands of 11 to 15 cards too.  There is no figure for the prize.  For scale,
L on the web at four players at 10 胡 was +0.080 ± 0.009; M was
+0.078 ± 0.014 at two players and +0.150 ± 0.015 at three, both from a gate
of 10 as here but from two deep to 17, where this table starts one deep.
The arms differ only in the budget; raising the floor instead (deep 17 or
20, or the gate to 15) is not part of P and would be its own run.

This declaration covers the timing and the trials.  The counted run is
declared here, with its budget and deal count, once those are read and
before it is queued, as M's were.

Declaration:

- **Tool change:** `examples/expect_time` takes an eighth argument, the 胡
  to win (default 10), the leaves read from that table's `Eval::of`.  With
  it left out it plays as before.  It is a measuring tool; no bot's code
  changes.
- **Timing:** as wasm under node (`wasm32-wasip1`),
  `expect_time 300 1000 10 0 0 <budget> 4 8`, at budget 0 (as it ships),
  3,000,000, 5,000,000 and 8,000,000: four timings, one after another, alone
  on the machine through the queue, `nice -n19`, on the Apple M4.  The limit
  is the iron rule's: a slowest move of 455 ms as wasm on the M4, 1 second
  on an iPhone 11.
- **Choosing the budget:** the largest of the three whose slowest move over
  the 300 rounds is under 455 ms with a margin, as L's and M's were picked.
  If none fits, there is no candidate and the table stays.  If 8,000,000
  fits with room to spare, a larger budget is another scan, declared then.
- **Trials:** 400 deals at seed base 1, not counted, for each of the three
  budgets.  Candidate
  `THRESHOLD=8 EXPECT=new GATE_CARDS=10 SHALLOW=0 BUDGET=<b>`; control
  `THRESHOLD=8 BASELINE_EXPECT=new BASELINE_GATE=10 BASELINE_SHALLOW=0`, the
  web's bot as it ships at this table, from `main` HEAD, `d36b53e`.  Four
  players.  The other seats are `HeuristicBot`, the score is the plain score
  of the deal, `RESHUFFLE=8`.
- **Counted run, to come:** at the chosen budget, the arms as in the trial,
  the seed base the clock at its start.  Its deal count is the fewest, in
  whole tens of thousands, that brings the standard error to 0.015 by its
  trial (M's target, about a fifth of L's +0.080); capped at 36 hours of the
  machine.
- **Queue:** one pueue task, `web-budget-eight`, from one frozen copy of the
  working tree (`target/budget-eight/batch.sh`): the four timings, then the
  three trials.  Nothing else is in the queue.

How to read it: a win ships nothing by itself.  The call is the maintainer's
against the timing (the page is also the mobile client, where the hint
blocks the main thread).  On insufficient data or a loss the table stays as
it is; on a loss the deals that moved the most are traced first.

Read 2026-12-11, the timings and the trials (pueue `web-budget-eight`,
control `d36b53e`; 15.5 minutes in all, on the Apple M4, alone on the
machine).  None of it is counted.  The timings are wasm under node,
`expect_time 300 1000 10 0 0 <budget> 4 8`, seed base 1000, 300 rounds, times
in ms over every decision, against the limit of 455 ms:

| Budget | Mean | p99 | Slowest |
| ---: | ---: | ---: | ---: |
| 0 (as it ships) | 0.79 | 3.83 | 20.10 |
| 3,000,000 | 41.75 | 157.35 | 219.27 |
| 5,000,000 | 68.34 | 258.57 | 319.68 |
| 8,000,000 | 108.19 | 422.05 | 626.13 |

8,000,000 breaks the limit (626 ms; its slowest moves are at 20 cards, the
opening discards, and 17, 18 and 20 cards each pass 455 ms).  5,000,000 is the
largest that fits, at 320 ms, about 0.70 s on an iPhone 11 by the benchmark
ratio (no phone timed), the same slowest move as M's table of two (319.92 ms)
and under the 377 ms shipped at four players at 10 胡.  I therefore take a
budget of 5,000,000, which is the web's budget at every measured table.  The
cost is in the mean: from 0.79 ms to 68 ms over every decision, on a page that
is also the mobile client; this table starts from a far cheaper bot than M's
did (3.5 ms), since it is one claim deep everywhere past the gate.

The trials are 400 deals each at seed base 1, `RESHUFFLE=8`, not counted,
each straddling 0 as a trial of 400 must (seconds include each trial's build,
a few seconds):

| Budget | Deals that part | Candidate minus control | Seat 1 wins, control → candidate | Seconds |
| ---: | ---: | ---: | ---: | ---: |
| 3,000,000 | 216 | +0.346 ± 0.262 | 22.78% → 23.59% | 75 |
| 5,000,000 | 218 | +0.189 ± 0.266 | 22.72% → 23.28% | 122 |
| 8,000,000 | 227 | +0.400 ± 0.267 | 22.94% → 23.91% | 223 |

Declared 2026-12-11, before any deal of it is played: **the counted run.**

- `web-budget-eight-run`: four players, candidate
  `THRESHOLD=8 EXPECT=new GATE_CARDS=10 SHALLOW=0 BUDGET=5000000`, control
  `THRESHOLD=8 BASELINE_EXPECT=new BASELINE_GATE=10 BASELINE_SHALLOW=0`,
  **130,000 deals**.  The trial's standard error of 0.266 at 400 deals takes
  400 × (0.266 / 0.015)² ≈ 125,800 deals to reach 0.015.
- `RESHUFFLE=8`, the seed base the clock at its start, the other seats
  `HeuristicBot`, the plain score of the deal, queued through `ab/queue.sh`,
  alone in the queue.  The control is `main` HEAD when queued, `d36b53e`; the
  frozen working tree it is measured from differs from it only in docs and in
  `expect_time`'s new argument, so the arms differ only in the budget.
- Time: the trial at 5,000,000 played 400 deals in 122 seconds, its build
  included, about 0.31 seconds a deal, so about 11 hours on the M4, inside the
  cap of 36.
- Reading: as declared above.  A win ships nothing by itself; at a standard
  error of 0.015 a gain under about 0.03 reads as insufficient data, which is
  not "no gain".

Read 2026-12-11, the counted run (pueue `web-budget-eight-run`, control
`d36b53e`, measured from the frozen tree `c1eeca3`, which plays as `d36b53e`
and differs from it only in docs and `expect_time`'s new argument, 130,000
deals declared before the data, seed base 1796926308, `RESHUFFLE=8`; 12.4
hours on the Apple M4 through the queue at `nice -n19`, against an estimate of
about 11): 70,448 of 130,000 deals part, 54.2%, and among them the mean is
+0.309, with a standard deviation of 18.16 within a deal and 3.44 between
deals.  Seat 1 wins 25.97% against the control's 25.56%.  **Candidate minus
control: +0.167 ± 0.015 points a deal, 95% CI [+0.138, +0.197], a win**, about
11 standard errors from zero; the standard error came out at the 0.015 aimed
at.  The arms are candidate `THRESHOLD=8 EXPECT=new GATE_CARDS=10 SHALLOW=0
BUDGET=5000000` against control `THRESHOLD=8 BASELINE_EXPECT=new
BASELINE_GATE=10 BASELINE_SHALLOW=0`, four players at 8 胡, no 底, no 點花,
with `HeuristicBot` in the other seats.  Because the arms differ only in the
budget, this is what a budget of 5,000,000 adds on top of the web's bot as it
ships at this table (exact DP at 10 cards or fewer, one claim deep at 11 to
20).  For scale, it is the largest gain of any budget so far, above M's
+0.150 ± 0.015 at three players and twice L's +0.080 ± 0.009 at four players
at 10 胡, as a bot that starts one claim deep everywhere past the gate leaves
the most to gain.

Nothing ships from this by itself, as declared.  The call is the maintainer's,
against the timing in the table above (wasm under node on the Apple M4): the
slowest move goes from 20.10 to 319.68 ms, under the 455 ms limit (about
0.70 s on an iPhone 11 by the benchmark ratio), p99 from 3.83 to 258.57 ms, and
the mean over every decision from 0.79 to 68.34 ms, on a page that is also
the mobile client.  On their call, `bot` in `web/src/lib.rs` gets
`.budget(5_000_000)` at four players at 8 胡 with no 底 or 點花 when `search`
is off (the web).  The desktop is not touched.  This closes P's runs.

Shipped on the web 2026-12-11, on the maintainer's call, after P's win: `bot`
in `web/src/lib.rs` now calls `ExpectBot::budget(5_000_000)` (was 0, off; the
same budget as the web's at every table of 10 胡 with no 底 or 點花) at four
players at 8 胡 with no 底 or 點花 when `search` is off, which is the web,
where this bot is the hint (the opponents are `HeuristicBot`).  The gate stays
at 10.  Past it the bot plays a graph one claim deep at 11 to 20 cards, as
before, and whole layers deeper for as long as the layers expanded weigh
5,000,000 or less together; a hand whose claims run out inside the budget is
solved exactly.  The A/B gain is +0.167 ± 0.015 points a deal (95% CI
[+0.138, +0.197], a win; seat 1 wins 25.97% against 25.56%, 70,448 of 130,000
deals parting).  Timed as wasm under node on an Apple M4 over 300 rounds
(`expect_time 300 1000 10 0 0 5000000 4 8`), the slowest move goes from 20.10
to 319.68 ms, under the 455 ms limit (about 0.70 s on an iPhone 11), p99 from
3.83 to 258.57 ms, and the mean over every decision from 0.79 to 68.34 ms.
P is closed.  The desktop's lower tier (O), which is `bot(rules, false)`
run natively, follows the web here as everywhere; native ran at about 0.7 of
the wasm time in O, about 224 ms on this table, under the 274 ms O's floor of
0.27 of the M4 was set from (not timed natively).  The web's other 8 胡
tables (three and two players), every table under a 底 or 點花, and the
desktop's upper tier are unchanged.

### Q: the desktop's budget at four players at 8 胡

Declared 2026-12-11, before any deal of it is played or timed.

The maintainer asked for this on 2026-12-11, after P shipped on the web.  The
desktop has the budget (`ExpectBot::budget`, section L) at every table of
10 胡 with no 底 or 點花: 8,000,000 at four, three and two players (L, N).
Every 8 胡 table and every table under a 底 or 點花 has a budget of 0 on the
desktop.  Q is one table on one client: the desktop, four players, 8 胡, no
底, no 點花.

Today that table plays `bot(rules, true)` in `web/src/lib.rs`: `(15, 17)`,
the exact DP at 15 cards or fewer, a graph two claims deep at 16 and 17 cards
and one deep at 18 to 20, no third claim, its leaves read from `Eval::of`,
which at this table is four's 8-胡 table (`src/eval-16-8.bin`), under
`ExpectBot::new`'s 8-胡 `Outlook`.  On the desktop this bot is the opponents
as well as the hint.  It is the desktop's upper tier (O); the lower tier,
`bot(rules, false)` run natively, already has P's budget of 5,000,000 here
and is not part of Q.  With a budget, the depths by card count stay as a
floor; past them whole layers are expanded while the layers expanded weigh
the budget or less together, and a hand whose claims run out inside the
budget is solved exactly.  The gate stays at 15, so the budget reaches only
hands of 16 to 20 cards.  There is no figure for the prize.  For scale, N
started from this same floor at 10 胡 and won +0.075 ± 0.009 at two players
and +0.130 ± 0.010 at three; L on the desktop at four players at 10 胡 won
+0.041 ± 0.007 from a deeper floor (two deep to 20, three deep to 18).  P's
+0.167 ± 0.015 does not carry over: the web's gate there is 10 and its floor
one claim deep.  The arms differ only in the budget; raising the floor
instead (G's two deep to 20, or J's and K's three deep to 18) is not part of
Q and would be its own run.

This declaration covers the timing and the trials.  The counted run is
declared here, with its budget and deal count, once those are read and
before it is queued, as P's was.

Declaration:

- **Timing:** natively on the Apple M4, release build,
  `expect_time 300 1000 15 17 0 <budget> 4 8`, at budget 0 (as it ships),
  5,000,000, 8,000,000 and 12,000,000: four timings, one after another, alone
  on the machine through the queue, `nice -n19`.  The limit is L's for the
  desktop: a slowest move of 500 ms natively on the M4, 1 second on a machine
  half as fast.
- **Choosing the budget:** the largest of the three whose slowest move over
  the 300 rounds is under 500 ms with a margin, as L's and N's were picked.
  If none fits, there is no candidate and the table stays.  If 12,000,000
  fits with room to spare, a larger budget is another scan, declared then.
- **Trials:** 400 deals at seed base 1, not counted, for each of the three
  budgets.  Candidate
  `THRESHOLD=8 EXPECT=new GATE_CARDS=15 SHALLOW=17 BUDGET=<b>`; control
  `THRESHOLD=8 BASELINE_EXPECT=new BASELINE_GATE=15 BASELINE_SHALLOW=17`, the
  desktop's bot as it ships at this table, from `main` HEAD, whose bots play
  as `0e52e89`'s do.  Four players.  The other seats are `HeuristicBot`, the
  score is the plain score of the deal, `RESHUFFLE=8`.  They give the
  standard error and the time a deal, nothing else; they do not change the
  budget.
- **Counted run, to come:** at the chosen budget, the arms as in the trial,
  the seed base the clock at its start.  Its deal count is the fewest, in
  whole tens of thousands, that brings the standard error to 0.010 by its
  trial (N's target, as the gain may be N's size); capped at 36 hours of the
  machine.
- **Queue:** one pueue task, `desktop-budget-eight`, from one frozen copy of
  the working tree (`target/budget-eight-desktop/batch.sh`): the four
  timings, then the three trials.  Nothing else is in the queue.

How to read it: a win ships nothing by itself.  The call is the maintainer's
against the timing.  On their call `bot` gets `.budget(<b>)` at four players
at 8 胡 with no 底 or 點花 when `search` is on (the desktop's upper tier).  At
a standard error of 0.010 a gain under about 0.02 reads as insufficient data,
which is not "no gain".  On insufficient data or a loss the table stays as it
is; on a loss the deals that moved the most are traced first.  The web and
the desktop's lower tier are not touched.

Read 2026-12-11, the timings and the trials.  None of it is counted.  The
first task, `desktop-budget-eight`, ran the four timings and then failed:
its control was mistyped `a0322e59` (the declaration's commit is `a0322e54`),
so no trial started.  The timings stand, as nothing in them reads the
control.  The trials were queued again on their own from the same frozen
tree, as `desktop-budget-eight-trials`, control `a0322e5` (11 minutes on the
Apple M4).  The timings are native, release build,
`expect_time 300 1000 15 17 0 <budget> 4 8`, seed base 1000, 300 rounds,
times in ms over every decision, against the limit of 500 ms:

| Budget | Mean | p99 | Slowest |
| ---: | ---: | ---: | ---: |
| 0 (as it ships) | 10.87 | 139.90 | 263.34 |
| 5,000,000 | 54.12 | 208.38 | 277.23 |
| 8,000,000 | 84.62 | 323.64 | 441.39 |
| 12,000,000 | 116.00 | 481.18 | 624.02 |

12,000,000 breaks the limit (624 ms; its slowest moves are at 20 cards, the
opening discards).  8,000,000 is the largest that fits, at 441 ms, about
0.88 s on the reference client, a machine half as fast: the same margin as
the desktop's budget at four players at 10 胡 (442 ms, L) and at three (437 ms,
N).  I therefore take a budget of 8,000,000, which is the desktop's budget
at every measured table.  Past the gate the cost is in every hand of 16 to
20 cards: their mean goes from 3.47 to 144.64 ms, while hands of 15 cards or
fewer, the gate's DP, are unchanged at about 19 ms.

The trials are 400 deals each at seed base 1, `RESHUFFLE=8`, not counted,
each straddling 0 as a trial of 400 must (seconds include each trial's build,
a few seconds):

| Budget | Deals that part | Candidate minus control | Seat 1 wins, control → candidate | Seconds |
| ---: | ---: | ---: | ---: | ---: |
| 5,000,000 | 166 | +0.177 ± 0.206 | 21.50% → 21.91% | 143 |
| 8,000,000 | 174 | +0.217 ± 0.212 | 21.56% → 21.94% | 201 |
| 12,000,000 | 176 | +0.130 ± 0.224 | 22.16% → 22.38% | 317 |

Declared 2026-12-11, before any deal of it is played: **the counted run.**

- `desktop-budget-eight-run`: four players, candidate
  `THRESHOLD=8 EXPECT=new GATE_CARDS=15 SHALLOW=17 BUDGET=8000000`, control
  `THRESHOLD=8 BASELINE_EXPECT=new BASELINE_GATE=15 BASELINE_SHALLOW=17`,
  **180,000 deals**.  The trial's standard error of 0.212 at 400 deals takes
  400 × (0.212 / 0.010)² ≈ 179,800 deals to reach 0.010.
- `RESHUFFLE=8`, the seed base the clock at its start, the other seats
  `HeuristicBot`, the plain score of the deal, queued through `ab/queue.sh`,
  alone in the queue.  The control is `main` HEAD when queued, this
  declaration's commit, whose bots play as `0e52e89`'s do, so the arms differ
  only in the budget.
- Time: the trial at 8,000,000 played 400 deals in 201 seconds, its build
  included, about 0.50 seconds a deal, so about 25 hours on the M4, inside the
  cap of 36.
- Reading: as declared above.  A win ships nothing by itself; at a standard
  error of 0.010 a gain under about 0.02 reads as insufficient data, which is
  not "no gain".

Read 2026-12-13, the counted run (pueue `desktop-budget-eight-run`, control
`14742e7`, measured from a frozen copy of that same commit, 180,000 deals
declared before the data, seed base 1796983342, `RESHUFFLE=8`; 28.0 hours on
the Apple M4 through the queue at `nice -n19`, against an estimate of about
25, inside the declared cap of 36): 70,843 of 180,000 deals part, 39.4%, and
among them the mean is +0.235, with a standard deviation of 18.30 within a
deal and 3.03 between deals.  Seat 1 wins 26.07% against the control's 25.85%.
**Candidate minus control: +0.092 ± 0.011 points a deal, 95% CI [+0.072,
+0.113], a win**, about 8 standard errors from zero; the standard error came
out at 0.011, just over the 0.010 aimed at.  The arms are candidate
`THRESHOLD=8 EXPECT=new GATE_CARDS=15 SHALLOW=17 BUDGET=8000000` against
control `THRESHOLD=8 BASELINE_EXPECT=new BASELINE_GATE=15
BASELINE_SHALLOW=17`, four players at 8 胡, no 底, no 點花, with
`HeuristicBot` in the other seats.  Because the arms differ only in the
budget, this is what a budget of 8,000,000 adds on top of the desktop's
upper-tier bot as it ships at this table (exact DP at 15 cards or fewer, two
claims deep at 16 and 17 cards, one deep at 18 to 20).  For scale, it sits
between N's wins from the same floor at 10 胡 (+0.075 ± 0.009 at two players,
+0.130 ± 0.010 at three), above L's +0.041 ± 0.007 on the desktop at four
players at 10 胡 (from a deeper floor), and below P's +0.167 ± 0.015 on the
web at this same table, whose gate is 10 and floor one claim deep.

Nothing ships from this by itself, as declared.  The call is the maintainer's,
against the timing in the table above (native, release build, on the Apple
M4): the slowest move goes from 263.34 to 441.39 ms, under the 500 ms limit
(about 0.88 s on the reference client, a machine half as fast), p99 from
139.90 to 323.64 ms, and the mean over every decision from 10.87 to 84.62 ms.
On their call, `bot` in `web/src/lib.rs` gets `.budget(8_000_000)` at four
players at 8 胡 with no 底 or 點花 when `search` is on (the desktop's upper
tier).  The web and the desktop's lower tier are not touched.  This closes Q's
runs.

Shipped on the desktop 2026-12-13, on the maintainer's call, after Q's win:
`bot` in `web/src/lib.rs` now calls `ExpectBot::budget(8_000_000)` (was 0,
off; the same budget as the desktop's at every table of 10 胡 with no 底 or
點花) at four players at 8 胡 with no 底 or 點花 when `search` is on, which is
the desktop's upper calibration tier (section O), where this bot is the three
opponents as well as the hint.  The gate stays at 15.  Past it the bot plays a
graph two claims deep at 16 and 17 cards and one deep at 18 to 20, as before,
and whole layers deeper for as long as the layers expanded weigh 8,000,000 or
less together; a hand whose claims run out inside the budget is solved
exactly.  The A/B gain is +0.092 ± 0.011 points a deal (95% CI [+0.072,
+0.113], a win; seat 1 wins 26.07% against 25.85%, 70,843 of 180,000 deals
parting).  Timed natively, release build, on an Apple M4 over 300 rounds
(`expect_time 300 1000 15 17 0 8000000 4 8`), the slowest move goes from
263.34 to 441.39 ms, under the 500 ms limit (about 0.88 s on the reference
client, a machine half as fast), p99 from 139.90 to 323.64 ms, and the mean
over every decision from 10.87 to 84.62 ms.  Q is closed.  The web and the
desktop's lower tier (which already have P's budget of 5,000,000 at this
table), the desktop's other 8 胡 tables (three and two players), and every
table under a 底 or 點花 are unchanged.

### R: the desktop's budget at three players at 8 胡

Declared 2026-12-13, before any deal of it is played or timed.

The maintainer asked for this on 2026-12-13, after Q shipped on the desktop,
taking item 1 of "What is left": 8 胡 at three players, the desktop first and
then the web (S, below).  The desktop has a budget of 8,000,000 at four, three
and two players at 10 胡 with no 底 or 點花 (L, N), and at four players at
8 胡 with no 底 or 點花 (Q).  It has a budget of 0 at 8 胡 at three and at two
players, and at every table under a 底 or 點花.  R is one table on one client:
the desktop, three players, 8 胡, no 底, no 點花.

Today that table plays `bot(rules, true)` in `web/src/lib.rs`: `(15, 17)`,
the exact DP at 15 cards or fewer, a graph two claims deep at 16 and 17 cards
and one deep at 18 to 20, no third claim, its leaves read from `Eval::of`,
which at three players at 8 胡 is four's 8-胡 table (`src/eval-16-8.bin`;
three play by four's tables, `doc/variants.md`, "Tables for four and three
players at 8 胡"), under `ExpectBot::new`'s `Outlook` for this table.  On the
desktop this bot is the opponents as well as the hint.  It is the desktop's
upper tier (section O); the lower tier, `bot(rules, false)` run natively, is
the web's bot and is S's table, not R's.  With a budget, the depths by card
count stay as a floor; past them whole layers are expanded while the layers
expanded weigh the budget or less together, and a hand whose claims run out
inside the budget is solved exactly.  The gate stays at 15, so the budget
reaches only hands of 16 to 20 cards.  There is no figure for the prize.  For
scale, N from this same floor at 10 胡 won +0.130 ± 0.010 at three players and
+0.075 ± 0.009 at two; Q at four players at 8 胡, from the same floor, won
+0.092 ± 0.011.  The arms differ only in the budget; raising the floor is not
part of R and would be its own run.

This declaration covers the timing and the trials.  The counted run is
declared here, with its budget and deal count, once those are read and before
it is queued, as Q's was.

Declaration:

- **Timing:** natively on the Apple M4, release build,
  `expect_time 300 1000 15 17 0 <budget> 3 8`, at budget 0 (as it ships),
  5,000,000, 8,000,000 and 12,000,000: four timings, one after another, alone
  on the machine through the queue, `nice -n19`.  The limit is the iron rule's
  for the desktop (L): a slowest move of 500 ms natively on the M4, 1 second
  on a machine half as fast.
- **Choosing the budget:** the largest of the three whose slowest move over
  the 300 rounds is under 500 ms with a margin, as L's, N's and Q's were
  picked.  If none fits, there is no candidate and the table stays.  If
  12,000,000 fits with room to spare, a larger budget is another scan,
  declared then.
- **Trials:** 400 deals at seed base 1, not counted, for each of the three
  budgets.  Candidate `PLAYERS=3 THRESHOLD=8 EXPECT=new GATE_CARDS=15
  SHALLOW=17 BUDGET=<b>`; control `PLAYERS=3 THRESHOLD=8 BASELINE_EXPECT=new
  BASELINE_GATE=15 BASELINE_SHALLOW=17`, the desktop's bot as it ships at this
  table, from `main` HEAD, `28d4b09`, whose bots play as `555be5c`'s do.  The
  other seats are `HeuristicBot`, the score is the plain score of the deal,
  `RESHUFFLE=8`.  They give the standard error and the time a deal, nothing
  else; they do not change the budget.
- **Counted run, to come:** at the chosen budget, the arms as in the trial,
  the seed base the clock at its start.  Its deal count is the fewest, in
  whole tens of thousands, that brings the standard error to 0.010 by its
  trial (N's and Q's target); capped at 36 hours of the machine.
- **Queue:** one pueue task, `desktop-budget-eight-three`, from one frozen
  copy of the working tree (`~/ab/tsap-oo-budget-eight-three`, script
  `target/budget-eight-three/desktop.sh`): the four timings, then the three
  trials.  S's task waits behind it in the same queue; nothing else is queued.

How to read it: a win ships nothing by itself.  The call is the maintainer's
against the timing.  On their call `bot` gets `.budget(<b>)` at three players
at 8 胡 with no 底 or 點花 when `search` is on (the desktop's upper tier).  At
a standard error of 0.010 a gain under about 0.02 reads as insufficient data,
which is not "no gain".  On insufficient data or a loss the table stays as it
is; on a loss the deals that moved the most are traced first.  The web and the
desktop's lower tier are not touched by R.

Read 2026-12-13, the timings and the trials.  None of it is counted.  One
pueue task, `desktop-budget-eight-three`, control `28d4b09`, ran alone on the
machine through the queue at `nice -n19` and succeeded (21.6 minutes in all
on the Apple M4).  The timings are native, release build,
`expect_time 300 1000 15 17 0 <budget> 3 8`, seed base 1000, 300 rounds,
times in ms over every decision, against the limit of 500 ms:

| Budget | Mean | p99 | Slowest |
| ---: | ---: | ---: | ---: |
| 0 (as it ships) | 11.36 | 147.89 | 397.81 |
| 5,000,000 | 53.75 | 221.16 | 307.34 |
| 8,000,000 | 82.46 | 310.44 | 433.99 |
| 12,000,000 | 114.95 | 474.85 | 658.57 |

12,000,000 breaks the limit (659 ms at 17 cards, with 20 cards at 621 ms and
19 at 535 ms also past 500).  8,000,000 is the largest that fits, at 434 ms,
about 0.87 s on the reference client, a machine half as fast: the same margin
as the desktop's budget at four players at 10 胡 (442 ms, L), at three at
10 胡 (437 ms, N) and at four at 8 胡 (441 ms, Q).  I therefore take a
budget of 8,000,000, which is the desktop's budget at every measured table.
Past the gate the cost is in every hand of 16 to 20 cards: their mean goes
from 3.35 to 143.54 ms, while hands of 15 cards or fewer, the gate's DP, are
unchanged at about 19 ms mean.

The slowest move with no budget, 397.81 ms, is the gate's exact DP at 15
cards, which no budget touches.  Each arm plays its own rounds past the first
move that differs, so each meets different 15-card hands: the DP's slowest at
15 cards was 397.81 ms (budget 0), 307.34 ms (5,000,000), 305.52 ms
(8,000,000) and 526.39 ms (12,000,000).  So the 526 ms in the 12,000,000
timing is the bot as it ships meeting a harder 15-card hand, not the budget's
cost, and it is past 500 ms.  It does not change R's choice (the budget's own
moves at 12,000,000 break the limit anyway, and at 8,000,000 its slowest
budgeted move is 433.99 ms at 20 cards), but it says the 15-card DP at this
table sits near the limit on rare hands whatever the budget.  That is the
gate's cost, outside R, and is raised with the maintainer.

The trials are 400 deals each at seed base 1, `RESHUFFLE=8`, not counted,
each inconclusive as a trial of 400 must be (seconds include each trial's
build).  The point estimates say nothing at this size; the trials only give
the standard error and the time a deal, as declared:

| Budget | Deals that part | Candidate minus control | Seat 1 wins, control → candidate | Seconds |
| ---: | ---: | ---: | ---: | ---: |
| 5,000,000 | 148 | −0.002 ± 0.170 | 35.50% → 35.59% | 135 |
| 8,000,000 | 151 | −0.028 ± 0.161 | 35.19% → 35.28% | 222 |
| 12,000,000 | 148 | +0.075 ± 0.166 | 35.22% → 35.62% | 313 |

Declared 2026-12-13, before any deal of it is played: **the counted run.**

- `desktop-budget-eight-three-run`: three players, candidate
  `PLAYERS=3 THRESHOLD=8 EXPECT=new GATE_CARDS=15 SHALLOW=17 BUDGET=8000000`,
  control `PLAYERS=3 THRESHOLD=8 BASELINE_EXPECT=new BASELINE_GATE=15
  BASELINE_SHALLOW=17`, **110,000 deals**.  The trial's standard error of
  0.161 at 400 deals takes 400 × (0.161 / 0.010)² ≈ 103,700 deals to reach
  0.010.
- `RESHUFFLE=8`, the seed base the clock at its start, the other seats
  `HeuristicBot`, the plain score of the deal, queued through `ab/queue.sh`,
  first in the queue with S's counted run behind it.  The control is `main`
  HEAD when queued, this declaration's commit, whose bots play as `555be5c`'s
  do, so the arms differ only in the budget.
- Time: the trial at 8,000,000 played 400 deals in 222 seconds, its build
  included, about 0.56 s a deal, so about 17 hours on the M4, inside the cap
  of 36.
- Reading: as declared above.  A win ships nothing by itself; at a standard
  error of 0.010 a gain under about 0.02 reads as insufficient data, which is
  not "no gain".

Read 2026-12-14, the counted run (pueue `desktop-budget-eight-three-run`,
control `c6dac10`, measured from a frozen copy of that same commit, 110,000
deals declared before the data, seed base 1797113725, `RESHUFFLE=8`; 18.7 hours
on the Apple M4 through the queue at `nice -n19`, against an estimate of about
17, inside the declared cap of 36): 47,385 of 110,000 deals part, 43.1%, and
among them the mean is +0.140, with a standard deviation of 14.67 within a deal
and 2.30 between deals.  Seat 1 wins 34.59% against the control's 34.38%.
**Candidate minus control: +0.060 ± 0.011 points a deal, 95% CI [+0.038,
+0.082], a win**, between 5 and 6 standard errors from zero; the standard error
came out at 0.011, just over the 0.010 aimed at.  The arms are candidate
`PLAYERS=3 THRESHOLD=8 EXPECT=new GATE_CARDS=15 SHALLOW=17 BUDGET=8000000`
against control `PLAYERS=3 THRESHOLD=8 BASELINE_EXPECT=new BASELINE_GATE=15
BASELINE_SHALLOW=17`, three players at 8 胡, no 底, no 點花, with
`HeuristicBot` in the other seats.  Because the arms differ only in the budget,
this is what a budget of 8,000,000 adds on top of the desktop's upper-tier bot
as it ships at this table.  For scale, it sits below Q's +0.092 ± 0.011 at four
players at 8 胡 and N's +0.130 ± 0.010 at three players at 10 胡 and
+0.075 ± 0.009 at two, all from the same floor.

Nothing ships from this by itself, as declared.  The call is the maintainer's,
against the timing above (native, release build, on the Apple M4): the slowest
move goes from 397.81 to 433.99 ms, under the 500 ms limit (about 0.87 s on the
reference client, a machine half as fast), p99 from 147.89 to 310.44 ms, and
the mean over every decision from 11.36 to 82.46 ms.  The gate's own 15-card
DP, which took 526.39 ms on one hand in the 12,000,000 timing, is outside R and
is T's subject (T does not cover this table; a gate-0 run here would need its
own declaration).  On their call, `bot` in `web/src/lib.rs` gets
`.budget(8_000_000)` at three players at 8 胡 with no 底 or 點花 when `search`
is on (the desktop's upper tier).  The web and the lower tier are not touched.
This closes R's runs.

Shipped on the desktop 2026-12-14, on the maintainer's call, after R's win:
`bot` in `web/src/lib.rs` now calls `ExpectBot::budget(8_000_000)` (was 0,
off; the same budget as the desktop's at every table of 10 胡 with no 底 or
點花 and at four players at 8 胡) at three players at 8 胡 with no 底 or 點花
when `search` is on, which is the desktop's upper calibration tier, where this
bot is the two opponents as well as the hint.  The gate stays at 15.  Past it
the bot plays a graph two claims deep at 16 and 17 cards and one deep at 18 to
20, as before, and whole layers deeper for as long as the layers expanded weigh
8,000,000 or less together; a hand whose claims run out inside the budget is
solved exactly.  The A/B gain is +0.060 ± 0.011 points a deal (95% CI [+0.038,
+0.082], a win; seat 1 wins 34.59% against 34.38%, 47,385 of 110,000 deals
parting).  Timed natively, release build, on an Apple M4 over 300 rounds
(`expect_time 300 1000 15 17 0 8000000 3 8`), the slowest move goes from
397.81 to 433.99 ms, under the 500 ms limit (about 0.87 s on the reference
client, a machine half as fast), p99 from 147.89 to 310.44 ms, and the mean
over every decision from 11.36 to 82.46 ms.  R is closed.  The web and the
desktop's lower tier (budget 0 at this table; S's run is in flight), the
desktop at two players at 8 胡, and every table under a 底 or 點花 are
unchanged.

### S: the web's budget at three players at 8 胡

Declared 2026-12-13, before any deal of it is played or timed, together with
R; it runs after R's task.

The web has a budget of 5,000,000 at four, three and two players at 10 胡 with
no 底 or 點花 (L, M), and at four players at 8 胡 with no 底 or 點花 (P).  It
has a budget of 0 at 8 胡 at three and two players and under any 底 or 點花.
S is one table on one client: the web, three players, 8 胡, no 底, no 點花.

Today that table plays `bot(rules, false)`: `(10, 0)`, the exact DP with 10
cards or fewer, and past that gate a graph one claim deep at 11 to 20 cards,
its leaves read from `Eval::of` (four's 8-胡 table, `src/eval-16-8.bin`) under
`ExpectBot::new`'s `Outlook` for this table.  It has neither H's depth (two
deep to 17), which the web has at three players at 10 胡, nor a gate of 15.
With a budget, the depths by card count stay as a floor; past them whole
layers are expanded while the layers expanded weigh the budget or less
together, and a hand whose claims run out inside the budget is solved exactly.
With a gate of 10 the budget reaches hands of 11 to 15 cards too.  There is no
figure for the prize.  For scale, P, at four players at 8 胡 from this same
gate and floor, won +0.167 ± 0.015; M at three players at 10 胡 won
+0.150 ± 0.015, from a gate of 10 but from two deep to 17.  The arms differ
only in the budget; raising the floor (deep 17) is not part of S and would be
its own run.  S's bot is also the desktop's lower tier (section O), where
`bot(rules, false)` runs natively; that tier follows the web's table, as it
did after P.

This declaration covers the timing and the trials.  The counted run is
declared here, with its budget and deal count, once those are read and before
it is queued, as P's was.

Declaration:

- **Timing:** as wasm under node (`wasm32-wasip1`),
  `expect_time 300 1000 10 0 0 <budget> 3 8`, at budget 0 (as it ships),
  3,000,000, 5,000,000 and 8,000,000: four timings, one after another, alone
  on the machine through the queue, `nice -n19`, on the Apple M4.  The limit
  is the iron rule's: a slowest move of 455 ms as wasm on the M4, 1 second on
  an iPhone 11.
- **Choosing the budget:** the largest of the three whose slowest move over
  the 300 rounds is under 455 ms with a margin, as L's, M's and P's were
  picked.  If none fits, there is no candidate and the table stays.  If
  8,000,000 fits with room to spare, a larger budget is another scan, declared
  then.
- **Trials:** 400 deals at seed base 1, not counted, for each of the three
  budgets.  Candidate `PLAYERS=3 THRESHOLD=8 EXPECT=new GATE_CARDS=10
  SHALLOW=0 BUDGET=<b>`; control `PLAYERS=3 THRESHOLD=8 BASELINE_EXPECT=new
  BASELINE_GATE=10 BASELINE_SHALLOW=0`, the web's bot as it ships at this
  table, from `main` HEAD, `28d4b09`.  The other seats are `HeuristicBot`, the
  score is the plain score of the deal, `RESHUFFLE=8`.  They give the standard
  error and the time a deal, nothing else; they do not change the budget.
- **Counted run, to come:** at the chosen budget, the arms as in the trial,
  the seed base the clock at its start.  Its deal count is the fewest, in
  whole tens of thousands, that brings the standard error to 0.015 by its
  trial (M's and P's target); capped at 36 hours of the machine.
- **Queue:** one pueue task, `web-budget-eight-three`, from the same frozen
  copy as R's (script `target/budget-eight-three/web.sh`), behind
  `desktop-budget-eight-three`: the four timings, then the three trials.

How to read it: a win ships nothing by itself.  The call is the maintainer's
against the timing (the page is also the mobile client, where the hint blocks
the main thread).  On their call `bot` gets `.budget(<b>)` at three players at
8 胡 with no 底 or 點花 when `search` is off.  On insufficient data or a loss
the table stays as it is; on a loss the deals that moved the most are traced
first.  R and S are read each on its own: neither waits on the other's
verdict.

Read 2026-12-13, the timings and the trials.  None of it is counted.  One
pueue task, `web-budget-eight-three`, control `28d4b09`, ran after R's task
from the same frozen tree and succeeded (16.8 minutes in all on the Apple
M4).  The timings are wasm under node (`wasm32-wasip1`),
`expect_time 300 1000 10 0 0 <budget> 3 8`, seed base 1000, 300 rounds, times
in ms over every decision, against the limit of 455 ms:

| Budget | Mean | p99 | Slowest |
| ---: | ---: | ---: | ---: |
| 0 (as it ships) | 0.80 | 3.53 | 22.93 |
| 3,000,000 | 41.92 | 147.60 | 176.50 |
| 5,000,000 | 66.66 | 245.50 | 360.69 |
| 8,000,000 | 106.05 | 425.29 | 530.69 |

8,000,000 breaks the limit (531 ms at 20 cards, the opening discards; 18
cards reaches 512 ms and 17 cards 455.58 ms).  5,000,000 is the largest that
fits, at 361 ms, about 0.79 s on an iPhone 11 by the benchmark ratio (no
phone timed): slower than P's 320 ms at four players at this 胡 and under the
377 ms shipped at four players at 10 胡.  I therefore take a budget of
5,000,000, which is the web's budget at every measured table.  The cost is in
the mean: 0.80 ms to 66.66 ms over every decision, on a page that is also the
mobile client, where the hint blocks the main thread.  Hands of 10 cards or
fewer, the gate's DP, are unchanged at about 0.6 ms.

The trials are 400 deals each at seed base 1, `RESHUFFLE=8`, not counted,
each inconclusive (seconds include each trial's build):

| Budget | Deals that part | Candidate minus control | Seat 1 wins, control → candidate | Seconds |
| ---: | ---: | ---: | ---: | ---: |
| 3,000,000 | 234 | +0.033 ± 0.228 | 35.47% → 35.62% | 102 |
| 5,000,000 | 232 | −0.009 ± 0.234 | 35.56% → 35.66% | 158 |
| 8,000,000 | 243 | +0.091 ± 0.232 | 35.06% → 35.50% | 228 |

Declared 2026-12-13, before any deal of it is played: **the counted run.**

- `web-budget-eight-three-run`: three players, candidate
  `PLAYERS=3 THRESHOLD=8 EXPECT=new GATE_CARDS=10 SHALLOW=0 BUDGET=5000000`,
  control `PLAYERS=3 THRESHOLD=8 BASELINE_EXPECT=new BASELINE_GATE=10
  BASELINE_SHALLOW=0`, **100,000 deals**.  The trial's standard error of
  0.234 at 400 deals takes 400 × (0.234 / 0.015)² ≈ 97,300 deals to reach
  0.015.
- `RESHUFFLE=8`, the seed base the clock at its start, the other seats
  `HeuristicBot`, the plain score of the deal, queued through `ab/queue.sh`,
  behind R's counted run (`desktop-budget-eight-three-run`), which runs
  first.  The control is `main` HEAD when queued, this declaration's commit,
  whose bots play as `555be5c`'s do, so the arms differ only in the budget.
- Time: the trial at 5,000,000 played 400 deals in 158 seconds, its build
  included, about 0.40 s a deal, so about 11 hours on the M4, inside the cap
  of 36; it starts when R's run ends, about 17 hours after that one starts.
- Reading: as declared above.  A win ships nothing by itself; at a standard
  error of 0.015 a gain under about 0.03 reads as insufficient data, which is
  not "no gain".

Read 2026-12-14, the counted run (pueue `web-budget-eight-three-run`, control
`99909af`, measured from a frozen copy of that same commit, 100,000 deals
declared before the data, seed base 1797181147, `RESHUFFLE=8`; 10.7 hours on
the Apple M4 through the queue at `nice -n19`, against an estimate of about
11): 57,500 of 100,000 deals part, 57.5%, and among them the mean is +0.292,
with a standard deviation of 14.66 within a deal and 2.76 between deals.  Seat
1 wins 34.58% against the control's 33.99%.  **Candidate minus control:
+0.168 ± 0.014 points a deal, 95% CI [+0.140, +0.196], a win**, about 12
standard errors from zero.  The arms are candidate `PLAYERS=3 THRESHOLD=8
EXPECT=new GATE_CARDS=10 SHALLOW=0 BUDGET=5000000` against control `PLAYERS=3
THRESHOLD=8 BASELINE_EXPECT=new BASELINE_GATE=10 BASELINE_SHALLOW=0`, three
players at 8 胡, no 底, no 點花, with `HeuristicBot` in the other seats.  For
scale, P won +0.167 ± 0.015 at four players at 8 胡 from the same gate and
floor, and M +0.150 ± 0.015 at three players at 10 胡 from a deeper floor.

Nothing ships from this by itself, as declared.  The call is the maintainer's,
against the timing above (wasm under node on the Apple M4): the slowest move
goes from 22.93 to 360.69 ms, under the 455 ms limit (about 0.79 s on an
iPhone 11 by the benchmark ratio, no phone timed), p99 from 3.53 to 245.50 ms,
and the mean over every decision from 0.80 to 66.66 ms, on the main thread of
the page.  On their call, `bot` in `web/src/lib.rs` gets `.budget(5_000_000)`
at three players at 8 胡 with no 底 or 點花 when `search` is off; the
desktop's lower tier follows.  This closes S's runs.

Shipped on the web 2026-12-14, on the maintainer's call, after S's win: `bot`
in `web/src/lib.rs` now calls `ExpectBot::budget(5_000_000)` (was 0, off) at
three players at 8 胡 with no 底 or 點花 when `search` is off, which is the
web's hint and, run natively, the desktop's lower calibration tier.  The gate
stays at 10 and the floor at one claim deep; the numbers are those above.  S
is closed.  The desktop's upper tier, the web at two players at 8 胡 (W), and
every table under a 底 or 點花 are unchanged.

### T: the budget inside the gate, on the desktop

Declared 2026-12-13, before any deal of it is played or timed.

R's timing at 12,000,000 met a 15-card hand whose exact DP, the gate's, took
526.39 ms natively on the M4, past the desktop's 500 ms limit; the same DP's
slowest in the timing of the bot as it ships there was 397.81 ms.  No budget
touches the gate's DP: a hand of 15 cards or fewer is expanded whole whatever
it costs.  On 2026-12-13 the maintainer decided: "budget DP too.  The budget
is based on UI/UX, so it should be the same regardless of algorithm.  Feel
free to move the gate based on the budget."  This lifts, for this purpose,
the decision of 2026-12-02 that every client's gate stays at 15
(`expectation.md`, D5); what ships stays at 15 until T's verdicts.

T measures the same budget on both sides of the gate, which the code already
has as a gate of 0 cards, `ExpectBot::gated(0)`, with no new algorithm.
Every hand is then built as a hand past the gate is today: the depths by card
count are a floor (two claims deep to `deep` cards, three to `deeper`), whole
layers are expanded past the floor while the layers expanded weigh the budget
or less together, and a hand whose claims run out inside the budget is solved
exactly, as the DP solves it.  A hand of 15 cards or fewer whose whole graph
fits 8,000,000 plays exactly as now (the same graph, the same values); one
whose graph does not fit is cut at the layer where the budget runs out and
its leaves read from `Eval::of`, instead of being expanded whole.  The gate
by card count goes; the budget is the gate.  Hands of 16 cards or more play
the same in both arms.  The shipped desktop bot (`bot(rules, true)` in
`web/src/lib.rs`) does not use `ExpectBot::dealing`, and at these tables
`Eval::of`'s tables are learnt on the whole 胡, so nothing else differs
between a whole graph inside the gate and one outside.

T covers the four desktop tables that have a budget, all at 8,000,000 with no
底 or 點花: four players at 10 胡 (`(15, 20)`, three deep to 18; shipped
slowest move 442 ms, L); three players at 10 胡 (`(15, 17)`; 437 ms, N); two
players at 10 胡 (`(15, 17)`; 380 ms, N); and four players at 8 胡
(`(15, 17)`; 441 ms, Q).  The budget itself is not rescanned: it is the
maintainer's point that it is one number whatever the algorithm.  Three
players at 8 胡 on the desktop is not in T, having no budget until R is read
(a gate of 0 with a budget of 0 would cut every hand at its floor); if R
ships, that table gets its own run.  The web is not in T either: only four
players at 10 胡 gates at 15 there (budget 5,000,000, shipped slowest 377 ms
as wasm), and its other tables gate at 10, where the DP's slowest move is
under 10 ms; the web's table is U, below, declared the same day.
The desktop's lower tier is the web's bot and is not touched.  Few deals are
expected to part, since only the rare hand of 15 cards or fewer whose graph
outweighs 8,000,000 plays differently.  There is no figure for the size or
the sign: the cut replaces an exact answer with a deep graph read from
tables, so a small loss would not surprise.  What T buys is the limit: the
slowest move inside the gate becomes bounded by the budget like every other.

This declaration covers the timing and the trials.  The counted runs are
declared here, with their deal counts, once those are read and before any is
queued.

Declaration:

- **Timing:** natively on the Apple M4, release build, at each table
  `expect_time 300 1000 <gate> <deep> <deeper> 8000000 <players> <胡>` with
  gate 15 (as it ships) and gate 0: eight timings, one after another through
  the queue at `nice -n19`.  They run behind the counted runs of R and S, so
  the machine is quiet.  The limit is the iron rule's 500 ms natively on the
  M4.  The commands: four players at 10 胡, `... <gate> 20 18 8000000 4 10`;
  three, `... <gate> 17 0 8000000 3 10`; two, `... <gate> 17 0 8000000 2 10`;
  four at 8 胡, `... <gate> 17 0 8000000 4 8`.  Read: the slowest move, p99
  and mean of each, and of hands of 15 cards or fewer on their own.  Caveat:
  300 rounds seldom meet the DP's worst hand (R's four timings met one), so
  the gate-15 timings may show no move past 500 ms; the gate-0 arm is
  bounded by construction and its timing checks that the bound sits where the
  budget's other moves do.
- **Trials:** one per table, 400 deals at seed base 1, `RESHUFFLE=8`, not
  counted.  Candidate `EXPECT=new GATE_CARDS=0 SHALLOW=<deep>
  DEEPER=<deeper> BUDGET=8000000`; control `BASELINE_EXPECT=new
  BASELINE_GATE=15 BASELINE_SHALLOW=<deep> BASELINE_DEEPER=<deeper>
  BASELINE_BUDGET=8000000`, the desktop's bot as it ships at that table, with
  `PLAYERS` and `THRESHOLD` for the table.  Control from `main` HEAD, this
  declaration's commit, whose bots play as `555be5c`'s do.  `BASELINE_BUDGET`
  is new in `ab/src/main.rs` with this declaration: the control's budget, as
  `BASELINE_DEEPER` is its depth; a harness knob, no bot's play changes.  The
  other seats are `HeuristicBot`, and the score is the plain score of the
  deal.  The trials give the share of deals that part, the standard error and
  the time a deal, nothing else.
- **Counted runs, to come:** one per table, declared here with their deal
  counts once the trials are read and before any is queued: the fewest deals,
  in whole tens of thousands, for a standard error of 0.010 by the table's
  trial (the desktop's target), capped at 36 hours each.  If a trial has no
  deal that parts, the gate of 0 plays as the gate of 15 on those deals and
  the count is declared from the timing's evidence instead, with the
  maintainer.
- **Queue:** one pueue task, `desktop-gate-budget`, from a frozen copy of the
  working tree at this declaration's commit (`~/ab/tsap-oo-gate-budget`,
  script `target/gate-budget/desktop.sh`): the eight timings, then the four
  trials, about an hour.  It waits behind `desktop-budget-eight-three-run`
  (R) and `web-budget-eight-three-run` (S).

How to read it: per table, each on its own.  A win ships on the maintainer's
call: `bot` gets a gate of 0 where `search` is on and the table has a budget.
A loss is traced first (the deals that moved the most), then is the
maintainer's call against the limit, since T is asked for the limit's sake
and not for points.  A CI that straddles 0 is insufficient data, not "no
loss", and is also the maintainer's call, weighed with the timing.  Nothing
ships from the timing or the trials.

Read 2026-12-14, the timings and the trials.  None of it is counted.  One
pueue task, `desktop-gate-budget`, control `42901b5`, ran alone on the machine
through the queue at `nice -n19` and succeeded (37.8 minutes in all on the
Apple M4).  The timings are native, release build, seed base 1000, 300 rounds,
budget 8,000,000, times in ms, against the limit of 500 ms; each cell is gate
15 → gate 0:

| Table | Mean | p99 | Slowest | 15 or fewer: p99 at 15 cards | 15 or fewer: slowest |
| --- | ---: | ---: | ---: | ---: | ---: |
| four at 10 胡 | 80.44 → 80.43 | 329.11 → 329.38 | 422.90 → 421.81 | 201.11 → 201.28 | 225.01 → 224.45 |
| three at 10 胡 | 78.28 → 78.30 | 328.14 → 327.49 | 450.45 → 451.86 | 219.09 → 219.58 | 327.06 → 328.29 |
| two at 10 胡 | 68.54 → 68.37 | 291.59 → 289.47 | 391.55 → 391.35 | 222.82 → 220.09 | 385.58 → 323.67 |
| four at 8 胡 | 87.65 → 87.57 | 333.50 → 332.37 | 456.56 → 456.26 | 237.54 → 237.03 | 287.32 → 285.21 |

Both gates made the same number of decisions at each card count at every
table (2430, 2541, 2841 and 2255 in all), and no move passed 500 ms in
either arm, so these rounds did not meet a hand like R's 526 ms one.  The one
gap inside the gate is at two players, 385.58 against 323.67 ms at 15 cards:
it may be a hand the budget cuts or a stall of the machine (a 17-card maximum,
where both arms run the same code, moved by 28 ms at four players), and the
timing does not tell them apart.  So the timing shows that a gate of 0 costs
nothing; it does not show the bound at work.

The trials are 400 deals each at seed base 1, `RESHUFFLE=8`, not counted
(seconds include each trial's build):

| Table | Deals that part | Candidate minus control | Seat 1 wins, both arms | Seconds |
| --- | ---: | ---: | ---: | ---: |
| four at 10 胡 | 0 | +0.000 ± 0.000 | 22.25% | 172 |
| three at 10 胡 | 0 | +0.000 ± 0.000 | 31.00% | 170 |
| two at 10 胡 | 0 | +0.000 ± 0.000 | 52.50% | 167 |
| four at 8 胡 | 0 | +0.000 ± 0.000 | 23.50% | 175 |

No deal parts at any table.  A standard error of zero sizes no run, and none
parting in 400 only says that fewer than about 0.75% do (95%).  As declared,
the deal counts are then to be settled with the maintainer, so **no counted
run is declared or queued**, and the gate stays at 15.  Proposed to them:
10,000 deals a table, about 1.2 hours each at the trials' 0.43 s a deal, read
first for the share of deals that part; a share too small for a verdict in
points leaves the call to the limit alone.

Amended 2026-12-14, with the maintainer, before any of the check's data: **a
check in place of the counted runs.**  The 10,000 deals proposed above would
not give a verdict.  If 0.75% of deals parted, the most the trials leave
likely, and each moved by S's +0.292 points, the effect would be about 0.002
points a deal, which takes about 250,000 deals, 30 hours a table, to tell from
zero.  And a win is not to be expected, since the cut replaces an exact answer.
So T is judged by what it is for, the limit, with the harm bounded instead of
a win shown.  The exception to the iron rule is written in `CLAUDE.md`, under
"Time limit", and covers only changes made to keep that limit.

- **The check:** `examples/gate_budget.rs`.  The bot as it ships at the table,
  gated at 15, sits in seat 1 among `HeuristicBot`s and plays every move.  At
  each hand of 15 cards or fewer the same bot gated at 0 is asked too.  Where
  the budget cuts its graph some value differs, and the program records
  whether the move changes and what the changed move loses by the gate-15
  graph's values, which are exact for the model.  Both are timed at every such
  hand, taking turns to go first.  A move past the limit is timed three times
  more on the same hand, and the median of those counts.
- **Tables:** T's four, and the desktop at three players at 8 胡, `(15, 17)`,
  which has a budget of 8,000,000 since R shipped and is where the 526 ms hand
  was met.  U's table is declared below.  The desktop at two players at 8 胡
  joins only if V wins and ships; with no budget, a gate of 0 would cut every
  hand at its floor.
- **Size:** 3,000 rounds a table, ten times the timings above, on one fresh
  seed base for all tables, the clock when the task starts.
- **A table passes** when both hold.  (1) The points lost a deal, summed over
  each deal's changed moves, have an upper 95% end (the mean plus 1.96 standard
  errors over deals) under 0.01.  (2) Every gate-0 move on a hand of 15 cards
  or fewer is inside the limit, 500 ms natively.  Past 15 cards the two bots
  are one, so those moves are timed and reported but are not part of the test;
  so are the gate-15 bot's own overruns, which are evidence for the change but
  not required.
- **No hand cut at a table** still passes, reported as "no cut seen" and not as
  proof that the bound works.
- **On a pass** the table's gate of 0 may ship on the maintainer's call with no
  A/B.  **On a fail** the table keeps its gate of 15, and the worst hands go to
  the maintainer.  Each table is read on its own.
- **Caveats:** the loss is the model's opinion, with the model's known errors
  ("Known approximations", below), not points won or lost at the table.  With
  few changed moves the normal interval is rough, so the count of them and the
  worst are reported beside it.
- **Queue:** one pueue task, `gate-budget-check`, behind V's and W's counted
  runs, single-threaded and alone on the machine: T's five tables natively,
  then U's as wasm, about 35 minutes a table by the timings above.  It runs
  from a frozen copy of this declaration's commit (`~/ab/tsap-oo-gate-check`,
  script `target/gate-budget/check.sh`).

Declared 2026-12-15, before any of its data: **the check at two players at
8 胡, on the desktop.**  T's amendment said the desktop at two players at 8 胡
joins only if V wins and ships.  It has.  This check is declared before any
result of the check of T and U is read, and no trial at a gate of 0 has been
played at this table.  It runs `examples/gate_budget.rs` under the same pass
rule, reading, and caveats as T's amended check, with no new rule.

- **Table:** desktop, two players, 8 胡, no 底, no 點花, `(15, 17)`, no third
  claim, budget 8,000,000: `gate_budget 3000 <seed> 17 0 8000000 2 8 500`.
- **Size:** 3,000 rounds on its own fresh seed base, the clock when the task
  starts.
- **Pass rule:** upper 95% end of points lost a deal under 0.01, and every
  gate-0 move on a hand of 15 cards or fewer inside 500 ms natively.  **On a
  pass** the gate of 0 may ship at this table on the maintainer's call with no
  A/B; **on a fail** it stays at 15.
- **Queue:** one pueue task, `gate-budget-check-eight-two`, behind
  `gate-budget-check`, single-threaded and alone on the machine, `nice -n19`,
  about 35 minutes, from a frozen copy of this declaration's commit
  (`~/ab/tsap-oo-gate-check-eight-two`).

Read 2026-12-15, the check (pueue `gate-budget-check`,
`examples/gate_budget.rs`, frozen copy `afa4a1d` (the unsigned twin, same
tree, of `02a0a0f` on main); seed base 1797290750 for all six tables, 3,000
rounds a table; 3.6 hours in all on the Apple M4 through the queue at
`nice -n19`, single-threaded, alone in the queue): natively against the
500 ms limit, **all five desktop tables pass**.  Every table has its upper 95%
end of points lost a deal under 0.01 and every gate-0 move on a hand of 15
cards or fewer inside 500 ms.

| Table | Hands of 15 or fewer | Cut | Move changes | Points lost a deal, upper 95% | Slowest, gate 15 → gate 0 (ms) | Past 500 ms, gate 15 → gate 0 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| four at 10 胡 | 11,870 | 2 | 0 | 0.00000 | 525.83 → 355.53 | 1 → 0 |
| three at 10 胡 | 13,100 | 1 | 0 | 0.00000 | 311.80 → 299.41 | 0 → 0 |
| two at 10 胡 | 14,738 | 3 | 1 | 0.00000 | 463.47 → 325.04 | 0 → 0 |
| four at 8 胡 | 10,629 | 8 | 2 | 0.00000 | 617.21 → 348.11 | 1 → 0 |
| three at 8 胡 | 12,006 | 4 | 0 | 0.00000 | 427.86 → 382.31 | 0 → 0 |

Every cut hand has 15 cards.  The three changed moves each lose 0.0000 points
to four decimals by the gate-15 graph's values.  So few changes make the
normal interval rough, as the declaration warned; the count and the worst are
what to read.

The gate-15 bot, which ships, passed 500 ms inside the gate at two tables, one
hand each (525.83 and 617.21 ms); both are hands the budget cuts, and at a
gate of 0 they took 355.53 and 310.90 ms.  Each was timed three times more and
the median counted, so they are not stalls.  The mean time inside the gate
does not move (12 to 18 ms at every table in both arms).

Outside the test, reported as declared: past 15 cards, where the two bots are
one, moves went past 500 ms at three tables: 4 of 12,205 at four players at
10 胡 (slowest 537.24 ms), 2 of 12,622 at three players at 10 胡 (547.74 ms),
and 1 of 12,325 at three players at 8 胡 (510.25 ms).  Those moves are timed
once, with no repeat, so a stall is not ruled out.  A gate of 0 neither causes
nor cures them.  The 300-round timings that chose the budget of 8,000,000 met
none.

Each table's gate of 0 may ship on the maintainer's call with no A/B; nothing
ships from this by itself, no bot's play changes, and the gate stays at 15
until then.  The desktop at two players at 8 胡 has its own check,
`gate-budget-check-eight-two`.

Read 2026-12-15, the check at two players at 8 胡 (pueue
`gate-budget-check-eight-two`, `examples/gate_budget.rs` on frozen copy
`40d7d7f`, the unsigned twin of `ef61e3a` on main with the same tree;
desktop, no 底, no 點花, `(15, 17)`, budget 8,000,000; seed base 1797303595;
3,000 rounds; 36 minutes on the Apple M4 through the queue at `nice -n19`,
alone in the queue): **the table passes**.  Across 13,385 hands of 15
cards or fewer, 9 are cut (all at 15 cards) and none changes the move:
points lost are 0.00000 a deal, upper 95% end 0.00000 (limit 0.01).  Inside
the gate, the slowest move is 408.23 ms at gate 15 and 314.12 ms at gate 0
(mean 15.82 and 15.79 ms), with no move past 500 ms in either arm.  Past 15
cards, where the two are one bot: 13,093 moves, slowest 463.51 ms, none
past the limit.

The gate-15 bot did not overrun here, so this run shows the cut lowering the
slowest move, not a limit broken and repaired.  With this, the gate of 0 has
passed at every desktop table that has a budget (the five other desktop
tables and the web's one had already passed).  It may ship on the
maintainer's call with no A/B; nothing ships from this by itself, the gate
stays at 15 until then, and no bot's play changes.

Declared 2026-12-15, before any of its data: **the desktop's moves past 15
cards, timed again.**  Asked for by the maintainer.  In T's check, past 15
cards, 7 of the desktop's moves passed 500 ms: 4 at four players at 10 胡
(slowest 537.24 ms), 2 at three players at 10 胡 (547.74 ms), and 1 at three
players at 8 胡 (510.25 ms).  Each was timed once.  The question is whether
those were stalls of the machine or a budget of 8,000,000 that is too large.
`examples/gate_budget.rs` now treats a move past the gate as it treats one
inside: a move past the limit is timed three times more on the same hand and
the median of those counts; it prints a row with the hand, the first time and
the median.

- **Tables and commands:** those three tables, 3,000 rounds each, on the same
  seed base as the check, 1797290750, so that the same hands come up again
  (play does not depend on time):
  `gate_budget 3000 1797290750 20 18 8000000 4 10 500`,
  `gate_budget 3000 1797290750 17 0 8000000 3 10 500`, and
  `gate_budget 3000 1797290750 17 0 8000000 3 8 500`.
- **Reading:** a hand is a real overrun when its median is past 500 ms.  No
  real overrun at a table: the budget stays there.  Any real overrun: the
  budget stays until the maintainer decides, and the hands go to the
  maintainer; a smaller budget would be its own declaration, with its own
  timing and check.  Nothing ships from this and no bot's play changes.
- **Caveat:** the three repeats follow the first ask, so they find the bot's
  kept block moves already worked out; the first time is therefore printed
  beside the median, and a hand whose first time is past 500 ms again but
  whose median is not is reported as undecided.
- **Queue:** one pueue task, `past-gate-retime`, natively at `nice -n19`,
  about 1.8 hours, from a frozen copy of this declaration's commit
  (`~/ab/tsap-oo-past-gate-retime`).

Read 2026-12-15, the desktop's moves past 15 cards, timed again (pueue
`past-gate-retime`, `examples/gate_budget.rs`, frozen copy `6206ae9`, the
unsigned twin, same tree, of `2ec16ed` on main; seed base 1797290750; 3,000
rounds a table; 1.8 hours on the Apple M4 through the queue at `nice -n19`):
by the declared rule (a real overrun when the median of three repeats is past
500 ms; undecided when the first time is past but the median is not), two
tables had real overruns, so the budget of 8,000,000 stays until the
maintainer decides.  Four players at 10 胡 had three real overruns and one
undecided; three players at 10 胡 had one real overrun; three players at 8 胡
had none (slowest 489.12 ms), and the budget stays there.

| Table | Seed | Cards | First ms | Median ms | Reading | Replay medians, ms |
| --- | ---: | ---: | ---: | ---: | --- | ---: |
| four at 10 胡 | 1797291393 | 18 | 521.79 | 503.54 | overrun | 446.85, 452.16, 465.91 |
| four at 10 胡 | 1797291407 | 18 | 552.62 | 507.07 | overrun | 455.40, 462.62, 472.42 |
| four at 10 胡 | 1797291915 | 20 | 619.85 | 1563.28 | overrun | 362.79, 373.38, 381.54 |
| four at 10 胡 | 1797293520 | 18 | 502.40 | 493.90 | undecided | 477.87, 485.45, 489.17 |
| three at 10 胡 | 1797291418 | 20 | 521.90 | 516.70 | overrun | 489.00, 501.86, 506.56 |

The median of 1563.28 ms cannot be the bot's own cost: T's check played the
same hand and its slowest move at that table was 537.24 ms.  The machine was
slowed for longer than one move, and a median of three back-to-back repeats
does not remove that.  Therefore an undeclared replay was run after the data,
a diagnostic that does not change the verdict: the same frozen binary
replayed only those five rounds, three passes on the same day, queue empty,
at `nice -n19`.  The last column is the median from each pass.  In a replay
the bot starts cold at that round rather than carrying over the earlier
rounds.

In the replay, every median at four players was under 500 ms, though one
first time (seed 1797293520) reached 500.39 ms.  The three-player hand stayed
at the limit: first times were 500.42, 511.07 and 519.97 ms, and two of three
medians passed 500 ms.  There the budget itself, not a stall, took the move
to the limit; the excess is about 1% on the replay's medians.

Nothing ships, and no bot's play changes.  A smaller budget would be its own
declaration, with its own timing and check.

Decided 2026-12-15, by the maintainer: the budget stays at 8,000,000 at both
tables, the overruns above known.

### U: the budget inside the gate, on the web

Declared 2026-12-13, before any deal of it is played or timed.

U is T's counterpart on the web, asked for by the maintainer on the same day,
after T was declared ("declare the web table too").  It covers one table on
one client: the web, four players at 10 胡, no 底, no 點花.  This is the
web's only table that gates at 15; its other tables gate at 10, where the
DP's slowest move is under 10 ms as wasm, so a gate of 0 has nothing to cut
there and they are not measured.  Today it plays `bot(rules, false)` in
`web/src/lib.rs`: `(15, 20)`, the exact DP at 15 cards or fewer, two claims
deep to all 20 cards past it, no third claim, and a budget of 5,000,000 (L);
shipped slowest move 377 ms as wasm on the M4 against the limit of 455 ms
(1 second on an iPhone 11).  No timing so far has met a move of the gate's DP
past 455 ms at this table; T's reason holds all the same, since nothing
bounds that DP.

U measures a gate of 0 against the gate of 15, both with the budget of
5,000,000 and two deep to 20: as in T, a hand of 15 cards or fewer whose
whole graph fits the budget plays as now, and one whose graph does not is cut
where the budget runs out.  The web's budget is smaller than the desktop's,
so more hands may be cut than in T.  The page is also the mobile client,
where the hint blocks the main thread.  This bot is also the desktop's lower
tier (section O), run natively; that tier follows the web's table, as it did
after P.

This declaration covers the timing and the trial.  The counted run is declared
here, with its deal count, once those are read and before it is queued.

Declaration:

- **Timing:** as wasm under node (`wasm32-wasip1`) on the Apple M4,
  `expect_time 300 1000 <gate> 20 0 5000000 4 10` with gate 15 (as it ships)
  and gate 0: two timings through the queue at `nice -n19`.  The limit is the
  iron rule's 455 ms as wasm on the M4.  Read as in T: the slowest move, p99
  and mean, and hands of 15 cards or fewer on their own.  T's caveat about
  300 rounds holds.
- **Trial:** 400 deals at seed base 1, `RESHUFFLE=8`, not counted.  Candidate
  `EXPECT=new GATE_CARDS=0 SHALLOW=20 BUDGET=5000000`; control
  `BASELINE_EXPECT=new BASELINE_GATE=15 BASELINE_SHALLOW=20
  BASELINE_BUDGET=5000000`, the web's bot as it ships at this table, four
  players at 10 胡.  Control `42901b5`, T's declaration, whose bots play as
  `555be5c`'s do.  The other seats are `HeuristicBot`, and the score is the
  plain score of the deal.  The trial gives the share of deals that part, the
  standard error and the time a deal, nothing else.
- **Counted run, to come:** declared here with its deal count once the trial
  is read and before it is queued: the fewest deals, in whole tens of
  thousands, for a standard error of 0.015 by the trial (the web's target),
  capped at 36 hours.  If no deal of the trial parts, as in T.
- **Queue:** one pueue task, `web-gate-budget`, from T's frozen copy
  (`~/ab/tsap-oo-gate-budget`, at `42901b5`; script
  `target/gate-budget/web.sh`), behind T's task `desktop-gate-budget`: the
  two timings, then the trial, about a quarter of an hour.

How to read it: as in T, on its own, not waiting on T's verdicts.  A win ships
on the maintainer's call: `bot` gets a gate of 0 at four players at 10 胡
when `search` is off, and the desktop's lower tier with it.  A loss is traced
first, then is the maintainer's call against the limit.  A CI that straddles
0 is insufficient data, not "no loss", also the maintainer's call.  Nothing
ships from the timing or the trial.

Read 2026-12-14, the timings and the trial.  None of it is counted.  One pueue
task, `web-gate-budget`, control `42901b5`, ran after T's task from the same
frozen tree and succeeded (7.7 minutes in all on the Apple M4).  The timings
are wasm under node (`wasm32-wasip1`), `expect_time 300 1000 <gate> 20 0
5000000 4 10`, seed base 1000, 300 rounds, times in ms, against the limit of
455 ms:

| Hands | Gate 15: mean, p99, slowest | Gate 0: mean, p99, slowest |
| --- | ---: | ---: |
| all | 71.04, 271.78, 367.60 | 70.56, 271.08, 362.99 |
| 14 cards | 29.99, 159.35, 264.30 | 29.78, 159.29, 260.18 |
| 15 cards | 55.50, 302.95, 342.99 | 53.98, 253.76, 282.27 |

Both gates made the same 2406 decisions at each card count, and no move passed
455 ms in either arm.  At 15 cards p99 falls by 49 ms and the slowest move by
61 ms with a gate of 0, while every other card count stays within 5 ms.  That
is what cutting the few heaviest hands at the budget would look like, though
the timing does not count the hands cut.

The trial, 400 deals at seed base 1, `RESHUFFLE=8`, not counted: 0 deals part,
+0.000 ± 0.000, seat 1 wins 22.00% in both arms, 111 seconds with its build.

As in T, a standard error of zero sizes no run, so **no counted run is
declared or queued**: the deal count is to be settled with the maintainer, and
the gate stays at 15.  Proposed to them: 10,000 deals, about 0.8 hours at the
trial's 0.28 s a deal, read as T's would be.

Amended 2026-12-14, with the maintainer, before any of the check's data: as in
T, the check `examples/gate_budget.rs` takes the place of the counted run, with
T's rules for a pass and a fail.  Here it runs as wasm under node
(`wasm32-wasip1`) with the web's `(15, 20)` and budget of 5,000,000 at four
players at 10 胡, 3,000 rounds on the same seed base, against the limit of
455 ms, last in the same task.

Read 2026-12-15, the check (pueue `gate-budget-check`, last in the same task,
`examples/gate_budget.rs`, frozen copy `afa4a1d` (the unsigned twin, same
tree, of `02a0a0f` on main); seed base 1797290750, 3,000 rounds; wasm under
node on the Apple M4 through the queue at `nice -n19`, single-threaded, alone
in the queue, part of the 3.6 hours in all): at four players at 10 胡,
`(15, 20)`, budget 5,000,000, against the 455 ms limit, **the table passes**.
Of 11,434 hands of 15 cards or fewer, 23 are cut, all at 15 cards; 1 changes
the move, losing 0.0000 points, and the upper 95% end of points lost is
0.00000 a deal (under 0.01).  The slowest move inside the gate goes from
717.51 ms at gate 15 to 347.01 ms at gate 0, and hands past 455 ms go from 2
(717.51 and 550.51 ms, medians of three repeats) to 0; those two hands took
202.81 and 316.41 ms at a gate of 0.  By the benchmark ratio (0.46), 717.51 ms
is about 1.56 s on an iPhone 11 (no phone timed).  Past the gate, the slowest
of 12,274 moves is 412.56 ms, none past the limit.

The gate of 0 may ship on the maintainer's call with no A/B, the desktop's
lower tier with it; nothing ships from this by itself, no bot's play changes,
and the gate stays at 15 until then.

Shipped 2026-12-15, on the maintainer's call, after the checks of T and U
passed: `bot` in `web/src/lib.rs` gates at 0 (was 15) at the desktop's six
tables with a budget of 8,000,000 (four, three and two players, at 10 胡 and
at 8 胡, no 底, no 點花, `search` on) and at the web's four players at 10 胡
(no 底, no 點花, budget 5,000,000, `search` off; the desktop's lower tier with
it).  A gate of 0 puts every hand under the budget: a hand whose whole graph
fits is still solved exactly, and one whose graph does not fit is cut where
the budget runs out and its leaves read from the `Eval` tables.  Unchanged:
the web's other tables gate at 10, where the DP takes under 10 ms; the
desktop's tables under a 底 or 點花 gate at 15, since they have no budget and
a gate of 0 there would cut every hand at its floor.

No A/B was run: the change shipped under the exception of 2026-12-14 in
`CLAUDE.md`, "Time limit", for a change made only to keep the limit, its harm
bounded by checks declared before their data (`examples/gate_budget.rs`, pueue
`gate-budget-check`, seed base 1797290750, and `gate-budget-check-eight-two`,
seed base 1797303595, 3,000 rounds a table).  In those checks 50 of 87,162
hands of 15 cards or fewer are cut over the seven tables and 4 change the
move, each losing 0.0000 points, with the upper 95% end of points lost 0.00000
a deal at every table.  Slowest move inside the old gate: desktop 617.21 to
382.31 ms across the tables (limit 500 ms); web 717.51 to 347.01 ms (limit
455 ms).  Hands past the limit inside the old gate drop from 4 (two desktop,
two web) to 0.  T and U are closed.

### V: the desktop's budget at two players at 8 胡

Declared 2026-12-13, before any deal of it is played or timed.

On 2026-12-13, with R's and S's counted runs and T's and U's tasks in flight,
the maintainer asked for more work to be authored and queued.  V and W take
the next table of item 1 of "What is left": 8 胡 at two players, the desktop
first and then the web (W, below).  This is the last table at 8 胡 with no
底 or 點花 that has no budget on either client.  The desktop has a budget
of 8,000,000 at four, three and two players at 10 胡 with no 底 or 點花
(L, N), and at four players at 8 胡 with no 底 or 點花 (Q).  It has a budget
of 0 at 8 胡 at three players (pending R) and at two players, and at every
table under a 底 or 點花.  V is one table on one client: the desktop, two
players, 8 胡, no 底, no 點花.

Today that table plays `bot(rules, true)` in `web/src/lib.rs`: `(15, 17)`,
the exact DP at 15 cards or fewer, a graph two claims deep at 16 and 17 cards
and one deep at 18 to 20, no third claim, its leaves read from `Eval::of`,
which at two players at 8 胡 is the two-player 8-胡 table
(`src/eval-16-2-8.bin`; "An `Eval` for two players at 8 胡", above), under
`ExpectBot::new`'s `Outlook` for this table, `Outlook::new` times 1.3.  On
the desktop this bot is the opponent as well as the hint.  It is the
desktop's upper tier (section O); the lower tier, `bot(rules, false)` run
natively, is the web's bot and is W's table, not V's.  With a budget, the
depths by card count stay as a floor; past them whole layers are expanded
while the layers expanded weigh the budget or less together, and a hand whose
claims run out inside the budget is solved exactly.  The gate stays at 15, as
this table ships, so the budget reaches only hands of 16 to 20 cards.  T
(above) asks whether the gate should be 0 at the desktop's four budgeted
tables and is not read; if T moves the gate, a gate of 0 at this table is its
own declaration.  There is no figure for the prize.  For scale, N from this
same floor at 10 胡 won +0.075 ± 0.009 at two players; Q at four players at
8 胡, from the same floor, won +0.092 ± 0.011; R at three players at 8 胡 is
not read yet.  The arms differ only in the budget; raising the floor is not
part of V and would be its own run.

This declaration covers the timing and the trials.  The counted run is
declared here, with its budget and deal count, once those are read and before
it is queued, as Q's and R's were.

Declaration:

- **Timing:** natively on the Apple M4, release build,
  `expect_time 300 1000 15 17 0 <budget> 2 8`, at budget 0 (as it ships),
  5,000,000, 8,000,000 and 12,000,000: four timings, one after another, alone
  on the machine through the queue, `nice -n19`.  The limit is the iron rule's
  for the desktop (L): a slowest move of 500 ms natively on the M4, 1 second
  on a machine half as fast.
- **Choosing the budget:** the largest of the three whose slowest move over
  the 300 rounds is under 500 ms with a margin, as L's, N's, Q's and R's were
  picked.  If none fits, there is no candidate and the table stays.  If
  12,000,000 fits with room to spare, a larger budget is another scan,
  declared then.
- **Trials:** 400 deals at seed base 1, not counted, for each of the three
  budgets.  Candidate `PLAYERS=2 THRESHOLD=8 EXPECT=new GATE_CARDS=15
  SHALLOW=17 BUDGET=<b>`; control `PLAYERS=2 THRESHOLD=8 BASELINE_EXPECT=new
  BASELINE_GATE=15 BASELINE_SHALLOW=17`, the desktop's bot as it ships at this
  table, from `main` HEAD, this declaration's commit, whose bots play as
  `63981cd`'s do.  The other seat is `HeuristicBot`, the score is the plain
  score of the deal, `RESHUFFLE=8`.  They give the standard error and the time
  a deal, nothing else; they do not change the budget.
- **Counted run, to come:** at the chosen budget, the arms as in the trial,
  the seed base the clock at its start.  Its deal count is the fewest, in
  whole tens of thousands, that brings the standard error to 0.010 by its
  trial (N's and Q's target); capped at 36 hours of the machine.
- **Queue:** one pueue task, `desktop-budget-eight-two`, from one frozen copy
  of the working tree (`~/ab/tsap-oo-budget-eight-two`, script
  `target/budget-eight-two/desktop.sh`), behind R's and S's counted runs and
  T's and U's tasks: the four timings, then the three trials.  W's task waits
  behind it in the same queue; the queue gives the timings the machine alone.

How to read it: a win ships nothing by itself.  The call is the maintainer's
against the timing.  On their call `bot` gets `.budget(<b>)` at two players
at 8 胡 with no 底 or 點花 when `search` is on (the desktop's upper tier).  At
a standard error of 0.010 a gain under about 0.02 reads as insufficient data,
which is not "no gain".  On insufficient data or a loss the table stays as it
is; on a loss the deals that moved the most are traced first.  The web and the
desktop's lower tier are not touched by V.

Read 2026-12-14, the timings and the trials.  None of it is counted.  One
pueue task, `desktop-budget-eight-two`, control `2393712`, ran alone on the
machine through the queue at `nice -n19` and succeeded (25.7 minutes in all on
the Apple M4).  The timings are native, release build,
`expect_time 300 1000 15 17 0 <budget> 2 8`, seed base 1000, 300 rounds, times
in ms, against the limit of 500 ms:

| Budget | Mean | p99 | Slowest | Slowest over 15 cards | Slowest at 15 or fewer |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 0 (as it ships) | 10.19 | 124.06 | 459.92 | 44.56 | 459.92 |
| 5,000,000 | 46.31 | 189.08 | 461.22 | 245.59 | 461.22 |
| 8,000,000 | 71.74 | 281.11 | 465.51 | 403.96 | 465.51 |
| 12,000,000 | 100.12 | 429.76 | 625.67 | 625.67 | 455.91 |

12,000,000 breaks the limit (626 ms at 20 cards, and 508 ms at 18).
8,000,000 is the largest that fits: its slowest budgeted move is 404 ms, at 20
cards.  I therefore take a budget of 8,000,000, which is the desktop's budget
at every measured table.  The slowest move of all, about 460 ms whatever the
budget, is the gate's exact DP at 15 cards, which the bot plays today; it is
inside the limit, but nearer to it than any budgeted move at 8,000,000, and is
T's subject, not V's.  The mean over every decision goes from 10.19 to
71.74 ms.

The trials are 400 deals each at seed base 1, `RESHUFFLE=8`, not counted,
each inconclusive (seconds include each trial's build).  The point estimates
are all below zero, but the trials share their deals, so that is one
observation, about one standard error from zero, and not three:

| Budget | Deals that part | Candidate minus control | Seat 1 wins, control → candidate | Seconds |
| ---: | ---: | ---: | ---: | ---: |
| 5,000,000 | 174 | −0.128 ± 0.102 | 51.88% → 51.31% | 216 |
| 8,000,000 | 187 | −0.144 ± 0.109 | 51.00% → 50.47% | 306 |
| 12,000,000 | 189 | −0.034 ± 0.120 | 50.69% → 50.72% | 411 |

Declared 2026-12-14, before any deal of it is played: **the counted run.**

- `desktop-budget-eight-two-run`: two players, candidate
  `PLAYERS=2 THRESHOLD=8 EXPECT=new GATE_CARDS=15 SHALLOW=17 BUDGET=8000000`,
  control `PLAYERS=2 THRESHOLD=8 BASELINE_EXPECT=new BASELINE_GATE=15
  BASELINE_SHALLOW=17`, **50,000 deals**.  The trial's standard error of
  0.109 at 400 deals takes 400 × (0.109 / 0.010)² ≈ 47,500 deals to reach
  0.010.
- `RESHUFFLE=8`, the seed base the clock at its start, the other seat
  `HeuristicBot`, the plain score of the deal, queued through `ab/queue.sh`,
  first in the queue with W's counted run behind it.  The control is `main`
  HEAD when queued, whose bots play as `2393712`'s do at this table, so the
  arms differ only in the budget.
- Time: the trial at 8,000,000 played 400 deals in 306 seconds, its build
  included, about 0.77 s a deal, so about 11 hours on the M4, inside the cap
  of 36.
- Reading: as declared above.  A win ships nothing by itself; at a standard
  error of 0.010 a gain under about 0.02 reads as insufficient data, which is
  not "no gain".

Read 2026-12-15, the counted run (pueue `desktop-budget-eight-two-run`,
control `ae049d7` (the unsigned twin, same tree, of `e688a32` on main),
measured from a frozen copy of that same commit, 50,000 deals declared before
the data, seed base 1797239842, `RESHUFFLE=8`; 9.6 hours on the Apple M4
through the queue at `nice -n19`, against an estimate of about 11, inside the
declared cap of 36): 22,100 of 50,000 deals part, 44.2%, and among them the
mean is +0.136, with a standard deviation of 9.25 within a deal and 1.32
between deals.  Seat 1 wins 51.20% against the control's 50.91%.  **Candidate
minus control: +0.060 ± 0.010 points a deal, 95% CI [+0.040, +0.081], a win**,
about 6 standard errors from zero; the standard error is the 0.010 aimed at.
The uncounted trial at this budget read −0.144 ± 0.109 on 400 deals, under two
standard errors from zero; the counted run, not the trial, gives the verdict.
The arms are candidate `PLAYERS=2 THRESHOLD=8 EXPECT=new GATE_CARDS=15
SHALLOW=17 BUDGET=8000000` against control `PLAYERS=2 THRESHOLD=8
BASELINE_EXPECT=new BASELINE_GATE=15 BASELINE_SHALLOW=17`, two players at
8 胡, no 底, no 點花, with `HeuristicBot` in the other seat.  Because the
arms differ only in the budget, this is what a budget of 8,000,000 adds on top
of the desktop's upper-tier bot as it ships at this table.  For scale, it
matches R's +0.060 ± 0.011 at three players at 8 胡 and sits below Q's
+0.092 ± 0.011 at four players at 8 胡 and N's +0.075 ± 0.009 at two players
at 10 胡, all from the same floor.

Nothing ships from this by itself, as declared.  The call is the maintainer's,
against the timing (native, release build, on the Apple M4): the slowest move
goes from 459.92 to 465.51 ms, under the 500 ms limit (about 0.93 s on the
reference client, a machine half as fast), p99 from 124.06 to 281.11 ms, and
the mean over every decision from 10.19 to 71.74 ms.  That slowest move is the
gate's own 15-card DP in both, and the slowest budgeted move is 403.96 ms; a
gate of 0 at this table needs its own declaration.  On their call, `bot` in
`web/src/lib.rs` gets `.budget(8_000_000)` at two players at 8 胡 with no 底
or 點花 when `search` is on (the desktop's upper tier).  The web and the lower
tier are not touched.  This closes V's runs.

Shipped on the desktop 2026-12-15, on the maintainer's call, after V's win:
`bot` in `web/src/lib.rs` now calls `ExpectBot::budget(8_000_000)` (was 0,
off) at two players at 8 胡 with no 底 or 點花 when `search` is on, which is
the desktop's upper calibration tier, where this bot is the one opponent as
well as the hint.  The desktop's upper tier now has this same budget at every
table size at 10 胡 and at 8 胡 with no 底 or 點花.  The gate stays at 15.
Past it the bot plays a graph two claims deep at 16 and 17 cards and one deep
at 18 to 20, as before, and whole layers deeper for as long as the layers
expanded weigh 8,000,000 or less together; a hand whose claims run out inside
the budget is solved exactly.  The A/B gain is +0.060 ± 0.010 points a deal
(95% CI [+0.040, +0.081], a win; seat 1 wins 51.20% against 50.91%, 22,100 of
50,000 deals parting).  Timed natively, release build, on an Apple M4 over 300
rounds (`expect_time 300 1000 15 17 0 8000000 2 8`), the slowest move goes
from 459.92 to 465.51 ms, under the 500 ms limit (about 0.93 s on the
reference client, a machine half as fast; the gate's own 15-card DP in both),
p99 from 124.06 to 281.11 ms, and the mean over every decision from 10.19 to
71.74 ms.  V is closed.  The web and the desktop's lower tier (budget 0 at
this table; W's run is in flight) and every table under a 底 or 點花 are
unchanged.

### W: the web's budget at two players at 8 胡

Declared 2026-12-13, before any deal of it is played or timed, together with
V; it runs after V's task.

The web has a budget of 5,000,000 at four, three and two players at 10 胡 with
no 底 or 點花 (L, M), and at four players at 8 胡 with no 底 or 點花 (P).  It
has a budget of 0 at 8 胡 at three players (pending S) and at two players, and
under any 底 or 點花.  W is one table on one client: the web, two players,
8 胡, no 底, no 點花.

Today that table plays `bot(rules, false)`: `(10, 0)`, the exact DP with 10
cards or fewer, and past that gate a graph one claim deep at 11 to 20 cards,
its leaves read from `Eval::of` (the two-player 8-胡 table,
`src/eval-16-2-8.bin`) under `ExpectBot::new`'s `Outlook` for this table
(`Outlook::new` times 1.3).  It has neither H's depth (two deep to 17), which
the web has at two players at 10 胡, nor a gate of 15.  With a budget, the
depths by card count stay as a floor; past them whole layers are expanded
while the layers expanded weigh the budget or less together, and a hand whose
claims run out inside the budget is solved exactly.  With a gate of 10 the
budget reaches hands of 11 to 15 cards too.  There is no figure for the prize.
For scale, P, at four players at 8 胡 from this same gate and floor, won
+0.167 ± 0.015; M at two players at 10 胡 won +0.078 ± 0.014, from a gate of
10 but from two deep to 17; S is not read yet.  The arms differ only in the
budget; raising the floor (deep 17) is not part of W and would be its own run.
W's bot is also the desktop's lower tier (section O), where
`bot(rules, false)` runs natively; that tier follows the web's table, as it
did after P.

This declaration covers the timing and the trials.  The counted run is
declared here, with its budget and deal count, once those are read and before
it is queued, as P's and S's were.

Declaration:

- **Timing:** as wasm under node (`wasm32-wasip1`),
  `expect_time 300 1000 10 0 0 <budget> 2 8`, at budget 0 (as it ships),
  3,000,000, 5,000,000 and 8,000,000: four timings, one after another, alone
  on the machine through the queue, `nice -n19`, on the Apple M4.  The limit
  is the iron rule's: a slowest move of 455 ms as wasm on the M4, 1 second on
  an iPhone 11.
- **Choosing the budget:** the largest of the three whose slowest move over
  the 300 rounds is under 455 ms with a margin, as L's, M's, P's and S's were
  picked.  If none fits, there is no candidate and the table stays.  If
  8,000,000 fits with room to spare, a larger budget is another scan, declared
  then.
- **Trials:** 400 deals at seed base 1, not counted, for each of the three
  budgets.  Candidate `PLAYERS=2 THRESHOLD=8 EXPECT=new GATE_CARDS=10
  SHALLOW=0 BUDGET=<b>`; control `PLAYERS=2 THRESHOLD=8 BASELINE_EXPECT=new
  BASELINE_GATE=10 BASELINE_SHALLOW=0`, the web's bot as it ships at this
  table, from `main` HEAD, this declaration's commit, whose bots play as
  `63981cd`'s do.  The other seat is `HeuristicBot`, the score is the plain
  score of the deal, `RESHUFFLE=8`.  They give the standard error and the time
  a deal, nothing else; they do not change the budget.
- **Counted run, to come:** at the chosen budget, the arms as in the trial,
  the seed base the clock at its start.  Its deal count is the fewest, in
  whole tens of thousands, that brings the standard error to 0.015 by its
  trial (M's and P's target); capped at 36 hours of the machine.
- **Queue:** one pueue task, `web-budget-eight-two`, from the same frozen copy
  as V's (script `target/budget-eight-two/web.sh`), behind
  `desktop-budget-eight-two`: the four timings, then the three trials.

How to read it: a win ships nothing by itself.  The call is the maintainer's
against the timing (the page is also the mobile client, where the hint blocks
the main thread).  On their call `bot` gets `.budget(<b>)` at two players at
8 胡 with no 底 or 點花 when `search` is off.  On insufficient data or a loss
the table stays as it is; on a loss the deals that moved the most are traced
first.  V and W are read each on its own: neither waits on the other's
verdict.

Read 2026-12-14, the timings and the trials.  None of it is counted.  One
pueue task, `web-budget-eight-two`, control `2393712`, ran after V's task from
the same frozen tree and succeeded (18.7 minutes in all on the Apple M4).  The
timings are wasm under node (`wasm32-wasip1`),
`expect_time 300 1000 10 0 0 <budget> 2 8`, seed base 1000, 300 rounds, times
in ms over every decision, against the limit of 455 ms:

| Budget | Mean | p99 | Slowest |
| ---: | ---: | ---: | ---: |
| 0 (as it ships) | 0.80 | 3.68 | 19.98 |
| 3,000,000 | 39.35 | 146.15 | 206.77 |
| 5,000,000 | 63.07 | 241.87 | 338.56 |
| 8,000,000 | 98.21 | 395.19 | 500.17 |

8,000,000 breaks the limit (500 ms at 20 cards and 493 ms at 17).  5,000,000
is the largest that fits, at 339 ms, about 0.74 s on an iPhone 11 by the
benchmark ratio (no phone timed).  I therefore take a budget of 5,000,000,
which is the web's budget at every measured table.  The cost is in the mean:
0.80 ms to 63.07 ms over every decision, on a page that is also the mobile
client, where the hint blocks the main thread.  Hands of 10 cards or fewer,
the gate's DP, are unchanged at about 0.6 ms.

The trials are 400 deals each at seed base 1, `RESHUFFLE=8`, not counted,
each inconclusive (seconds include each trial's build); as in V, they share
their deals:

| Budget | Deals that part | Candidate minus control | Seat 1 wins, control → candidate | Seconds |
| ---: | ---: | ---: | ---: | ---: |
| 3,000,000 | 235 | −0.115 ± 0.147 | 52.28% → 51.69% | 118 |
| 5,000,000 | 239 | −0.118 ± 0.145 | 53.31% → 52.84% | 182 |
| 8,000,000 | 243 | −0.051 ± 0.143 | 51.78% → 51.81% | 274 |

Declared 2026-12-14, before any deal of it is played: **the counted run.**

- `web-budget-eight-two-run`: two players, candidate
  `PLAYERS=2 THRESHOLD=8 EXPECT=new GATE_CARDS=10 SHALLOW=0 BUDGET=5000000`,
  control `PLAYERS=2 THRESHOLD=8 BASELINE_EXPECT=new BASELINE_GATE=10
  BASELINE_SHALLOW=0`, **40,000 deals**.  The trial's standard error of
  0.145 at 400 deals takes 400 × (0.145 / 0.015)² ≈ 37,400 deals to reach
  0.015.
- `RESHUFFLE=8`, the seed base the clock at its start, the other seat
  `HeuristicBot`, the plain score of the deal, queued through `ab/queue.sh`,
  behind V's counted run (`desktop-budget-eight-two-run`).  The control is
  `main` HEAD when queued, this declaration's commit, whose bots play as
  `2393712`'s do at this table, so the arms differ only in the budget.
- Time: the trial at 5,000,000 played 400 deals in 182 seconds, its build
  included, about 0.46 s a deal, so about 5 hours on the M4, inside the cap
  of 36.
- Reading: as declared above.  A win ships nothing by itself; at a standard
  error of 0.015 a gain under about 0.03 reads as insufficient data, which is
  not "no gain".

Read 2026-12-15, the counted run (pueue `web-budget-eight-two-run`, control
`ae049d7` (the unsigned twin, same tree, of `e688a32` on main), measured from
a frozen copy of that same commit, 40,000 deals declared before the data,
seed base 1797274268, `RESHUFFLE=8`; 4.6 hours on the Apple M4 through the
queue at `nice -n19`, against an estimate of about 5, inside the declared cap
of 36): 23,084 of 40,000 deals part, 57.7%; among them the mean is +0.175,
sd 9.53 within a deal and 1.59 between deals.  Seat 1 wins 51.10% against the
control's 50.60%.  **Candidate minus control: +0.101 ± 0.014 points a deal,
95% CI [+0.073, +0.129], a win**, about 7 standard errors from zero; the
standard error aimed at was 0.015.  The uncounted trial at this budget read
−0.118 ± 0.145 on 400 deals, under one standard error from zero; the counted
run, not the trial, gives the verdict.  The arms are candidate `PLAYERS=2
THRESHOLD=8 EXPECT=new GATE_CARDS=10 SHALLOW=0 BUDGET=5000000` against
control `PLAYERS=2 THRESHOLD=8 BASELINE_EXPECT=new BASELINE_GATE=10
BASELINE_SHALLOW=0`, two players at 8 胡, no 底, no 點花, with
`HeuristicBot` in the other seat.  They differ only in the budget, so this
is what a budget of 5,000,000 adds on top of the web's bot as it ships at
this table.  For scale, S won +0.168 ± 0.014 at three players and P
+0.167 ± 0.015 at four players, both at 8 胡 from the same gate and floor;
M won +0.078 ± 0.014 at two players at 10 胡 from a deeper floor (two claims
deep to 17 cards).

Nothing ships from this by itself, as declared.  The call is the maintainer's,
against the timing (wasm under node on the Apple M4, `expect_time 300 1000 10
0 0 5000000 2 8`): slowest move 19.98 to 338.56 ms, under the 455 ms limit
(about 0.74 s on an iPhone 11 by the benchmark ratio, no phone timed), p99
3.68 to 241.87 ms, and mean over every decision 0.80 to 63.07 ms, on the main
thread of the page, which is also the mobile client.  On their call, `bot` in
`web/src/lib.rs` gets `.budget(5_000_000)` at two players at 8 胡 with no 底
or 點花 when `search` is off; the desktop's lower tier follows.  This closes
W's runs.

Shipped on the web 2026-12-15, on the maintainer's call, after W's win: `bot`
in `web/src/lib.rs` calls `ExpectBot::budget(5_000_000)` (was 0, off) at two
players at 8 胡 with no 底 or 點花 when `search` is off (the web's hint and,
run natively, the desktop's lower calibration tier).  The gate stays 10 and
the floor stays one claim deep; the A/B and timing numbers are those above.
The web now has this same budget at every table size at 10 胡 and at 8 胡 with
no 底 or 點花.  W is closed; the desktop's upper tier and every table under a
底 or 點花 are unchanged.

### X: the budget under a 底 of 1

Declared 2026-12-15, before any deal of it is played or timed.

With no 底 and no 點花 both clients already have the budget at every table
size at 10 胡 and at 8 胡: the web 5,000,000 (L, M, P, S, W), the desktop
8,000,000 (L, N, Q, R, V).  Today, under a 底 of 1 with no 點花, both
clients have a budget of 0 at every table.  The web plays `bot(rules, false)`:
`(10, 0)`, the exact DP with 10 cards or fewer and past that gate a graph one
claim deep at 11 to 20 cards.  The desktop's upper tier plays
`bot(rules, true)`: `(15, 17)`, the exact DP with 15 cards or fewer, two
claims deep at 16 and 17 cards, one deep at 18 to 20, no third claim.  Leaves
are read from `Eval::of`, which under a 底 of 1 is `src/eval-16-base.bin` at
four and three players at 10 胡, `src/eval-16-2-base.bin` at two players at
10 胡, `src/eval-16-8-base.bin` at four and three players at 8 胡, and
`src/eval-16-2-8-base.bin` at two players at 8 胡.

X is twelve tables: two clients (web, desktop) × four, three, two players ×
10 胡 and 8 胡, all at a 底 of 1 with no 點花.  At each table the arms
differ only in the budget; the gate and the floor (depths by card count) stay
as they ship.  With a budget, past the floor whole layers are expanded while
the layers expanded weigh the budget or less together, and a hand whose claims
run out inside the budget is solved exactly.  Not part of X, each its own run
if wanted: a gate of 0 under a 底 (as T and U shipped with no 底); on the
web, H's two deep to 17, and at four players the gate of 15 with two deep to
20; on the desktop a third claim (`deeper` 18); any other 底; and 點花 (out
of scope).

There is no figure for the prize.  For scale only, with no 底 at 8 胡: on the
web from this same gate and floor P won +0.167 ± 0.015 (four players), S
+0.168 ± 0.014 (three), W +0.101 ± 0.014 (two); on the desktop from this same
gate and floor Q won +0.092 ± 0.011 (four), R +0.060 ± 0.011 (three), V
+0.060 ± 0.010 (two).  Under a 底 a win pays the 底 and the 胡 above the
threshold in place of the whole 胡, so points a deal are on a smaller scale
and do not compare one to one.

This declaration covers the timing and the trials.  Each table's counted run
is declared here, with its budget and deal count, once that table's timings
and trials are read and before it is queued.

Declaration:

- **Timing:** four timings a table, one after another, alone on the machine
  through the queue, `nice -n19`.  On the web, as wasm under node
  (`wasm32-wasip1`), `expect_time 300 1000 10 0 0 <budget> <players>
  <threshold> 1`, at budget 0 (as it ships), 3,000,000, 5,000,000 and
  8,000,000; limit the iron rule's, slowest move 455 ms as wasm on the Apple
  M4 (1 second on an iPhone 11).  On the desktop, natively, `expect_time 300
  1000 15 17 0 <budget> <players> <threshold> 1`, at budget 0 (as it ships),
  5,000,000, 8,000,000 and 12,000,000; limit 500 ms natively on the M4 (half
  this M4 is the reference).  The trailing `1` is the 底:
  `examples/expect_time.rs` takes it as a ninth argument as of this
  declaration (default 0, none); without it the example times as before.
- **Choosing the budget:** for each table, the largest of its three whose
  slowest move over the 300 rounds is under the limit with a margin, as L's to
  W's were picked.  If none fits, that table has no candidate and stays.  If
  the largest fits with room to spare, a larger budget is another scan,
  declared then.
- **Trials:** 400 deals at seed base 1, not counted, for each of the three
  budgets at each table.  Web candidate `PLAYERS=<n> THRESHOLD=<t> BASE=1
  EXPECT=new GATE_CARDS=10 SHALLOW=0 BUDGET=<b>`, control `PLAYERS=<n>
  THRESHOLD=<t> BASE=1 BASELINE_EXPECT=new BASELINE_GATE=10
  BASELINE_SHALLOW=0`.  Desktop the same with `GATE_CARDS=15 SHALLOW=17` and
  `BASELINE_GATE=15 BASELINE_SHALLOW=17`.  The control is `main` HEAD when
  queued, `95e5a0e`; the frozen copy differs from it only by this declaration
  and by `expect_time`'s new argument, so the bots play as `95e5a0e`'s do.
  The other seats are `HeuristicBot`, the score is the plain score of the
  deal, `RESHUFFLE=8`.  The trials give the standard error and the time a
  deal, nothing else; they do not change the budget.
- **Counted runs, to come:** one per table that has a candidate, at the chosen
  budget, arms as in the trial, seed base the clock at its start.  Each is
  declared here with its budget and deal count once that table's timings and
  trials are read and before it is queued.  Deal count: the fewest, in whole
  tens of thousands, that brings the standard error to 0.015 by its trial;
  capped at 36 hours of the machine each.
- **Queue:** twelve pueue tasks, `budget-base-<client>-<players>-<threshold>`,
  all from one frozen copy (`~/ab/tsap-oo-budget-base`, scripts
  `target/budget-base/table.sh` and `queue.sh`), one at a time, in this order:
  10 胡 then 8 胡; within each four, three, then two players; at each the web
  then the desktop.  So the first is `budget-base-web-4-10` and the last
  `budget-base-desktop-2-8`.  Each task is that table's four timings then its
  three trials.

| Task | Client | Players | 胡 | Eval table |
| --- | --- | ---: | ---: | --- |
| `budget-base-web-4-10` | web | 4 | 10 | `src/eval-16-base.bin` |
| `budget-base-desktop-4-10` | desktop | 4 | 10 | `src/eval-16-base.bin` |
| `budget-base-web-3-10` | web | 3 | 10 | `src/eval-16-base.bin` |
| `budget-base-desktop-3-10` | desktop | 3 | 10 | `src/eval-16-base.bin` |
| `budget-base-web-2-10` | web | 2 | 10 | `src/eval-16-2-base.bin` |
| `budget-base-desktop-2-10` | desktop | 2 | 10 | `src/eval-16-2-base.bin` |
| `budget-base-web-4-8` | web | 4 | 8 | `src/eval-16-8-base.bin` |
| `budget-base-desktop-4-8` | desktop | 4 | 8 | `src/eval-16-8-base.bin` |
| `budget-base-web-3-8` | web | 3 | 8 | `src/eval-16-8-base.bin` |
| `budget-base-desktop-3-8` | desktop | 3 | 8 | `src/eval-16-8-base.bin` |
| `budget-base-web-2-8` | web | 2 | 8 | `src/eval-16-2-8-base.bin` |
| `budget-base-desktop-2-8` | desktop | 2 | 8 | `src/eval-16-2-8-base.bin` |

How to read it: a win ships nothing by itself.  The call is the maintainer's
against the timing (the page is also the mobile client, where the hint blocks
the main thread).  On their call `bot` in `web/src/lib.rs` gets the budget at
that table under a 底 of 1.  On insufficient data or a loss the table stays as
it is; on a loss the deals that moved the most are traced first.  Each table
is read on its own; none waits on another's verdict.

Read 2026-12-16, the timings and the trials of `budget-base-web-4-10` (pueue
0, control `95e5a0e`, wasm under node, Apple M4; times in ms over every
decision, limit 455 ms; trials of 400 deals at seed base 1, not counted):

| Budget | Mean | p99 | Slowest | at cards | Deals that part | Candidate minus control | Seat 1 wins, control → candidate | Seconds |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 (as it ships) | 0.72 | 3.69 | 19.59 | 20 | | | | |
| 3,000,000 | 42.07 | 153.97 | 220.93 | 20 | 223 | +0.118 ± 0.096 | 21.78% → 22.41% | 80 |
| 5,000,000 | 70.15 | 258.83 | 352.31 | 17 | 226 | +0.163 ± 0.098 | 21.72% → 22.44% | 118 |
| 8,000,000 | 105.88 | 425.89 | 587.16 | 20 | 238 | +0.189 ± 0.098 | 21.94% → 22.66% | 219 |

8,000,000 breaks the limit (587.16 ms at 20 cards).  5,000,000 is the largest
that fits, at 352.31 ms, about 0.77 s on an iPhone 11 by the benchmark ratio
(no phone timed), so it is this table's budget; the mean goes from 0.72 to
70.15 ms.  Its trial's standard error of 0.098 gives 20,000 deals by the
declared rule (0.015, in whole tens of thousands), about 1.6 hours.  All three
trials are inconclusive.

Read 2026-12-16, the timings and the trials of `budget-base-desktop-4-10`
(pueue 1, control `95e5a0e`, native, Apple M4; times in ms over every
decision, limit 500 ms; trials of 400 deals at seed base 1, not counted):

| Budget | Mean | p99 | Slowest | at cards | Deals that part | Candidate minus control | Seat 1 wins, control → candidate | Seconds |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 (as it ships) | 8.65 | 99.73 | 217.91 | 15 | | | | |
| 5,000,000 | 53.44 | 212.91 | 272.27 | 20 | 143 | +0.024 ± 0.060 | 20.59% → 20.84% | 132 |
| 8,000,000 | 78.65 | 320.76 | 413.18 | 20 | 159 | +0.045 ± 0.064 | 21.12% → 21.38% | 240 |
| 12,000,000 | 110.85 | 496.32 | 663.73 | 20 | 158 | +0.067 ± 0.065 | 21.06% → 21.62% | 345 |

12,000,000 breaks the limit (663.73 ms at 20 cards).  8,000,000 is the largest
that fits, at 413.18 ms, so it is this table's budget; the mean goes from 8.65
to 78.65 ms.  Its trial's standard error of 0.064 gives 10,000 deals by the
declared rule (0.015, in whole tens of thousands), about 1.7 hours.  All three
trials are inconclusive.

Read 2026-12-16, the timings and the trials of `budget-base-web-3-10` (pueue
2, control `95e5a0e`, wasm under node, Apple M4; times in ms over every
decision, limit 455 ms; trials of 400 deals at seed base 1, not counted):

| Budget | Mean | p99 | Slowest | at cards | Deals that part | Candidate minus control | Seat 1 wins, control → candidate | Seconds |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 (as it ships) | 0.75 | 3.64 | 23.03 | 20 | | | | |
| 3,000,000 | 41.42 | 162.51 | 297.08 | 20 | 245 | +0.077 ± 0.080 | 31.47% → 32.88% | 107 |
| 5,000,000 | 67.43 | 265.94 | 365.90 | 20 | 247 | +0.079 ± 0.083 | 31.94% → 33.44% | 146 |
| 8,000,000 | 104.72 | 442.84 | 1601.14 | 17 | 263 | +0.028 ± 0.077 | 31.44% → 32.66% | 254 |

8,000,000 breaks the limit (1601.14 ms at 17 cards).  5,000,000 is the largest
that fits, at 365.90 ms, about 0.80 s on an iPhone 11 by the benchmark ratio
(no phone timed), so it is this table's budget; the mean goes from 0.75 to
67.43 ms.  The 1601.14 ms at 8,000,000 is one move; without it the slowest at
20 cards, 786.27 ms, breaks the limit too.  Its trial's standard error of
0.083 gives 20,000 deals by the declared rule (0.015, in whole tens of
thousands), about 2.0 hours.  All three trials are inconclusive.

Read 2026-12-16, the timings and the trials of `budget-base-desktop-3-10`
(pueue 3, control `95e5a0e`, native, Apple M4; times in ms over every
decision, limit 500 ms; trials of 400 deals at seed base 1, not counted):

| Budget | Mean | p99 | Slowest | at cards | Deals that part | Candidate minus control | Seat 1 wins, control → candidate | Seconds |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 (as it ships) | 9.21 | 108.71 | 318.67 | 15 | | | | |
| 5,000,000 | 51.96 | 215.34 | 321.01 | 15 | 183 | +0.123 ± 0.071 | 32.28% → 33.69% | 151 |
| 8,000,000 | 76.28 | 310.41 | 433.47 | 20 | 198 | +0.065 ± 0.069 | 32.28% → 33.28% | 272 |
| 12,000,000 | 105.68 | 469.07 | 616.55 | 20 | 196 | +0.099 ± 0.065 | 31.81% → 33.34% | 363 |

12,000,000 breaks the limit (616.55 ms at 20 cards).  8,000,000 is the largest
that fits, at 433.47 ms, so it is this table's budget; the mean goes from 9.21
to 76.28 ms.  Its trial's standard error of 0.069 gives 10,000 deals by the
declared rule (0.015, in whole tens of thousands), about 1.9 hours.  All three
trials are inconclusive.

Read 2026-12-16, the timings and the trials of `budget-base-web-2-10` (pueue
4, control `95e5a0e`, wasm under node, Apple M4; times in ms over every
decision, limit 455 ms; trials of 400 deals at seed base 1, not counted):

| Budget | Mean | p99 | Slowest | at cards | Deals that part | Candidate minus control | Seat 1 wins, control → candidate | Seconds |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 (as it ships) | 0.74 | 3.58 | 20.27 | 20 | | | | |
| 3,000,000 | 37.58 | 148.08 | 214.89 | 17 | 243 | +0.088 ± 0.045 | 46.81% → 47.84% | 84 |
| 5,000,000 | 58.71 | 234.50 | 323.19 | 20 | 241 | +0.073 ± 0.047 | 46.62% → 47.44% | 146 |
| 8,000,000 | 88.66 | 385.15 | 574.71 | 20 | 248 | +0.114 ± 0.051 | 47.06% → 48.28% | 238 |

8,000,000 breaks the limit (574.71 ms at 20 cards).  5,000,000 is the largest
that fits, at 323.19 ms, about 0.71 s on an iPhone 11 by the benchmark ratio
(no phone timed), so it is this table's budget; the mean goes from 0.74 to
58.71 ms.  Its trial's standard error of 0.047 gives 10,000 deals by the
declared rule (0.015, in whole tens of thousands), about 1.0 hours.  The trial
at 8,000,000 reads a 95% CI above 0, the other two inconclusive; none is
counted, and they do not change the budget.

Read 2026-12-16, the timings and the trials of `budget-base-desktop-2-10`
(pueue 5, control `95e5a0e`, native, Apple M4; times in ms over every
decision, limit 500 ms; trials of 400 deals at seed base 1, not counted):

| Budget | Mean | p99 | Slowest | at cards | Deals that part | Candidate minus control | Seat 1 wins, control → candidate | Seconds |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 (as it ships) | 7.98 | 95.18 | 371.33 | 15 | | | | |
| 5,000,000 | 44.07 | 179.53 | 372.02 | 15 | 167 | −0.003 ± 0.035 | 49.44% → 49.50% | 155 |
| 8,000,000 | 66.35 | 283.12 | 381.19 | 20 | 186 | +0.029 ± 0.041 | 49.31% → 49.59% | 262 |
| 12,000,000 | 92.08 | 409.62 | 571.92 | 20 | 195 | +0.008 ± 0.041 | 51.00% → 51.03% | 384 |

12,000,000 breaks the limit (571.92 ms at 20 cards).  8,000,000 is the largest
that fits, at 381.19 ms, so it is this table's budget; the mean goes from 7.98
to 66.35 ms.  Its trial's standard error of 0.041 gives 10,000 deals by the
declared rule (0.015, in whole tens of thousands), about 1.8 hours.  All three
trials are inconclusive.

Read 2026-12-16, the timings and the trials of `budget-base-web-4-8` (pueue 6,
control `95e5a0e`, wasm under node, Apple M4; times in ms over every decision,
limit 455 ms; trials of 400 deals at seed base 1, not counted):

| Budget | Mean | p99 | Slowest | at cards | Deals that part | Candidate minus control | Seat 1 wins, control → candidate | Seconds |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 (as it ships) | 0.83 | 3.83 | 20.58 | 20 | | | | |
| 3,000,000 | 42.49 | 159.26 | 221.78 | 17 | 213 | +0.214 ± 0.124 | 21.03% → 22.25% | 84 |
| 5,000,000 | 68.86 | 259.60 | 311.78 | 17 | 214 | +0.242 ± 0.118 | 21.53% → 22.97% | 149 |
| 8,000,000 | 107.02 | 420.09 | 613.67 | 20 | 228 | +0.237 ± 0.112 | 21.06% → 22.53% | 235 |

8,000,000 breaks the limit (613.67 ms at 20 cards).  5,000,000 is the largest
that fits, at 311.78 ms, about 0.69 s on an iPhone 11 by the benchmark ratio
(no phone timed), so it is this table's budget; the mean goes from 0.83 to
68.86 ms.  Its trial's standard error of 0.118 gives 30,000 deals by the
declared rule (0.015, in whole tens of thousands), about 3.1 hours.  The
trials at 5,000,000 and 8,000,000 read a 95% CI above 0, the other
inconclusive; none is counted, and they do not change the budget.

Read 2026-12-16, the timings and the trials of `budget-base-desktop-4-8`
(pueue 7, control `95e5a0e`, native, Apple M4; times in ms over every
decision, limit 500 ms; trials of 400 deals at seed base 1, not counted):

| Budget | Mean | p99 | Slowest | at cards | Deals that part | Candidate minus control | Seat 1 wins, control → candidate | Seconds |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 (as it ships) | 11.54 | 149.29 | 316.86 | 15 | | | | |
| 5,000,000 | 55.22 | 210.43 | 261.70 | 20 | 156 | +0.146 ± 0.095 | 23.31% → 24.28% | 153 |
| 8,000,000 | 86.07 | 316.75 | 440.87 | 20 | 173 | +0.085 ± 0.122 | 22.81% → 23.78% | 267 |
| 12,000,000 | 116.52 | 464.63 | 659.52 | 20 | 168 | +0.091 ± 0.114 | 22.47% → 23.44% | 346 |

12,000,000 breaks the limit (659.52 ms at 20 cards).  8,000,000 is the largest
that fits, at 440.87 ms, so it is this table's budget; the mean goes from
11.54 to 86.07 ms.  Its trial's standard error of 0.122 gives 30,000 deals by
the declared rule (0.015, in whole tens of thousands), about 5.6 hours.  All
three trials are inconclusive.

Read 2026-12-16, the timings and the trials of `budget-base-web-3-8` (pueue 8,
control `95e5a0e`, wasm under node, Apple M4; times in ms over every decision,
limit 455 ms; trials of 400 deals at seed base 1, not counted):

| Budget | Mean | p99 | Slowest | at cards | Deals that part | Candidate minus control | Seat 1 wins, control → candidate | Seconds |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 (as it ships) | 0.82 | 3.88 | 22.79 | 20 | | | | |
| 3,000,000 | 42.40 | 149.01 | 183.03 | 17 | 221 | +0.196 ± 0.088 | 32.16% → 34.00% | 79 |
| 5,000,000 | 67.37 | 252.60 | 360.96 | 20 | 225 | +0.148 ± 0.088 | 33.09% → 34.94% | 143 |
| 8,000,000 | 107.29 | 427.88 | 533.29 | 20 | 231 | +0.049 ± 0.089 | 33.97% → 35.09% | 232 |

8,000,000 breaks the limit (533.29 ms at 20 cards).  5,000,000 is the largest
that fits, at 360.96 ms, about 0.79 s on an iPhone 11 by the benchmark ratio
(no phone timed), so it is this table's budget; the mean goes from 0.82 to
67.37 ms.  Its trial's standard error of 0.088 gives 20,000 deals by the
declared rule (0.015, in whole tens of thousands), about 2.0 hours.  The trial
at 3,000,000 reads a 95% CI above 0, the other two inconclusive; none is
counted, and they do not change the budget.

Read 2026-12-16, the timings and the trials of `budget-base-desktop-3-8`
(pueue 9, control `95e5a0e`, native, Apple M4; times in ms over every
decision, limit 500 ms; trials of 400 deals at seed base 1, not counted):

| Budget | Mean | p99 | Slowest | at cards | Deals that part | Candidate minus control | Seat 1 wins, control → candidate | Seconds |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 (as it ships) | 11.84 | 140.79 | 526.76 | 15 | | | | |
| 5,000,000 | 55.12 | 223.59 | 410.63 | 15 | 146 | +0.005 ± 0.070 | 35.66% → 36.28% | 146 |
| 8,000,000 | 82.93 | 308.90 | 430.88 | 20 | 166 | −0.063 ± 0.075 | 35.44% → 35.59% | 256 |
| 12,000,000 | 115.93 | 472.50 | 617.75 | 20 | 171 | −0.046 ± 0.078 | 35.59% → 35.84% | 354 |

12,000,000 breaks the limit (617.75 ms at 20 cards).  8,000,000 is the largest
that fits, at 430.88 ms, so it is this table's budget; the mean goes from
11.84 to 82.93 ms.  At a budget of 0, as it ships, one move at 15 cards took
526.76 ms, past the limit; it is the gate's exact DP, not the budget, and with
any of the three budgets the slowest move inside the gate took about 411 ms.
Its trial's standard error of 0.075 gives 10,000 deals by the declared rule
(0.015, in whole tens of thousands), about 1.8 hours.  All three trials are
inconclusive.

Read 2026-12-16, the timings and the trials of `budget-base-web-2-8` (pueue
10, control `95e5a0e`, wasm under node, Apple M4; times in ms over every
decision, limit 455 ms; trials of 400 deals at seed base 1, not counted):

| Budget | Mean | p99 | Slowest | at cards | Deals that part | Candidate minus control | Seat 1 wins, control → candidate | Seconds |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 (as it ships) | 0.80 | 3.86 | 20.07 | 20 | | | | |
| 3,000,000 | 37.71 | 141.02 | 189.26 | 19 | 216 | −0.012 ± 0.061 | 49.75% → 49.81% | 85 |
| 5,000,000 | 60.23 | 237.18 | 315.87 | 17 | 220 | −0.014 ± 0.062 | 49.88% → 50.03% | 154 |
| 8,000,000 | 93.01 | 377.65 | 483.20 | 20 | 228 | +0.000 ± 0.064 | 50.53% → 50.84% | 251 |

8,000,000 breaks the limit (483.20 ms at 20 cards).  5,000,000 is the largest
that fits, at 315.87 ms, about 0.69 s on an iPhone 11 by the benchmark ratio
(no phone timed), so it is this table's budget; the mean goes from 0.80 to
60.23 ms.  Its trial's standard error of 0.062 gives 10,000 deals by the
declared rule (0.015, in whole tens of thousands), about 1.1 hours.  All three
trials are inconclusive.

Read 2026-12-16, the timings and the trials of `budget-base-desktop-2-8`
(pueue 11, control `95e5a0e`, native, Apple M4; times in ms over every
decision, limit 500 ms; trials of 400 deals at seed base 1, not counted):

| Budget | Mean | p99 | Slowest | at cards | Deals that part | Candidate minus control | Seat 1 wins, control → candidate | Seconds |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 (as it ships) | 9.69 | 114.90 | 443.64 | 15 | | | | |
| 5,000,000 | 44.28 | 181.50 | 442.02 | 15 | 165 | −0.018 ± 0.046 | 50.50% → 50.19% | 169 |
| 8,000,000 | 68.08 | 270.30 | 400.53 | 15 | 177 | −0.007 ± 0.047 | 50.25% → 50.06% | 276 |
| 12,000,000 | 94.76 | 405.29 | 606.57 | 20 | 181 | +0.012 ± 0.052 | 49.19% → 49.34% | 371 |

12,000,000 breaks the limit (606.57 ms at 20 cards).  8,000,000 is the largest
that fits, at 400.53 ms, so it is this table's budget; the mean goes from 9.69
to 68.08 ms.  Its trial's standard error of 0.047 gives 10,000 deals by the
declared rule (0.015, in whole tens of thousands), about 1.9 hours.  All three
trials are inconclusive.

Declared 2026-12-16, before any deal of it is played: **the counted runs**,
one a table, all twelve.

| Task | Budget | Deals | Estimated hours |
| --- | ---: | ---: | ---: |
| `budget-base-web-4-10-run` | 5,000,000 | 20,000 | 1.6 |
| `budget-base-desktop-4-10-run` | 8,000,000 | 10,000 | 1.7 |
| `budget-base-web-3-10-run` | 5,000,000 | 20,000 | 2.0 |
| `budget-base-desktop-3-10-run` | 8,000,000 | 10,000 | 1.9 |
| `budget-base-web-2-10-run` | 5,000,000 | 10,000 | 1.0 |
| `budget-base-desktop-2-10-run` | 8,000,000 | 10,000 | 1.8 |
| `budget-base-web-4-8-run` | 5,000,000 | 30,000 | 3.1 |
| `budget-base-desktop-4-8-run` | 8,000,000 | 30,000 | 5.6 |
| `budget-base-web-3-8-run` | 5,000,000 | 20,000 | 2.0 |
| `budget-base-desktop-3-8-run` | 8,000,000 | 10,000 | 1.8 |
| `budget-base-web-2-8-run` | 5,000,000 | 10,000 | 1.1 |
| `budget-base-desktop-2-8-run` | 8,000,000 | 10,000 | 1.9 |

- Arms: as in the trials.  Web: candidate `PLAYERS=<n> THRESHOLD=<t> BASE=1
  EXPECT=new GATE_CARDS=10 SHALLOW=0 BUDGET=5000000`, control the same table
  with `BASELINE_EXPECT=new BASELINE_GATE=10 BASELINE_SHALLOW=0`.  Desktop:
  `GATE_CARDS=15 SHALLOW=17 BUDGET=8000000` against `BASELINE_GATE=15
  BASELINE_SHALLOW=17`.
- `RESHUFFLE=8`, `HeuristicBot` in the other seats, the plain score of the
  deal, the seed base the clock at each start.
- Control `95e5a0e`, run from the frozen copy the trials ran from
  (`~/ab/tsap-oo-budget-base`, script `target/budget-base/runs.sh`).  `main`
  HEAD differs from `95e5a0e` only in `doc/` and `examples/`, so this is
  HEAD's play.
- Queue: in the order of the table, one at a time, behind the smoke runs and
  timings of items 2 to 6 and ahead of their counted runs; about 26 hours in
  all, each inside the cap of 36.  Traces: `~/ab/budget-base-*-run.tsv`.
- Reading: as declared above, each table on its own.  At a standard error of
  0.015 a gain under about 0.03 reads as insufficient data, which is not "no
  gain".

Read 2026-12-16, `budget-base-web-4-10-run` (pueue 37): **a win, shipped on
the web the same day** by the ruling below ("Items 2 to 6: authored and
queued", "Ruled 2026-12-16").  20,000 deals, seed base 1,797,366,007, control
`95e5a0e`, `RESHUFFLE=8`: 11,236 deals part (56.2%), +0.092 ± 0.012 points a
deal, 95% CI [+0.068, +0.115]; seat 1 wins 25.19% against 24.57%.  `bot` in
`web/src/lib.rs` calls `ExpectBot::budget(5_000_000)` (was 0) at four players
at 10 胡 under a 底 of 1 with no 點花 when `search` is off: the web's hint
and, natively, the desktop's lower tier.  The gate stays 10 and the floor one
claim deep.

Read 2026-12-16, `budget-base-desktop-4-10-run` (pueue 38): **a win, shipped
on the desktop the same day** by the same ruling.  10,000 deals, seed base
1,797,376,026, control `95e5a0e`, `RESHUFFLE=8`: 3,676 deals part (36.8%),
+0.051 ± 0.013 points a deal, 95% CI [+0.026, +0.076]; seat 1 wins 24.13%
against 23.84%.  `bot` calls `ExpectBot::budget(8_000_000)` (was 0) at four
players at 10 胡 under a 底 of 1 with no 點花 when `search` is on.  The gate
stays 15 and the depths by card count stay as the floor.

Read 2026-12-16, `budget-base-web-3-10-run` (pueue 39): **a win, shipped on
the web the same day** by the same ruling.  20,000 deals, seed base
1,797,381,386, control `95e5a0e`, `RESHUFFLE=8`: 13,267 deals part (66.3%),
+0.023 ± 0.011 points a deal, 95% CI [+0.003, +0.044]; seat 1 wins 33.90%
against 33.19%.  The smallest gain of the budget on the web so far, and its
CI barely clears 0.  `bot` calls `ExpectBot::budget(5_000_000)` (was 0) at
this table when `search` is off; the gate stays 10 and the floor one claim
deep.

Read 2026-12-16, `budget-base-desktop-3-10-run` (pueue 40): insufficient
data, so the desktop keeps a budget of 0 at three players at 10 胡 under a 底
of 1.  10,000 deals, seed base 1,797,388,889, control `95e5a0e`,
`RESHUFFLE=8`: 4,983 deals part (49.8%), +0.022 ± 0.012 points a deal, 95% CI
[−0.003, +0.046]; seat 1 wins 33.97% against 33.55%.  It does not say that
there is no gain.

Read 2026-12-16, `budget-base-web-2-10-run` (pueue 41): **a win, shipped on
the web the same day** by the same ruling.  10,000 deals, seed base
1,797,394,909, control `95e5a0e`, `RESHUFFLE=8`: 6,360 deals part (63.6%),
+0.026 ± 0.009 points a deal, 95% CI [+0.008, +0.043]; seat 1 wins 50.07%
against 49.41%.  `bot` calls `ExpectBot::budget(5_000_000)` (was 0) at this
table when `search` is off; the gate stays 10 and the floor one claim deep.
The web now has the budget at every table size at 10 胡 under a 底 of 1.

Read 2026-12-16, `budget-base-desktop-2-10-run` (pueue 42): **a win, shipped
on the desktop the same day** by the same ruling.  10,000 deals, seed base
1,797,399,541, control `95e5a0e`, `RESHUFFLE=8`: 4,884 deals part (48.8%),
+0.030 ± 0.008 points a deal, 95% CI [+0.015, +0.045]; seat 1 wins 49.39%
against 48.91%.  `bot` calls `ExpectBot::budget(8_000_000)` (was 0) at two
players at 10 胡 under a 底 of 1 with no 點花 when `search` is on; the gate
stays 15 and the depths by card count stay as the floor.  The six tables at
10 胡 are all read: five won, and the desktop at three players keeps a budget
of 0.

Read 2026-12-16, `budget-base-web-4-8-run` (pueue 43): **a win, shipped on the
web the same day** by the same ruling.  30,000 deals, seed base 1,797,406,931,
control `95e5a0e`, `RESHUFFLE=8`: 15,607 deals part (52.0%), +0.073 ± 0.013
points a deal, 95% CI [+0.048, +0.099]; seat 1 wins 25.54% against 25.20%.
`bot` calls `ExpectBot::budget(5_000_000)` (was 0) at four players at 8 胡
under a 底 of 1 with no 點花 when `search` is off; the gate stays 10 and the
floor one claim deep.

Read 2026-12-16, `budget-base-desktop-4-8-run` (pueue 44): **a win, shipped
on the desktop the same day** by the same ruling.  30,000 deals, seed base
1,797,417,080, control `95e5a0e`, `RESHUFFLE=8`: 11,367 deals part (37.9%),
+0.029 ± 0.011 points a deal, 95% CI [+0.007, +0.050]; seat 1 wins 25.41%
against 25.23%.  `bot` calls `ExpectBot::budget(8_000_000)` (was 0) at this
table when `search` is on; the gate stays 15 and the depths by card count stay
as the floor.

Read 2026-12-17, `budget-base-web-3-8-run` (pueue 45): **a win, shipped on the
web the same day** by the same ruling.  20,000 deals, seed base 1,797,436,241,
control `95e5a0e`, `RESHUFFLE=8`: 11,218 deals part (56.1%), +0.069 ± 0.013
points a deal, 95% CI [+0.043, +0.094]; seat 1 wins 34.03% against 33.22%.
`bot` calls `ExpectBot::budget(5_000_000)` (was 0) at three players at 8 胡
under a 底 of 1 with no 點花 when `search` is off; the gate stays 10 and the
floor one claim deep.

Read 2026-12-17, `budget-base-desktop-3-8-run` (pueue 46): insufficient data,
so the desktop keeps a budget of 0 at three players at 8 胡 under a 底 of 1
with no 點花.  10,000 deals, seed base 1,797,443,753, control `95e5a0e`,
`RESHUFFLE=8`: 4,325 deals part (43.3%), +0.024 ± 0.015 points a deal, 95% CI
[−0.006, +0.055]; seat 1 wins 33.97% against 33.70%.  It does not say that
there is no gain.  As it ships, this table has a slowest move inside the gate,
at 15 cards, of 529.15 ms (median of three timings) against the limit of 500
ms; a budget of 8,000,000 took 430.88 ms at most in its timing.  Without a
win, that overrun stays and goes to the maintainer.

Read 2026-12-17, `budget-base-web-2-8-run` (pueue 47): **a win, shipped on the
web the same day** by the same ruling.  10,000 deals, seed base 1,797,450,001,
control `95e5a0e`, `RESHUFFLE=8`: 5,547 deals part (55.5%), +0.029 ± 0.011
points a deal, 95% CI [+0.007, +0.052]; seat 1 wins 50.30% against 49.72%.
`bot` calls `ExpectBot::budget(5_000_000)` (was 0) at two players at 8 胡
under a 底 of 1 with no 點花 when `search` is off; the gate stays 10 and the
floor one claim deep.  The web now has the budget at every table size at 8 胡
under a 底 of 1, as at 10 胡.

Read 2026-12-17, `budget-base-desktop-2-8-run` (pueue 48): insufficient data,
so the desktop keeps a budget of 0 at two players at 8 胡 under a 底 of 1 with
no 點花.  10,000 deals, seed base 1,797,453,859, control `95e5a0e`,
`RESHUFFLE=8`: 4,405 deals part (44.1%), +0.018 ± 0.009 points a deal, 95% CI
[−0.000, +0.036]; seat 1 wins 50.38% against 50.17%.  Unrounded, the lower end
is −0.00005: just short of a win, and so not one.  It does not say that there
is no gain.  As it ships, this table's slowest move took 443.64 ms in its
timing, inside the limit.

The twelve tables are all read: nine won and shipped, the web at all six and
the desktop at four and two players at 10 胡 and at four at 8 胡.  The desktop
at three players at 10 胡, and at three and two at 8 胡, is insufficient data
and keeps a budget of 0.

Declared 2026-12-17, before any deal of it is played or timed: **the three
desktop tables again, and the cure of the slow move.**  Asked for by the
maintainer.

A correction first.  The reads above, and that of `desktop-base-retime` below,
take the budget for the cure of the 529 ms move at three players at 8 胡.  It
is not: with a gate of 15 a hand of 15 cards or fewer is expanded whole and
the budget is never read (T).  Why the timings with a budget were faster there
was not looked into.  What bounds the move is T's change, a gate of 0 with a
budget, so at that table the candidate is both together.

- **The check,** `budget-base-gate-check`: `examples/gate_budget.rs`, which
  takes the 底 as a ninth argument as of this declaration, `gate_budget 3000
  2103300000 17 0 8000000 3 8 500 1`, natively, about 35 minutes.  T's rule: it
  passes when the points lost a deal have an upper 95% end under 0.01 and
  every gate-0 move on a hand of 15 cards or fewer is inside 500 ms.  Moves
  past 15 cards are reported; one whose median is past 500 ms goes to the
  maintainer.  This bounds the gate's part of the change only.
- **The counted runs:** `RESHUFFLE=8`, `HeuristicBot` in the other seats, the
  plain score of the deal, control the bot as it ships at the table, gate 15,
  two deep to 17, no budget, from `main` HEAD, this declaration's commit.

| Task | Candidate | Deals | Seed base | Estimated hours |
| --- | --- | ---: | ---: | ---: |
| `budget-base-desktop-3-8-again` | gate 0, budget 8,000,000 | 70,000 | 2,103,000,000 | 12.1 |
| `budget-base-desktop-3-10-again` | gate 15, budget 8,000,000 | 50,000 | 2,103,100,000 | 8.4 |
| `budget-base-desktop-2-8-again` | gate 15, budget 8,000,000 | 30,000 | 2,103,200,000 | 5.9 |

- **Size:** the fewest deals, in whole tens of thousands, for a standard error
  of 0.006 by the first run's trace, which gives 66,071, 42,896 and 23,858.
- **Reading:** on the new deals alone, never pooled with the first run's.
  `win` when the 95% CI lies above 0, `loss` below, otherwise insufficient
  data.  These are the tables that did not win the first time, so each has had
  two chances at a false win.  There is no third run at this budget.
- **At three players at 10 胡 and two at 8 胡** a win ships the budget by the
  ruling on X; otherwise the table stays as it is, a loss traced first.
- **At three players at 8 胡** the run is also the harm check of the whole
  change, under the exception of 2026-12-14 in `CLAUDE.md`.  If the check above
  passes and the run is a win, or its 95% CI has a lower end above −0.01, the
  gate of 0 with the budget may ship on the maintainer's call.  If the lower
  end is −0.01 or less, or the check fails, it does not ship under the
  exception, and the overrun goes back to the maintainer.
- **Queue:** the check, then the runs in the order of the table, behind
  everything queued, from one frozen copy of this commit,
  `~/ab/tsap-oo-budget-base-again` (script `target/budget-base/again.sh`).
  Traces `~/ab/budget-base-desktop-<n>-<hu>-again.tsv`.

Read 2026-12-18, `budget-base-gate-check` (pueue 57): **it passes.**
`gate_budget 3000 2103300000 17 0 8000000 3 8 500 1`, natively, three players
at 8 胡 under a 底 of 1.  Of 11,520 hands of 15 cards or fewer the budget cuts
12, all of 15 cards, and 1 changes its move, to one worth the same: 0.00000 ±
0.00000 points lost a deal, upper 95% end 0.00000 against 0.01.

| Hands | Timed | Mean ms | 99th percentile | Slowest | Past 500 ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| 15 cards or fewer, gate 15 | 11,520 | 18.27 | 174.60 | 416.04 | 0 |
| 15 cards or fewer, gate 0 | 11,520 | 18.24 | 174.72 | 347.82 | 0 |
| past 15 cards | 12,556 | 145.16 | 340.21 | 452.18 | 0 |

Every move is inside 500 ms, past 15 cards too, so nothing goes to the
maintainer from here.  With a gate of 15 no hand of these rounds passes 500 ms
either: the 529 ms move is not among them, so the check does not show that move
itself brought under the limit, only that none of these is over it.  It bounds
the gate's part of the change; whether the gate of 0 with the budget may ship
waits on `budget-base-desktop-3-8-again`.

Read 2026-12-18, `budget-base-desktop-3-8-again` (pueue 58): **a win.**  Gate
0 with a budget of 8,000,000 against control `4fe3d0a` (the unsigned twin of
`7246a29`, same tree), 70,000 deals, seed base 2,103,000,000, `RESHUFFLE=8`:
29,746 deals part, +0.028 ± 0.006 points a deal, 95% CI [+0.016, +0.039];
among the deals that part a mean of +0.065, sd 6.17 within a deal and 0.94
between deals; seat 1 wins 33.85% against the control's 33.56%.  Read on the
new deals alone.  With the check above passed, the gate of 0 with the budget
may ship on the desktop at this table, on the maintainer's call; nothing ships
until then.  Trace `~/ab/budget-base-desktop-3-8-again.tsv`.

Shipped 2026-12-18, on the maintainer's call: the desktop at three players at
8 胡 under a 底 of 1 with no 點花 has a gate of 0 with a budget of 8,000,000.
`bot` calls `ExpectBot::gated(0)` (was 15) and `ExpectBot::budget(8_000_000)`
(was 0) there when `search` is on; the floor stays two deep to 17 cards.  The
run above is a win in its own right, so the exception of 2026-12-14 is not
what ships it; the check bounds the gate's part and the time.  The slowest
move of the check's 24,076 is 452.18 ms, at more than 15 cards, against 500.
Ten of X's twelve tables now have the budget; the desktop at three players at
10 胡 and at two at 8 胡 waits on its reruns.

Read 2026-12-19, `budget-base-desktop-3-10-again` (pueue 59): **a win, shipped
on the desktop the same day** by the standing ruling on X (a win ships).  This
is the table's second run, read on the new deals alone, not pooled; the first
run (10,000 deals) was insufficient data at +0.022 ± 0.012.  50,000 deals
declared before the data, seed base 2,103,100,000, gate 15 with a budget of
8,000,000 against the same with no budget on control `4fe3d0a` (the unsigned
twin of `7246a29`, same tree), `RESHUFFLE=8`: 24,975 deals part (50.0%),
+0.022 ± 0.006 points a deal, 95% CI [+0.011, +0.033]; among the deals that
part, mean +0.044, sd 4.58 within a deal and 0.75 between deals; seat 1 wins
33.56% against 33.30%.  `bot` calls `ExpectBot::budget(8_000_000)` (was 0,
off) at three players at 10 胡 under a 底 of 1 with no 點花 when `search` is
on (the desktop's upper calibration tier); the gate stays 15 and the floor
stays two claims deep to 17 cards.  Eleven of X's twelve tables now have the
budget; the desktop now has it at every table size at 10 胡.  Trace in
`~/ab/budget-base-desktop-3-10-again.tsv`.

Read 2026-12-19, `budget-base-desktop-2-8-again` (pueue 60): insufficient
data; as declared before the run, the desktop keeps a budget of 0 at two
players at 8 胡 under a 底 of 1 with no 點花 (gate 15, two claims deep to 17
cards), and there is no third run at this budget.  Gate 15 with a budget of
8,000,000 against the same with no budget on control `4fe3d0a`, the unsigned
twin of `7246a29` (same tree).  30,000 deals declared before the data, seed
base 2,103,200,000, `RESHUFFLE=8`: 13,253 deals part (44.2%), +0.006 ± 0.006
points a deal, 95% CI [−0.005, +0.016]; among the deals that part, mean
+0.013, sd 3.76 within a deal and 0.54 between deals; seat 1 wins 50.24%
against the control's 50.14%.  The CI straddles 0.  It is not a loss, so no
trace is owed; it also does not say there is no gain.  This is the table's
second run, read on the new deals alone, never pooled with the first (+0.018 ±
0.009 on 10,000 deals, also insufficient data).  Trace file:
`~/ab/budget-base-desktop-2-8-again.tsv`.

X is closed.  Eleven of its twelve tables have the budget: the web at all six,
and the desktop at every table size at 10 胡 and at four and three players at
8 胡 (three players there with a gate of 0).  The one table without it is the
desktop at two players at 8 胡, which stays as it ships.  As it ships, its
slowest move took 443.64 ms in its timing, inside the limit of 500.

## What is left

As of 2026-12-15, applications A to Q are read and closed or shipped; R and
S, 8 胡 at three players on the desktop and on the web, are declared above,
their timings, trials and counted runs read (R a win, shipped on the desktop;
S a win, shipped on the web); T and U, the budget inside
the gate on the desktop and on the web, are declared above, their
timings and trials read (no deal parts) and a check of 3,000 rounds a table
in place of their counted runs read (all six tables pass, and so does the
desktop at two players at 8 胡, checked behind them; shipped
2026-12-15 at all seven), with the desktop's slow moves past 15 cards timed
again and read (real overruns at four and three players at 10 胡 by the
declared rule; the budget stays at 8,000,000, on the maintainer's call); V and W, 8 胡 at two players on the desktop and
on the web, are declared above, their timings and trials read, with
their counted runs read (V a win, shipped on the desktop; W a win,
shipped on the web).  What follows is undeclared: none of it has a declaration, a deal
count or a run.  Each item that changes play needs its own timing (where it
costs time), declaration and A/B.  In the order they would be taken up:

1. The budget and the depths at the other rule sets.  With no 底 or 點花 the
   budget is now shipped on both clients at every table size at 10 胡 and at
   8 胡, while `deep` and `deeper` are turned on only at 10 胡 with no 底
   and no 點花; elsewhere the web plays `(10, 0)` and the desktop `(15, 17)`
   (`(0, 17)` at 8 胡 with no 底 or 點花), both with no third claim.  Under a 底
   of 1 a table gets the budget when its run of X wins; under any other 底
   both clients have a budget of 0.
   The budget under a 底 of 1 at all twelve tables is X, declared above and
   read 2026-12-17: nine wins shipped, three desktop tables insufficient data.
   Run again, the desktop at three players at 8 胡 won with a gate of 0 and
   shipped 2026-12-18, and at three players at 10 胡 won and shipped
   2026-12-19; at two players at 8 胡 it was insufficient data again, so that
   table keeps a budget of 0 and X is closed.
   Still undeclared, each table and each client its own run: the depths and the gate of 0 under a 底
   of 1; any other 底; and at the web's 8 胡 tables and its tables under a
   底 the floor itself (H's two deep to 17, and at four players the gate of
   15 with two deep to 20).  Likeliest to win: every extension of the budget
   so far has won.
2. (Closed 2026-12-18: the short playouts a loss, and traced.)
   Application B, k = 0 for Monte Carlo's playouts and leaves
   (`expectation.md`, application H, "Not started").  Its condition, a win
   in batch 4, has held for some time.  No client ships `MonteCarloBot`, so
   a win changes nothing a player sees.
3. Application C, the hint shows the chance to win (`expectation.md`,
   application E adds the expected 胡).  Does not change play; not built:
   `web/` asks for no `Payoff` but points.
4. (Decided 2026-12-16: `dead` a win, shipped; the discard rule insufficient
   data, and a win with 17 draws left or more only, shipped.)  The two items
   left of batch 4 of `hu-ceiling.md` (`expectation.md`, application F): `dead`, and not discarding the card that
   drops the ceiling below the threshold.  They are `HeuristicBot`'s, which
   is the web's opponents.  The other two uses moved play by +0.002
   and −0.002 points a deal, so runs of several hundred thousand deals.
5. (The second, the labels at 18 cards or more, closed 2026-12-18: within
   tolerance.)  The two open questions below ("Open questions") that are not struck out:
   the win rate of long hands underestimated by 24% (`Loose` or h × 1.5?),
   and how far off the labels at 18 cards or more are.  Diagnostics; either
   could lead to relabelling and retraining `Eval`; no candidate yet.
6. (Decided: averaging in points insufficient data, closed 2026-12-16; the
   weights by pile segment a win, shipped 2026-12-17 at four players at 10 胡
   with no 底.)
   `stronger-bot.md`, route 2, "Not yet tried": averaging the grade in
   points, weights that vary with the state of the round, non-linear
   features.  That document gives no reason to expect the first to win and
   puts the second at two million deals or more.

### The plan for items 2 to 6

Written 2026-12-15, on the maintainer's word that all six items are to be taken
up.  Item 1 is X, declared above and queued.  This is a plan, not a
declaration: each item that changes play still gets its own declaration, with
its deal count, written here or in its own document before its data.

Common to all:

- The machine runs one task at a time through pueue.  X's counted runs come
  first; the runs below queue behind them through `ab/queue.sh`.
- Nothing is built or tested on the machine while one of X's twelve timing
  tasks is in flight, so the code below is written once they finish.  While a
  counted run is in flight the working tree may be edited and checked, since
  `ab/queue.sh` runs from a frozen copy.
- Every A/B: control is `main` HEAD's own code, paired deals, a fresh seed
  base, deal count declared before the data, verdict by the 95% CI (a CI that
  straddles 0 is insufficient data).  A loss is traced (the deals that moved
  the most) before it is called dead.
- Deal counts are set from an uncounted smoke run at seed base 1 (its standard
  error and its share of deals that part), never from a counted run.  Cap: 36
  hours of the machine a run, as for X; a run whose count would pass the cap is
  not queued and that is written down instead.
- A change meant to leave play alone owes the harness reading zero deals that
  part.
- Order: 4, then 5, then 3, then 2, then 6.  4 alone besides 3 reaches players
  today (`HeuristicBot` is the web's opponents); 3 waits on 5's first question;
  2 changes nothing a player sees; 6 has the least reason to win.

**Item 2, application B: k = 0 for Monte Carlo's playouts and leaves.**  In
`expectation.md` (application H) two ways are ideas so far: the cheap one stops
a playout early and takes a value in place of the played-out score; the dear
one switches the playout policy from `HeuristicBot` to `ExpectBot`, tens of
times dearer per playout.  Build the cheap one first as an off-by-default
option on `MonteCarloBot` (`src/montecarlo.rs`): a playout ends at the seat's
next decision and returns that hand's value, the exact DP at 10 cards or fewer
and `Eval` at k = 0 (the hand valued as it stands) past that; `ab/` needs one
new switch.  No client ships `MonteCarloBot`, so the time limit binds no client
here; time a decision anyway to size the run.  A/B: `MonteCarloBot` with the
option against `MonteCarloBot` without it, same samples and gate (`SAMPLES`,
`BASELINE_SAMPLES`), `HeuristicBot` in the other seats, `RESHUFFLE=0` (the iron
rule for Monte Carlo candidates: every replay is a search).  Scale already
measured: gated Monte Carlo won +0.070 ± 0.026 over `HeuristicBot`
(`expectation.md`, batch 3); target standard error 0.02, deal count from the
smoke run.  A win ships nothing (no client seats this bot); it earns the
head-to-head against the desktop's `ExpectBot`, declared then, which would
decide whether a client ever seats it.  The dear one is designed only if the
cheap one wins.  Insufficient data or a loss closes B, a loss after its trace.

**Item 3, application C: the hint shows the chance to win.**  `Payoff::Win`
already exists in `src/expect.rs` (1 for a win, 0 otherwise); `web/` asks only
for `Payoff::Points` and the page shows only points.  Calibration gates
building: batch 1 above measured predicted over actual win rate at 1.11 for 10
cards or fewer, 0.97 for 11 to 14, 0.80 for 15 to 17, and 0.71 for 18 to 20.
"Showing a probability that is off is worse than showing none"
(`expectation.md`, application E, which adds the expected 胡), so C waits on
item 5's first question.  Before building, declare a tolerance on predicted
over actual by card band; show the chance only in bands that pass after item 5
(if only the bands inside the gate pass, only there), and if none passes, do
not build C and write that down.  Build: one more sweep of the same graph with
`Payoff::Win` for the move the hint recommends, returned by `web/` beside the
points and shown on the page in Chinese as the rest of the page is; the
expected 胡 is a second payoff kind, added only after the chance to win is on
the page.  Time the slowest move again as wasm against 455 ms (`expect_time`'s
limit) before anything else, since the extra sweep is on the hint's path; past
the limit it is not shown at that table.  Play must not change: the harness
reads zero deals that part for the web's bot at each table size.  No A/B win
is owed and none can be had (no deal count); the check is calibration, timing,
and the zero, and C stops once passing bands and tables clear all three.

**Item 4: the two uses left of the 胡 ceiling in `HeuristicBot`.**  Two
candidates remain in `src/heuristic.rs` (`hu-ceiling.md`, batch 4): for `dead`
(today `HeuristicBot::dead` assumes every card is exchanged for a general, so
loose it blocks almost nothing), mark a hand dead when its ceiling
(`ceiling::reach`) is below the threshold; for discards, do not discard the
card that drops the ceiling below the threshold.  `HeuristicBot` is also every
playout's policy and the web's opponents, so time its decision before and after
using the examples (`cargo bench` is not assumed to exist) and note any
noticeable slowdown in the declaration.  Run two A/Bs, each alone against
`main` HEAD with plain `ab/run.sh` (four players, 10 胡, `RESHUFFLE=8`);
rebase the second on the first only if the first wins and ships.  Sibling uses
measured +0.002 ± 0.000 on 200,000 deals (555 part, a win) for the floor on
`short` and −0.002 ± 0.000 on 400,000 deals (3,072 part, a loss) for the
pair-eat rule in `draw`; expect effects of this size.  Set each deal count from
a discarded 5,000-deal smoke run at seed 1, as for pair-eat (expect 200,000 to
800,000 deals); past the cap, record it as not measurable at this size and
close it, an ending `hu-ceiling.md` already names as likely.  Inside the gate
`ExpectBot` already does both exactly (`expectation.md`, F), so gains come only
where `HeuristicBot` plays (the web's opponents and the other seats of every
A/B); a change shifts the opponents prior measurements used, so its declaration
says so and nothing measured before is re-read.  A win ships on `main` as a bot
change with its numbers in the changelog; insufficient data ships nothing; a
loss closes after its trace.  Stop once both are decided or closed at the cap.

**Item 5: the two open questions.**  Both are diagnostics; they change no play
and need no A/B.  For 5a (long-hand win rate underestimated by 24%: `Loose` or
h × 1.5, named above and neither measured), 15 to 17 cards read 0.80 without
pruning, so `Loose` can account at most for the further step to 0.71 at 18 to
20.  Rerun calibration (`examples/outlook.rs`) on fresh deals at h × 1.0,
× 1.25, and × 1.5 by the same card bands, and at 18 to 20 cards compare
`Discards::Loose` against unpruned graphs on 5b's sample; declare the rounds,
seed, and calibrated ratio beforehand, and queue through pueue (hours of
offline compute).  For 5b (how far off labels at 18 cards or more are), build
both graphs offline on a sample of 18-to-20-card hands (unpruned has
1.2 × 10⁸ edges at 18 cards, measured, so the sample is small and its size is
declared from the time one graph takes) and report the bias and RMSE of the
root's value and how often the best move differs, against batch 2's yardstick
(k = 1 tolerates a leaf error of σ 2 and a bias of ±1).  Within tolerance,
strike the question out as "not the bottleneck" and stop with no retraining.
Outside it, there is a candidate at last: an `Outlook` whose h depends on the
stage of the round, or labels from unpruned graphs; either means relabelling
and retraining `Eval`, with its own declaration, timing, and A/B at every table
that reads the table.  5a's answer is also C's condition.

**Item 6: `stronger-bot.md`, route 2, "Not yet tried".**  First, average the
grade in points: `HeuristicBot::draw` averages the grade over cards that may be
drawn, and because the curve bends, converting to points first changes eat and
pong decisions.  Cheap to build; run one A/B, last, with its deal count from
the smoke run (`stronger-bot.md` gives no reason to expect a win).  A win ships
on `main` as a `HeuristicBot` change; a loss (after its trace) or insufficient
data closes it without a second run.  Second, weights varying with the state of
the round: fitting by pile segment showed loose cards cheaper and waiting
dearer later in the round, yet swapping the whole set showed no difference, and
`stronger-bot.md` puts a segmented version at two million deals or more (even
with `RESHUFFLE=8` needing about a fifth of the deals, likely still past the
cap).  Plan only to the smoke run: fit by segment (`examples/fit.rs`) on deals
never used for a verdict, smoke, queue only if the count fits the cap, else
stop and record it.  Third, non-linear or new features are not planned: those
are routes 3 and 4, which `ExpectBot` and `Eval` already are.

Decided and not to be reopened: no client's gate by card count goes past 15
(`expectation.md`, D5, 2026-12-02; since 2026-12-13 the gate may move by the
budget, and since 2026-12-15 it does: T and U); the opponents batches are closed with no
sampler (`opponents.md`); 點花 is out of scope.

### Items 2 to 6: authored and queued

Written 2026-12-15, before any of this data exists.  This records the six
candidates authored for plan items 2, 4, 5 and 6 and the uncounted checks,
zero checks, timings and smokes queued for them.  It is not a declaration of
any counted run: each counted run is declared later, with its deal count and
fresh seed base, once its smoke is read.  All six sit on `main` `7e4d4f8`;
none was compiled when written because X's timing tasks were in flight, so
each was reviewed by reading only (`rustfmt --edition 2024 --check` passed).
Each is frozen as `main` HEAD (`7e4d4f8`) plus `target/plan/<slug>.patch` in
`~/ab/tsap-oo-plan-<slug>`, driven by `target/plan/queue.sh`, `check.sh` and
`arena-time.sh`.  Nothing is committed to `main`, and no patch ships without
its own declared counted run and a win (item 5's diagnostics excepted, which
change no play).  Control of every A/B: `7e4d4f8`.

**Item 4, `dead` (`ceiling-dead`).**  `src/heuristic.rs` (+7/−6), in
`HeuristicBot::terms_of` (reached by `value`, `after_discard`, `take`, `draw`,
`claims`, `discards`, `terms`): a hand is dead (−32,000, `-SCALE * DEAD`) when
`HeuristicBot::dead(hand, &laid, need)` holds or `self.reach(hand) < need`,
via `HeuristicBot::reach` (`Reach::get(self.shown, hand, self.live, 1)`).  The
ceiling floor on `short` is removed as always 0 on graded hands
(play-identical); no switch, no new test.  Choices open to veto before the
counted run: `HeuristicBot::dead` is untouched (the plan named `dead`) so
`away`/`shanten` keep exact pruning; g = 1 (as the floor on `short`; g = 0
lost −0.036 ± 0.003 on 200,000 deals, though winners draw 0.70 generals on
average, and all-dead ties throw the last card and claim anything away from
the next seat); `None` (no 21-card layout) stays reach 0, so `need == 0` is
never killed.  It moves every hand with g = 1 reach below `need`, a superset
of where the floor bound (0.28% is not an upper bound; g = 0 parted 4.2%).
Shipping changes `HeuristicBot` everywhere (web opponents, hint showing `null`
more often, other seats of A/Bs, `MonteCarloBot` playouts, `ExpectBot` outside
its gate and graph) and `ExpectBot` inside its gate and graph
(`ExpectBot::claims` and `discards` stable-sort over `HeuristicBot`, moving
equal-value all-dead ties).  Tasks 21 and 22 give parting share, SE, wall
time, trace and `arena` speed.

**Item 4, discard rule (`ceiling-discard`).**  `src/heuristic.rs` (+76/−4).
`HeuristicBot::discards` tags each legal discard with private
`HeuristicBot::keeps(rest, need)` (`self.reach.get(self.shown, rest,
self.live, 0).is_some_and(|hu| to_i32(hu) >= need)`, `None` below) and sorts
descending by `(keeps, grade)` instead of `grade`, keeping the stable sort,
tie rule and grades.  It reuses `terms_of`'s memoised `Reach` tables (16 hash
lookups a discard) and adds `keeps_the_ceiling` and
`discards_keep_the_ceiling` (20 deals under `rand`, asserting `mixed > 0`).
Choices open to veto before the counted run: g = 0 (as `lowers`; g = 1 is a
one-character change and parts rarely since `short` fines it); the plan's
threshold rule rather than `hu-ceiling.md`'s max-ceiling comparison (missing
its yellow 兵 example, ceilings 11, 11, 10 at 10 胡); a hard filter over grade
(a keeping discard outranks a dropping one even if `dead` grades it −32,000 or
it breaks a meld); `after_discard` untouched (like batch 2's probe, so claim
forecasts can disagree with real discards).  When kinds mix, `discards` is not
in grade order (web hint's top row can show a lower grade).  Shipping changes
`HeuristicBot` everywhere, `MonteCarloBot`'s `truncate(CANDIDATES)`, and
`ExpectBot::discards` (past its gate without `shallow`, equal-DP ties inside
its gate, plus a memo read a discard on its timed path).  Tasks 23 and 24 size
the run, trace discard-only partings and negative movers, and time `arena`.

**Item 5, calibration and 18 to 20 card labels (`calibration`).**  Only
`examples/regret.rs` and `examples/nodes.rs` change (`src/`, `ab/`, `web/`,
`tauri/` untouched; no bot plays differently).  For 5a, `examples/regret.rs`
(`Logged::record`, `SCALES = [1.0, 1.25, END_SCALE]`) keeps points, regret and
the per-card table at h × 1.5, sweeps the same graph with `Payoff::Win` at
h × 1.0, × 1.25 and × 1.5 on the played answer's best root by points at
h × 1.5, and prints predicted / actual win by band (0 to 10, 11 to 14, 15 to
17, 18 to 20) with by-round delta-method SE.  For 5b and 5a's `Loose` check,
`examples/nodes.rs` adds `LEAST` (default 0), `EXPECT` (default 1) and four
compare-mode columns: `root bias`, `root RMSE` (unpruned minus pruned over all
roots, including cannot-win node 0 with error 0), and `win` / `whole win`
(mean `Payoff::Win` of `HeuristicBot`'s discard under both graphs).  Choices
open to veto before the counted runs: extended `regret.rs` rather than
`examples/outlook.rs` (which calibrates only ≤ 10 cards); all three scales
read on one node (same h × 1.5 policy, not a bot playing by each h); `Loose`
vs unpruned uses paired `whole win / win` on four-`HeuristicBot` discards
(near 0.80 / 0.71 = 1.13 vs 1.00) without recording winners.  For 5b, read
both `|root bias| <= 1` point and `root RMSE <= 2` points at 18, 19, 20 cards
and overall (a heavy tail can fail RMSE even though pruned ≤ unpruned), beside
`Loose`'s regret against half of `HeuristicBot`'s R(n) (0.191, 0.231, 0.203,
about 0.10).  `dp-nodes.md` (`bb73339`) measured unpruned 20-card decisions at
4.2 s and 7.9 GB peak (6.0 GB resident) on this 16 GB machine, so compare mode
must run alone.  Tasks 25 to 27 time unpruned graphs/memory and smoke 5b, 5a.

**Item 2, application B (`montecarlo-leaf`).**  `src/montecarlo.rs`,
`src/expect.rs`, `ab/src/main.rs`, `examples/gate.rs` (234-line patch).
`MonteCarloBot` gains `leaf: Option<ExpectBot>` (`None` by default) and public
`MonteCarloBot::short(self, rules: &Rules) -> Self`, setting
`ExpectBot::new(rules).shallow(Eval::of(rules), 0).flat()`.  `playout` returns
`f64`: when `leaf` is set and the searching seat hits its next `Claim(seat)`
or `Discard(seat)` where `ExpectBot::searches` holds, it returns
`leaf.claims(&view, &options)[0].1` or `leaf.discards(&view)[0].1` (after a
pong, the forced discard; an eat is only staked, so a later pong keeps the
playout going); else it plays on with `HeuristicBot` and returns
`f64::from(game.scores()[seat])` if the round ends first.  `ExpectBot` gains
private `flat` (false by default), `pub(crate) const fn flat(self)` under
`feature = "rand"`, and an arm in `ExpectBot::depth` giving depth 0 past the
gate when `flat` is set (roots from `Eval::curve`, dead hands exact).
`ab/src/main.rs` (`candidate_bot`) and `examples/gate.rs` read `LEAF`; new
test `plays_a_round_with_short_playouts` runs ungated with 2 samples.  Choices
open to veto before the counted run: at `GATE_CARDS=10`, searched hands stay
≤ 10 cards so `Eval` k = 0 is never reached and the A/B tests only the
whole-graph DP leaf (a wider gate is the maintainer's call; past the gate
`short` must not run under a 底 other than 1); playouts mix settled scores
with DP values (carrying batch 1's bias); "cheap" is unverified (14 ms a
batch-4 DP before `Kept` memos vs 2.3 ms a `HeuristicBot` playout).  Nobody
plays differently (off by default; no client seats `MonteCarloBot`).  Tasks
18, 19, 28, 29 run two zero checks, an 8-round `gate` timing (verifying counts
differ), and an 800-deal smoke to size N = 800 × (smoke SE / 0.02)² (up to
the next thousand).

**Item 6, grade in points (`grade-points`).**  `src/heuristic.rs` (+110/−6).
Adds `POINTS: [[(i32, f64); 10]; 3]` (the ten printed rows per stretch from
−1280 to 640 in `research/grade-in-points.md`, at midpoints −1264 to 656),
`to_points`, `to_grade`, `HeuristicBot::stage` and test `points`.
`HeuristicBot::start` cuts `stage` on draws left,
`view.pile_len().saturating_sub(view.rules().dead())` (`17.. => 0`,
`8..=16 => 1`, `_ => 2`), matching 23+, 14 to 22 and ≤ 13 at four players
while aligning the 25 draws at two and three players (46 and 26 dead cards).
`HeuristicBot::draw` adds exposed 胡 (`SCALE * (threshold - need)`), converts
via `to_points`, averages in `f64` over unseen cards, converts back with
`to_grade` and subtracts exposed 胡; only Pass for the seat next to draw
changes.  Choices open to veto before the counted run: three stretch curves
rather than whole-round; only the ten printed rows from `fc6ca57` (before the
floor on `short`) rather than the 72-bin curve to 992 at HEAD; linear
extrapolation beyond both ends instead of `fit.rs`'s flat ends, pricing dead
hands (−32,000, skipped by `fit.rs`) near −304, −52 and −282 points (early,
middle, late) and mapping the late flat (−944 to −624) to −624 (ties to Pass);
wins priced as unfinished hands of grade 32 × 胡 (about +23 early, +14 middle,
+7 late at 10 胡); four-player 10-胡 points at every rule set; suggested
target SE 0.005, rounded up to 100,000, at least 200,000.  Shipping changes
`HeuristicBot` everywhere (`ExpectBot` past its gate via
`self.policy.claims`).  Task 30 gives parting share, SE, wall time and trace.

**Item 6, weights by pile segment (`grade-segments`).**  `src/heuristic.rs`
(136-line patch); `examples/fit.rs` is untouched since its hand fit already
prints segment tables ("early (23+)", "mid (14-22)", "late (-13)") with
`per hu×32` (choice fit left unsegmented).  Adds private `Weights { loose,
short, own, kept, lonely, waits, gain }`, `NOW` (−128, −64, 2, 1, −1, 8, 32),
`STAGES: [Weights; 3] = [NOW; 3]`, `stage(pile)` (23+, 14 to 22, ≤ 13) and
`HeuristicBot::weights`, set in `HeuristicBot::start` and read by
`Terms::grade` and `HeuristicBot::take` (`gain`); `Terms::hu`, win grades
(`HeuristicBot::win`, `draw`'s win branch) and `-SCALE * DEAD` stay `SCALE` =
32.  Choices open to veto before pasting a fit: win grades stay `SCALE` = 32
while claimed melds take fitted `gain` (23 to 26); integer weights round small
late terms coarsely; `stage` cuts on raw `view.pile_len()` (no unit test) and
applies one four-player 10-胡 table to every rule set (`ponytail:` comment on
`STAGES`; shipping needs a restriction or a run per table); proposed target SE
0.01, rounded up to 100,000.  Scaling from `hu-ceiling.md`'s 14-second
5,000-deal smoke (7.5% parting; 7 to 8 ms a deal at 30% parting) puts SE 0.01
(460,000 deals) near 1 hour, SE 0.0025 (7.4 million) near 15 hours and about
17 million deals (SE 0.0016) inside 36 hours, though insufficient data stays
likely (whole-set swap −0.005 ± 0.034); the smoke replaces all estimates.
Nobody plays differently while `STAGES` holds `NOW`; shipping fitted rows
changes `HeuristicBot` everywhere.  Task 20 checks `0 part`.

**Item 3, application C (the hint shows the chance to win).**  Not built;
waits on 5a as planned.  Proposed tolerance (not yet declared): a band passes
when the whole 95% CI of predicted / actual win, at the scale shown, lies
inside 0.85 to 1.15; straddling an edge is insufficient data (not shown) and
wholly outside is a fail (3.5 to 4 percentage points at a 0.23 to 0.28 win
rate; with SE 0.02 the half-width is 0.04; a display scale other than 1.5 owes
a fresh-seed confirmation first; four players at 10 胡 only).  Past the web's
gate the hint's value comes from `Eval` leaves (points curves, no win chance),
while 5a calibrates the exact graph (`Loose` from 18 cards), so C is probably
confined to hands inside the gate whatever 5a reads.

Queue:

| Task label | Kind | What it runs | What it owes |
| --- | --- | --- | --- |
| `plan-<slug>-check` (ids 12 to 17) | check | `target/plan/check.sh` in each of the six worktrees: `cargo fmt --check`, clippy `-D warnings`, `cargo test --all-features`, `cargo check --no-default-features`, `web/` tests, docs build | clean pass; every later task of that patch depends on it |
| `plan-montecarlo-leaf-zero` (id 18) | zero check | `SEED_BASE=1 SAMPLES=16 BASELINE_SAMPLES=16 GATE_CARDS=10 RESHUFFLE=0`, 300 deals, `LEAF` unset | `0 differ`, `Verdict: inconclusive` |
| `plan-montecarlo-leaf-zero-expect` (id 19) | zero check | `SEED_BASE=1 EXPECT=new SHALLOW=17 BASELINE_EXPECT=new BASELINE_SHALLOW=17`, 500 deals (`ExpectBot`'s private `flat`) | `0 part`, `Verdict: inconclusive` |
| `plan-grade-segments-zero` (id 20) | zero check | `SEED_BASE=1 RESHUFFLE=8`, 20,000 deals | `0 part`, `Verdict: inconclusive` |
| `plan-ceiling-dead-smoke` (id 21) | smoke | `SEED_BASE=1 RESHUFFLE=8`, 5,000 deals, 4 players, 10 胡, trace `~/ab/plan-ceiling-dead-smoke.tsv` | parting share, SE, wall time, trace |
| `plan-ceiling-dead-time` (id 22) | timing | `target/plan/arena-time.sh`: 100,000 rounds of `examples/arena` (four `HeuristicBot`s, every core, seed 0), `/usr/bin/time -p`, control then candidate, three alternating pairs | `user` and `real` medians |
| `plan-ceiling-discard-smoke` (id 23) | smoke | `SEED_BASE=1 RESHUFFLE=8`, 5,000 deals, 4 players, 10 胡, trace `~/ab/plan-ceiling-discard-smoke.tsv` | parting share, SE, wall time, trace |
| `plan-ceiling-discard-time` (id 24) | timing | `target/plan/arena-time.sh`, same three alternating pairs as id 22 | `user` and `real` medians |
| `plan-calibration-time-unpruned` (id 25) | timing | `LEAST=18 nodes 20 1 20 0` under `/usr/bin/time -l` | time and peak memory of unpruned 18 to 20 card graphs |
| `plan-calibration-smoke-5b` (id 26) | smoke | `EXPECT=1.5 LEAST=18 nodes 20 1 20 1` | seconds a round and memory for 5b |
| `plan-calibration-smoke-5a` (id 27) | smoke | `regret 100 1` | wall time and per-band SE at h × 1.5 for 5a |
| `plan-montecarlo-leaf-time` (id 28) | timing | `gate 8 1 1 128` then `LEAF=1 gate 8 1 1 128` (8 rounds, not the author's 32, since `LEAF`'s cost is unknown) | ms a decision, s a round; confirm counts differ |
| `plan-montecarlo-leaf-smoke` (id 29) | smoke | `SEED_BASE=1 SAMPLES=128 BASELINE_SAMPLES=128 GATE_CARDS=10 RESHUFFLE=0 LEAF=1`, 800 deals | SE, differ count, wall time |
| `plan-grade-points-smoke` (id 30) | smoke | `SEED_BASE=1 RESHUFFLE=8`, 5,000 deals, trace `~/ab/plan-grade-points-smoke.tsv` | parting share, SE, wall time, trace |

All tasks (pueue ids 12 to 30) run at `nice -n19`, one at a time.  Priority 5
checks (12 to 17) run between X's timing tasks, each alone on the machine;
every later task of a patch depends on its check.  Priority 4 zero checks (18
to 20) follow; priority 0 smokes and timings run behind X's twelve timing
tasks in order (21 to 30).

Read 2026-12-15, the checks and the zero checks only.  Tasks 12 to 17 shared
one build directory, so cargo took the first patch's build for the other
five and they checked nothing; the six were queued again with a build
directory each (`plan-<slug>-check2`, ids 31 to 36) and all six pass every
step, the new tests among them (38 unit tests with `ceiling-discard`, 37 with
`montecarlo-leaf` and with `grade-points`, against 36).  The three zero checks
pass: task 18 reads 0 differ on 300 deals, task 19 0 differ on 500, task 20
0 part on 20,000 (task 20 measured the wrong bot: corrected below).  No smoke run or timing is read.

Not queued, and why:

- **The fit by pile segment (`fit 200000 3000000000`):** seeds 3,000,000,000
  to 3,000,199,999, fresh (largest seed cited in the repo is 1,807,300,001),
  estimated 2 to 3 hours, unmeasured.  Item 6 is last, and a `HeuristicBot`
  change from item 4 shipping first would supersede it.  Queued from
  `~/ab/tsap-oo-plan-grade-segments` once item 4 is decided; the A/B smoke
  follows pasting the fitted rows into `STAGES`.
- **The counted runs of 5a and 5b:** round counts and fresh seeds are declared
  after tasks 25 to 27 are read (non-numeric placeholders fall back to seed
  0).  Proposals: for 5b (`EXPECT=1.5 LEAST=18`), rounds = largest multiple of
  100 (at most 1,000; reviewer correction of the author's "largest thousand")
  within 6 hours, skipped past 12 GB peak memory; for 5a, rounds from task 27
  for largest band SE of predicted / actual win at h × 1.5 of 0.02, rounded up
  to the thousand, cap 36 hours (author proposed 4,000 rounds from SE 0.04 and
  batch 1's 4,469 s per 1,000 rounds; reviewer noted batch 1's 10-or-fewer
  band of 855 decisions implies SE 0.09 to 0.10 at 1,000 rounds, about 20,000
  to 25,000 rounds and 25 to 31 hours at `ab/cores 2`, and `regret.rs` now
  runs four sweeps a decision, so take time from task 27).
- **Any counted A/B:** none is declared or queued until its smoke is read.
- **Regenerating the full grade-to-points table (`fit 60000 20261119`) for
  `grade-points`:** optional, the maintainer's call before the counted run
  (about 17 minutes on 16 cores); if pasted, the smoke is run again.

How to read it: a failed check stops that patch's downstream tasks; fix the
patch and queue its tasks again.  Smokes are never counted.  From each smoke,
read the parting share, standard error and wall time, then declare the counted
run's deal count here before queueing it (cap 36 hours; past the cap it is
recorded and closed).  A zero check passes on `0 part` (for
`plan-montecarlo-leaf-zero`, `0 differ`) with `Verdict: inconclusive`.  X's
counted runs go ahead of every counted run here.

Corrected 2026-12-16, task 20 (`plan-grade-segments-zero`): it does not pass,
it measured the wrong bot.  `target/plan/queue.sh` sets a task's environment
as `VAR=x add ...` with `add` a shell function, and in macOS's `/bin/sh` such
an assignment stays set for every later call.  So task 20 inherited
`EXPECT=new GATE_CARDS=10 SHALLOW=17` and `BASELINE_EXPECT=new
BASELINE_SHALLOW=17` from task 19, and both arms played `ExpectBot`.  0 part
on 20,000 deals says that bot does not move, not that `HeuristicBot` does not,
which is what the patch changes.  The check is owed again.

The same leak reaches tasks 21 to 30.  It spoils the A/Bs among them (21, 23,
29, 30: `ExpectBot` in the candidate's seat) and stops 25 (`nodes` cannot
parse `EXPECT=new`).  It does not touch 22, 24, 27 and 28, whose examples read
no such variable (28 sets `LEAF` itself), nor 26, which sets `EXPECT` itself;
18 and 19 ran before it mattered.  X's tasks, trials and counted runs, are set
through `env` and are clean.

Read 2026-12-16, task 21 (`plan-ceiling-dead-smoke`): not the smoke it was
meant to be, by the leak above.  The patch was measured inside `ExpectBot`
(gate 10, two claims deep to 17 cards) against the same bot without it: 172 of
5,000 deals part, +0.008 ± 0.007 points a deal, 95% CI [−0.006, +0.021],
inconclusive, seed base 1, control `7e4d4f8`, 59 seconds.  It says nothing on
the share that parts or the standard error for `HeuristicBot`, so no counted
run is sized from it.

Read 2026-12-16, task 22 (`plan-ceiling-dead-time`; `examples/arena` reads
only its arguments, so it is sound): 100,000 rounds of four `HeuristicBot`s,
control then candidate, three pairs.  `user` seconds 519.43 → 509.98, 509.48 →
484.47, 478.37 → 466.87, medians 509.48 → 484.47; `real` medians 51.97 →
49.50.  The patch costs no time.  Both fell from pair to pair and the control
always ran first, so the 5% is not claimed as a speed-up.  Rounds won 96,708 →
96,712.

Read 2026-12-16, task 23 (`plan-ceiling-discard-smoke`): the wrong bot again,
as task 21.  Inside `ExpectBot` (gate 10, two claims deep to 17 cards) the
rule parts 2 of 5,000 deals and moves the score by 0.000 ± 0.000, seed base 1,
control `7e4d4f8`, 53 seconds.  It says nothing on `HeuristicBot`, so no
counted run is sized from it.

Queued again 2026-12-16, the six the leak spoiled, through
`target/plan/requeue.sh`, which sets each task's environment with `env` from
an empty one.  Same frozen copies, same control `7e4d4f8`, none counted; they
run ahead of X's counted runs, and tasks 25, 29 and 30 are ignored when they
finish:

| Task label | In place of | Environment | What it runs |
| --- | --- | --- | --- |
| `plan-grade-segments-zero-2` | 20 | `SEED_BASE=1 RESHUFFLE=8` | 20,000 deals |
| `plan-ceiling-dead-smoke-2` | 21 | `SEED_BASE=1 RESHUFFLE=8`, trace | 5,000 deals |
| `plan-ceiling-discard-smoke-2` | 23 | `SEED_BASE=1 RESHUFFLE=8`, trace | 5,000 deals |
| `plan-calibration-time-unpruned-2` | 25 | `LEAST=18` | `nodes 20 1 20 0` |
| `plan-montecarlo-leaf-smoke-2` | 29 | `SEED_BASE=1 SAMPLES=128 BASELINE_SAMPLES=128 GATE_CARDS=10 RESHUFFLE=0 LEAF=1` | 800 deals |
| `plan-grade-points-smoke-2` | 30 | `SEED_BASE=1 RESHUFFLE=8`, trace | 5,000 deals |

Each owes what its first run owed.  Traces: `~/ab/plan-<slug>-smoke-2.tsv`.

Read 2026-12-16, task 24 (`plan-ceiling-discard-time`, sound): 100,000 rounds
of four `HeuristicBot`s, control then candidate, three pairs.  Median `user`
seconds 464.55 → 462.99, `real` 49.48 → 47.41: the rule costs no measurable
time.  Rounds won 96,708 → 96,716.

Read 2026-12-16, task 25 (`plan-calibration-time-unpruned`): failed in under a
second, as foreseen above: `nodes` cannot parse the leaked `EXPECT=new`.
`plan-calibration-time-unpruned-2` stands in for it.

Read 2026-12-16, `plan-grade-segments-zero-2`: passes, now with `HeuristicBot`
in both arms: 0 part on 20,000 deals, seed base 1, control `7e4d4f8`, 11
seconds.

Read 2026-12-16, `plan-ceiling-dead-smoke-2`, not counted: 402 of 5,000 deals
part, 8.0%, +0.059 ± 0.017 points a deal, 95% CI [+0.025, +0.093], seed base
1, control `7e4d4f8`, 5 seconds.  181 of the deals that part move up and 161
down.  A standard error of 0.003 takes 5,000 × (0.017 / 0.003)² ≈ 161,000
deals.

Read 2026-12-16, `plan-ceiling-discard-smoke-2`, not counted: 153 of 5,000
deals part, 3.1%, −0.034 ± 0.021 points a deal, 95% CI [−0.075, +0.007],
inconclusive, seed base 1, control `7e4d4f8`, 4 seconds.  70 of the deals that
part move up and 62 down; the four worst lose 31 to 34 points each.  A
standard error of 0.003 takes 5,000 × (0.021 / 0.003)² = 245,000 deals.

Read 2026-12-16, `plan-grade-points-smoke-2`, not counted: 284 of 5,000 deals
part, 5.7%, +0.037 ± 0.026 points a deal, 95% CI [−0.014, +0.089],
inconclusive, seed base 1, control `7e4d4f8`, 8 seconds.  It sizes no counted
run: the curve is fitted again first (the rulings below).

Read 2026-12-16, `plan-calibration-time-unpruned-2` (`LEAST=18 nodes 20 1 20
0`, h × 1, Apple M4): 48 decisions with 18 cards or more after the discard in
20 rounds, 93 seconds, peak memory 5.6 GB (4.3 GB resident).

| Cards | Decisions | Nodes | Edges | Build ms | Sweep ms |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 20 | 20 | 1,098,473 | 117,511,230 | 1,508 | 2,285 |
| 19 | 5 | 337,730 | 29,711,199 | 315 | 512 |
| 18 | 23 | 213,122 | 17,741,190 | 243 | 327 |

Nodes, edges and times are means a decision.  Memory is under the 12 GB at
which 5b is skipped, on 20 rounds only.

Read 2026-12-16, `plan-montecarlo-leaf-smoke-2`, not counted: 34 of 800 deals
differ, +0.041 ± 0.170 points a deal, 95% CI [−0.293, +0.375], inconclusive,
seed base 1, control `7e4d4f8`, `RESHUFFLE=0`, 25 seconds.  A standard error
of 0.02 takes 800 × (0.170 / 0.02)² = 57,800 deals.

Ruled 2026-12-16, by the maintainer, before any counted deal of items 2 to 6
or of X is played:

- **Item 4.**  Both patches run as written: `dead` at g = 1 with the floor on
  `short` removed, the discard rule at g = 0 as a hard filter.  A win ships on
  `main` without another call.  If both win, the second is rebased on the
  first and measured again before it ships.  A loss is traced before any
  variant is proposed.  X finishes against the old opponents from its frozen
  copy, and its verdicts stand.
- **Item 6.**  `grade-points` waits until item 4 is decided; then its curve is
  fitted again (about 17 minutes) and its smoke run again.  The fit by pile
  segment also starts then, and its A/B is queued only if its smoke's deal
  count fits the cap of 36 hours.  Both are fitted at four players at 10 胡: a
  win there ships at that table only, without another call.
- **Item 2.**  The gate stays at 10 cards, so the run tests the exact DP's
  leaves only.  A wider gate waits for a win.
- **X.**  Every table that wins at its declared budget ships, without another
  call.  A loss or insufficient data leaves the table as it is.
- **Item 3.**  A band of card counts passes only if the whole 95% CI of
  predicted over actual wins lies inside 0.85 to 1.15; one that straddles an
  edge is not shown.  The chance is shown only for hands solved exactly, in
  bands that pass, at four players at 10 胡.  If no band passes, it is not
  built.
- **Item 5a.**  Rounds from task 27 for a standard error of 0.02 in the widest
  band; if that passes 36 hours it goes back to the maintainer.
- **Item 5b.**  The largest multiple of 100 rounds that fits in 6 hours, at
  most 1,000, skipped past 12 GB of memory.  It passes if the bias is within
  ±1 point and the RMSE at most 2, at 18, 19 and 20 cards and overall.  A pass
  closes the question; a fail brings a plan for retraining to the maintainer
  and starts nothing.
- **Order.**  The short runs declared below go ahead of X's counted runs,
  which changes the order declared above; then X, then 5b, then 5a.

Declared 2026-12-16, before any deal of them is played: **three counted runs
and a timing**, queued by `target/plan/runs.sh`, ahead of X's counted runs.

| Task | Deals | Seed base | Environment |
| --- | ---: | ---: | --- |
| `plan-ceiling-dead-run` | 200,000 | 2,100,000,000 | `RESHUFFLE=8` |
| `plan-ceiling-discard-run` | 250,000 | 2,100,300,000 | `RESHUFFLE=8` |
| `plan-montecarlo-leaf-run` | 58,000 | 2,100,600,000 | `SAMPLES=128 BASELINE_SAMPLES=128 GATE_CARDS=10 RESHUFFLE=0 LEAF=1` |

- Each runs from its smoke's frozen copy against control `7e4d4f8`, whose play
  is `main` HEAD's, at four players at 10 胡 with no 底, `HeuristicBot` in the
  other seats.  The seed bases are fixed so that the three share no deal.
  Traces: `~/ab/plan-<slug>-run.tsv`.
- Sizes: by the smokes, standard errors near 0.003, 0.003 and 0.02.  Minutes
  for the first two, about half an hour for the third.
- Reading: `win` when the 95% CI lies above 0, `loss` below, otherwise
  insufficient data.  What follows is in the rulings above.
- `desktop-base-retime`: `expect_time 300 1000 15 17 0 0 3 8 1` natively,
  three times, from X's frozen copy: the desktop as it ships at three players
  at 8 胡 under a 底 of 1, where one move at 15 cards took 526.76 ms.  With no
  budget the bot plays the same moves each time, so the slowest at 15 cards is
  taken as that move.  It counts as past the limit only if the median of the
  three is over 500 ms.  Nothing is changed on it before X's verdict at that
  table.

Read 2026-12-16, task 26 (`plan-calibration-smoke-5b`, sound, not counted):
`EXPECT=1.5 LEAST=18 nodes 20 1 20 1`, each decision's graph built with
`Loose` and again without pruning.  405 seconds for 20 rounds, 20.2 a round;
peak memory 5.9 GB (4.3 GB resident).  Bias and RMSE are over the roots, in
points, unpruned minus `Loose`:

| Cards | Decisions | Best move differs | Regret | Root bias | Root RMSE | Win, `Loose` | Win, unpruned |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 20 | 20 | 15.00% | 0.0087 | 0.0504 | 0.1399 | 0.0995 | 0.1017 |
| 19 | 5 | 0.00% | 0.0000 | 0.0136 | 0.0413 | 0.1565 | 0.1573 |
| 18 | 23 | 0.00% | 0.0000 | 0.0671 | 0.2218 | 0.1765 | 0.1780 |
| all | 48 | 6.25% | 0.0036 | 0.0539 | 0.1757 | 0.1423 | 0.1440 |

By the ruling, the largest multiple of 100 rounds that fits in 6 hours is
1,000 (5.6 hours), which is also its most, and memory is under 12 GB on these
20 rounds.  48 decisions give no verdict on the question.

Read 2026-12-16, task 27 (`plan-calibration-smoke-5a`): failed, no reading.
`examples/regret.rs` asserts that inside the gate the bot's answer is worth
exactly the best of its own graph, and seven threads stopped on values that
differ in the last bits (1.5384411403768796 against 1.53844114037688).  The
two sums are the same to about 2 × 10⁻¹⁵, so the assertion is at fault and
not the bot: it is to allow a rounding error, and the smoke is run again.

Read 2026-12-16, task 28 (`plan-montecarlo-leaf-time`, sound): `gate 8 1 1
128`, 8 rounds at seed base 1, one thread, without and with `LEAF`.  Searching
every hand, 219 → 97 ms a decision (70 and 64 decisions) and 1.9 → 0.8 seconds
a round.  At 10 cards or fewer, the gate the A/B plays at, 89 → 175 ms, over 7
and 10 decisions only.  The counts differ, so the switch does switch.  The
short playout is cheap only where `Eval` would be its leaf; inside the gate,
where the DP is, it looks about twice as dear.

Read 2026-12-16, `plan-ceiling-dead-run` (pueue 49): **a win, shipped on
`main` the same day** by the ruling above.  200,000 deals, seed base
2,100,000,000, control `7e4d4f8`, `RESHUFFLE=8`: 14,535 deals part (7.3%),
+0.066 ± 0.003 points a deal, 95% CI [+0.061, +0.071]; seat 1 wins 24.34%
against 24.19%.  The reading by kind of decision is in `hu-ceiling.md`,
"`dead` by the ceiling".

Read 2026-12-16, `plan-ceiling-discard-run` (pueue 50): insufficient data, so
nothing ships.  250,000 deals, seed base 2,100,300,000, control `7e4d4f8`,
`RESHUFFLE=8`: 7,951 deals part (3.2%), −0.002 ± 0.003 points a deal, 95% CI
[−0.008, +0.005]; seat 1 wins 24.40% against 24.39%.  It gains early in a
round and loses late (`hu-ceiling.md`, "The discard rule").  Item 4 is
decided: one of the two won, so nothing is rebased and measured again, and
item 6 may start.

Read 2026-12-16, `plan-montecarlo-leaf-run` (pueue 51): **a loss.**  58,000
deals, seed base 2,100,600,000, control `7e4d4f8`, 128 samples on both sides,
gate of 10 cards, `RESHUFFLE=0`: 2,769 deals differ (4.8%), −0.067 ± 0.027
points a deal, 95% CI [−0.119, −0.014]; seat 1 wins 24.40% against 24.53%, in
30 minutes.  Nothing ships and the dear variant, `ExpectBot` as the playout
policy, is not designed.  The patch is kept as
`research/montecarlo-leaf.patch`.  B is not closed yet: a loss owes its trace,
and `ab/` writes none under `RESHUFFLE=0`, so `TRACE` made no file.

Read 2026-12-16, `desktop-base-retime` (pueue 52): **past the limit.**  The
slowest move at 15 cards took 529.15, 530.49 and 527.18 ms, a median of
529.15 ms against 500: the desktop as it ships, at three players at 8 胡 under
a 底 of 1, has one move of 1,126 inside the gate about 6% over.  No other card
count passes 172 ms, and the 99th percentile at 15 cards is about 310 ms.  As
declared, nothing is changed on it before X's verdict at that table
(`budget-base-desktop-3-8-run`).  X's three runs with a budget took about
411 ms on it, so a win there ships the cure with the budget.

Declared 2026-12-16, after item 4 was decided, and queued by
`target/plan/followups.sh`.  The fits and item 5 run from one frozen copy of
this commit, `~/ab/tsap-oo-plan-follow`, so they see the `HeuristicBot` that
now ships; the trace runs from the patch's old copy.

| Task | Priority | What it runs | What it answers |
| --- | ---: | --- | --- |
| `plan-calibration-smoke-5a-2` | 1 | `regret 100 1` | 5a's seconds a round and standard error by band, to size its run; not counted |
| `plan-grade-points-fit` | 1 | `fit 60000 20261119` | the curve from grade to points, for `grade-points` and `research/grade-in-points.md` |
| `plan-grade-segments-fit` | 1 | `fit 200000 3000000000` | the weights by pile segment, for `STAGES` |
| `plan-montecarlo-leaf-trace` | 0 | `plan-montecarlo-leaf-run` again at its own seed base, 2,100,600,000, and 58,000 deals, with `RESHUFFLE=8` and a trace | where short playouts lose |
| `plan-calibration-5b-run` | 0 | `EXPECT=1.5 LEAST=18 nodes 1000 2100900000 20 1` | 5b |

- Priority 1 goes ahead of X's counted runs left in the queue, priority 0
  behind them.
- The trace plays deals already read, so it gives no verdict: the loss stands
  whatever its mean.
- 5b is counted: 1,000 rounds, about 5.6 hours by its smoke, from one random
  stream seeded 2,100,900,000.  It passes if the root bias is within ±1 point
  and the root RMSE at most 2, at 18, 19 and 20 cards and overall.  A pass
  closes the question; a fail brings a plan to the maintainer.
- The grade's curve is fitted on the seeds the old one was, which have never
  given a verdict; the segments' seeds are fresh.  Each patch is then rebased
  on `main`, and its smoke run before its deal count is declared.

Declared 2026-12-16, on the maintainer's word and before any deal of it is
played: **the discard rule early in the round only**, one counted run.

- **The candidate.**  `ceiling-discard` as it was (g = 0, a filter over the
  grade), but only with 17 draws left or more, which is 23 cards in the pile
  at a table of four; later the grades alone order the discards.  It sits on
  the `HeuristicBot` that ships, with `dead` by the ceiling.  The patch is
  `target/plan/ceiling-discard-early.patch`, and all the checks pass.
- **Where it comes from.**  `plan-ceiling-discard-run` gained 0.012 points a
  deal with 23 cards or more in the pile and lost 0.014 with fewer.  That
  split was made after the data, so those deals give this rule no verdict.
- **The run.**  `plan-ceiling-discard-early-run`, 500,000 deals, seed base
  2,101,200,000, `RESHUFFLE=8`, four players at 10 胡, control this commit's
  own code, trace `~/ab/plan-ceiling-discard-early-run.tsv`, at priority 1.
- **The size.**  The uncounted smoke of the whole rule had a standard error of
  0.021 on 5,000 deals.  This rule should part fewer, so 500,000 deals should
  give 0.002 or less, in about 4 minutes.
- **Reading.**  `win` when the 95% CI lies above 0, `loss` below, otherwise
  insufficient data, and then the rule is closed: no other cut of the pile is
  tried on it.  The ruling that ships a win was made for the patches of item 4
  as written, so shipping this one is the maintainer's call.

Read 2026-12-16, `plan-calibration-smoke-5a-2` (pueue 49, not counted):
`regret 100 1`, 837 decisions of seat 1 in 100 rounds, 284 seconds and 5.3 GB
at the peak.  Predicted over actual chance to win, by band, with its standard
error by round:

| Cards | Decisions | h × 1 | h × 1.25 | h × 1.5 |
| --- | ---: | ---: | ---: | ---: |
| 0 to 10 | 84 | 1.375 ± 0.390 | 1.221 ± 0.346 | 1.094 ± 0.309 |
| 11 to 14 | 235 | 0.984 ± 0.167 | 0.853 ± 0.144 | 0.749 ± 0.127 |
| 15 to 17 | 271 | 0.861 ± 0.144 | 0.725 ± 0.121 | 0.621 ± 0.104 |
| 18 to 20 | 247 | 0.815 ± 0.151 | 0.669 ± 0.125 | 0.560 ± 0.105 |

No verdict on 100 rounds.  The widest band at h × 1.5, the bot's own, is 0 to
10 cards: a standard error of 0.02 takes 100 × (0.309 / 0.02)² ≈ 23,900
rounds, so 24,000, about 19 hours at 2.84 seconds a round, inside the cap of
36.  The 0.309 rests on 84 decisions and 20 wins, so the size is rough; batch
1's decisions gave 20,000 to 25,000 by another road.  At h × 1 the same band
would take 38,000 rounds and is left to come out wider.

Read 2026-12-16, `plan-grade-points-fit` (pueue 50): the curve from grade to
points fitted again under the `HeuristicBot` that ships, 60,000 rounds at seed
base 20,261,119, in under 4 minutes.  It is close to the old one: at the ten
grades `grade-points` uses, the early stretch moves by at most 0.5 points, the
middle by at most 1.1 and the late by at most 2.4 (`research/grade-in-points.md`, "Fitted
again").  It still tells little of a choice: the slope of actual on predicted
is 1.24 ± 0.01 over all choices and 3.3 ± 0.1 for those 16 to 64 behind.  The
new rows go into `POINTS` of `target/plan/grade-points.patch`, which is rebased
on `main` and smoked again before its deal count is declared.

Read 2026-12-16, `plan-grade-segments-fit` (pueue 51): the weights fitted to
the score by stretch of the pile, 200,000 rounds at seed base 3,000,000,000,
under the `HeuristicBot` that ships, in 11 minutes.  Each is scaled so that the
胡 of the hand weighs 32, as now:

| Term | Now | 23 or more | 14 to 22 | 13 or fewer |
| --- | ---: | ---: | ---: | ---: |
| `loose` | −128 | −54.97 ± 0.77 | −39.59 ± 0.42 | −28.78 ± 2.69 |
| `short` | −64 | −14.62 ± 0.38 | −12.67 ± 0.60 | −13.98 ± 1.41 |
| `own` | 2 | −2.62 ± 0.29 | −3.02 ± 0.28 | −4.56 ± 1.07 |
| `kept` | 1 | 2.67 ± 0.04 | 2.17 ± 0.11 | 1.68 ± 0.26 |
| `lonely` | −1 | −1.61 ± 0.10 | −2.20 ± 0.18 | −3.24 ± 0.63 |
| `waits` | 8 | 25.57 ± 0.14 | 28.76 ± 0.15 | 35.24 ± 0.56 |
| `gain`, the 胡 of a meld claimed | 32 | 22.17 ± 0.57 | 25.14 ± 0.77 | 26.49 ± 1.62 |

As in `research/fitted-weights.md`, a loose card is fitted cheaper and a card
waited on dearer, the more so the later it is.  Weights fitted to the whole
round moved nothing that could be measured there, so there is no reason yet to
expect a win.  The rows, rounded to whole numbers, go into `STAGES` of
`target/plan/grade-segments.patch`, which is rebased on `main`; its A/B is
queued only if its smoke's count fits the cap.

Read 2026-12-16, `plan-ceiling-discard-early-run` (pueue 54): **a win, not
shipped: it waits on the maintainer**, as declared.  500,000 deals, seed base
2,101,200,000, control `57e39d4` (the same tree as `e6235a2` on `main`),
`RESHUFFLE=8`: 9,396 deals part (1.9%), +0.007 ± 0.001 points a deal, 95% CI
[+0.004, +0.009]; seat 1 wins 24.18% against 24.16%, in 4 minutes.  That is
about a tenth of `dead`'s gain.  The reading by the pile is in
`hu-ceiling.md`, "The discard rule early in the round".  Shipped later the
same day, on the maintainer's call.

Declared 2026-12-16, after the fits and the smoke above were read, and queued
by `target/plan/followups2.sh`: two smokes and item 5a's counted run.

| Task | Priority | What it runs | What it answers |
| --- | ---: | --- | --- |
| `plan-grade-points-smoke-3` | 1 | 5,000 deals, `SEED_BASE=1 RESHUFFLE=8`, trace | the standard error under the new curve, to size its run; not counted |
| `plan-grade-segments-smoke` | 1 | the same | the same for the fitted weights; not counted |
| `plan-calibration-5a-run` | 0 | `regret 24000 2101800000` | 5a |

- The patches are the two above with their new numbers, on `abe56de`, which is
  also the control; all their checks pass.  `grade-segments` takes the fit
  rounded to whole numbers: `loose` −55, −40, −29; `short` −15, −13, −14;
  `own` −3, −3, −5; `kept` 3, 2, 2; `lonely` −2, −2, −3; `waits` 26, 29, 35;
  `gain` 22, 25, 26.  A win keeps 32 for each 胡.
- Each smoke sizes a counted run: a standard error of 0.005 for `grade-points`
  and 0.01 for `grade-segments`, in whole hundreds of thousands of deals,
  inside the cap of 36 hours; past the cap it is not queued.
- 5a is counted: 24,000 rounds at seeds 2,101,800,000 to 2,101,823,999, about
  19 hours by its smoke, from the frozen copy the smoke ran from, behind X and
  5b.  Read at h × 1.5, the bot's own: a band passes when the whole 95% CI of
  predicted over actual wins lies inside 0.85 to 1.15, fails when it lies
  wholly outside, and otherwise is insufficient data.  A band that passes is
  what item 3 may show.  The readings at h × 1 and × 1.25 are leads: showing
  the chance at another scale than 1.5 owes a run on fresh seeds first.

Read 2026-12-16, `plan-grade-points-smoke-3` (pueue 54), not counted: 255 of
5,000 deals part, 5.1%, +0.047 ± 0.022 points a deal, 95% CI [+0.004,
+0.090], seed base 1, control `abe56de`, 4 seconds after the build.  123 of
the deals that part move up and 88 down.  It gives no verdict, though its CI
lies above 0: it was run to size the counted run, and the curve before it was
smoked on the same deals.  A standard error of 0.005 takes 5,000 × (0.0221 /
0.005)² ≈ 98,000 deals, under the least declared, 200,000.

Declared 2026-12-16, before any deal of it is played: **`grade-points`'
counted run**, `plan-grade-points-run`, queued by
`target/plan/grade-points-run.sh`.

- 200,000 deals, seed base 2,102,000,000, `RESHUFFLE=8`, four players at 10 胡
  with no 底, `HeuristicBot` in the other seats, from the smoke's frozen copy,
  `~/ab/tsap-oo-plan-grade-points`.  Control `abe56de`, whose `HeuristicBot`
  is `main` HEAD's.  Trace `~/ab/plan-grade-points-run.tsv`.
- The standard error should come to about 0.0035, in about 3 minutes; it goes
  ahead of X's runs left in the queue, at priority 1.
- Reading: `win` when the 95% CI lies above 0, `loss` below, otherwise
  insufficient data.  By the ruling on item 6 a win ships at four players at
  10 胡 only, without another call; a loss is traced first.

Read 2026-12-16, `plan-grade-segments-smoke` (pueue 55), not counted: 2,858 of
5,000 deals part, 57.2%, +0.121 ± 0.082 points a deal, 95% CI [−0.041,
+0.282], inconclusive, seed base 1, control `abe56de`, 11 seconds after the
build.  1,237 of the deals that part move up and 1,265 down.  A standard error
of 0.01 takes 5,000 × (0.0824 / 0.01)² ≈ 340,000 deals, so 400,000 in whole
hundreds of thousands, far inside the cap of 36 hours.

Declared 2026-12-16, before any deal of it is played: **`grade-segments`'
counted run**, `plan-grade-segments-run`, queued by
`target/plan/grade-segments-run.sh`.

- 400,000 deals, seed base 2,102,300,000, `RESHUFFLE=8`, four players at 10 胡
  with no 底, `HeuristicBot` in the other seats, from the smoke's frozen copy,
  `~/ab/tsap-oo-plan-grade-segments`.  Control `abe56de`, whose `HeuristicBot`
  is `main` HEAD's.  Trace `~/ab/plan-grade-segments-run.tsv`.
- The standard error should come to about 0.009, in about 15 minutes, behind
  `plan-grade-points-run` and ahead of X's runs left in the queue, at priority
  1.
- Reading: as `plan-grade-points-run`.  If both win, the second is rebased on
  the first and measured again before it ships, as ruled for item 4.

Withdrawn 2026-12-16, before either played a deal: `plan-grade-points-run` and
`plan-grade-segments-run`, declared above.  The maintainer shipped the discard
rule early in the round (`5406805`), so `abe56de` no longer plays as `main`
does.  Their seed bases are still fresh and are kept for the runs that replace
them.

Declared in their place, queued by `target/plan/followups3.sh` at priority 1:
two smokes, `plan-grade-points-smoke-rebased` and
`plan-grade-segments-smoke-rebased`, each 5,000 deals, `SEED_BASE=1
RESHUFFLE=8`, traces `~/ab/plan-grade-<slug>-smoke-rebased.tsv`, not counted.

- Both patches are rebased on `5406805`, which is also the control, with no
  line of theirs changed; all their checks pass.  The curve and the weights
  are not fitted again: the rule parts 1.9% of deals, and `dead`, which parts
  7.3%, moved the curve by 2.4 points at most.
- Each smoke sizes its counted run as before: a standard error of 0.005 for
  `grade-points`, at least 200,000 deals, and of 0.01 for `grade-segments`, in
  whole hundreds of thousands, inside the cap of 36 hours.  Reading and
  shipping as declared above.
- X, the Monte Carlo trace, 5b and 5a stay queued from their frozen copies,
  against the `HeuristicBot` of their day, as ruled for X.

Read 2026-12-16, `plan-grade-points-smoke-rebased` (pueue 57), not counted:
249 of 5,000 deals part, 5.0%, +0.048 ± 0.021 points a deal, 95% CI [+0.007,
+0.089], seed base 1, control `5406805` (run as its unsigned twin `a2924c1`,
the same tree), 6 seconds with the build.  122 of the deals that part move up
and 86 down.  Like the smoke before it, it gives no verdict, though its CI
lies above 0.  A standard error of 0.005 takes 5,000 × (0.021 / 0.005)² ≈
88,000 deals, under the least declared, 200,000.

Declared 2026-12-16, before any deal of it is played: **`grade-points`'
counted run**, `plan-grade-points-run`, queued by `target/plan/grade-run.sh
points`.

- 200,000 deals, seed base 2,102,000,000, `RESHUFFLE=8`, four players at 10 胡
  with no 底, `HeuristicBot` in the other seats, from the smoke's frozen copy,
  `~/ab/tsap-oo-plan-grade-points`.  Control `5406805`, whose `HeuristicBot`
  is `main` HEAD's.  Trace `~/ab/plan-grade-points-run.tsv`.
- The standard error should come to about 0.0033, in a few minutes; it goes
  ahead of X's runs left in the queue, at priority 1.
- Reading: `win` when the 95% CI lies above 0, `loss` below, otherwise
  insufficient data.  By the ruling on item 6 a win ships at four players at
  10 胡 only, without another call; a loss is traced first.

Read 2026-12-16, `plan-grade-segments-smoke-rebased` (pueue 58), not counted:
2,843 of 5,000 deals part, 56.9%, +0.125 ± 0.082 points a deal, 95% CI
[−0.037, +0.286], inconclusive, seed base 1, control `5406805` (run as
`a2924c1`), 13 seconds with the build.  1,227 of the deals that part move up
and 1,255 down.  A standard error of 0.01 takes 5,000 × (0.082 / 0.01)² ≈
336,000 deals, so 400,000 in whole hundreds of thousands, far inside the cap
of 36 hours.

Declared 2026-12-16, before any deal of it is played: **`grade-segments`'
counted run**, `plan-grade-segments-run`, queued by `target/plan/grade-run.sh
segments`.

- 400,000 deals, seed base 2,102,300,000, `RESHUFFLE=8`, four players at 10 胡
  with no 底, `HeuristicBot` in the other seats, from the smoke's frozen copy,
  `~/ab/tsap-oo-plan-grade-segments`.  Control `5406805`, whose `HeuristicBot`
  is `main` HEAD's.  Trace `~/ab/plan-grade-segments-run.tsv`.
- The standard error should come to about 0.009, in about 15 minutes, behind
  `plan-grade-points-run` and ahead of X's runs left in the queue, at priority
  1.
- Reading: as `plan-grade-points-run`.  If both win, the second is rebased on
  the first and measured again before it ships, as ruled for item 4.

Read 2026-12-16, `plan-grade-points-run` (pueue 59): insufficient data, so
nothing ships.  It tests averaging in points in `HeuristicBot::draw`: instead
of averaging the grade over the cards that may be drawn, the candidate
converts each grade to points on a curve by stage of the pile, averages, and
converts back.  200,000 deals declared before the data, seed base
2,102,000,000, `RESHUFFLE=8`, control `5406805` (run as its unsigned twin
`a2924c1`, the same tree), four players at 10 胡 with no 底: 10,146 deals part
(5.1%), +0.002 ± 0.004 points a deal, 95% CI [−0.005, +0.009]; seat 1 wins
24.19% against the control's 24.20%.  That is neither a loss nor shown to be
harmless or useful.  In the trace, the control claims and the candidate passes
in 10,054 of the 10,146 (7,076 eats, 2,978 pongs) and the reverse in 92; by
deal, +0.004 points comes from the eats passed and −0.002 from the pongs
passed, neither distinguishable from 0 and the split made after the data.  The
plan says insufficient data closes it without a second run, so averaging in
points is closed.  The patch is kept as `research/grade-points.patch`, against
`5406805`.

Read 2026-12-17, `plan-grade-segments-run` (pueue 60): **a win, shipped the
same day** at four players at 10 胡 with no 底 and no 點花 only, by the ruling
on item 6 (a win ships at that table without another call).  It tests weighing
loose cards, 胡 short of the threshold, waits and so on in `HeuristicBot`'s
grade with one of three sets of fitted weights, chosen by the cards left in
the pile (23 or more, 14 to 22, 13 or fewer), instead of one set for the whole
round; in the fitted sets a loose card is cheaper and a card waited on dearer,
the more so the later it is.  400,000 deals declared before the data, seed
base 2,102,300,000, `RESHUFFLE=8`, control `5406805` (run as its unsigned twin
`a2924c1`, the same tree), `HeuristicBot` in the other seats, at that table:
228,330 deals part (57.1%), +0.089 ± 0.010 points a deal, 95% CI [+0.070,
+0.108]; seat 1 wins 24.39% against the control's 24.14%, and 100,246 of the
deals that part move up, 100,892 down.  Earlier, swapping the whole set of
weights for one fitted to the whole round gave −0.005 ± 0.034, insufficient
data.  In the trace (split made after the data, so only descriptive), by what
the first parting is: a different discard 160,101 deals, +0.068 ± 0.008 points
a deal; eats passed (control eats, candidate passes) 19,481, +0.018 ± 0.003;
eats instead of pongs 5,260, +0.009 ± 0.001; pongs passed 10,202, +0.005 ±
0.003; but eats the control passes 25,938, −0.017 ± 0.003.  By the pile at the
first parting: 23 or more 200,549 deals, +0.090 ± 0.009; 14 to 22, 25,865
deals, +0.000 ± 0.003; 13 or fewer, 1,916 deals, −0.001 ± 0.001.  Nearly all
of the measured gain is in deals that part early; this does not measure the
later sets alone, as the sets act together after the first parting.  `weights`
in `src/heuristic.rs` returns `STAGES` only when the rules equal
`Rules::new()`; every other table keeps the old weights, `FLAT`, and plays as
before.  The patch is not kept in `research/`, being the code now.

Declared 2026-12-17, before any deal of it is played: **the zero check of the
weights by pile segment at the other tables**, `plan-grade-segments-elsewhere`,
queued by `target/plan/elsewhere.sh`.  The weights ship under `Rules::new()`
only, so `HeuristicBot` should play as before everywhere else.  20,000 deals a
table at seed base 1, `RESHUFFLE=8`, at three players at 10 胡, four players at
8 胡 and four players at 10 胡 under a 底 of 1, against the commit before the
weights.  It passes if no deal parts at any of the three; a deal that parts is
a bug in the restriction.

Read 2026-12-17, `plan-grade-segments-elsewhere` (pueue 57): **it passes**.  No
deal parts in 20,000 at any of the three tables, seed base 1, `RESHUFFLE=8`,
control `4a068a1` (run as its unsigned twin `49ad778`, the same tree): at three
players at 10 胡, four at 8 胡, and four at 10 胡 under a 底 of 1,
`HeuristicBot` plays as it did before the weights.

Read 2026-12-18, `plan-montecarlo-leaf-trace` (pueue 52): **the loss is traced
and application B is closed.**  The 58,000 deals of `plan-montecarlo-leaf-run`
again (seed base 2,100,600,000, control `7e4d4f8`, 128 samples on both sides,
gate of 10 cards), now with `RESHUFFLE=8`, in an hour: 6,652 deals part
(11.5%), −0.065 ± 0.014 points a deal, 95% CI [−0.091, −0.038]; seat 1 wins
24.43% against 24.54%.  The deals were read before, so this is no second
verdict.  By the first parting, in points a deal over all 58,000 (the split was
made after the data, so it only describes):

| Control → candidate | Deals | 23 or more in the pile | 14 to 22 | 13 or fewer | All |
| --- | ---: | ---: | ---: | ---: | ---: |
| eat → pass | 901 | −0.006 ± 0.003 | −0.018 ± 0.004 | −0.006 ± 0.002 | −0.030 ± 0.006 |
| pong → pass | 1,120 | −0.007 ± 0.004 | −0.012 ± 0.005 | +0.001 ± 0.003 | −0.018 ± 0.007 |
| another discard | 4,564 | −0.011 ± 0.008 | −0.006 ± 0.007 | −0.001 ± 0.002 | −0.017 ± 0.010 |
| other claims | 67 | −0.000 ± 0.001 | +0.001 ± 0.001 | −0.000 ± 0.000 | +0.000 ± 0.001 |
| all | 6,652 | −0.024 ± 0.009 | −0.035 ± 0.010 | −0.006 ± 0.004 | −0.065 ± 0.014 |

Three quarters of the loss, −0.048, is in 2,021 deals where the short playout
passes a claim that the full one takes; the reverse is 28 deals.  The other
discards are more than two thirds of the deals and a quarter of the loss, not
distinguishable from 0 alone.  No few deals make it: 2,727 of those that part
move down and 2,516 up.  Why the DP's value as a leaf leans to passing was not
looked into.  No variant is proposed: no client seats this bot, and by the plan
a loss closes B after its trace.

Read 2026-12-18, `plan-calibration-5b-run` (pueue 53): **it passes, and the
question is closed.**  `EXPECT=1.5 LEAST=18 nodes 1000 2100900000 20 1`,
counted as declared: 1,000 rounds, 2,414 decisions with 18 cards or more after
the discard, each graph built with `Loose` and again without pruning, in 4.8
hours, 10.7 GB at the peak (6.9 GB resident).  Bias and RMSE are over the
roots, in points, unpruned minus `Loose`:

| Cards | Decisions | Best move differs | Regret | Root bias | Root RMSE | Win, `Loose` | Win, unpruned |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 20 | 1,000 | 7.80% | 0.0046 | 0.0743 | 0.2222 | 0.1403 | 0.1428 |
| 19 | 263 | 7.98% | 0.0049 | 0.0715 | 0.2470 | 0.1255 | 0.1285 |
| 18 | 1,151 | 6.69% | 0.0049 | 0.0529 | 0.2151 | 0.1286 | 0.1308 |
| all | 2,414 | 7.29% | 0.0048 | 0.0644 | 0.2220 | 0.1331 | 0.1355 |

The limits are a bias within ±1 and an RMSE of at most 2, so both are met about
eight times over or better, at each card count and overall.  The labels from
`Loose` graphs are a little low, as pruning must make them, and are not the
bottleneck: nothing is relabelled or retrained.  On 5a's question, pruning
lowers the chance to win by 1.8% here, where the step of batch 1's calibration
from 15 to 17 cards to 18 to 20 (0.80 to 0.71) is 11%: `Loose` is a small part
of it at most.  The rest is 5a's to read.

Read 2026-12-19, pueue task 56 (`plan-calibration-5a-run`): failed (exit 101),
no reading.  The run was `regret 24000 2101800000` from the frozen copy
`~/ab/tsap-oo-plan-follow` (commit `403d3e1`).  After 27 minutes each of its
ten threads had stopped on the assertion "inside the gate the bot plays the
best", and no table was printed.  `examples/regret.rs` valued the bot's
answers at h × 1.5 and took that for the bot's own scale.  It is not: at four
players at 10 胡 `ExpectBot::new` has played by the measured h unscaled,
h × 1, since the ranks' rates went in (`doc/generals.md`, batch 2b).  A
decision whose best answer differs between the two scales trips the assertion.
The bot is not at fault; the example is.

A copy of the example that prints instead of asserting, run at `main` HEAD
over 120 rounds of the same seed base, showed one such decision, at 14 cards:
0.031 points short of the best at h × 1.5 and exactly the best at h × 1.  The
smoke of 2026-12-16 (`regret 100 1`) passed only because no such decision fell
in its 100 rounds.  The declaration of 2026-12-16 carried the same mistake: it
reads the verdict "at h × 1.5, the bot's own".  Nothing was read from the
counted seeds beyond that one diagnostic line; the seed base 2,101,800,000 is
retired all the same.

Declared 2026-12-19, before any round of it is played: **item 5a again.**

- Corrected example (this commit, `examples/regret.rs` only; no bot plays
  differently): points, the regret and the per-card table are valued under the
  bot's own outlook, h × 1, and `main` asserts at its start that the outlook
  of `ExpectBot::new(&Rules::new())` is that one, so this mistake cannot come
  back unseen.  The chance to win is still swept at h × 1, × 1.25 and × 1.5 on
  the played answer's best root by points.  A decision inside the gate where
  the bot's answer is 10⁻⁹ points or more short of the best is printed and
  counted instead of asserted, the count is printed at the end, and the run
  exits 1 if it is not 0, so a day's run is read to its end.  Tried on 20
  rounds at seed base 7: 0 short.
- Frozen copy: of this commit, `~/ab/tsap-oo-plan-5a`.  The three other seats,
  and seat 1 past its gate, are thus the `HeuristicBot` that ships today (its
  weights by pile segment shipped 2026-12-17), not that of `403d3e1`: the
  opponents the hint's player meets.  The old copy `~/ab/tsap-oo-plan-follow`
  is removed.
- Smoke: `plan-calibration-5a-smoke-3`, `regret 600 1`, not counted, about 28
  minutes.  It passes when it exits 0, that is with 0 decisions short inside
  the gate.  The counted run is queued after it and starts only if it passes.
- Counted run: `plan-calibration-5a-run-2`, `regret 38000 2103400000`, seeds
  2,103,400,000 to 2,103,437,999, about 30 hours at 2.84 seconds a round,
  inside the cap of 36.  Size: a standard error of 0.02 in the widest band at
  the bot's own scale, which by the smoke of 2026-12-16 is 0 to 10 cards at
  h × 1, 0.390 on 100 rounds: 100 × (0.390 / 0.02)² ≈ 38,000, the figure that
  read already gave for h × 1.  Both the smoke and the counted run are queued
  at priority −1, behind anything else queued.
- Reading: as declared 2026-12-16 with the scale corrected.  At h × 1, the
  bot's own, a band passes when the whole 95% CI of predicted over actual wins
  lies inside 0.85 to 1.15, fails when it lies wholly outside, and otherwise
  is insufficient data.  A band that passes is what item 3 may show.  The
  readings at h × 1.25 and × 1.5 are leads: showing the chance at another
  scale than the bot's own owes a run on fresh seeds first.  A run that
  reports any decision short inside the gate gives no verdict.
- Open to the maintainer's veto while queued (`pueue remove` drops it): three
  things differ from the declaration of 2026-12-16 — the scale read (h × 1 for
  × 1.5), the rounds (38,000 for 24,000, so about 30 hours for 19), and the
  frozen copy (today's `HeuristicBot`).

Read 2026-12-19, `plan-calibration-5a-smoke-3` (pueue 57), not counted:
passed, `regret 600 1` exited 0; 600 rounds at seed base 1, 4,701 decisions,
the bot short of the best at 0 decisions inside the gate, meeting the pass
condition declared just above; from the frozen copy `~/ab/tsap-oo-plan-5a`,
1,602 seconds on 10 threads, 2.67 seconds a round.  At that pace the counted
run's 38,000 rounds take about 28 hours, inside the cap of 36 (the declaration
estimated about 30 hours at 2.84 seconds a round).  The sizing holds: the
widest band at the bot's own scale, h × 1, is again 0 to 10 cards, with a
standard error of 0.135 on predicted over actual wins over 449 decisions; at
38,000 rounds that is 0.135 × √(600 / 38,000) ≈ 0.017, under the 0.02 the run
was sized for.  The smoke's own ratios give no verdict and are not read as
one.  The counted run `plan-calibration-5a-run-2` (pueue 58) started behind it
at 07:59 on 2026-12-19.

Read 2026-12-21, `plan-calibration-5a-run-2` (pueue 58), counted:
`regret 38000 2103400000` from the frozen copy `~/ab/tsap-oo-plan-5a`, seeds
2,103,400,000 to 2,103,437,999, 304,785 decisions; 104,655 seconds (about 29
hours) on 10 threads, 2.75 seconds a round, peak memory 9.96 GB.  The last
line reports the bot short of the best at 0 decisions inside the gate, so the
run gives a verdict.  Declared rule at h × 1, the bot's own scale: a band
passes when the whole 95% CI of predicted over actual wins (ratio ± 1.96 SE)
lies inside 0.85 to 1.15, fails when wholly outside, else insufficient data:

| Cards    | Decisions | Pred win |   Won | Pred/won |    SE | 95% CI         |
| -------- | --------: | -------: | ----: | -------: | ----: | -------------- |
| 0 to 10  |    31,868 |    0.340 | 0.308 |    1.105 | 0.015 | [1.076, 1.134] |
| 11 to 14 |    85,995 |    0.268 | 0.274 |    0.980 | 0.009 | [0.962, 0.998] |
| 15 to 17 |    95,877 |    0.214 | 0.251 |    0.852 | 0.008 | [0.836, 0.868] |
| 18 to 20 |    91,045 |    0.184 | 0.247 |    0.743 | 0.007 | [0.729, 0.757] |

0 to 10 and 11 to 14 pass; 15 to 17 is insufficient data (straddles 0.85);
18 to 20 fails.  The widest band's SE, 0.015, is under the 0.02 the run was
sized for.  Verdict: item 3 (the hint shows the chance to win, four players at
10 胡 only) may show the chance for hands of 0 to 14 cards, not 15 or more, so
item 3 is to be built, confined to those two bands.  Leads only (not verdicts,
per the declaration): at h × 1.25 the ratios are 0.979, 0.847, 0.715, 0.610
(same order) and at h × 1.5 0.875, 0.741, 0.610, 0.510.  Raising the scale
lowers every ratio, so no swept scale puts 15 to 20 cards inside the tolerance:
from 15 cards the outlook underrates the chance to win even at h × 1.  The step
from 15 to 17 cards to 18 to 20 (0.852 to 0.743) is about 13%; the earlier 5b
read found `Loose` pruning lowers the chance by only 1.8%, so pruning explains
at most a small part.  Next: pop pueue tasks 57 and 58 and remove the frozen
copy; building item 3 is a change to the web hint's display, not to play.

Declared 2026-12-21, before any of its runs: **item 3 built.**

- Built (this commit): `ExpectBot::chances(cards)`, off unless asked.  After
  its points sweep, where the hand was solved whole (its graph has no `Eval`
  leaves) with `cards` concealed cards or fewer once discarded, the bot sweeps
  the same graph once more with `Payoff::Win` and keeps the chance to win of
  the answer it ranks first, through that answer's best hand by points: the
  quantity item 5a calibrated.  Its answers are the same; a test checks that
  the rankings match a bot without it and that the chance equals that of a
  whole graph built afresh for the pick.  `ExpectBot::chance` reads it.
- Hint: asks for it only at `Rules::new`'s table (four players, 10 胡, no 底,
  no 點花), to 14 cards: 5a's two passing bands, 0 to 10 and 11 to 14.  Both
  clients show the same page, so it is on in the web and on the desktop alike.
  The page adds " · 27%" (for example) after the pick's expected points and,
  in its tooltip, "這局胡牌的機會約 27%".  The chance is shown only on the
  pick.
- Harness: `examples/expect_time.rs` takes a tenth argument, `chances`; `ab/`
  takes `CHANCES` for the candidate's `ExpectBot`.
- Timing (first): from a frozen copy of this commit, `~/ab/tsap-oo-chance`,
  through pueue behind the ToG tasks: the web as wasm under node,
  `expect_time 300 1000 0 20 0 5000000 4 10 0 14`, against 455 ms for the
  slowest move; the desktop natively,
  `expect_time 300 1000 0 20 18 8000000 4 10 0 14`, against 500 ms.  Each runs
  again without the last argument on the same seeds, to price the extra sweep.
  A client whose slowest move passes its limit with the chance does not show
  it, without another call.
- Zero: `ab/run.sh`, `RESHUFFLE=0`, control the commit before this one (its
  code is that of `accdd51`); the pass is 0 deals that part in every run, and
  any deal that parts is a defect, traced, and nothing ships.  Runs:
  - web, four players: `EXPECT=new GATE_CARDS=0 SHALLOW=20 BUDGET=5000000
    CHANCES=14` against `BASELINE_EXPECT=new BASELINE_GATE=0
    BASELINE_SHALLOW=20 BASELINE_BUDGET=5000000`, 10,000 deals, seed base
    2,103,500,000;
  - desktop, four players: the same with `DEEPER=18`, `BUDGET=8000000` on both
    sides, 10,000 deals, seed base 2,103,510,000;
  - web, three and two players (`PLAYERS=3`, `PLAYERS=2`): `GATE_CARDS=10
    SHALLOW=17 BUDGET=5000000` on both sides and no `CHANCES`, since the
    change also rewrote how each answer's best hand is picked, which every
    table plays through; 5,000 deals each, seed bases 2,103,520,000 and
    2,103,530,000.
- Verdict: no A/B win is owed and none can be had, as item 3 says; its checks
  are calibration (passed, 5a), timing and the zero.  The changelog line goes
  in with the verdict.
- Seeds: used up to 2,103,534,999; the next starts at 2,103,600,000.

Read 2026-12-21, `chance-time-web` (pueue 67): passed; slowest move with the
chance was 389.28 ms against the 455 ms limit (66 ms under). Ran wasm under
node from `~/ab/tsap-oo-chance`, `expect_time 300 1000 0 20 0 5000000 4 10 0`
then the same with last argument `14`, 300 rounds at seed base 1000 (2,421
decisions each), 18:44 to 18:49 with nothing else running in the queue.

| Web      | Mean ms |   p50 |    p95 |    p99 |    Max | Max at 14 cards |
| -------- | ------: | ----: | -----: | -----: | -----: | --------------: |
| without  |   66.47 | 39.92 | 199.56 | 253.31 | 340.53 |          249.49 |
| with     |   68.97 | 44.99 | 199.46 | 255.73 | 389.28 |          389.28 |

The extra sweep cost 2.50 ms a decision on average (3.8%), paid at 11 to 14
cards only; the mean at 14 cards went from 27.56 to 42.45 ms, and the slowest
move overall moved from 17 cards (340.53 ms) to 14 cards (389.28 ms). From 15
cards the two runs agreed to within noise.

Read 2026-12-21, `chance-time-desktop` (pueue 68): passed; slowest move with
the chance was 409.21 ms against the 500 ms limit. Ran native from
`~/ab/tsap-oo-chance`, `expect_time 300 1000 0 20 18 8000000 4 10 0` then the
same with `14`, 300 rounds at seed base 1000 (2,379 decisions each), 18:49 to
18:56 with the queue otherwise idle.

| Desktop  | Mean ms |   p50 |    p95 |    p99 |    Max | Max at 14 cards |
| -------- | ------: | ----: | -----: | -----: | -----: | --------------: |
| without  |   79.35 | 44.09 | 249.34 | 323.23 | 411.02 |          160.25 |
| with     |   81.20 | 48.79 | 250.31 | 323.13 | 409.21 |          265.00 |

The sweep cost 1.85 ms a decision on average (2.3%); the mean at 14 cards
went from 22.02 to 34.33 ms. The slowest move stayed at 20 cards, where the
chance was not computed (411.02 and 409.21 ms were the same move within
noise). Both clients stayed inside their limits with the chance, so neither
needed it turned off on timing.

Read 2026-12-21, `chance-zero-web` (pueue 69): passed; 0 deals differed, so
the web's four-player play was unchanged with the chance on. Ran
`ab/run.sh 10000` from `~/ab/tsap-oo-chance` with control `5685f8a` (the
unsigned twin of `2b57fce`, the commit before the build; its code was
`accdd51`'s), four players,
`EXPECT=new GATE_CARDS=0 SHALLOW=20 BUDGET=5000000 CHANCES=14` against the
same without `CHANCES`, `RESHUFFLE=0`, seed base 2,103,500,000, 10,000 deals,
18:56 to 19:35. The seat won 25.86% on both sides; difference was
+0.000 ± 0.000 (the harness printed "inconclusive" for a zero interval; the
declared reading was the count of deals that differed). Still owed before
item 3's verdict, when this was read: the three zeros below.

Read 2026-12-22, `chance-zero-desktop` (pueue 70): passed; 0 deals differed,
so the desktop's four-player play was unchanged with the chance on. Ran
`ab/run.sh 10000` with the same control and frozen copy as the web's run,
four players,
`EXPECT=new GATE_CARDS=0 SHALLOW=20 DEEPER=18 BUDGET=8000000 CHANCES=14`
against the same without `CHANCES`, `RESHUFFLE=0`, seed base 2,103,510,000,
10,000 deals, 2026-12-21 19:35 to 20:36. The task's environment was checked
against the declaration and matched. The seat won 25.28% on both sides;
difference was +0.000 ± 0.000.

Read 2026-12-22, `chance-zero-3p` (pueue 71): passed; 0 deals differed, so
the web's bot was unchanged at three players. Ran `ab/run.sh 5000` with the
same control and frozen copy, `PLAYERS=3`,
`EXPECT=new GATE_CARDS=10 SHALLOW=17 BUDGET=5000000` on both sides without
`CHANCES`, `RESHUFFLE=0`, seed base 2,103,520,000, 5,000 deals, 2026-12-21
20:36 to 20:57. The chance is not shown at this table; this run guarded the
rewrite of how each answer's best hand is picked, which every table plays
through. The seat won 34.70% on both sides; difference was +0.000 ± 0.000.

Read 2026-12-22, `chance-zero-2p` (pueue 72): passed; 0 deals differed, so
the web's bot was unchanged at two players. Ran `ab/run.sh 5000` with the
same control, frozen copy, and settings as the three-player run
(`EXPECT=new GATE_CARDS=10 SHALLOW=17 BUDGET=5000000` on both sides without
`CHANCES`, `RESHUFFLE=0`), with `PLAYERS=2`, seed base 2,103,530,000, 5,000
deals, 2026-12-21 20:57 to 21:16. The seat won 49.54% on both sides.

Every declared check for item 3 passed: calibration (5a), both timings
(389.28 ms against 455 ms on the web, 409.21 ms against 500 ms on the
desktop), and all four zeros (0 of 10,000, 10,000, 5,000 and 5,000 deals
differed). So the hint's chance to win stays on in both clients as built; no
A/B win was owed. The changelog line goes in with this read.

## Known approximations

- **All six items of `expectation.md` are inherited.**  The eval learns the
  model's value, and where the model is wrong it is wrong too.  A long hand
  looks further ahead, and "`live` fixed at the root" and "the other seats'
  discards taken as uniform" are more wrong than for a short hand; that is
  what batch 1's calibration measures.
- **The nine blocks' vectors add.**  The blocks constrain one another only
  through the threshold, the card count and the clock, and one layer of relu
  has to learn these three; should it learn them badly, batch 3 lists three
  remedies.
- **The labels at 18 cards or more come from graphs with pruned discards.**
  They are low by 0.06 points, with an RMSE of 0.22 (item 5b, read
  2026-12-18).
- **The teacher is not the opponent.**  The table learns the DP's value, not
  how to beat `HeuristicBot`, so it has one doubt fewer than route 4's
  original distillation, "valid only against this opponent"; `Outlook`'s
  constants are still measured from `HeuristicBot` self-play.

## Not doing

- **A knapsack for every live card at run time.**  "How many cards short of
  the threshold" and "which cards make it one fewer" are mahjong's shanten
  and effective tiles; by the cost of the present `reach` it is about 100
  microseconds a leaf (an estimate), which k = 2 cannot afford.  It serves
  only as a remedy for batch 3, and then computed once, not for every card.
- **Hand-tuned weights for melds, 搭子 and lone cards.**  That is
  `HeuristicBot`'s grade; route 2 measured that its linear combinations are
  already used up.
- **Monte Carlo labels.**  The DP's values have no noise, and have already
  beaten the gated Monte Carlo (`expectation.md` batch 4).
- **Expanding in full once a leaf is short enough to be inside the gate.**
  How large the subgraphs under many leaves are together has not been
  measured; look again once batch 4 has won.
- **Reusing the accumulator or the graph across decisions.**  `live` changes
  at every decision.

## Open questions

- The win rate of long hands is underestimated by 24%: is it `Loose` or
  h × 1.5?  (Batch 1's calibration)
- ~~How accurate must the eval be, and how much error does one more level
  buy?~~  Batch 2: k = 0 needs σ within 0.4; k = 1 tolerates σ 2, bias ±1,
  λ 0.5.  Of the errors that misjudge similar hands together, only the scale
  was measured.
- ~~Can nine added vectors learn the threshold?  How large must D be?~~
  Batch 3: they can, validation RMSE 0.78 at D = 16; D = 1 is not enough.
- ~~How far off are the labels at 18 cards or more, taken from `Loose`
  graphs?~~  Low by 0.06 points, RMSE 0.22, against a tolerance of 1 and 2:
  not the bottleneck (item 5b, read 2026-12-18).
- Whom should the tables of two be measured against?  They are measured
  from `HeuristicBot` self-play, and at two players the bot that ships is
  `ExpectBot` with these tables: the hint advises a player whose opponent
  is that bot.  `examples/outlook.rs` seats only `HeuristicBot`.  Seat the
  bot that ships; if h or e moves by a tenth, relabel `Eval` under the new
  `Outlook`.  The A/B needs the other seat settable first: against
  `HeuristicBot`, as `ab/` seats it, a table measured against `ExpectBot`
  has nothing to show.  (Raised 2026-11-25; measured 2026-11-28 in "The
  table of two against the bot that ships": h moved by 4% and 6%, e by
  1%, so nothing is relabelled.)
