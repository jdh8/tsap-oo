# What is the deal worth?

Measured 2026-12-01.  The question: the winner of a round deals the next
one, and an exhausted pile or a foul leaves the dealer where it is
(`Game::settle`).  The dealer gets 21 cards, the others 20.  How much is
the deal worth, and so how much is a win worth beyond the round's own
score, by the seat's place after the dealer?  It comes from asking how the
DP (`ExpectBot`'s exact dynamic program, `doc/expectation.md`) could take
"the winner deals next" into account.

## Answer

- **The dealer wins 30% of rounds.**  Win shares fall to 25%, 22% and 20%
  further round.  The dealer scores +3.1 ± 0.04 a round under
  `HeuristicBot` (+3.3 ± 0.16 under the desktop bots).
- **A win is worth about +3.4 points beyond the round (+3.6 desktop),
  whoever wins.**  That is `g(0)`, the value of taking the next deal.
- **The change is largest for seats far from the deal.**  At place 3 under
  `HeuristicBot`, a win moves `g` from −2.25 to +3.42, 5.7 points, against
  a loss's −1.28.
- **The two bots agree within their errors.**  The desktop's dealer edge
  is a little larger.

## Method

The probe is `examples/dealer.rs`, kept as `research/dealer.patch` against
`425cec5` (not merged).  Four bots of the same kind play with seat 1
dealing every round, so a seat's index is its place after the dealer (0 =
the dealer, 1 = next).  Each round is scored by a fresh `Game::settle`.
Per place, the probe records win share `w`, mean 胡 of a win, mean score
`r` and its standard error.

A seat's place is a Markov chain over the rounds; its differential value
`g` (mean over places 0) solves

    g(j) = r(j) + x·g(j) + Σ_k w(k)·g(j − k)

with `x` the chance nobody wins, solved by value iteration.  "Win pays" is
`g(0)`, what a win adds beyond the round; "loss pays" is the mean of
`g(j − k)` over the other seats' wins (`k ≠ j`) weighted by `w(k)`; "no
win pays" is `g(j)`, the place kept.

Both ran through `pueue` alone with `nice -n19`: task `probe-dealer`
(`dealer 400000 1807000000`, four `HeuristicBot`s, 3.5 minutes) and task
`probe-dealer-desktop` (`BOT=desktop dealer 20000 1807100000`, four of the
desktop's `ExpectBot`s, gate 14, a graph to 17, 21 minutes).

## Numbers

Four `HeuristicBot`s (400,000 rounds; nobody wins 3.18%).  Win pays
`g(0)` = +3.423; no win pays `g(j)`.

| place |   wins | 胡 a win |  score |    se |      g | loss pays |
| ----: | -----: | -------: | -----: | ----: | -----: | --------: |
|     0 | 0.3020 |    12.34 | +3.091 | 0.036 | +3.423 |    -1.218 |
|     1 | 0.2469 |    12.12 | +0.154 | 0.033 | +0.316 |    -0.960 |
|     2 | 0.2153 |    12.16 | -1.351 | 0.032 | -1.493 |    -1.104 |
|     3 | 0.2041 |    12.16 | -1.894 | 0.031 | -2.246 |    -1.281 |

Four desktop `ExpectBot`s (20,000 rounds; nobody wins 1.71%).  Win pays
`g(0)` = +3.587; no win pays `g(j)`.

| place |   wins | 胡 a win |  score |    se |      g | loss pays |
| ----: | -----: | -------: | -----: | ----: | -----: | --------: |
|     0 | 0.3108 |    12.13 | +3.261 | 0.160 | +3.587 |    -1.264 |
|     1 | 0.2498 |    11.93 | +0.103 | 0.148 | +0.271 |    -0.999 |
|     2 | 0.2152 |    11.98 | -1.508 | 0.141 | -1.668 |    -1.178 |
|     3 | 0.2071 |    12.03 | -1.856 | 0.140 | -2.189 |    -1.339 |

## What it means for the DP

Proposed, not done; nothing is declared.  The DP would pay a win `g(0)`
more, another seat's win `g(j − k)` more, and an exhausted round `g(j)` in
place of 0.

Then the A/B must score each deal plus `g` of the place it leaves, or the
change reads as a loss by construction, since `ab/` scores each deal
through a fresh `Game::settle` and does not see the next deal.  Changing
the A/B's score is an open decision.

## Reproduce

```sh
git apply research/dealer.patch
cargo run --release --example dealer -- 400000 1807000000
BOT=desktop cargo run --release --example dealer -- 20000 1807100000
```
