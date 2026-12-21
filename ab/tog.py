#!/usr/bin/env python3
"""Run the slots of doc/tog-experiments.md on a frozen export."""

import csv
import hashlib
import json
import math
import os
import platform
import shutil
import subprocess
import sys
import time
from pathlib import Path
from statistics import fmean, stdev

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / "ab/target/release/tsap-oo-ab"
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
    12: 12,
    13: 400,
    # 14 is burnt: its run was named "match", and match-time had saved match.json.
    15: 4000,
}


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
        }
    if name in ("c1", "c2"):
        # Only the two primaries have a verdict, and only by this interval.
        low, high = result["points"]["ci975"]
        result["verdict"] = "gain" if low > 0 else "harm" if high < 0 else "inconclusive"
    return result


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
    elif stage in ("match-time", "match-score"):
        matched(stage)
    elif stage in ("s8", "s9", "s10"):
        secondary(stage)
    elif stage == "read":
        for path in sorted(OUT.glob("*.tsv")):
            if "delta" in path.open().readline():
                print(path.stem, json.dumps(analyze(path.stem), indent=2), flush=True)
    else:
        {"calibrate": calibrate, "select": select, "verify": verify}[stage]()
