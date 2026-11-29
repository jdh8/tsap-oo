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

partial = rows["partial"]
kinds = ["兵卒", "將士象", "車馬炮", "士象"]


def more(r):
    return [int(n) for n in r["more"].split("+")]


shares("Discards from a hand with a 搭子, by whether it holds a lone card",
       [("a lone card held", [r for r in partial if more(r)[0] > 0]),
        ("no lone card", [r for r in partial if more(r)[0] == 0])],
       ["lone"] + kinds + ["beside", "kept"])

tight = [r for r in partial if "+" in r["spot"] and more(r)[0] == 0]
held = sorted({r["spot"] for r in tight}, key=lambda s: (s.count("+"), s))
shares("Discards with 搭子 of two kinds or more and no lone card, by the kinds held",
       [(s, [r for r in tight if r["spot"] == s]) for s in held], kinds + ["beside", "kept"])

print("\nDiscards that break a 搭子 of a kind held with more and with fewer unseen cards to wait on\n")
print("| | Kind | Spots | The fewest | The most |\n|---|---|---:|---:|---:|")
for who, at in (("played", 1), ("heuristic", 4)):
    for kind in kinds:
        spans = [more(r)[at:at + 3] for r in partial if r[who] == kind]
        spans = [s for s in spans if s[1] < s[2]]
        if spans:
            fewest, most = (sum(s[0] == s[i] for s in spans) for i in (1, 2))
            print(f"| {who} | {kind} | {len(spans)} | {100 * fewest / len(spans):.1f}% | {100 * most / len(spans):.1f}% |")
