#!/usr/bin/env python3
# Nayeem Chess Engine, Rattle dialect prototype.
# Copyright (C) 2026 Mohamed Nayeem
# Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

"""Compares the Rattle prototype's perft program with a reference engine.

For each position of tests/perft.sh, it runs "go perft <depth>" in the
reference engine and then in the prototype, never both at once, and compares
the whole output block: every "<move>: <count>" line in order, the empty line,
"Nodes searched: <total>" and the empty line after it. At the depths of
tests/perft.sh it also checks the total that the script expects.

With keys on (the default), it then compares the "Fen:", "Key:" and
"Checkers:" lines of the command "d" in the start position of each test, after
each legal first move and after each legal pair of moves.

Standard library only. Exit status 0 if everything matches, 1 otherwise.

    python3 perft_check.py --reference <engine> --prototype <perft program>
"""

import argparse
import os
import pathlib
import re
import subprocess
import sys
import time

# The runs of tests/perft.sh: position command, depth, expected total, Chess960. Read from the
# script itself, as tests/differential.py does, so that both always use the same positions.
PERFT_SH = pathlib.Path(__file__).resolve().parents[3] / "tests" / "perft.sh"
POSITIONS = [
    (text, int(depth), int(nodes), chess960 == "true")
    for text, depth, nodes, chess960 in re.findall(
        r'^run_test "(.*)" (\d+) (\d+) "(true|false)"', PERFT_SH.read_text(), re.MULTILINE
    )
]

MOVE_LINE = re.compile(r"^([a-h][1-8][a-h][1-8][nbrq]?): (\d+)$")


def run(engine, commands, timeout):
    """Runs one engine on the commands, which end with "quit", and returns its
    output lines without line ends and trailing spaces."""
    result = subprocess.run(
        [engine],
        input="\n".join(commands + ["quit"]) + "\n",
        capture_output=True,
        text=True,
        timeout=timeout,
    )
    return [line.rstrip() for line in result.stdout.splitlines()]


def perft_blocks(lines):
    """The perft outputs in the lines: for each, its lines from the first move
    line to the line after "Nodes searched", the moves with their counts, and
    the total."""
    blocks = []
    for i, line in enumerate(lines):
        if not line.startswith("Nodes searched: "):
            continue
        first = i
        if first > 0 and lines[first - 1] == "":
            first -= 1
        while first > 0 and MOVE_LINE.match(lines[first - 1]):
            first -= 1
        block = lines[first:i + 2]
        moves = [(m.group(1), int(m.group(2))) for m in map(MOVE_LINE.match, block) if m]
        blocks.append((block, moves, int(line.split()[2])))
    return blocks


def describe_difference(ref_moves, proto_moves):
    """The differences between two lists of (move, count), in words."""
    ref, proto = dict(ref_moves), dict(proto_moves)
    notes = []
    for name in ref:
        if name not in proto:
            notes.append(f"missing {name} ({ref[name]})")
        elif ref[name] != proto[name]:
            notes.append(f"{name}: reference {ref[name]}, prototype {proto[name]}")
    for name in proto:
        if name not in ref:
            notes.append(f"extra {name} ({proto[name]})")
    if not notes and [m for m, _ in ref_moves] != [m for m, _ in proto_moves]:
        notes.append("same moves and counts in another order")
    return notes


def setup(position, chess960):
    return (["setoption name UCI_Chess960 value true"] if chess960 else []) + ["isready"]


def with_moves(position, moves):
    return f"position {position} moves {' '.join(moves)}" if moves else f"position {position}"


def d_triples(lines):
    """The (Fen, Key, Checkers) lines of each output of "d"."""
    triples, current = [], []
    for line in lines:
        if line.startswith(("Fen: ", "Key: ", "Checkers:")):
            current.append(line)
            if line.startswith("Checkers:"):
                triples.append(tuple(current))
                current = []
    return triples


def root_moves(engine, position, chess960, lines_of_moves, timeout):
    """For each line of moves, the legal moves after it, by "go perft 1"."""
    commands = setup(position, chess960)
    for moves in lines_of_moves:
        commands += [with_moves(position, moves), "go perft 1"]
    blocks = perft_blocks(run(engine, commands, timeout))
    if len(blocks) != len(lines_of_moves):
        raise RuntimeError(f"{engine}: {len(blocks)} perft outputs for {len(lines_of_moves)} commands")
    return [[name for name, _ in moves] for _, moves, _ in blocks]


def check_keys(reference, prototype, position, chess960, timeout):
    """Compares "d" after no move, each first move and each pair of moves.
    Returns the number of positions compared and the differences."""
    first = root_moves(reference, position, chess960, [[]], timeout)[0]
    second = root_moves(reference, position, chess960, [[m] for m in first], timeout)
    lines = [[]] + [[m] for m in first] + [[m1, m2] for m1, after in zip(first, second)
                                           for m2 in after]
    commands = setup(position, chess960)
    for moves in lines:
        commands += [with_moves(position, moves), "d"]
    outputs = {}
    for name, engine in (("reference", reference), ("prototype", prototype)):
        outputs[name] = d_triples(run(engine, commands, timeout))
        if len(outputs[name]) != len(lines):
            return len(lines), [f"{name}: {len(outputs[name])} outputs of d for {len(lines)}"]
    problems = []
    for moves, ref, proto in zip(lines, outputs["reference"], outputs["prototype"]):
        if ref != proto:
            problems.append(f"after '{' '.join(moves)}': reference {ref}, prototype {proto}")
    return len(lines), problems


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", required=True, help="C++ or Rust engine")
    parser.add_argument("--prototype", required=True, help="perft program of the prototype")
    parser.add_argument("--standard-only", action="store_true", help="leave out Chess960")
    parser.add_argument("--depth-offset", type=int, default=0,
                        help="run each position this much below the depth of tests/perft.sh")
    parser.add_argument("--no-keys", action="store_true", help="leave out the comparison of d")
    parser.add_argument("--timeout", type=int, default=3600, help="seconds for one engine run")
    args = parser.parse_args()
    args.reference = os.path.abspath(args.reference)
    args.prototype = os.path.abspath(args.prototype)

    started = time.monotonic()
    failures = 0
    positions = [p for p in POSITIONS if not (args.standard_only and p[3])]
    print(f"reference: {args.reference}\nprototype: {args.prototype}\n")
    print(f"{'#':>2} {'960':>3} {'depth':>5} {'reference':>12} {'prototype':>12} {'perft.sh':>12}  result")
    total_nodes = 0
    for number, (position, full_depth, expected, chess960) in enumerate(positions, 1):
        depth = max(1, full_depth - args.depth_offset)
        commands = setup(position, chess960) + [f"position {position}", f"go perft {depth}"]
        outputs = {}
        for name, engine in (("reference", args.reference), ("prototype", args.prototype)):
            blocks = perft_blocks(run(engine, commands, args.timeout))
            outputs[name] = blocks[0] if len(blocks) == 1 else None
        problems = []
        ref, proto = outputs["reference"], outputs["prototype"]
        if ref is None or proto is None:
            problems.append("no single perft output from " +
                            " and ".join(n for n in outputs if outputs[n] is None))
        else:
            if ref[0] != proto[0]:
                problems += describe_difference(ref[1], proto[1]) or ["the text differs"]
            for name, (_, moves, total) in (("reference", ref), ("prototype", proto)):
                if sum(c for _, c in moves) != total:
                    problems.append(f"{name}: the counts do not add up to the total")
            if depth == full_depth and proto[2] != expected:
                problems.append(f"prototype total differs from tests/perft.sh ({expected})")
            total_nodes += proto[2]
        shown = (f"{expected:>12}" if depth == full_depth else f"{'-':>12}")
        ref_total = f"{ref[2]:>12}" if ref else f"{'?':>12}"
        proto_total = f"{proto[2]:>12}" if proto else f"{'?':>12}"
        verdict = "OK" if not problems else "DIFFERENT"
        print(f"{number:>2} {'yes' if chess960 else 'no':>3} {depth:>5} {ref_total} {proto_total} "
              f"{shown}  {verdict} ({len(ref[1]) if ref else 0} root moves)")
        for problem in problems:
            print(f"     {problem}")
        failures += bool(problems)

    if not args.no_keys:
        print("\nd after no move, each first move and each pair of moves:")
        compared = 0
        for number, (position, _, _, chess960) in enumerate(positions, 1):
            count, problems = check_keys(args.reference, args.prototype, position, chess960,
                                         args.timeout)
            compared += count
            print(f"{number:>2} {count:>6} positions  {'OK' if not problems else 'DIFFERENT'}")
            for problem in problems[:10]:
                print(f"     {problem}")
            failures += bool(problems)
        print(f"   {compared} outputs of d compared")

    print(f"\n{len(positions)} perft positions, {total_nodes} nodes counted by the prototype, "
          f"{'all equal' if failures == 0 else f'{failures} checks with differences'}, "
          f"{time.monotonic() - started:.0f} s in all")
    return 0 if failures == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
