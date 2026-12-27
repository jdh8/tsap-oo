#!/usr/bin/env python3
"""Run the slots of doc/tog-experiments.md on a frozen export."""

import csv
import hashlib
import json
import math
import os
import platform
import random
import shutil
import subprocess
import sys
import time
from pathlib import Path
from statistics import fmean, stdev

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / "ab/target/release/tsap-oo-ab"
EVAL = ROOT / "target/release/examples/eval"
OUT = ROOT.parent / "results"
G = {"EXPECT": "new", "GATE_CARDS": 10}
FIXED = {
    "H": {},
    "G": G,
    "S": dict(G, SHALLOW=0, BUDGET=0),
    "V": {"EVAL_ONLY": 1},
    "E": {"EXPECT": "new", "GATE_CARDS": 0, "SHALLOW": 20, "DEEPER": 18, "BUDGET": 8000000},
    "W": {"EXPECT": "new", "GATE_CARDS": 0, "SHALLOW": 20, "DEEPER": 0, "BUDGET": 5000000},
}
GRID = {
    f"M{n}-{g}": {"SAMPLES": n, "GATE_CARDS": g}
    for g in (10, 15, 20)
    for n in (2, 4, 8, 16, 32, 64, 128)
}
# Frozen on slot 2, and the arm that costs what E does, fixed by cost alone.
M = {"M16-20": {"SAMPLES": 16, "GATE_CARDS": 20}, "M44-20": {"SAMPLES": 44, "GATE_CARDS": 20}}
# The most deals a slot may hold: the seed ledger.
SLOTS = {
    1: 400,
    2: 2000,
    3: 3000,
    4: 2000,
    5: 2000,
    6: 462576,
    7: 68968,
    8: 4000,
    9: 4000,
    10: 4008,
    11: 500,
    12: 12,
    13: 400,
    # 14 is burnt: its run was named "match", and match-time had saved match.json.
    15: 4000,
    # The follow-up family of 2026-12-23: its pilots, then its four contrasts.
    16: 2000,
    17: 2000,
    18: 2000,
    19: 2000,
    20: 10**7,
    21: 10**7,
    22: 10**7,
    23: 10**7,
    # The third family of 2026-12-25: its pilots, then its three contrasts.
    24: 2000,
    25: 2000,
    26: 2000,
    27: 10**7,
    28: 10**7,
    29: 10**7,
    # The fourth family of 2026-12-28: its pilots, then its three contrasts.
    30: 2000,
    31: 2000,
    32: 2000,
    33: 10**7,
    34: 10**7,
    35: 10**7,
    # The fifth family of 2026-12-28.  The history-aware Monte Carlo arm:
    # its timing at 16 samples, its timing at the matched samples, its
    # development deals, and the chosen arm against H on fresh deals.
    36: 400,
    37: 400,
    38: 20000,
    39: 40000,
    # E0 timed beside E.
    40: 3000,
    # Its pilots, then its four contrasts.
    41: 2000,
    42: 2000,
    43: 2000,
    44: 2000,
    45: 10**7,
    46: 10**7,
    47: 10**7,
    48: 10**7,
}
# The follow-up family: four contrasts under one Bonferroni rate of 0.05.
Z4 = 2.4977
EVEN = OUT / "even-16.bin"
E_CONTROL = {
    "BASELINE_EXPECT": "new",
    "BASELINE_GATE": 0,
    "BASELINE_SHALLOW": 20,
    "BASELINE_DEEPER": 18,
    "BASELINE_BUDGET": 8000000,
}
S_CONTROL = {"BASELINE_EXPECT": "new", "BASELINE_GATE": 10, "BASELINE_SHALLOW": 0, "BASELINE_BUDGET": 0}
# Each contrast: its pilot's slot, its own slot, the candidate and its control.
FOLLOW = {
    # F1, E minus M44-20: the matched cost.
    "f1": (16, 20, dict(FIXED["E"], BASELINE_GATE=20, BASELINE_SAMPLES=44, RESHUFFLE=0)),
    # F2, E minus H.
    "f2": (17, 21, dict(FIXED["E"], RESHUFFLE=8)),
    # F3, E minus S: what the budget and its floor add to one claim of search.
    "f3": (18, 22, dict(FIXED["E"], **S_CONTROL, RESHUFFLE=8)),
    # F4, E reading the table retrained under its own outlook, minus E.
    "f4": (19, 23, dict(FIXED["E"], EVAL=EVEN, **E_CONTROL, RESHUFFLE=8)),
}
# The third family: three contrasts under one Bonferroni rate of 0.05.
Z3 = 2.3940
# The table of F4, copied from the fifth export's results: its hash there.
EVEN_SHA256 = "7f8584ef0469fb8a83a9c04e7b214dd0d23f843bc587e0246472a9d563b74e4f"
THIRD = {
    # T1, E minus H among three G: another pool than the one the model was measured on.
    "t1": (24, 27, dict(FIXED["E"], OPPONENTS="GGG", RESHUFFLE=8)),
    # T2, G minus H: the first rung of the ladder.
    "t2": (25, 28, dict(G, RESHUFFLE=8)),
    # T3, S reading the table of F4 minus S: the table where every search ends on it.
    "t3": (26, 29, dict(FIXED["S"], EVAL=EVEN, **S_CONTROL, RESHUFFLE=8)),
}
# The fourth family: three contrasts under one Bonferroni rate of 0.05, z as
# the third family's.  E0 is E with no budget: its floor alone.
E0_CONTROL = dict(E_CONTROL, BASELINE_BUDGET=0)
# Each contrast: its pilot's slot, its own slot, its arms and the resolution
# it is sized for, in points a deal.
FOURTH = {
    # R1, E minus E0: what the budget adds to its floor, in play.  Sized finer,
    # because the model's regret puts the gain under 0.10.
    "r1": (30, 33, dict(FIXED["E"], **E0_CONTROL, RESHUFFLE=8), 0.05),
    # R2, E minus H among three S.
    "r2": (31, 34, dict(FIXED["E"], OPPONENTS="SSS", RESHUFFLE=8), 0.10),
    # R3, E minus H among three E: the strongest pool there is.
    "r3": (32, 35, dict(FIXED["E"], OPPONENTS="EEE", RESHUFFLE=8), 0.10),
}
# The fifth family: four contrasts under one Bonferroni rate of 0.05, z as
# the follow-up family's.
# The history-aware Monte Carlo arm N: M with its sampled deals weighed by
# the play so far (`MonteCarloBot::fitted`).  At 1 it only drops the deals
# that could not have happened.
FITS = (1, 0.9, 0.75, 0.5)
W_CONTROL = {
    "BASELINE_EXPECT": "new",
    "BASELINE_GATE": 0,
    "BASELINE_SHALLOW": 20,
    "BASELINE_DEEPER": 0,
    "BASELINE_BUDGET": 5000000,
}
# The tables of 1 and 16 dimensions retrained on the same labels in the
# fourth export (`m-train`), copied from its results: their hashes there.
ONE = OUT / "retrained-1.bin"
SIXTEEN = OUT / "retrained-16.bin"
RETRAINED_SHA256 = {
    ONE: "998d06ffd705dd0cf7221458e31c1fd2194106106bb490efde2f1a65f37184d7",
    SIXTEEN: "bd72c8a6523d57aabcd0d2ef1ba0fb30f825b49ea2f230ab722f517e9d216378",
}
# Each contrast: its pilot's slot, its own slot, its arms and the resolution
# it is sized for.  U1's control is the arm `n-dev` chose.
FIFTH = {
    # U1, E minus N: the history-aware arm at E's mean cost.
    "u1": (41, 45, dict(FIXED["E"], RESHUFFLE=0), 0.10),
    # U2, S minus V: one claim of search over the leaves against the leaves alone.
    "u2": (42, 46, dict(FIXED["S"], BASELINE_EVAL_ONLY=1, RESHUFFLE=8), 0.10),
    # U3, S reading the table of 1 dimension minus S reading that of 16.
    "u3": (43, 47, dict(FIXED["S"], EVAL=ONE, **S_CONTROL, BASELINE_EVAL=SIXTEEN, RESHUFFLE=8), 0.10),
    # U4, E minus W: the desktop preset against the web's.
    "u4": (44, 48, dict(FIXED["E"], **W_CONTROL, RESHUFFLE=8), 0.05),
}
# The P2 pilot's log on the Linux machine (slot 5, the first export).
LINUX_P2_SHA256 = "ca49739c57b6a2f308bf8c369a013b315584c255f4b2ddf12a766eefe31eb71f"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(name, data):
    with (OUT / name).open("x") as f:
        json.dump(data, f, indent=2, allow_nan=False)
        print(file=f)


def load(name):
    return json.loads((OUT / name).read_text())


def run(name, slot, n, config, timed=False):
    # Slot 12 contains only deterministic checks.
    if not 0 < n <= SLOTS.get(slot, 0):
        raise ValueError((slot, n))
    base = 10**12 + slot * 10**7
    path = OUT / (name + ".tsv")
    opts = dict(config)
    opts["MOVES" if timed else "DEALS"] = path
    if timed:
        opts["WARMUP"] = 100 if slot != 12 else 0
    # No inherited A/B flags, including PEEK, NEXT_DEAL or BASE.
    env = {k: str(v) for k, v in opts.items()}
    cmd = [str(BIN), str(base), str(n)]
    if timed:
        cmd = ["/usr/bin/time", "-l" if sys.platform == "darwin" else "-v", *cmd]
    print(name, base, n, env, flush=True)
    save(name + ".run.json", {"command": cmd, "env": env, "binary": digest(BIN)})
    with (OUT / (name + ".log")).open("x") as log:
        start = time.monotonic()
        subprocess.run(cmd, env=env, check=True, stdout=log, stderr=subprocess.STDOUT)
        elapsed = time.monotonic() - start
    with path.open() as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    ids = [int(r["seed"]) for r in rows if not timed or r["kind"] == "end"]
    if sorted(ids) != list(range(base, base + n)) or any(
        not base <= int(r["seed"]) < base + n or (int(r["seed"]) - base) % 4 != int(r["dealer"])
        for r in rows
    ):
        raise ValueError("Incomplete or mispaired deals")
    if timed:
        result = timings(rows, n)
    else:
        deltas = [float(r["delta"]) for r in rows]
        result = {"mean": fmean(deltas), "sd": stdev(deltas)}
    result.update(seconds=elapsed, sha256=digest(path))
    save(name + ".json", result)
    print(name, result, flush=True)
    return result


def timings(rows, n):
    moves = [(int(r["cards"]), int(r["ns"]) / 1e6) for r in rows if r["kind"] != "end"]
    summary = {"ms_per_deal": sum(t for _, t in moves) / n}
    for lo, hi in [(0, 20), (0, 10), (11, 14), (15, 17), (18, 20)]:
        group = sorted(t for cards, t in moves if lo <= cards <= hi)
        if group:
            stats = {f"p{p}": group[math.ceil(len(group) * p / 100) - 1] for p in (50, 95, 99)}
            summary[f"{lo}-{hi}"] = dict(
                stats,
                count=len(group),
                mean=fmean(group),
                max=group[-1],
                over500=sum(t > 500 for t in group),
            )
    return summary


def check():
    # Match ab/run.sh's control export, without accessing the live git checkout.
    base = ROOT / "ab/target/base"
    base.mkdir(parents=True, exist_ok=True)
    for item in ("src", "examples", "tests"):
        shutil.copytree(ROOT / item, base / item, dirs_exist_ok=True)
    shutil.copy(ROOT / "README.md", base)
    manifest = (ROOT / "Cargo.toml").read_text()
    (base / "Cargo.toml").write_text(
        manifest.replace('name = "tsap-oo"', 'name = "tsap-oo-base"', 1)
    )
    cargo = [
        "cargo",
        "build",
        "--locked",
        "--release",
        "--no-default-features",
        "--manifest-path",
        "ab/Cargo.toml",
    ]
    subprocess.run(cargo, check=True)
    for crate, test in [
        ("Cargo.toml", "a_determinized_round_looks_the_same"),
        ("web/Cargo.toml", "tog_presets_match_the_clients"),
    ]:
        subprocess.run(["cargo", "test", "--locked", "--manifest-path", crate, test], check=True)
    files = [
        "Cargo.lock",
        "web/Cargo.lock",
        "ab/Cargo.lock",
        "src/eval-16.bin",
        "ab/tog.py",
        "ab/target/release/tsap-oo-ab",
    ]
    cpu = (
        subprocess.check_output(["sysctl", "-n", "machdep.cpu.brand_string"], text=True).strip()
        if sys.platform == "darwin"
        else next(
            (
                line
                for line in Path("/proc/cpuinfo").read_text().splitlines()
                if line.startswith("model name")
            ),
            platform.processor(),
        )
    )
    save(
        "machine.json",
        {
            "platform": platform.platform(),
            "cpu": cpu,
            "threads": os.cpu_count(),
            "rustc": subprocess.check_output(["rustc", "-Vv"], text=True),
            "hashes": {p: digest(ROOT / p) for p in files},
        },
    )
    for name, cfg in [
        ("same-H", {"RESHUFFLE": 8}),
        ("same-G", dict(G, RESHUFFLE=8, BASELINE_EXPECT="new", BASELINE_GATE=10, OPPONENTS="GGG")),
        (
            "same-M",
            {
                "RESHUFFLE": 0,
                "SAMPLES": 2,
                "BASELINE_SAMPLES": 2,
                "GATE_CARDS": 20,
                "BASELINE_GATE": 20,
            },
        ),
        ("same-mixed", {"RESHUFFLE": 0, "OPPONENTS": "HGE"}),
    ]:
        result = run(name, 12, 12, cfg)
        if result["sd"] or result["mean"]:
            raise RuntimeError(name + " identity check failed")
    for name, cfg in FIXED.items():
        run("smoke-" + name, 12, 4, cfg, timed=True)
    save("ready.json", digest(BIN))


def pilot(p):
    if p == "p2":
        result = run(
            p, 5, 2000, dict(FIXED["S"], BASELINE_EXPECT="new", BASELINE_GATE=10, RESHUFFLE=8)
        )
    else:
        m = GRID[load("selected.json")]
        result = run(
            p,
            4,
            2000,
            dict(
                FIXED["E"],
                BASELINE_GATE=m["GATE_CARDS"],
                BASELINE_SAMPLES=m["SAMPLES"],
                RESHUFFLE=0,
            ),
        )
    if result["sd"] == 0:
        raise ValueError("Review zero variance")
    n = max(10000, 4 * math.ceil(((2.2414 + 0.8416) * 1.1 * result["sd"] / 0.10) ** 2 / 4))
    print("Proposed N", n, "projected hours", result["seconds"] * n / 2000 / 3600)


def follow(stage):
    labels = OUT / "labels-even.bin"
    if stage == "f-check":
        # The controls of F3 and F4 are S and E, and a table read from a file is the one built in.
        for name, cfg in [
            ("same-S", dict(FIXED["S"], **S_CONTROL, RESHUFFLE=8)),
            ("same-E", dict(FIXED["E"], **E_CONTROL, RESHUFFLE=8)),
            ("same-file", dict(FIXED["E"], EVAL=ROOT / "src/eval-16.bin", **E_CONTROL, RESHUFFLE=8)),
        ]:
            result = run(name, 12, 12, cfg)
            if result["sd"] or result["mean"]:
                raise RuntimeError(name + " identity check failed")
    elif stage in ("f-label", "f-train"):
        if load("m-ready.json") != digest(EVAL):
            raise ValueError("Binary changed")
        if stage == "f-label":
            # The labels of m-label, under the outlook E plays by: h as measured.
            probe("f-label", ["label", 2000, LABELS, labels], log=False, EXPECT=1)
            save("f-labels.json", digest(labels))
        else:
            if load("f-labels.json") != digest(labels):
                raise ValueError("Labels changed")
            probe("f-train", ["train", labels, OUT / "even", 20, 16], log=False)
            save("f-table.json", {"sha256": digest(EVEN), "bytes": EVEN.stat().st_size})
    else:
        name = stage.removeprefix("p")
        pilot_slot, slot, cfg = FOLLOW[name]
        if name == "f4" and load("f-table.json")["sha256"] != digest(EVEN):
            raise ValueError("Table changed")
        if stage.startswith("p"):
            result = run(stage, pilot_slot, 2000, cfg)
            if result["sd"] == 0:
                raise ValueError("Review zero variance")
            n = max(10000, 4 * math.ceil(((Z4 + 0.8416) * 1.1 * result["sd"] / 0.10) ** 2 / 4))
            hours = result["seconds"] * n / 2000 / 3600
            save(stage + "-size.json", {"n": n, "hours": hours})
            print("Proposed N", n, "projected hours", hours)
        else:
            # The size is the pilot's, by the rule: nothing else sets it.
            run(name, slot, load("p" + name + "-size.json")["n"], cfg)


def third(stage):
    if stage == "t-check":
        # A table S reads from a file is the one built in, and so it is among three G.
        for name, cfg in [
            ("same-file-S", dict(FIXED["S"], EVAL=ROOT / "src/eval-16.bin", **S_CONTROL, RESHUFFLE=8)),
            ("same-E-GGG", dict(FIXED["E"], **E_CONTROL, OPPONENTS="GGG", RESHUFFLE=8)),
        ]:
            result = run(name, 12, 12, cfg)
            if result["sd"] or result["mean"]:
                raise RuntimeError(name + " identity check failed")
    elif stage == "x-linux":
        # The P2 pilot again, on this machine: the same deals, policies and K as
        # on the Linux machine.  It reports whether the two logs are one, and
        # stops nothing if they are not.
        result = run(
            "x-p2", 5, 2000, dict(FIXED["S"], BASELINE_EXPECT="new", BASELINE_GATE=10, RESHUFFLE=8)
        )
        save("x-linux.json", {"linux": LINUX_P2_SHA256, "same": result["sha256"] == LINUX_P2_SHA256})
    else:
        name = stage.removeprefix("p")
        pilot_slot, slot, cfg = THIRD[name]
        if name == "t3" and digest(EVEN) != EVEN_SHA256:
            raise ValueError("Table changed")
        if stage.startswith("p"):
            result = run(stage, pilot_slot, 2000, cfg)
            if result["sd"] == 0:
                raise ValueError("Review zero variance")
            n = max(10000, 4 * math.ceil(((Z3 + 0.8416) * 1.1 * result["sd"] / 0.10) ** 2 / 4))
            hours = result["seconds"] * n / 2000 / 3600
            save(stage + "-size.json", {"n": n, "hours": hours})
            print("Proposed N", n, "projected hours", hours)
        else:
            # The size is the pilot's, by the rule: nothing else sets it.
            run(name, slot, load("p" + name + "-size.json")["n"], cfg)


def fourth(stage):
    if stage == "r-check":
        # E0 is its own control, and E is its own control among three S and three E.
        for name, cfg in [
            ("same-E0", dict(FIXED["E"], BUDGET=0, **E0_CONTROL, RESHUFFLE=8)),
            ("same-E-SSS", dict(FIXED["E"], **E_CONTROL, OPPONENTS="SSS", RESHUFFLE=8)),
            ("same-E-EEE", dict(FIXED["E"], **E_CONTROL, OPPONENTS="EEE", RESHUFFLE=8)),
        ]:
            result = run(name, 12, 12, cfg)
            if result["sd"] or result["mean"]:
                raise RuntimeError(name + " identity check failed")
    else:
        name = stage.removeprefix("p")
        pilot_slot, slot, cfg, fine = FOURTH[name]
        if stage.startswith("p"):
            result = run(stage, pilot_slot, 2000, cfg)
            if result["sd"] == 0:
                raise ValueError("Review zero variance")
            n = max(10000, 4 * math.ceil(((Z3 + 0.8416) * 1.1 * result["sd"] / fine) ** 2 / 4))
            hours = result["seconds"] * n / 2000 / 3600
            save(stage + "-size.json", {"n": n, "hours": hours})
            print("Proposed N", n, "projected hours", hours)
        else:
            # The size is the pilot's, by the rule: nothing else sets it.
            run(name, slot, load("p" + name + "-size.json")["n"], cfg)


def arm(samples, fit):
    """The Monte Carlo arm of `samples` at 20 cards: M if `fit` is None, else N."""
    cfg = {"SAMPLES": samples, "GATE_CARDS": 20}
    return (f"M{samples}-20", cfg) if fit is None else (f"N{samples}-20-f{round(fit * 100)}", dict(cfg, FIT=fit))


def fifth(stage):
    for path, sha in RETRAINED_SHA256.items():
        if digest(path) != sha:
            raise ValueError("Table changed")
    if stage == "u-check":
        # Each new arm is its own control.
        n4 = {"SAMPLES": 4, "GATE_CARDS": 20, "BASELINE_SAMPLES": 4, "BASELINE_GATE": 20, "RESHUFFLE": 0}
        for name, cfg in [
            ("same-N-f100", dict(n4, FIT=1, BASELINE_FIT=1)),
            ("same-N-f75", dict(n4, FIT=0.75, BASELINE_FIT=0.75)),
            ("same-V", dict(FIXED["V"], BASELINE_EVAL_ONLY=1, RESHUFFLE=8)),
            ("same-W", dict(FIXED["W"], **W_CONTROL, RESHUFFLE=8)),
            ("same-one", dict(FIXED["S"], EVAL=ONE, **S_CONTROL, BASELINE_EVAL=ONE, RESHUFFLE=8)),
            ("same-sixteen", dict(FIXED["S"], EVAL=SIXTEEN, **S_CONTROL, BASELINE_EVAL=SIXTEEN, RESHUFFLE=8)),
        ]:
            result = run(name, 12, 12, cfg)
            if result["sd"] or result["mean"]:
                raise RuntimeError(name + " identity check failed")
        for fit in FITS:
            name, cfg = arm(4, fit)
            run("smoke-" + name, 12, 4, cfg, timed=True)
    elif stage == "n-cal":
        # Each arm at 16 samples beside E: what a sample costs, and the
        # samples that cost what E does.
        cost = run("ncal-E", 36, 400, FIXED["E"], timed=True)["ms_per_deal"]
        samples = {}
        for fit in (None, *FITS):
            name, cfg = arm(16, fit)
            ms = run("ncal-" + name, 36, 400, cfg, timed=True)["ms_per_deal"]
            samples[str(fit)] = max(2, round(16 * cost / ms))
        save("n-cal.json", samples)
    elif stage == "n-verify":
        # Each arm at those samples beside E on other deals: within a tenth
        # either way, or it is out.
        cost = run("nverify-E", 37, 400, FIXED["E"], timed=True)["ms_per_deal"]
        ratios = {}
        for fit in (None, *FITS):
            name, cfg = arm(load("n-cal.json")[str(fit)], fit)
            ratios[name] = run("nverify-" + name, 37, 400, cfg, timed=True)["ms_per_deal"] / cost
        save("n-verify.json", ratios)
    elif stage == "n-dev":
        # Each arm that fits minus H on the same development deals.  The N
        # with the highest mean is chosen, the larger fit on a tie; U1 runs
        # only if it does no worse than M there, or M does not fit.
        ratios, scores = load("n-verify.json"), {}
        for fit in (None, *FITS):
            name, cfg = arm(load("n-cal.json")[str(fit)], fit)
            if 0.9 <= ratios[name] <= 1.1:
                scores[str(fit)] = run("ndev-" + name, 38, 20000, dict(cfg, RESHUFFLE=0))["mean"]
        fitted = [fit for fit in FITS if str(fit) in scores]
        if not fitted:
            raise ValueError("No N fits the measured budget")
        best = max(fitted, key=lambda fit: (scores[str(fit)], fit))
        go = scores[str(best)] >= scores.get("None", -math.inf)
        chosen = {"fit": best, "samples": load("n-cal.json")[str(best)], "go": go, "scores": scores}
        save("n-selected.json", chosen)
        print("chosen", chosen, flush=True)
    elif stage == "n-fresh":
        # The chosen arm minus H on deals that did not choose it.
        chosen = load("n-selected.json")
        if chosen["go"]:
            name, cfg = arm(chosen["samples"], chosen["fit"])
            run("vsH-" + name, 39, 40000, dict(cfg, RESHUFFLE=0))
    elif stage == "e0-time":
        for name, cfg in (("E", FIXED["E"]), ("E0", dict(FIXED["E"], BUDGET=0))):
            run("e0-" + name, 40, 3000, cfg, timed=True)
    else:
        name = stage.removeprefix("p")
        pilot_slot, slot, cfg, fine = FIFTH[name]
        if name == "u1":
            chosen = load("n-selected.json")
            if not chosen["go"]:
                # By the rule: no N did as well as M, so F1 stands and U1 is not run.
                print(stage, "not run: no N did as well as M in development", flush=True)
                return
            cfg = dict(
                cfg, BASELINE_GATE=20, BASELINE_SAMPLES=chosen["samples"], BASELINE_FIT=chosen["fit"]
            )
        if stage.startswith("p"):
            result = run(stage, pilot_slot, 2000, cfg)
            if result["sd"] == 0:
                raise ValueError("Review zero variance")
            n = max(10000, 4 * math.ceil(((Z4 + 0.8416) * 1.1 * result["sd"] / fine) ** 2 / 4))
            hours = result["seconds"] * n / 2000 / 3600
            save(stage + "-size.json", {"n": n, "hours": hours})
            print("Proposed N", n, "projected hours", hours)
        else:
            # The size is the pilot's, by the rule: nothing else sets it.
            run(name, slot, load("p" + name + "-size.json")["n"], cfg)


def versus(name, slot, n, m, **more):
    """E minus the Monte Carlo arm `m`, K = 0."""
    arm = dict(FIXED["E"], BASELINE_GATE=M[m]["GATE_CARDS"], BASELINE_SAMPLES=M[m]["SAMPLES"])
    return run(name, slot, n, dict(arm, RESHUFFLE=0, **more))


def confirm(stage):
    if stage == "c1":
        versus("c1", 6, 462576, "M16-20")
    else:
        run("c2", 7, 68968, dict(FIXED["S"], BASELINE_EXPECT="new", BASELINE_GATE=10, RESHUFFLE=8))


def matched(stage):
    if stage == "match-time":
        costs = {
            name: run("match-" + name, 13, 400, cfg, timed=True)["ms_per_deal"]
            for name, cfg in (("E", FIXED["E"]), ("M44-20", M["M44-20"]))
        }
        ratio = costs["M44-20"] / costs["E"]
        save("match.json", {"ratio": ratio, "matched": 0.9 <= ratio <= 1.1})
    else:
        versus("match-score", 15, 4000, "M44-20")


def secondary(stage):
    if stage == "s8":
        for name, cfg in (FIXED | M).items():
            if name != "H":
                run("vsH-" + name, 8, 4000, dict(cfg, RESHUFFLE=0))
    elif stage == "s9":
        versus("ggg", 9, 4000, "M16-20", OPPONENTS="GGG")
    else:
        versus("mixed", 10, 4008, "M16-20", OPPONENTS="HGE")


def analyze(name):
    """The paired analysis of the plan, from the per-deal log alone."""
    with (OUT / (name + ".tsv")).open() as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    n = len(rows)
    result = {"n": n}
    for key, xs in [
        ("points", [float(r["delta"]) for r in rows]),
        ("wins", [float(r["candidate_win"]) - float(r["control_win"]) for r in rows]),
    ]:
        mean, se = fmean(xs), stdev(xs) / math.sqrt(n)
        result[key] = {
            "mean": mean,
            "sd": stdev(xs),
            "se": se,
            "ci95": [mean - 1.96 * se, mean + 1.96 * se],
            "ci975": [mean - 2.2414 * se, mean + 2.2414 * se],
            "ci9875": [mean - Z4 * se, mean + Z4 * se],
            "ci9833": [mean - Z3 * se, mean + Z3 * se],
        }
    if name in ("c1", "c2") or name in FOLLOW or name in THIRD or name in FOURTH or name in FIFTH:
        # Only the two primaries, the follow-up and fifth families' four each
        # and the third and fourth families' three each have a verdict, by
        # its own family's interval alone.
        three = name in THIRD or name in FOURTH
        four = name in FOLLOW or name in FIFTH
        key = "ci9833" if three else "ci9875" if four else "ci975"
        low, high = result["points"][key]
        result["verdict"] = "gain" if low > 0 else "harm" if high < 0 else "inconclusive"
    return result


def bootstrap(name, resamples=10000):
    """A percentile interval for a contrast's mean at its family's level, by
    resampling its deals: descriptive, beside `analyze`, and no verdict."""
    with (OUT / (name + ".tsv")).open() as f:
        deltas = [float(r["delta"]) for r in csv.DictReader(f, delimiter="\t")]
    three = name in THIRD or name in FOURTH
    alpha = 0.05 / (3 if three else 4 if name in FOLLOW or name in FIFTH else 2)
    rng = random.Random(20261228)
    means = sorted(fmean(rng.choices(deltas, k=len(deltas))) for _ in range(resamples))
    low = means[math.floor(alpha / 2 * resamples)]
    high = means[math.ceil((1 - alpha / 2) * resamples) - 1]
    return {"resamples": resamples, "level": 1 - alpha, "interval": [low, high]}


def seeds(slot, n):
    if not 0 < n <= SLOTS.get(slot, 0):
        raise ValueError((slot, n))
    return 10**12 + slot * 10**7


def probe(name, args, log=True, **env):
    """One mode of examples/eval.rs, its rows a decision in NAME.tsv."""
    env = {k: str(v) for k, v in env.items()}
    if log:
        env["LOG"] = str(OUT / (name + ".tsv"))
    cmd = ["/usr/bin/time", "-l" if sys.platform == "darwin" else "-v", str(EVAL), *map(str, args)]
    print(name, cmd, env, flush=True)
    save(name + ".run.json", {"command": cmd, "env": env, "binary": digest(EVAL)})
    with (OUT / (name + ".log")).open("x") as out:
        start = time.monotonic()
        subprocess.run(cmd, env=env, check=True, stdout=out, stderr=subprocess.STDOUT)
        elapsed = time.monotonic() - start
    lines = (OUT / (name + ".log")).read_text().splitlines()
    views = [line.split()[1] for line in lines if line.startswith("views ")]
    result = {"seconds": elapsed, "views": views[0] if views else None}
    if log:
        result["sha256"] = digest(OUT / (name + ".tsv"))
    save(name + ".json", result)
    print(name, result, flush=True)
    return result


def table(name):
    with (OUT / (name + ".tsv")).open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


SHAPE = ["seed", "kind", "cards", "depth", "budget_pick", "floor_pick"] + [
    f"{bot}_{x}" for bot in ("budget", "floor") for x in ("nodes", "depth", "leaves")
]


def same_picks(a, b):
    """Whether two runs of `floor` saw the same decisions answered the same way."""
    return [[r[k] for k in SHAPE] for r in table(a)] == [[r[k] for k in SHAPE] for r in table(b)]


# The rounds src/eval-16.bin was learnt on (doc/eval.md, batch 3).
LABELS = 1795800000


def mechanism(stage):
    base, n = seeds(11, 500), 500
    labels, shipped = OUT / "labels.bin", ROOT / "src/eval-16.bin"
    if stage == "m-check":
        subprocess.run(["cargo", "build", "--locked", "--release", "--example", "eval"], check=True)
        save("m-ready.json", digest(EVAL))
        smoke = seeds(12, 12)
        runs = [
            probe("m-smoke-leaf", ["loss", 12, smoke, "src/eval-16.bin"]),
            probe("m-smoke-dag", ["dag", 12, smoke], THREADS=1),
            probe("m-smoke-floor-time", ["floor", 12, smoke], THREADS=1, EXACT=0),
            probe("m-smoke-floor", ["floor", 12, smoke]),
        ]
        probe("m-smoke-audit", ["audit", 2, smoke, 12])
        if len({r["views"] for r in runs}) != 1 or not same_picks(
            "m-smoke-floor-time", "m-smoke-floor"
        ):
            raise RuntimeError("the probes read different views")
    elif load("m-ready.json") != digest(EVAL):
        raise ValueError("Binary changed")
    elif stage == "m-label":
        probe("m-label", ["label", 2000, LABELS, labels], log=False)
        save("m-labels.json", digest(labels))
    elif stage == "m-train":
        if load("m-labels.json") != digest(labels):
            raise ValueError("Labels changed")
        probe("m-train", ["train", labels, OUT / "eval", 20, 1, 4, 16], log=False)
        tables = {
            str(d): {"sha256": digest(path), "bytes": path.stat().st_size}
            for d in (1, 4, 16)
            for path in [OUT / f"eval-{d}.bin"]
        }
        tables["shipped"] = {"sha256": digest(shipped), "bytes": shipped.stat().st_size}
        tables["same"] = tables["16"]["sha256"] == tables["shipped"]["sha256"]
        save("m-tables.json", tables)
    elif stage == "m-leaf":
        tables = load("m-tables.json")
        paths = [f"../results/eval-{d}.bin" for d in (1, 4, 16)]
        if any(digest(ROOT / p) != tables[d]["sha256"] for p, d in zip(paths, "1 4 16".split())):
            raise ValueError("Tables changed")
        # The table E reads is reported too where the retrained one is another.
        probe("m-leaf", ["loss", n, base, *paths, *([] if tables["same"] else ["src/eval-16.bin"])])
    elif stage == "m-audit":
        probe("m-audit", ["audit", 50, base, n], THREADS=1)
    elif stage == "m-dag":
        probe("m-dag", ["dag", n, base], THREADS=1)
    elif stage == "m-floor-time":
        probe("m-floor-time", ["floor", n, base], THREADS=1, EXACT=0)
    else:
        probe("m-floor", ["floor", n, base])


def mean_se(xs):
    return [fmean(xs), stdev(xs) / math.sqrt(len(xs))]


def ratio(num, den):
    """A ratio of two sums over deals; its SE is linearized over the deals."""
    if not sum(den):
        return None
    r = sum(num) / sum(den)
    return [r, stdev([a - r * b for a, b in zip(num, den)]) / math.sqrt(len(den)) / fmean(den)]


def mechanisms(base=10**12 + 11 * 10**7, n=500):
    """The analysis of the mechanism probes, from the per-decision logs alone.

    Every interval is over deals: a deal's decisions are summed first, and a
    deal with no decision in a band counts zero.
    """

    def deals(rows, value=lambda r: 1.0):
        sums = [0.0] * n
        for r in rows:
            sums[int(r["seed"]) - base] += value(r)
        return sums

    def band(rows, lo, hi):
        return [r for r in rows if lo <= int(r["cards"]) <= hi]

    def num(key):
        return lambda r: float(r[key])

    def cost(key):
        return lambda r: float(float(r[key]) > 1e-9)

    out = {}
    runs = ("m-leaf", "m-dag", "m-floor-time", "m-floor")
    views = {name: load(name + ".json")["views"] for name in runs}
    out["views"] = dict(
        views,
        same=len(set(views.values())) == 1,
        same_picks=same_picks("m-floor-time", "m-floor"),
    )

    rows = table("m-leaf")
    out["leaf"] = leaf = {}
    for lo, hi in [(11, 14), (15, 17), (18, 20), (11, 20)]:
        at = band(rows, lo, hi)
        greedy = deals([r for r in at if r["table"] == "H"], num("regret"))
        for key in sorted({(r["table"], r["k"]) for r in at}):
            mine = [r for r in at if (r["table"], r["k"]) == key]
            count, regret = deals(mine), deals(mine, num("regret"))
            values = sum(float(r["values"]) for r in mine)
            leaf[f"{lo}-{hi} {key[0]} k={key[1]}"] = {
                "decisions": len(mine),
                "regret_per_deal": mean_se(regret),
                "regret_per_decision": ratio(regret, count),
                "greedy_less_this_per_deal": mean_se([a - b for a, b in zip(greedy, regret)]),
                "differs": ratio(deals(mine, num("differs")), count),
                "differs_at_a_cost": ratio(deals(mine, cost("regret")), count),
                "leaf_values": values,
                "leaf_rmse": values and math.sqrt(sum(float(r["square"]) for r in mine) / values),
                "leaf_bias": values and sum(float(r["error"]) for r in mine) / values,
            }
    out["tables"] = load("m-tables.json")

    rows = table("m-audit")
    out["audit"] = {
        "decisions": len(rows),
        "shifts": sum(int(r["shift"]) for r in rows),
        "regret_mean": fmean(float(r["regret"]) for r in rows),
        "regret_max": max(float(r["regret"]) for r in rows),
        "gap_mean": fmean(float(r["gap"]) for r in rows),
        "gap_max": max(float(r["gap"]) for r in rows),
        "all_over_loose_nodes": sum(int(r["all_nodes"]) for r in rows)
        / sum(int(r["loose_nodes"]) for r in rows),
        "greedy_regret_loose": fmean(float(r["greedy_regret_loose"]) for r in rows),
        "greedy_regret_all": fmean(float(r["greedy_regret_all"]) for r in rows),
    }

    rows = table("m-dag")
    out["dag"] = dag = {}
    for lo, hi in [(0, 10), (11, 14), (0, 14)]:
        at = band(rows, lo, hi)
        roots = sum(int(r["roots"]) for r in at)
        cell = dag[f"{lo}-{hi}"] = {
            "decisions": len(at),
            "roots": roots,
            "apart_gaps_over_1e-9": sum(float(r["apart_gap"]) > 1e-9 for r in at),
            "apart_gap_max": max(float(r["apart_gap"]) for r in at),
            "whole_gap_max": max(float(r["whole_gap"]) for r in at),
            "whole_error_mean": sum(float(r["whole_error"]) for r in at) / roots,
            "whole_error_rms": math.sqrt(sum(float(r["whole_square"]) for r in at) / roots),
            "whole_shifts": sum(int(r["whole_shift"]) for r in at),
            "whole_shifts_at_a_cost": sum(float(r["whole_regret"]) > 1e-9 for r in at),
            "whole_regret_per_decision": ratio(deals(at, num("whole_regret")), deals(at)),
            "whole_regret_max": max(float(r["whole_regret"]) for r in at),
        }
        for other in ("apart", "whole"):
            for x in ("nodes", "edges", "build", "sweep"):
                cell[f"{other}_over_shared_{x}"] = ratio(
                    deals(at, num(f"{other}_{x}")), deals(at, num(f"shared_{x}"))
                )
            cell[f"{other}_over_shared_time"] = ratio(
                deals(at, lambda r: float(r[f"{other}_build"]) + float(r[f"{other}_sweep"])),
                deals(at, lambda r: float(r["shared_build"]) + float(r["shared_sweep"])),
            )

    rows, timed = table("m-floor"), table("m-floor-time")
    out["floor"] = floor = {}
    for lo, hi in [(11, 14), (15, 17), (18, 20), (11, 20)]:
        at, clock = band(rows, lo, hi), band(timed, lo, hi)
        count = deals(at)
        cell = floor[f"{lo}-{hi}"] = {
            "decisions": len(at),
            "picks_differ": ratio(
                deals(at, lambda r: float(r["budget_pick"] != r["floor_pick"])), count
            ),
            "budget_over_floor_ns": ratio(
                deals(clock, num("budget_ns")), deals(clock, num("floor_ns"))
            ),
        }
        for bot in ("budget", "floor"):
            ms = sorted(int(r[bot + "_ns"]) / 1e6 for r in clock)
            cell[bot] = dict(
                {f"p{p}_ms": ms[math.ceil(len(ms) * p / 100) - 1] for p in (50, 95, 99)},
                mean_ms=fmean(ms),
                max_ms=ms[-1],
                over500=sum(t > 500 for t in ms),
                depth=ratio(deals(at, num(bot + "_depth")), count),
                nodes=ratio(deals(at, num(bot + "_nodes")), count),
                read_to_the_end=ratio(deals(at, lambda r: float(r[bot + "_leaves"] == "0")), count),
            )
        for scale in ("", "_scaled"):
            for bot in ("greedy", "budget", "floor"):
                key = f"{bot}_regret{scale}"
                cell[key + "_per_deal"] = mean_se(deals(at, num(key)))
                cell[key + "_per_decision"] = ratio(deals(at, num(key)), count)
            pair = [deals(at, num(f"{bot}_regret{scale}")) for bot in ("floor", "budget")]
            cell[f"floor_less_budget_regret{scale}_per_deal"] = mean_se(
                [a - b for a, b in zip(*pair)]
            )
    return out


def calibrate():
    for name, cfg in (FIXED | GRID).items():
        run("cal-" + name, 1, 400, cfg, timed=True)


def select():
    limit = 1.1 * load("cal-E.json")["ms_per_deal"]
    ranking = []
    for name, cfg in GRID.items():
        ms = load("cal-" + name + ".json")["ms_per_deal"]
        if ms <= limit:
            score = run("dev-" + name, 2, 2000, dict(cfg, RESHUFFLE=0))["mean"]
            ranking.append((-score, ms, cfg["GATE_CARDS"], cfg["SAMPLES"], name))
    if not ranking:
        raise ValueError("No M fits the measured budget")
    print("ranking", sorted(ranking))
    save("selected.json", min(ranking)[-1])


def verify():
    selected = load("selected.json")
    costs = {
        name: run("verify-" + name, 3, 3000, cfg, timed=True)["ms_per_deal"]
        for name, cfg in (FIXED | {selected: GRID[selected]}).items()
    }
    ratio = costs[selected] / costs["E"]
    save("cost.json", {"ratio": ratio, "matched": 0.9 <= ratio <= 1.1})
    print("M/E", ratio, "matched" if 0.9 <= ratio <= 1.1 else "frontier only")


if __name__ == "__main__":
    os.chdir(ROOT)
    if (ROOT / ".git").exists():
        raise SystemExit("Run only in a dedicated git archive export, results go next to it")
    OUT.mkdir(exist_ok=True)
    (stage,) = sys.argv[1:]
    if stage == "check":
        check()
    elif load("ready.json") != digest(BIN):
        raise ValueError("Binary changed")
    elif stage == "clients":
        # The same timing slot, separate client engines. WASI is a proxy.
        args = ["3000", "1000030000000", "0", "20"]
        build = ["cargo", "build", "--locked", "--release", "--example", "expect_time"]
        subprocess.run(build, check=True)
        with (OUT / "native.log").open("x") as log:
            subprocess.run(
                ["target/release/examples/expect_time", *args, "18", "8000000"],
                check=True,
                stdout=log,
            )
        subprocess.run(
            [*build, "--target", "wasm32-wasip1"], check=True, env=dict(os.environ, RUSTFLAGS="")
        )
        with (OUT / "wasi.log").open("x") as log:
            subprocess.run(
                [
                    "node",
                    "--no-warnings",
                    "research/wasi.mjs",
                    "target/wasm32-wasip1/release/examples/expect_time.wasm",
                    *args,
                    "0",
                    "5000000",
                ],
                check=True,
                stdout=log,
            )
    elif stage in ("p1", "p2"):
        if stage == "p1":
            load("cost.json")
        pilot(stage)
    elif stage in ("c1", "c2"):
        confirm(stage)
    elif stage in ("f-check", "f-label", "f-train", *FOLLOW, *("p" + f for f in FOLLOW)):
        follow(stage)
    elif stage in ("t-check", "x-linux", *THIRD, *("p" + t for t in THIRD)):
        third(stage)
    elif stage in ("r-check", *FOURTH, *("p" + r for r in FOURTH)):
        fourth(stage)
    elif stage in (
        "u-check",
        "n-cal",
        "n-verify",
        "n-dev",
        "n-fresh",
        "e0-time",
        *FIFTH,
        *("p" + u for u in FIFTH),
    ):
        fifth(stage)
    elif stage in ("match-time", "match-score"):
        matched(stage)
    elif stage in ("s8", "s9", "s10"):
        secondary(stage)
    elif stage.startswith("m-") and stage != "m-read":
        mechanism(stage)
    elif stage == "m-read":
        print(json.dumps(mechanisms(), indent=2), flush=True)
    elif stage == "read":
        for path in sorted(OUT.glob("*.tsv")):
            if "delta" in path.open().readline():
                print(path.stem, json.dumps(analyze(path.stem), indent=2), flush=True)
    else:
        {"calibrate": calibrate, "select": select, "verify": verify}[stage]()
