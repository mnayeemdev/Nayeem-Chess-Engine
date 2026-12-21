#!/usr/bin/env python3
"""Lets an engine play complete games against itself with a clock.

  python stability.py REFERENCE ENGINE [--seconds N] [--jobs N] [--time S] [--increment S]

The reference engine only says which moves are legal. The test fails if the engine
crashes, does not answer, plays an illegal move or loses on time. It keeps one process
for many games and changes Threads, Hash and pondering between them. It says nothing
about playing strength.
"""

import argparse
import collections
import concurrent.futures
import pathlib
import random
import time

from differential import START, Engine, chess960_fen, legal_moves, position


def draw(reference):
    fen = next(line for line in reference.ask("d") if line.startswith("Fen: ")).split()
    return fen, int(fen[5]) >= 100


def play(engine, reference, rng, args, chess960):
    fen = chess960_fen(rng) if chess960 else START
    clock = {0: args.time, 1: args.time}
    moves, seen, ponder, slowest = [], collections.Counter(), None, 0.0
    # A few random moves give different games
    for ply in range(400):
        legal = legal_moves(reference.ask(position(fen, moves), "go perft 1"))
        state, fifty = draw(reference)
        seen[" ".join(state[1:5])] += 1
        if not legal:
            return "no legal moves", ply, slowest
        if fifty or max(seen.values()) >= 3:
            return "draw", ply, slowest
        if ply < 6:
            moves.append(rng.choice(legal))
            continue
        side = ply % 2
        times = [int(1000 * clock[0]), int(1000 * clock[1])]
        inc = int(1000 * args.increment)
        go = f"wtime {times[0]} btime {times[1]} winc {inc} binc {inc}"
        begin = time.perf_counter()
        best = engine.search(position(fen, moves), f"go {go}")[-1].split()
        used = time.perf_counter() - begin
        assert best[1] in legal, f"illegal move {best[1]} in {position(fen, moves)}"
        assert used <= clock[side], f"lost on time, {used:.3f} s of {clock[side]:.3f} s"
        slowest = max(slowest, used)
        clock[side] += args.increment - used
        moves.append(best[1])
        if len(best) > 3 and rng.random() < 0.1:
            # A ponder search that is ended by a hit or by another move
            engine.send(position(fen, moves + [best[3]]), f"go ponder {go}")
            time.sleep(0.01)
            engine.send(rng.choice(["ponderhit", "stop"]), "stop")
            engine.read_until("bestmove")
    return "400 plies", ply, slowest


def work(args, seed, end):
    rng = random.Random(seed)
    chess960 = seed % 4 == 3
    options = [("UCI_Chess960", str(chess960).lower())]
    engine, reference = Engine(args.engine, options), Engine(args.reference, options)
    results = []
    while time.time() < end:
        engine.send(
            f"setoption name Threads value {rng.choice([1, 1, 2, 4])}",
            f"setoption name Hash value {rng.choice([1, 16, 64])}",
            "ucinewgame",
        )
        results.append(play(engine, reference, rng, args, chess960))
    engine.close()
    reference.close()
    assert engine.process.returncode == 0, f"exit code {engine.process.returncode}"
    return results


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("reference")
    parser.add_argument("engine")
    parser.add_argument("--seconds", type=float, default=50, help="no new games after this time")
    parser.add_argument("--jobs", type=int, default=8, help="games at the same time")
    parser.add_argument("--time", type=float, default=1.0)
    parser.add_argument("--increment", type=float, default=0.01)
    args = parser.parse_args()
    args.reference = str(pathlib.Path(args.reference).resolve())
    args.engine = str(pathlib.Path(args.engine).resolve())
    end = time.time() + args.seconds
    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        jobs = [pool.submit(work, args, seed, end) for seed in range(args.jobs)]
        games = [game for job in jobs for game in job.result()]
    ends = collections.Counter(game[0] for game in games)
    print(f"{len(games)} games, {sum(game[1] for game in games)} plies, {dict(ends)}")
    print("no crash, illegal move or loss on time")


if __name__ == "__main__":
    main()
