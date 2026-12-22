# 兵兵卒 at the waiting discard: which soldier to throw?

Measured 2026-12-21.  The question: a hand whose only soldiers are two of
one colour and one of another must discard, and either throw leaves it
waiting.  Throwing the odd soldier leaves every card in a meld: it wins at
h + 1 胡 at the least and usually waits on more cards.  Throwing one of the
pair waits on the other two colours, at h + 3 胡.  At what ratio of unseen
cards waited on, odd throw over pair throw, do the two break even?  The
table is four players at 10 胡 with a 底 of 1 and 點花.

## Answer

- **At h = 9 the odd throw needs about three times the cards.**  It wins at
  exactly 10 胡 there.  Break-even is 3.08, 95% CI 2.79 to 3.43.  At 2 to 3
  times the cards the pair throw is still better by 0.746 ± 0.160 points.
- **From h = 10 up the line is lower and loosely placed**, between 1.31 and
  1.92, with wide intervals.
- **At three times the cards or more the odd throw is better at every h**,
  by 0.757 to 3.839 points.
- **The arithmetic written down before the run is wrong at h = 9** (1.74)
  and not refuted above it, though at h = 11 it sits on the interval's
  lower edge.

## Method

`examples/soldiers.rs` finds the spots, reshuffles the pile at each with
every hand as it truly is (`View::peek`), plays both throws out on each
reshuffle and pays the seat as `Game::settle` does.  Declared before the
data: 600,000 rounds, seed 1797717061, 32 reshuffles a spot, four desktop
`ExpectBot`s (the DP from 15 concealed cards, a graph two claims deep to
17).  It ran as pueue task `soldiers`, 9 h 57 min, from a frozen copy of
`accdd51` with the example of `855c2a9`.

```sh
cargo run --release --features peek --example soldiers -- 600000 1797717061 32 > soldiers.csv
python3 research/soldiers.py soldiers.csv
```

Of 6,775 spots the tables keep the 5,719 plain ones, from 5,693 rounds: the
odd throw's cheapest win is at h + 1, and every card the pair throw waits on
wins at h + 3.  "Diff" is the points of throwing the odd soldier less those
of throwing one of the pair.

The arithmetic line is 1 + 2 / (h − 8 + f + ℓ), with f ≈ 0.6 for the 點花
and ℓ ≈ 1.1 for what not winning costs.  It takes the chance to win as
proportional to the cards waited on.

## Numbers

Break-even is where a least-squares line of the diff on the log of the
ratio crosses 0.  Its interval is a bootstrap by round, 4,000 resamples,
worked out after the run and not part of `soldiers.py`.

|   h | spots | slope | break-even |       95% CI | arithmetic |
| --: | ----: | ----: | ---------: | -----------: | ---------: |
|   9 | 1,369 | +2.21 |       3.08 | 2.79 to 3.43 |       1.74 |
|  10 | 1,684 | +1.34 |       1.79 | 1.24 to 2.18 |       1.54 |
|  11 |   890 | +2.20 |       1.92 | 1.43 to 2.29 |       1.43 |
|  12 |   897 | +3.36 |       1.63 | 1.19 to 1.93 |       1.35 |
| 13+ |   879 | +3.46 |       1.31 | 0.75 to 1.65 |       1.30 |

By ratio.  "Bot odd" is how often the bot threw the odd soldier.  The bins
below 1.0 hold 8 spots in all and are left out.

|   h |      ratio | spots | bot odd |   diff |    SE |           95% CI |
| --: | ---------: | ----: | ------: | -----: | ----: | ---------------: |
|   9 | 1.0 to 1.5 |    32 |      0% | -0.352 | 0.623 | -1.572 to +0.869 |
|   9 | 1.5 to 2.0 |   259 |      0% | -1.355 | 0.265 | -1.874 to -0.837 |
|   9 | 2.0 to 3.0 |   667 |      0% | -0.746 | 0.160 | -1.060 to -0.432 |
|   9 | 3.0 and up |   410 |     24% | +0.757 | 0.188 | +0.389 to +1.125 |
|  10 | 1.0 to 1.5 |    75 |      0% | -0.835 | 0.585 | -1.981 to +0.312 |
|  10 | 1.5 to 2.0 |   315 |      0% | -0.006 | 0.290 | -0.574 to +0.562 |
|  10 | 2.0 to 3.0 |   833 |      3% | +0.283 | 0.176 | -0.062 to +0.628 |
|  10 | 3.0 and up |   459 |     70% | +1.304 | 0.218 | +0.877 to +1.732 |
|  11 | 1.0 to 1.5 |    46 |      0% | -1.404 | 0.871 | -3.112 to +0.304 |
|  11 | 1.5 to 2.0 |   219 |      0% | +0.034 | 0.418 | -0.785 to +0.852 |
|  11 | 2.0 to 3.0 |   406 |     14% | +0.134 | 0.290 | -0.433 to +0.702 |
|  11 | 3.0 and up |   217 |     89% | +2.027 | 0.363 | +1.315 to +2.738 |
|  12 | 1.0 to 1.5 |    40 |      0% | -2.512 | 1.125 | -4.717 to -0.306 |
|  12 | 1.5 to 2.0 |   208 |      0% | +0.508 | 0.481 | -0.435 to +1.451 |
|  12 | 2.0 to 3.0 |   446 |     26% | +1.139 | 0.360 | +0.433 to +1.845 |
|  12 | 3.0 and up |   202 |     98% | +3.192 | 0.450 | +2.310 to +4.074 |
| 13+ | 1.0 to 1.5 |    80 |      0% | -0.410 | 1.187 | -2.736 to +1.917 |
| 13+ | 1.5 to 2.0 |   258 |      4% | +0.875 | 0.544 | -0.191 to +1.940 |
| 13+ | 2.0 to 3.0 |   386 |     55% | +1.844 | 0.465 | +0.932 to +2.756 |
| 13+ | 3.0 and up |   153 |    100% | +3.839 | 0.673 | +2.520 to +5.158 |

The chance to win grows more slowly than the cards waited on.  In the bins
at 3 and up the odd throw waits on 3.9 to 4.4 times the cards and wins 1.67
to 1.85 times as often.

The bot threw the odd soldier at 1,378 of the plain spots, where that was
better by 2.375 ± 0.178 points, and one of the pair at 4,341, where the
diff was +0.010 ± 0.090.  This split was not declared.  It shows no loss
from the bot's choice on average, and does not show that there is none.  No
bot knows 點花, and no bot's play changes from this run.

## Limits

- One table: four players, 10 胡, a 底 of 1, 點花.  The default settlement
  is read below, with the same bots.
- The opponents are `ExpectBot`s, and the spots are those they reach.
- A straight line on the log of the ratio is a summary, not a model.
- h = 13+ pools everything from 13 up.

## Declared: the default settlement

Declared 2026-12-21, before any of its data, and asked for by the
maintainer.  The same example with a last argument of 0, so no 底 and no
點花: a win pays its whole 胡 and a 相公 pays every seat 10.

```sh
cargo run --release --features peek --example soldiers -- 600000 1797840000 32 0 > soldiers.csv
```

- The bots are those of the run above (gate 15, a graph to 17), not the
  budgeted one the desktop seats at this table now, so the two runs differ
  only in the settlement.  Four players, 10 胡, a fresh seed, 1797840000.
- The verdict is by bin of h and ratio, as `soldiers.py` prints them: the
  throw whose side of 0 the 95% CI lies on is better there, and a CI that
  straddles 0 is insufficient data.  Break-even and its bootstrap by round
  (4,000 resamples) are reported where the line crosses 0 inside the
  ratios seen.
- The arithmetic, with the same chance of losing: 1 + 2 / (h + 1 + ℓ) with
  ℓ ≈ 3.7, so 1.15 at h = 9 falling to 1.11 at 13.  A win at 12 胡 pays
  only 1.2 times one at 10 here, not 3 times.  Expected: the odd throw is
  better from a ratio of 1.5 at every h.

## Read: the default settlement

Under the default settlement (no 底, no 點花), a win pays its whole 胡 and a 相公 pays every seat 10. Pueue task `soldiers-plain` ran 10 h 46 min, frozen from the commit "Declare the soldiers rerun at the default settlement": 600,000 rounds, seed 1797840000, 32 reshuffles a spot, same bots as before. It produced 8,507 spots, of which 6,269 are plain spots from 6,248 rounds.

Declared expectation: the odd throw is better from ratio 1.5 at every h, with arithmetic break-even falling from 1.15 at h = 9 to 1.11 at 13. From ratio 2 the odd throw is better at every h. From 1.5 to 2 it is better at h = 9, 10, and 12; at 11 and 13+ that bin is insufficient data. From 1.0 to 1.5 every h is insufficient data. The expectation holds from 2, and from 1.5 at three h of five. Bins below 1.0 hold 5 spots in all and are left out.

| h | ratio | spots | bot odd | diff | SE | 95% CI |
| :--- | :--- | ---: | ---: | ---: | ---: | :--- |
| 9 | 1.0 to 1.5 | 120 | 2% | +0.871 | 1.408 | -1.889 to +3.632 |
| 9 | 1.5 to 2.0 | 643 | 47% | +3.201 | 0.578 | +2.068 to +4.335 |
| 9 | 2.0 to 3.0 | 1,342 | 96% | +6.074 | 0.395 | +5.300 to +6.849 |
| 9 | 3.0 and up | 691 | 100% | +9.259 | 0.522 | +8.235 to +10.283 |
| 10 | 1.0 to 1.5 | 89 | 2% | +2.564 | 1.742 | -0.851 to +5.978 |
| 10 | 1.5 to 2.0 | 341 | 59% | +4.594 | 0.886 | +2.858 to +6.331 |
| 10 | 2.0 to 3.0 | 962 | 98% | +7.331 | 0.492 | +6.366 to +8.296 |
| 10 | 3.0 and up | 551 | 100% | +10.602 | 0.626 | +9.375 to +11.830 |
| 11 | 1.0 to 1.5 | 30 | 3% | +0.678 | 2.530 | -4.280 to +5.636 |
| 11 | 1.5 to 2.0 | 102 | 57% | +3.703 | 2.011 | -0.239 to +7.646 |
| 11 | 2.0 to 3.0 | 325 | 97% | +5.717 | 0.910 | +3.933 to +7.501 |
| 11 | 3.0 and up | 185 | 100% | +11.138 | 1.024 | +9.130 to +13.146 |
| 12 | 1.0 to 1.5 | 20 | 0% | +4.431 | 4.919 | -5.209 to +14.072 |
| 12 | 1.5 to 2.0 | 106 | 47% | +5.420 | 1.734 | +2.021 to +8.819 |
| 12 | 2.0 to 3.0 | 257 | 97% | +6.768 | 1.141 | +4.532 to +9.004 |
| 12 | 3.0 and up | 138 | 100% | +10.333 | 1.454 | +7.484 to +13.182 |
| 13+ | 1.0 to 1.5 | 30 | 0% | +0.959 | 4.003 | -6.887 to +8.806 |
| 13+ | 1.5 to 2.0 | 92 | 48% | +2.425 | 1.833 | -1.168 to +6.017 |
| 13+ | 2.0 to 3.0 | 167 | 96% | +8.222 | 1.548 | +5.189 to +11.255 |
| 13+ | 3.0 and up | 73 | 100% | +11.639 | 1.994 | +7.731 to +15.547 |

The diffs are several times those under the 底: a 相公 costs 10 a seat here, so not winning costs far more than the 2 胡 the pair throw adds. Break-even below (worked out after the run and not in `soldiers.py`) is where the least-squares line of diff on log ratio crosses 0, bootstrapped by round with 4,000 resamples.

| h | spots | slope | break-even | 95% CI | arithmetic |
| :--- | ---: | ---: | ---: | :--- | ---: |
| 9 | 2,798 | +5.94 | 0.89 | 0.66 to 1.09 | 1.15 |
| 10 | 1,944 | +6.38 | 0.78 | 0.52 to 1.02 | 1.14 |
| 11 | 643 | +7.10 | 0.98 | 0.47 to 1.37 | 1.13 |
| 12 | 521 | +4.51 | — | — | 1.12 |
| 13+ | 363 | +8.64 | 1.01 | 0.30 to 1.46 | 1.11 |

At h = 12 the line crosses at 0.50, below the least ratio seen (1.12), so it is not reported, as declared. Break-even sits near 1: the arithmetic is too cautious at h = 9 and 10, where the CI lies below it; at 11 and 13+ it is not refuted.

Undeclared split: the bot threw the odd soldier at 5,262 plain spots (diff +7.509 ± 0.213) and one of the pair at 1,007 (diff +2.536 ± 0.518). Where it threw the pair, the odd throw was better on average. Not declared, so this is a lead, not a verdict; no bot's play changes from this run. Under a 底 the answer was about three times the cards at exactly 10 胡; under the default settlement it is about even, and the odd throw is safe to prefer from twice the cards.
