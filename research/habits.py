#!/usr/bin/env python3
"""Tables from `examples/habits.rs`: python3 research/habits.py habits.csv

Each row is a spot where the book gives a rule `HeuristicBot` was tuned by;
`played` is what the seat's bot did and `heuristic` what `HeuristicBot` would
have done in its place.
"""
import csv
import sys
from collections import Counter, defaultdict

rows = defaultdict(list)
for r in csv.DictReader(open(sys.argv[1])):
    rows[r["kind"]].append(r)


def shares(title, groups, acts):
    print(f"\n{title}\n\n| | Spots | " + " | ".join(f"{a} played | {a} heuristic" for a in acts) + " |")
    print("|---|---:|" + "---:|---:|" * len(acts))
    for name, group in groups:
        n = len(group)
        played, heuristic = Counter(r["played"] for r in group), Counter(r["heuristic"] for r in group)
        cells = [f"{100 * c[a] / n:.1f}%" for a in acts for c in (played, heuristic)]
        print(f"| {name} | {n} | " + " | ".join(cells) + " |")


eat = rows["eat"]
shares("Offers with an eat, by whether one is a swap (an eat into a meld already held)",
       [("a swap on offer", [r for r in eat if r["spot"] == "1"]),
        ("a swap on the seat before's card", [r for r in eat if r["spot"] == "1" and r["more"] == "0"]),
        ("a swap on the seat's own draw", [r for r in eat if r["spot"] == "1" and r["more"] == "1"]),
        ("no swap", [r for r in eat if r["spot"] == "0"])],
       ["swap", "eat", "pair", "pong", "pass"])

wait = rows["wait"]
print("\nDiscards where some discard leaves the hand waiting\n")
print("| | Spots | Left waiting | Waits on the most |\n|---|---:|---:|---:|")
for who in ("played", "heuristic"):
    left = sum(int(r[who]) > 0 for r in wait)
    most = sum(r[who] == r["spot"] for r in wait)
    print(f"| {who} | {len(wait)} | {100 * left / len(wait):.1f}% | {100 * most / len(wait):.1f}% |")

lone = rows["lone"]
families = sorted({r["spot"] for r in lone}, key=lambda s: (s.count("+"), s))
shares("Discards with lone cards of two families or more, by the families held",
       [(f, [r for r in lone if r["spot"] == f]) for f in families], ["兵卒", "士象", "車馬炮", "kept"])

print("\nThe lone cards held at those discards, by family\n\n| | 兵卒 | 士象 | 車馬炮 |\n|---|---:|---:|---:|")
for f in families:
    group, names = [r for r in lone if r["spot"] == f], f.split("+")
    held = [dict(zip(names, map(int, r["more"].split("+")))) for r in group]
    cells = [f"{100 * sum(h.get(a, 0) / sum(h.values()) for h in held) / len(held):.1f}%" for a in ("兵卒", "士象", "車馬炮")]
    print(f"| {f} | " + " | ".join(cells) + " |")
