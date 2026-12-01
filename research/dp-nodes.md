# The node count of single-player dynamic programming

Measured 2026-11-18.  The question: in the dynamic programming of route 3 of
`doc/stronger-bot.md`, a state is (concealed cards, exposed 胡), an edge is
"claim a card not yet seen, then discard one", and hands whose ceiling
cannot reach the threshold are pruned.  It estimated that a hand of 20 cards
has 10³ to 10⁴ reachable sub-hands and 10⁶ to 10⁷ table lookups, on the
order of milliseconds.  What does the count come to?  No change to play; the
base is `67d849a`.

## Answer

- **The estimate was two to three orders of magnitude too low.**  A freshly
  dealt hand of 20 cards averages 7.0 × 10⁵ nodes and 5.8 × 10⁷ edges, and
  takes 22 seconds to count once; the largest hand has 1.2 × 10⁶ nodes and
  1.2 × 10⁸ edges.  Neither the web page's hint nor an A/B of 800,000 deals
  can afford it.
- **Pruning only the nodes that "do not reach the threshold at
  `generals = 0` either" leaves 80% of them.**  Pruning does not save it.
- **Only hands of 12 cards or fewer are on the order of milliseconds**: 12
  cards average 2.0 × 10³ nodes, 5.8 × 10⁴ edges and 41 ms; 11 cards
  1.1 × 10³, 2.8 × 10⁴ and 20 ms; 10 cards 6 × 10², 1.5 × 10⁴ and 11 ms.
  That is the same stretch as the gate of route 6 (search only at 10
  concealed cards or fewer).
- So batch 4 of `doc/hu-ceiling.md` is not taken over by dynamic
  programming; its four candidates each get their own A/B.  A gated DP is
  another route, at a cost close to that of the gated Monte Carlo.

## Method

`examples/nodes.rs`.  Four `HeuristicBot`s in self-play; after every
decision of every seat, once the hand has settled (it has discarded or
passed), breadth first from that hand:

- A node is (concealed cards, exposed 胡).  The same concealed cards can be
  reached through different melds, for example ponging 士士 and then
  discarding 相, against eating 士相 into 將士相 and then discarding 士; the
  exposed 胡 differ, so the concealed cards alone are not the state.
- An edge: every card not yet seen (`live`, by the same computation as
  `HeuristicBot::start`, fixed at the root), every meld it can make in
  `locked_completions` (generals (將帥) are not eaten into pairs), and every
  card that can be discarded after.
- The nodes kept are those whose `ceiling(generals = 1)` reaches the
  threshold; those that reach it at `generals = 0` as well are counted apart
  ("certain").  Pruned nodes are remembered too and not computed again.
- Each decision point records the nodes, the certain nodes, the edges and
  the time; the edges counted are those that lead to a kept node, including
  one already seen.

The time is that of this census: two calls of `ceiling` for each new node
and one `HashMap` lookup for each edge, with none of the arithmetic of an
expectation.  The DP has to walk the same edges at least.

## Numbers

5 rounds, seed 1, hands of every size (`nodes 5 1`):

| Cards | Decision points | Nodes a point | Certain a point | Edges a point | Most nodes | Most edges | ms a point |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 20 | 17 | 699,775 | 556,517 | 57,846,262 | 1,225,317 | 118,096,407 | 21,814 |
| 19 | 1 | 132,504 | 109,910 | 9,401,181 | 132,504 | 9,401,181 | 3,796 |
| 18 | 8 | 140,355 | 100,918 | 8,459,740 | 322,182 | 21,238,151 | 3,846 |
| 17 | 20 | 65,139 | 51,392 | 3,891,157 | 251,516 | 18,409,176 | 1,605 |
| 16 | 4 | 19,498 | 14,678 | 821,270 | 29,308 | 1,388,991 | 430 |
| 15 | 5 | 16,503 | 11,746 | 643,687 | 33,076 | 1,309,333 | 353 |
| 14 | 14 | 8,040 | 5,730 | 300,434 | 20,502 | 825,158 | 168 |

200 rounds, seed 2, hands of 13 cards or fewer (`nodes 200 2 13`):

| Cards | Decision points | Nodes a point | Certain a point | Edges a point | Most nodes | Most edges | ms a point |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 13 | 225 | 5,405 | 3,921 | 205,698 | 29,606 | 1,654,648 | 114 |
| 12 | 297 | 1,957 | 1,352 | 57,890 | 9,231 | 414,569 | 41 |
| 11 | 340 | 1,061 | 710 | 27,859 | 4,722 | 176,690 | 20 |
| 10 | 143 | 607 | 409 | 14,690 | 4,295 | 158,800 | 11 |
| 9 | 153 | 193 | 128 | 3,244 | 953 | 24,843 | 3.2 |
| 8 | 114 | 130 | 87 | 2,126 | 892 | 23,395 | 2.0 |
| 7 | 55 | 63 | 41 | 812 | 221 | 3,966 | 0.9 |
| 6 | 40 | 16 | 10 | 126 | 61 | 726 | 0.2 |
| 5 | 25 | 18 | 12 | 152 | 72 | 887 | 0.2 |
| 4 or fewer | 14 | 3 | 1 | 9 | 9 | 31 | 0.0 |

## Discarding only loose cards

Measured 2026-11-18, base `2dcc17e`.  The question: a card in a meld is
hardly ever one to discard, and a card in a 搭子 seldom is; if a node tries
only the discards that leaves, how much smaller is the graph?  The fourth
argument of `nodes`:

- **1:** discard only the cards that at least one of `HeuristicBot`'s two
  layouts (a loose card costing 1 and 16) takes as loose; when there is
  none at all, try every card as before.
- **2:** of those, discard only the lone cards that make no 搭子 with
  another loose card; when there is no lone card, fall back to 1.
- **3:** see "A 搭子 counts only while the card it waits on is live" below.

Means per point, with the factor against no pruning in brackets
(`nodes 5 1 20 p` and `nodes 200 2 13 p`; the two runs at 20 cards ran at
the same time, so their times are a little high):

| Cards | Pruning | Nodes | Edges | ms |
| ---: | ---: | ---: | ---: | ---: |
| 20 | 0 | 699,775 | 57,846,262 | 21,814 |
| 20 | 1 | 104,580 (÷ 7) | 4,578,275 (÷ 13) | 5,176 |
| 20 | 2 | 33,697 (÷ 21) | 658,851 (÷ 88) | 1,241 |
| 17 | 0 | 65,139 | 3,891,157 | 1,605 |
| 17 | 2 | 6,205 | 111,895 | 176 |
| 16 | 2 | 2,857 | 38,048 | 73 |
| 14 | 2 | 1,396 | 19,112 | 32 |
| 13 | 0 | 5,405 | 205,698 | 114 |
| 13 | 1 | 1,913 (÷ 2.8) | 43,865 (÷ 4.7) | 50 |
| 13 | 2 | 1,227 (÷ 4.4) | 17,847 (÷ 12) | 28 |
| 10 | 0 | 608 | 14,690 | 10.8 |
| 10 | 1 | 316 (÷ 1.9) | 5,299 (÷ 2.8) | 6.4 |
| 10 | 2 | 229 (÷ 2.7) | 2,563 (÷ 5.7) | 4.4 |

- 20 cards still take 1.2 seconds, the same order as the gated Monte Carlo;
  pruning does not save the full hand.
- It pushes the gate up: 16 cards under pruning 2 (73 ms) are cheaper than
  13 cards unpruned (114 ms).
- This counts the size of the graph only.  How much too low the pruned
  discards make the values, and whether the choice at the root changes,
  waits for the core (`doc/expectation.md`, batch 1) to compare point by
  point on hands it can compute unpruned as well; the time includes two
  layouts for each edge, which the core has to pay too.

### Short nodes left unpruned

The fifth argument N: nodes of N concealed cards or fewer in the graph try
every discard as before, and only longer ones are pruned.  The reason is
that short hands are cheap, and the likeliest to hold a discard that should
not be pruned.  Pruning 2, `nodes 5 1 20 2 N`, nodes and ms per point (the
runs at N = 7 and 10 ran at the same time):

| Cards | N = 0 | N = 7 | N = 10 |
| ---: | ---: | ---: | ---: |
| 20 | 33,697 / 1,241 | 61,904 / 1,785 | 157,556 / 4,388 |
| 17 | 6,205 / 176 | 12,675 / 293 | 30,073 / 697 |
| 16 | 2,857 / 73 | 4,457 / 96 | 9,191 / 196 |
| 14 | 1,396 / 32 | 2,926 / 57 | 5,974 / 121 |
| 13 | 1,542 / 31 | 3,411 / 58 | 5,876 / 107 |

Most of the graph's nodes are short hands, so leaving the bottom unpruned
gives back most of what was saved: N = 7 costs twice as much and N = 10 four
times, and at 13 cards it is almost back to the unpruned 114 ms.

### A 搭子 counts only while the card it waits on is live

Pruning 3: as pruning 2, but two loose cards count as a 搭子 only while the
card that completes them into a meld is still in `live`; once the cards
waited on are all out, both are lone cards and may be discarded.  It
replaces "unpruned at so many cards or fewer": whether to prune depends on
whether the card is still there, not on how long the hand is.  Nodes and ms
per point (`nodes 5 1 20 3`, `nodes 200 2 13 3`):

| Cards | Pruning 2 | Pruning 3 |
| ---: | ---: | ---: |
| 20 | 33,697 / 1,241 | 34,717 / 1,321 |
| 17 | 6,205 / 176 | 6,318 / 181 |
| 13 | 1,227 / 28 | 1,260 / 30 |
| 10 | 229 / 4.4 | 229 / 4.5 |

Within 3% more: dead 搭子 are few, and letting them back in costs almost
nothing.

## The graph of one decision: batch 1

Measured 2026-11-18, base `7d3157a`.  Once the core of batch 1 of
`doc/expectation.md` (`Graph` in `src/expect.rs`) was written,
`examples/nodes.rs` switched to it: the numbers above are for "a hand after
its discard", these are for "one decision to discard", whose roots are the
hands left by discarding each card that can be discarded, sharing one graph.
The card counts are after the discard.  Once built, the graph is swept by
the actual pile, T = (pile − dead cards) × 1.3.  The four constants of the
table model are provisional (h 0.015, L −12, e 0.45, generals 0.25) and are
measured only in batch 2; they affect only the values under "how much
pruning changes" below, not the sizes or the times.  Since batch 2 `nodes`
uses the measured `Outlook::default()` (`research/outlook.md`); to reproduce
the values below use `c0aea83`.

The parameters of the two sections above (the "certain" column, the fifth
argument N) went away with the old census; to reproduce them use
`examples/nodes.rs` at `7d3157a`.  The edges now include those that lead to
the "can no longer win" node, so there are slightly more than above.

200 rounds, seed 2, 13 cards or fewer after the discard, no discards pruned
(`nodes 200 2 13 0`):

| Cards | Decisions | Roots | Nodes | Edges | Most nodes | Build ms | Sweep ms |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 13 | 174 | 9.1 | 8,333 | 392,882 | 54,828 | 121.5 | 10.7 |
| 12 | 227 | 8.1 | 3,198 | 131,171 | 16,972 | 48.2 | 3.7 |
| 11 | 253 | 7.5 | 1,669 | 56,964 | 8,211 | 22.3 | 1.6 |
| 10 | 115 | 6.9 | 1,052 | 33,218 | 7,863 | 13.0 | 0.9 |
| 9 | 128 | 5.9 | 315 | 7,053 | 1,721 | 3.7 | 0.2 |
| 8 | 100 | 5.6 | 238 | 5,083 | 1,593 | 2.5 | 0.1 |
| 7 or fewer | 121 | 4.1 | 59 | 926 | 399 | 0.6 | 0.0 |

- **The gate is passed.**  A decision at 10 cards takes 14 ms; the limit
  declared beforehand was 50.
- **The sweep is over ten times cheaper than the build**: the sweep is 6% to
  9% of the build.  "The multiplier for the chances left multiplies the
  sweep only" holds.
- A decision has 7 roots, yet the graph is only about twice the size of a
  single hand's (10 cards: 1,052 nodes against the census's 607): the roots
  share most of their sub-hands.

### How much pruning the discards changes the choice

On the same decisions, one graph is built for each of prunings 1 to 3 and
one more unpruned; each of the two graphs picks its root of highest value.
"Changed" is the decisions where the root picked under pruning is the worse
one by the unpruned values; "loss" is how many points it gives up by the
unpruned values, averaged over every decision; "bias" is the best root's
unpruned value less its pruned value (`nodes 200 2 13 p`):

| Cards | Pruning | Build + sweep ms | Changed | Loss a decision | Largest loss | Bias |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 13 | 0 | 132.3 | | | | |
| 13 | 1 | 104.0 | 2.3% | 0.008 | 1.03 | 0.042 |
| 13 | 2 | 54.4 | 5.2% | 0.022 | 1.03 | 0.096 |
| 13 | 3 | 57.3 | 4.0% | 0.019 | 1.03 | 0.093 |
| 12 | 0 | 51.8 | | | | |
| 12 | 2 | 21.1 | 8.4% | 0.022 | 0.90 | 0.107 |
| 10 | 0 | 13.9 | | | | |
| 10 | 1 | 12.1 | 0.9% | 0.003 | 0.35 | 0.036 |
| 10 | 2 | 7.1 | 4.3% | 0.023 | 1.44 | 0.054 |
| 10 | 3 | 7.4 | 4.3% | 0.023 | 1.44 | 0.054 |
| All | 1 | 30.2 | 3.2% | 0.010 | 1.03 | 0.048 |
| All | 2 | 16.5 | 5.5% | 0.020 | 1.44 | 0.074 |
| All | 3 | 17.3 | 5.3% | 0.019 | 1.44 | 0.073 |

- **The gate at 10 cards needs no pruning.**  Unpruned takes 14 ms and
  pruning 2 saves 7 ms, in exchange for 4% of decisions picked wrong and
  0.02 points a decision; the gated Monte Carlo wins only +0.070 a deal.
- Pruning is for opening a wider gate (application D): 13 cards under
  pruning 2 (54 ms) cost the same as 12 cards unpruned (52 ms).  The price
  then is about 0.02 points a decision, and only an A/B can say whether it
  is worth it.
- Pruning 3 picks wrong a little less often than pruning 2 only at 13 cards;
  otherwise they are the same.
- At 6 cards or fewer not one decision changes: there the prunings find
  almost nothing to prune.

### Groups that repeat

A group is one claim from a node: the card taken into a meld, then one
child for each discard tried after (`Build::group`).  Its children depend
only on what is left after the claim, the exposed 胡 and the discards
tried, so two groups that match on those three have the same children.
`Graph::sweep` takes each group's maximum over its children once a step,
for every group.

Measured 2026-12-01 (base `425cec5`) with the unmerged probe
`research/shared-groups.patch`, which counts the groups that differ while
`Graph` is built.  `Graph::sharing` returns groups, distinct groups and
the children (edges) of the distinct groups; "Edges" is the children of
all groups.  The graph is built as `ExpectBot` builds it (`Graph::with`,
one `Kept` carried from decision to decision) on `nodes 100 1807200000 20`
(100 rounds of `HeuristicBot` self-play, seed 1807200000, 1,444 decisions
with 20 cards or fewer after the discard, no discards pruned, swept by the
measured `Outlook::default()`).  Run alone as Pueue task `probe-groups`,
`nice -n19`: 17 minutes, peak memory footprint 9.7 GB (resident 7.1 GB).
Build ms includes the probe's own counting memo; sweep ms does not.  Per
decision, by cards after the discard:

| Cards | Decisions | Groups | Distinct | ratio | Edges | Their edges | ratio | Build ms | Sweep ms |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 20 | 100 | 17,215,099 | 3,386,927 | 5.08 | 116,809,512 | 22,951,986 | 5.09 | 2,534 | 4,073 |
| 19 | 20 | 8,274,170 | 1,513,634 | 5.47 | 52,970,383 | 9,716,283 | 5.45 | 1,168 | 1,610 |
| 18 | 107 | 3,595,396 | 716,034 | 5.02 | 22,014,760 | 4,407,197 | 5.00 | 440 | 709 |
| 17 | 268 | 1,838,214 | 363,035 | 5.06 | 10,572,035 | 2,099,577 | 5.04 | 207 | 350 |
| 16 | 74 | 879,358 | 169,611 | 5.18 | 4,726,369 | 921,884 | 5.13 | 97.3 | 138.6 |
| 15 | 126 | 361,302 | 74,817 | 4.83 | 1,836,173 | 382,941 | 4.79 | 36.0 | 55.2 |
| 14 | 190 | 202,799 | 42,071 | 4.82 | 955,220 | 200,398 | 4.77 | 19.7 | 28.4 |
| 13 | 79 | 73,723 | 15,095 | 4.88 | 309,402 | 64,405 | 4.80 | 7.3 | 8.3 |
| 12 | 115 | 32,636 | 7,251 | 4.50 | 126,649 | 28,673 | 4.42 | 3.4 | 3.4 |
| 11 | 124 | 17,713 | 4,075 | 4.35 | 64,265 | 15,119 | 4.25 | 1.7 | 1.8 |
| 10 | 62 | 7,375 | 1,733 | 4.25 | 23,318 | 5,589 | 4.17 | 0.7 | 0.6 |

- **Only about one group in five is new.**  At 14 to 20 cards, groups
  repeat 4.8 to 5.5 to 1, growing from about 4 at 10 cards.  Edges share
  in the same ratio.
- **The sweep now costs more than the build.**  It takes 58% to 63% of a
  decision's time from 14 cards up (at 20 cards 4.1 s against 2.5 s).  In
  batch 1 above the sweep was 6% to 9% of the build; "What a bot keeps"
  (the `Kept` carried across decisions) has since made the build several
  times cheaper.
- **The next speed-up is in the sweep, not the build.**  Give each group
  the index of its first copy in `Build::group`, store the children of
  distinct groups only, and take each distinct group's maximum once a step
  in `Graph::sweep`.  The values stay bit-identical (a maximum over the
  same children), so it owes zero deals that part in the A/B, not a win.
  If the sweep's time follows its edges, it falls to about a fifth, and a
  decision at 20 cards from 6.6 s to near 3.4 s; the children array
  shrinks by the same factor.  A prediction, not measured.

**The prediction was wrong: sharing repeated groups cut the sweep by about
36%, not to a fifth.**  In `bb73339`, `Graph` keeps each claim's group and
stores the children of distinct groups only; the sweep takes each group's
maximum once a step.  Play is unchanged (zero deals part in four runs, see
CHANGELOG).  On 2026-12-01, pueue task `dedup-nodes` ran the same
`nodes 100 1807200000 20` at `bb73339` alone under `nice -n19` in 11
minutes against the probe's 17.  Per decision (`425cec5` probe → `bb73339`):
20 cards, build 2,534 → 1,615 ms, sweep 4,073 → 2,625 ms; 17 cards, build
207 → 134, sweep 350 → 218; 14 cards, build 19.7 → 13.4, sweep 28.4 → 17.7.
Over all 1,444 decisions: build 274 → 175, sweep 438 → 278.  Peak memory
footprint 9.7 → 7.9 GB (resident 7.1 → 6.0 GB).  The probe's build included
its own counting memo, so part of the build's fall is the probe's cost gone;
the rest is the children a repeated group no longer looks up.  Sweep time
does not follow the edges alone: every node still runs through each of its
entries every step, and that loop, not the groups' maxima, is now most of
the sweep.  The sweep is still about 60% of a decision at 14 cards and up.

Reproduce:

```sh
git apply research/shared-groups.patch
cargo run --release --example nodes -- 100 1807200000 20
```

## Why the estimate was wrong

Route 3 pictured the "reachable sub-hands" as a few thousand, but each step
has about 28 kinds of card, one to three melds for each kind and a dozen or
more cards to discard after, to a depth of 7; the ceiling prunes only the
hands that cannot be made, and a freshly dealt hand can still make almost
anything.  The node count divides by about 5 to 8 for every three cards
fewer in hand, so 20 cards and 12 cards are three orders of magnitude apart.

## What is not counted

- `live` is fixed at the root, so the same card can be asked for more times
  than it has copies left; nor do a node's edges care whether the seat is in
  turn to eat.  Both make the numbers too large, but that is how the DP's
  state is defined, and counting them in would only make more states.
- The dimension of the chances left is not counted; it is a multiplier
  (about 60), not part of the nodes.
- The decision points include the repeats of one hand passing several
  times; for the DP `live` differs each time, so it has to compute again
  too.
