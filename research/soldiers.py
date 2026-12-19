#!/usr/bin/env python3
"""Tables from `examples/soldiers.rs`: python3 research/soldiers.py soldiers.csv

Only the plain spots: the odd throw's cheapest win is at h + 1 (a fourth
card to a triplet or a fourth colour may win at more) and every card the
pair throw waits on wins at h + 3.  `diff` is the points of
throwing the odd soldier less those of throwing one of the pair, a spot one
observation.  By h and by the ratio of the unseen cards waited on, odd over
pair: the spots, how often the bot threw the odd soldier, the mean
difference, its standard error and 95% CI.  Then by h the ratio where a
least-squares line of the difference on the log of the ratio crosses 0.
"""
import csv
import math
import sys
from collections import defaultdict

BINS = [1.0, 1.5, 2.0, 3.0, math.inf]


def stats(xs):
    n = len(xs)
    mean = sum(xs) / n
    se = math.sqrt(sum((x - mean) ** 2 for x in xs) / (n - 1) / n) if n > 1 else math.nan
    return n, mean, se


cells, lines, odd = defaultdict(list), defaultdict(list), defaultdict(int)
for row in csv.DictReader(open(sys.argv[1])):
    h = int(row["h"])
    if not int(row["odd_least"]) == h + 1 == int(row["pair_least"]) - 2 == int(row["pair_most"]) - 2:
        continue
    h = min(h, 13)
    ratio = int(row["odd_live"]) / int(row["pair_live"])
    key = (h, next(i for i, top in enumerate(BINS) if ratio < top))
    cells[key].append(float(row["diff"]))
    odd[key] += row["played"] == "odd"
    lines[h].append((math.log(ratio), float(row["diff"])))

print("h\tratio\tspots\tbot odd\tdiff\tSE\t95% CI")
for (h, i), xs in sorted(cells.items()):
    n, mean, se = stats(xs)
    low = 0 if i == 0 else BINS[i - 1]
    print(
        f"{h}{'+' if h == 13 else ''}\t{low}-{BINS[i]}\t{n}\t{odd[h, i] / n:.0%}\t"
        f"{mean:+.3f}\t{se:.3f}\t{mean - 1.96 * se:+.3f} to {mean + 1.96 * se:+.3f}"
    )
print("\nh\tspots\tslope\tratio at 0")
for h, points in sorted(lines.items()):
    n = len(points)
    mx, my = sum(x for x, _ in points) / n, sum(y for _, y in points) / n
    sxx = sum((x - mx) ** 2 for x, _ in points)
    if n < 3 or sxx == 0:
        continue
    slope = sum((x - mx) * (y - my) for x, y in points) / sxx
    cross = math.exp(mx - my / slope) if slope else math.nan
    print(f"{h}{'+' if h == 13 else ''}\t{n}\t{slope:+.3f}\t{cross:.2f}")
