# The pair limit counted at the table, against the ceiling

Measured 2026-12-16. The question: `../tsap-oo-book/src/material/pairs.md`
teaches a three-step count of how many pairs a hand can carry: (1) count
lone 將帥 and four-card melds; (2) add up what rich melds have over 1 胡 per
three cards; (3) compare with the 3 胡 that 10 胡 needs over 7, adding three
pairs for each full 2 胡 over and taking off three (or six) when short. How
often does it say the same as the exact 胡 ceiling (`doc/hu-ceiling.md`),
and when does the desktop bot choose to overspend by one pair? Run with
`examples/overspend.rs` and `research/overspend.py` at commit `1293d53` (a
frozen copy). No bot's play changes; this is a description, not an A/B.

## Answer

- **The hopeful count matches the ceiling.** Counting partials completed by a
  live card agrees on 95.8% across `A`/`B`/`C`, and 97.8% (49,613 of 50,705)
  on `C` vs not; strict whole-meld counting agrees on 54.7% (63.5%).
- **Hopeful errors sit mostly in `B`.** Of 2,142 errors, 955 count `B` as `A`
  and 706 count `B` as `C`. Error rate rises with exposed pairs (3.8% to
  11.1%), loose cards left (3.5% to 11.2%), and fewer cards in hand.
- **The bot overspends on losing, loose hands.** Eat rates are 0.2% in `A`,
  19.7% in `B1`, 35.5% in `B2`, and 49.9% in `C`. In `B`, eating tracks the
  value of not eating (31.1% / 42.3% below −8 pts vs 4.4% / 6.3% at 0+) and
  loose cards left, not draws left or unseen 將帥.

## Setup

20,000 rounds (declared before the data), seed base `2101500000`, with
`BOT=desktop` (four desktop `ExpectBot`s), one seat recorded: 50,705
decisions where a pair could be eaten and 11,996 waiting hands. Run in 22
minutes as `pueue` task `pair-count-run`:

```sh
BOT=desktop cargo run --release --example overspend -- 20000 2101500000 \
  > pairs.csv 2> waiting.csv ; \
  python3 research/overspend.py pairs.csv waiting.csv
```

Groups by exact ceiling after the eat at 10 胡: `A` is short even with one
more 將帥 from outside; `B` reaches 10 胡 only with one more 將帥 (overspent
by one), split into `B1` (reached 10 胡 without before the eat) and `B2`
(already short before); `C` is within the limit. For the count, pairs exposed
after the eat minus the limit give `A` (2 or more), `B` (1), or `C` (0 or
less). Strict counts only whole melds as rich; hopeful also counts a partial
that a live card completes into a rich meld.

## Count against the ceiling

| Ceiling | Strict A | Strict B | Strict C | Agree | Hopeful A | Hopeful B | Hopeful C | Agree |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| A | 5,638 | 43 | 5 | 99.2% | 5,583 | 95 | 8 | 98.2% |
| B | 4,426 | 954 | 240 | 17.0% | 955 | 3,959 | 706 | 70.4% |
| C | 12,602 | 5,672 | 21,125 | 53.6% | 167 | 211 | 39,021 | 99.0% |

Overall agreement is 54.7% for strict and 95.8% for hopeful. On the question
a player asks, whether the eat is within the limit (`C`) or not, hopeful
agrees on 97.8% (49,613 of 50,705) and strict on 63.5%. Hopeful says no to
378 eats the ceiling allows and yes to 714 it does not. The 2,142 hopeful
errors fall mostly in `B`, between one short and the neighbours: 955 counted
`A` where the ceiling says `B` (too strict by a step), 706 `C` where `B`
(too generous), 211 `B` where `C`, 167 `A` where `C`, 95 `B` where `A`, and
8 `C` where `A`.

Hopeful error rate rises with pairs already exposed — 0: 3.8% (33,177
decisions), 1: 4.3% (13,834), 2: 7.3% (3,230), 3: 11.1% (441) — and with
loose cards left after the eat: 0: 3.5%, 1: 3.7%, 2: 4.4%, 3: 5.6%, 4: 6.9%,
5 or more: 11.2%. Agreement by cards in hand before the eat: 3 or more 81.1%
(90), 6 or more 89.6% (1,050), 9 or more 93.5% (4,503), 12 or more 95.3%
(10,179), 15 or more 95.9% (15,060), 18 or more 96.8% (19,823). Part of the
reason is by the count's own design: it does not check that the melds fit in
21 cards, as the book says.

## When the bot overspends

| Group | Decisions | Eaten | Eat rate | Eat − best alt (pts) | Won (eat) | Won (no eat) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| A | 5,686 | 11 | 0.2% | −1.95 | 0% ± 0 | 5% ± 0 |
| B1 | 4,139 | 814 | 19.7% | −2.83 | 6% ± 1 | 15% ± 1 |
| B2 | 1,481 | 526 | 35.5% | −0.63 | 4% ± 1 | 8% ± 1 |
| C | 39,399 | 19,679 | 49.9% | −0.08 | 25% ± 0 | 28% ± 0 |

Over the eats it took, the bot's own estimate favours eating by 0.90 points
in `B1` and 1.22 in `B2`; over those it left, it favours not eating by 3.74
and 1.66. Eat rate in `B` by loose cards left after the eat, and by the value
the bot gives to not eating (value grouping chosen after the data):

| Loose cards left | B1 eat rate | B2 eat rate |
| --- | ---: | ---: |
| 0 | 10% (112/1,147) | 20% (56/287) |
| 1 | 22% (315/1,447) | 33% (168/511) |
| 2 | 25% (245/981) | 41% (151/371) |
| 3 | 25% (109/430) | 50% (111/221) |
| 4 or more | 25% (33/134) | 44% (40/91) |

| Value of not eating (pts) | B1 eat rate | B2 eat rate |
| --- | ---: | ---: |
| below −8 | 31.1% (610/1,961) | 42.3% (445/1,052) |
| −8 to −4 | 13.2% (153/1,156) | 23.9% (66/276) |
| −4 to 0 | 5.6% (28/503) | 12.2% (11/90) |
| 0 or more | 4.4% (23/519) | 6.3% (4/63) |

So it overspends mainly with hands it already expects to lose, and with loose
cards to get rid of. Draws left hardly matter: over `B`, eats are 24% with 15
draws or more (1,125 of 4,646), 22% with 8 to 14 (171 of 790), and 24% with 0
to 7 (44 of 184). Nor do 將帥 not yet seen: 12 or more 25% (963 of 3,832), 8
to 11 21% (360 of 1,719), and 7 or fewer 25% (17 of 69).

## Caveats

- Win rates after eating and after not eating are of different hands, since
  the bot chooses, so they do not say that an overspend loses. The bot eats
  its worst hands; nothing here is a paired comparison.
- Standard errors are by decision, though decisions of one round are related.
- Only one table: four players at 10 胡 with no 底.
- Seeds 2101500000 to 2101519999 sit inside `plan-ceiling-discard-early-run`'s
  2101200000 to 2101699999; neither was tuned on the other.
- Agreement with the ceiling says the count is right about what a hand can
  reach, not that following it wins more. The next step, if wanted, is an A/B
  of `HeuristicBot` refusing pair eats by the count instead of the ceiling.
