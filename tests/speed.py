#!/usr/bin/env python3
"""Compares the speed of engines with paired measurements.

  python speed.py REFERENCE ENGINE... [--rounds N] [--depth N] [--threads N] [--cpus LIST]

Every round runs "bench" once with each engine, in alternating order. The result is the
median of the ratios to the reference within the rounds, with a 95 % bootstrap interval.
--cpus binds the engines to processors, for example "4" or "0,2,4,6". This matters on
processors with different kinds of cores. Also prints the time from the start of the
program to "readyok", and the largest memory use. Close other programs before measuring.

With one thread, engines with equal search have equal node counts, so the ratio also
compares the time for the same work. A faster engine is not automatically a stronger one.
"""

import argparse
import ctypes
import os
import pathlib
import random
import re
import statistics
import subprocess
import sys
import time


def bind(process, cpus):
    if not cpus:
        return
    if sys.platform == "win32":
        mask = ctypes.c_size_t(sum(1 << c for c in cpus))
        handle = ctypes.c_void_p(int(process._handle))
        if not ctypes.windll.kernel32.SetProcessAffinityMask(handle, mask):
            raise ctypes.WinError()
    else:
        os.sched_setaffinity(process.pid, cpus)


def peak_memory(process):
    """Largest memory use in MB, of a process that has not been waited for."""
    if sys.platform != "win32":
        status = pathlib.Path(f"/proc/{process.pid}/status").read_text()
        return int(re.search(r"VmHWM:\s*(\d+)", status).group(1)) / 1024
    counters = (ctypes.c_size_t * 9)()
    handle = ctypes.c_void_p(int(process._handle))
    size = ctypes.sizeof(counters)
    if not ctypes.windll.psapi.GetProcessMemoryInfo(handle, counters, size):
        raise ctypes.WinError()
    return counters[1] / 2**20


def bench(engine, args):
    command = [engine, "bench", str(args.hash), str(args.threads), str(args.depth)]
    process = subprocess.Popen(
        command, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True
    )
    bind(process, args.cpus)
    output = process.communicate()[1]
    assert process.returncode == 0, f"{engine}: exit code {process.returncode}\n{output[-300:]}"
    nodes, nps = (int(re.search(rf"{t}\s*: (\d+)", output)[1]) for t in ("Nodes searched", "Nodes/second"))
    return nodes, nps


def start(engine, args):
    """Seconds until the engine is ready with its network, and memory in MB."""
    begin = time.perf_counter()
    process = subprocess.Popen([engine], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    options = f"setoption name Threads value {args.threads}\nsetoption name Hash value {args.hash}\n"
    process.stdin.write(f"uci\n{options}isready\n")
    process.stdin.flush()
    while process.stdout.readline().strip() != "readyok":
        assert process.poll() is None
    seconds = time.perf_counter() - begin
    process.stdin.write("go depth 12\n")
    process.stdin.flush()
    while not process.stdout.readline().startswith("bestmove"):
        assert process.poll() is None
    memory = peak_memory(process)
    process.communicate("quit\n")
    return seconds, memory


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("engines", nargs="+", metavar="engine")
    parser.add_argument("--rounds", type=int, default=20)
    parser.add_argument("--depth", type=int, default=13)
    parser.add_argument("--threads", type=int, default=1)
    parser.add_argument("--hash", type=int, default=16)
    parser.add_argument("--cpus", type=lambda s: [int(c) for c in s.split(",")], default=[])
    args = parser.parse_args()
    engines = [str(pathlib.Path(e).resolve()) for e in args.engines]

    starts = [[start(e, args) for _ in range(5)] for e in engines]
    results = [[] for _ in engines]
    for n in range(args.rounds):
        order = list(range(len(engines)))
        for i in order[:: 1 if n % 2 else -1]:
            results[i].append(bench(engines[i], args))

    rng = random.Random(1)
    print(f"{args.rounds} rounds, bench {args.hash} {args.threads} {args.depth}, cpus {args.cpus or 'any'}")
    for i, engine in enumerate(engines):
        nps = [r[1] for r in results[i]]
        ratios = [a[1] / b[1] for a, b in zip(results[i], results[0])]
        samples = sorted(
            statistics.median(rng.choices(ratios, k=len(ratios))) for _ in range(2000)
        )
        nodes = {r[0] for r in results[i]}
        print(engine)
        print(f"  nodes          {nodes.pop() if len(nodes) == 1 else 'vary'}")
        print(f"  nodes/second   {statistics.median(nps):.0f} median")
        if i:
            print(
                f"  to reference   {statistics.median(ratios):.3f}"
                f" (95 %: {samples[50]:.3f} to {samples[-50]:.3f})"
            )
        print(f"  start          {1000 * statistics.median(s[0] for s in starts[i]):.0f} ms")
        print(f"  memory         {max(s[1] for s in starts[i]):.0f} MB")


if __name__ == "__main__":
    main()
