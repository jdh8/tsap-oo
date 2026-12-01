# Does flattening turn order show in the DP's values?

Measured 2026-12-02. The question: the DP (`ExpectBot`'s exact dynamic
program, `doc/expectation.md`, "Known approximations", "Turn order is
flattened") averages over whose card comes next. Does that flattening
show in its predictions, enough to put "whose draw is next" into the
sweep (4× the sweep's cost)?

## Answer

- **No period-4 swing shows.** For hands not yet waiting, detrended
  over-prediction by `d mod 4` stays within ±0.001 at SE 0.0018; waiting
  hands stay flat too.
- **Only hands not yet waiting could show it.** In `src/round.rs`, a win
  takes any seat's card (`Round::resolve`), so a waiting hand does not
  care whose draw is next. Before the hand waits, eats come only from the
  seat's own draw and its 上家's discards, and claiming another seat's
  card passes the next draw to the 下家, so the seat loses its place in
  line; the DP charges a claim nothing for that.
- **The gap is level, not phase.** Both groups are over-predicted
  throughout (all decisions: predicted 0.3137, won 0.2942). That is the
  known level offset of the "measured" outlook, not a turn-order effect.
- **Closed: the approximation stays.** A sweep with whose-draw-is-next is
  not worth designing at 4× the cost.

## Method

After a discard, the drawers run 下家, 對家, 上家, self. If flattening
turn order mattered, the over-prediction of the chance to win for hands
not yet waiting would swing with period 4 in draws left after the
discard, while waiting hands would stay flat.

The probe is `calibrate` in `examples/outlook.rs`, extended to also bin
the first outlook's ("measured") predictions by draws left after the
discard (0 to 25, 25 meaning 25 or more), keeping waiting hands apart
from the rest ("waiting" means some live card would win the hand left
after the discard). It is kept as `research/turn-order.patch` against
`88f09fa` (not merged).

The run was pueue task `probe-turn` (`cargo run --release --example
outlook -- 0 1807300000 100000`): four `HeuristicBot`s, 100,000 rounds,
seed 1807300001, discards leaving 10 cards or fewer, 84 seconds, 230,694
decisions.

For each draws-left bin `d` from 4 to 23, take `gap = predicted − won`,
detrend with a centred 2×4 moving average (which removes any period-4
component from the trend exactly), take the residual, and average
residuals by `d mod 4`, weighted by `1/se²`, where `se` is the binomial
SE of the won share. The SEs treat decisions as independent though
several come from one round, so they are if anything too small, which
makes a flat result firmer.

## Reading

Mean detrended residual of `gap` by `d mod 4` (`d` from 4 to 23):

| d mod 4 |      not waiting |          waiting |
| ------: | ---------------: | ---------------: |
|       0 | +0.0004 ± 0.0017 | −0.0025 ± 0.0029 |
|       1 | +0.0008 ± 0.0018 | −0.0009 ± 0.0029 |
|       2 | −0.0005 ± 0.0018 | +0.0007 ± 0.0030 |
|       3 | −0.0004 ± 0.0018 | +0.0020 ± 0.0030 |

No bin of either group stands out; the largest single-bin `|z|` among
not-waiting hands is 2.1 (`d = 18`) out of 20 bins.

What shows is the level, not the phase. Not-waiting hands are
over-predicted throughout, by 0.012 to 0.026 in the won share (e.g.
`d = 10`: predicted 0.0896, won 0.0632; `d = 20`: 0.1947 vs 0.1787).
Waiting hands are over-predicted by 0.001 to 0.05, shrinking as draws
left grow. That over-prediction is the known level offset of the
"measured" outlook (all decisions: predicted 0.3137, won 0.2942), not
something turn order explains.

The flattened turn order does not show in the values, so a sweep with
whose-draw-is-next is not worth designing; the approximation stays.

## Reproducing

```sh
git apply research/turn-order.patch
cargo run --release --example outlook -- 0 1807300000 100000
```
