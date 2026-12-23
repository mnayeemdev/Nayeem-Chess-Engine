#!/usr/bin/env python3
"""Builds the Rust engine with profile-guided optimization (PGO).

  python3 scripts/rust_pgo.py [--target TRIPLE] [--out DIR] [--jobs N] [--bench N]

Works from any folder. RUSTFLAGS from the environment apply to both builds, for
example RUSTFLAGS="-C target-cpu=x86-64-v3". The training runs on this computer,
so it must have the instructions that RUSTFLAGS require. The steps:

1. Checks the toolchain of rust/rust-toolchain.toml: the standard library of the
   target must contain the profiler runtime, and llvm-profdata of the same LLVM
   version must exist ("rustup component add llvm-tools").
2. Builds an instrumented engine.
3. Trains it: self-play games with one thread and a fixed number of nodes, with
   several threads on a clock, Chess960, perft and evaluation, and short games
   with the AVX2 and the scalar NNUE code where the build can choose them. No
   position of "bench" is searched; two of the five perft positions are also
   bench positions.
4. Merges the profiles with llvm-profdata.
5. Builds the optimized engine. A warning about missing or mismatched profiles
   is an error.
6. Checks the bench signature against --bench or the last "Bench:" in the git log.

The result is OUT/nayeem, or OUT/nayeem.exe on Windows; OUT is rust/target/pgo
unless given. See docs/rust/PGO.md. Needs only the Python standard library.
"""

import argparse
import concurrent.futures
import glob
import hashlib
import os
import re
import shutil
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RUST = os.path.join(ROOT, "rust")

# Short openings in UCI notation, for self-play from the start position
OPENINGS = [
    "e2e4 c7c5 g1f3 d7d6 d2d4 c5d4 f3d4 g8f6 b1c3 a7a6",
    "d2d4 d7d5 c2c4 e7e6 b1c3 g8f6 c1g5 f8e7",
    "e2e4 e7e5 g1f3 b8c6 f1b5 a7a6 b5a4 g8f6 e1g1 f8e7",
    "c2c4 e7e5 b1c3 g8f6 g2g3 d7d5 c4d5 f6d5",
    "d2d4 g8f6 c2c4 g7g6 b1c3 f8g7 e2e4 d7d6 g1f3 e8g8",
    "e2e4 e7e6 d2d4 d7d5 b1c3 f8b4 e4e5 c7c5",
    "e2e4 c7c6 d2d4 d7d5 e4e5 c8f5",
    "g1f3 d7d5 g2g3 g8f6 f1g2 c7c6 e1g1 c8g4",
]

CHESS960 = "fen 1rqbkrbn/1ppppp1p/1n6/p1N3p1/8/2P4P/PP1PPPP1/1RQBKRBN w FBfb - 0 9"

# Positions of tests/perft.sh, with smaller depths
PERFT = [
    ("fen r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq -", 4),
    ("fen 8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - -", 5),
    ("fen r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1", 4),
    ("fen rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8", 4),
    ("fen r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10", 4),
]


def fail(message):
    sys.exit(f"rust_pgo: {message}")


def run(command, **kwargs):
    return subprocess.run(command, check=True, text=True, capture_output=True, **kwargs).stdout


class Engine:
    """A UCI engine in its own process."""

    def __init__(self, exe, env, options):
        self.process = subprocess.Popen(
            [exe], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL, text=True, env=env)
        self.send("uci")
        self.wait_for("uciok")
        for name, value in options.items():
            self.send(f"setoption name {name} value {value}")
        self.ready()

    def send(self, line):
        self.process.stdin.write(line + "\n")
        self.process.stdin.flush()

    def wait_for(self, prefix):
        while True:
            line = self.process.stdout.readline()
            if not line:
                raise RuntimeError("the engine stopped")
            if line.startswith(prefix):
                return line.split()

    def ready(self):
        self.send("isready")
        self.wait_for("readyok")

    def game(self, start, opening, go, plies):
        """Plays against itself until no move is left or after `plies` plies."""
        self.send("ucinewgame")
        self.ready()
        moves = opening.split()
        while len(moves) < plies:
            self.send(f"position {start} moves {' '.join(moves)}")
            self.send(go)
            move = self.wait_for("bestmove")[1]
            if move == "(none)":
                break
            moves.append(move)
        return len(moves)

    def quit(self):
        """The profile is written when the engine exits normally."""
        self.send("quit")
        if self.process.wait(timeout=120) != 0:
            raise RuntimeError(f"the engine exited with {self.process.returncode}")


def train(exe, profiles, jobs):
    """Runs the training workload; each process writes its own profile."""
    threads = max(2, min(8, os.cpu_count() or 2))

    def task(index, name, options, work, simd=None):
        # A file of its own for each process, also if a process number is used again
        env = dict(os.environ, LLVM_PROFILE_FILE=os.path.join(profiles, f"train-{index}-%p.profraw"))
        env.pop("NAYEEM_SIMD", None)
        if simd:
            env["NAYEEM_SIMD"] = simd
        engine = Engine(exe, env, options)
        result = work(engine)
        engine.quit()
        return f"{name}: {result}"

    games = lambda openings, go, plies: lambda e: sum(  # noqa: E731
        e.game("startpos", o, go, plies) for o in openings)
    tasks = [(f"game {i + 1}, 1 thread, nodes", {"Hash": 16},
              games([o], "go nodes 20000", 140)) for i, o in enumerate(OPENINGS)]
    tasks += [
        (f"game, {threads} threads, clock", {"Hash": 64, "Threads": threads},
         games(OPENINGS[:1], "go wtime 5000 btime 5000 winc 50 binc 50", 100)),
        ("Chess960 game", {"Hash": 16, "UCI_Chess960": "true"},
         lambda e: e.game(CHESS960, "", "go nodes 10000", 120)),
        ("perft and eval", {}, lambda e: perft_and_eval(e)),
    ]
    # The code for processors without AVX-VNNI or AVX2, if this build has it
    tasks += [(f"game, NNUE code {simd}", {"Hash": 16},
               games(OPENINGS[1:2], "go nodes 5000", 60), simd) for simd in ("avx2", "ssse3", "scalar")]

    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        for line in pool.map(lambda it: task(it[0], *it[1]), enumerate(tasks)):
            print(f"  {line}", flush=True)


def perft_and_eval(engine):
    nodes = 0
    for position, depth in PERFT:
        engine.send(f"position {position}")
        engine.send(f"go perft {depth}")
        nodes += int(engine.wait_for("Nodes searched")[-1])
    for position, _ in PERFT:
        engine.send(f"position {position}")
        engine.send("eval")
        engine.wait_for("Final evaluation")
    return f"{nodes} perft nodes"


def flags(extra):
    """RUSTFLAGS of the environment and more flags, also for paths with spaces."""
    if "CARGO_ENCODED_RUSTFLAGS" in os.environ:
        base = [f for f in os.environ["CARGO_ENCODED_RUSTFLAGS"].split("\x1f") if f]
    else:
        base = os.environ.get("RUSTFLAGS", "").split()
    return "\x1f".join(base + extra)


def build(target, target_dir, extra, log):
    env = dict(os.environ, CARGO_ENCODED_RUSTFLAGS=flags(extra), CARGO_TARGET_DIR=target_dir)
    env.pop("RUSTFLAGS", None)
    result = subprocess.run(
        ["cargo", "build", "--release", "--locked", "--target", target],
        cwd=RUST, env=env, text=True, capture_output=True)
    with open(log, "w", encoding="utf-8") as f:
        f.write(result.stdout + result.stderr)
    if result.returncode != 0:
        fail(f"the build failed, see {log}")
    exe = os.path.join(target_dir, target, "release", "nayeem" + (".exe" if "windows" in target else ""))
    return exe, result.stderr


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--target", help="target triple, by default that of the host")
    parser.add_argument("--out", default=os.path.join(RUST, "target", "pgo"))
    parser.add_argument("--jobs", type=int, default=max(1, min(4, (os.cpu_count() or 2) // 2)),
                        help="training processes at the same time")
    parser.add_argument("--bench", help="expected bench, by default the last one in the git log")
    args = parser.parse_args()
    out = os.path.abspath(args.out)

    # 1. The toolchain
    info = run(["rustc", "-vV"], cwd=RUST)
    host = re.search(r"^host: (\S+)", info, re.M).group(1)
    target = args.target or host
    sysroot = run(["rustc", "--print", "sysroot"], cwd=RUST).strip()
    runtime = glob.glob(os.path.join(sysroot, "lib", "rustlib", target, "lib", "libprofiler_builtins-*"))
    if not runtime:
        hint = ""
        if target.endswith("windows-gnu"):
            hint = (" The Rust packages for windows-gnu are built without it (rust-lang/rust#122613)."
                    " Use --target x86_64-pc-windows-gnullvm with an LLVM MinGW linker, see"
                    " docs/rust/PGO.md.")
        fail(f"the standard library of {target} has no profiler runtime, or the target is not"
             f" installed (rustup target add {target}).{hint}")
    exe_suffix = ".exe" if sys.platform == "win32" else ""
    profdata = os.path.join(sysroot, "lib", "rustlib", host, "bin", "llvm-profdata" + exe_suffix)
    if not os.path.exists(profdata):
        fail("llvm-profdata is missing: rustup component add llvm-tools")
    if target.endswith("windows-gnullvm") and not shutil.which(f"{target.split('-')[0]}-w64-mingw32-clang"):
        fail("the linker x86_64-w64-mingw32-clang is not on PATH: install an LLVM MinGW"
             " toolchain, for example MSYS2 CLANG64 or llvm-mingw, see docs/rust/PGO.md.")

    profiles = os.path.join(out, "profiles")
    if os.path.isdir(profiles):
        shutil.rmtree(profiles)
    os.makedirs(profiles)
    print(f"Target {target}, flags: {flags([]).replace(chr(31), ' ') or '(none)'}", flush=True)

    # 2. Instrumented build. The profiles of the training go to their own files.
    print("Instrumented build", flush=True)
    instrumented, _ = build(target, os.path.join(out, "build-instrumented"),
                            [f"-Cprofile-generate={profiles}"], os.path.join(out, "build-instrumented.log"))

    # 3. Training
    print("Training", flush=True)
    train(instrumented, profiles, args.jobs)
    raw = glob.glob(os.path.join(profiles, "*.profraw"))
    if not raw:
        fail("the training wrote no profiles")

    # 4. Merge
    merged = os.path.join(out, "merged.profdata")
    run([profdata, "merge", "-o", merged] + raw)

    # 5. Optimized build: with the profile of exactly this source and these flags
    # no function may lack a profile or have a different control flow.
    print("Optimized build", flush=True)
    optimized, messages = build(
        target, os.path.join(out, "build-optimized"),
        [f"-Cprofile-use={merged}", "-Cllvm-args=-pgo-warn-missing-function"],
        os.path.join(out, "build-optimized.log"))
    # Not the summary of cargo, "... generated N warnings"
    warnings = [line for line in messages.splitlines()
                if "warning" in line.lower() and not re.search(r"generated \d+ warnings?", line)]
    if warnings:
        fail(f"{len(warnings)} warnings, the profile does not match, see"
             f" {os.path.join(out, 'build-optimized.log')}:\n" + "\n".join(warnings[:5]))

    # 6. Bench signature
    bench = subprocess.run([optimized, "bench"], capture_output=True, text=True)
    found = re.search(r"Nodes searched\s*:\s*(\d+)", bench.stderr)
    if bench.returncode != 0 or not found:
        fail(f"bench failed with exit code {bench.returncode}:\n{bench.stderr[-2000:]}")
    nodes = found.group(1)
    expected = args.bench
    if not expected:
        log = subprocess.run(["git", "log", "-100", "--format=%B"], cwd=ROOT,
                             capture_output=True, text=True).stdout
        match = re.search(r"^\s*[Bb]ench[ :]+([1-9][0-9]{5,7})\s*$", log, re.M)
        if not match:
            fail("no \"Bench:\" in the git log, give the expected value with --bench")
        expected = match.group(1)
    if expected != nodes:
        fail(f"bench gives {nodes}, expected {expected}")

    result = os.path.join(out, "nayeem" + (".exe" if "windows" in target else ""))
    shutil.copy2(optimized, result)
    with open(merged, "rb") as f:
        digest = hashlib.sha256(f.read()).hexdigest()
    print(f"Bench {nodes} as expected")
    print(f"Profile {merged}, {len(raw)} files merged, SHA-256 {digest}")
    print(f"Result {result}")


if __name__ == "__main__":
    main()
