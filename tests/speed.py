#!/usr/bin/env python3
"""Compares the speed of engines with paired measurements.

  python speed.py REFERENCE ENGINE... [--rounds N] [--depth N] [--threads N] [--cpus LIST]
                  [--simd LIST]

Every round runs "bench" once with each engine, in alternating order. The result is the
median of the ratios to the reference within the rounds, with a 95 % bootstrap interval.
--cpus binds the engines to processors, for example "4" or "0,2,4,6". This matters on
processors with different kinds of cores. Also prints the time from the start of the
program to "readyok", and the largest memory use. Close other programs before measuring.

If other programs cannot be closed, --cpus with one group of processors per engine, separated
by "/", for example "0/2" or "0,2,4,6/8,10,12,14", runs the engines of a round at the same
time, each on its own group, and rotates the groups from round to round. The engines then
share the load of other programs, and each group serves each engine equally often. The
ratio is then computed per full rotation, as the geometric mean of its rounds, so that a
faster group does not count. Use groups of the same kind of core.

--simd sets the environment variable NAYEEM_SIMD of each engine, separated by "/" in the
order of the engines, to compare the code for different processors, for example
"scalar/ssse3". An empty entry runs that engine without the variable. The script checks with
the command "compiler" that each engine uses the code it was given: a build for AVX-VNNI
ignores the variable. Only the build without target flags compiles the code as a processor
without AVX2 gets it.

With one thread, engines with equal search have equal node counts, so the ratio also
compares the time for the same work. A faster engine is not automatically a stronger one.
"""

import argparse
import concurrent.futures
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


# Values of NAYEEM_SIMD and the code that the engine names for them
SIMD = {"": None, "scalar": "scalar", "ssse3": "SSSE3", "avx2": "AVX2"}


def simd_list(text):
    entries = text.split("/")
    for entry in entries:
        if entry not in SIMD:
            choices = ", ".join(map(repr, SIMD))
            raise argparse.ArgumentTypeError(f"{entry!r} is not one of {choices}")
    return entries


def check_simd(engine, args, i):
    """Stops if engine i does not use the code that --simd gives it."""
    expected = SIMD[args.simd[i]]
    if expected is None:
        return
    output = subprocess.run(
        [engine, "compiler"], capture_output=True, text=True, env=environment(args, i), check=True
    ).stdout
    found = re.search(r"Instructions for the NNUE\s*: (.+)", output)
    found = found[1].strip() if found else "nothing"
    if found != expected:
        sys.exit(f"{engine} with NAYEEM_SIMD={args.simd[i]} uses {found}, not {expected}")


def environment(args, i):
    """The environment of engine i, with its entry of --simd as NAYEEM_SIMD."""
    env = {k: v for k, v in os.environ.items() if k.upper() != "NAYEEM_SIMD"}
    simd = args.simd[i] if args.simd else os.environ.get("NAYEEM_SIMD")
    if simd:
        env["NAYEEM_SIMD"] = simd
    return env


def launch(engine, args, cpus, i):
    command = [engine, "bench", str(args.hash), str(args.threads), str(args.depth)]
    process = subprocess.Popen(
        command,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
        text=True,
        env=environment(args, i),
    )
    bind(process, cpus)
    return process


def result(engine, process):
    output = process.communicate()[1]
    assert process.returncode == 0, f"{engine}: exit code {process.returncode}\n{output[-300:]}"
    nodes, nps = (int(re.search(rf"{t}\s*: (\d+)", output)[1]) for t in ("Nodes searched", "Nodes/second"))
    return nodes, nps


def together(engines, args, n):
    """One round with all engines at the same time, engine i on group (i + n) % k. The
    order of the starts rotates as well, so that no engine always starts first."""
    k = len(engines)
    processes = [None] * k
    try:
        for i in [(n + j) % k for j in range(k)]:
            processes[i] = launch(engines[i], args, args.cpus[(i + n) % k], i)
        # All outputs are read at the same time: an engine whose output filled the pipe
        # would otherwise wait inside its measured time until the engines before it ended
        with concurrent.futures.ThreadPoolExecutor(k) as pool:
            return list(pool.map(result, engines, processes))
    finally:
        for process in processes:
            if process is not None and process.poll() is None:
                process.kill()
                process.wait()


def start(engine, args, i):
    """Seconds until the engine is ready with its network, and memory in MB."""
    begin = time.perf_counter()
    process = subprocess.Popen(
        [engine], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, env=environment(args, i)
    )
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
    parser.add_argument(
        "--cpus", type=lambda s: [[int(c) for c in g.split(",")] for g in s.split("/")], default=[[]]
    )
    parser.add_argument("--simd", type=simd_list)
    args = parser.parse_args()
    engines = [str(pathlib.Path(e).resolve()) for e in args.engines]
    if args.simd and len(args.simd) != len(engines):
        parser.error("--simd needs one entry for each engine")
    for i, engine in enumerate(engines if args.simd else []):
        check_simd(engine, args, i)
    at_once = len(args.cpus) > 1
    if at_once and len(args.cpus) != len(engines):
        parser.error("--cpus needs one group of processors for each engine")
    if at_once and len({c for g in args.cpus for c in g}) != sum(map(len, args.cpus)):
        parser.error("the groups of processors must not overlap")
    if at_once and args.rounds % len(engines):
        parser.error("the number of rounds must be a multiple of the number of engines")

    starts = [[start(e, args, i) for _ in range(5)] for i, e in enumerate(engines)]
    results = [[] for _ in engines]
    for n in range(args.rounds):
        if at_once:
            for i, r in enumerate(together(engines, args, n)):
                results[i].append(r)
            continue
        order = list(range(len(engines)))
        for i in order[:: 1 if n % 2 else -1]:
            results[i].append(result(engines[i], launch(engines[i], args, args.cpus[0], i)))

    rng = random.Random(1)
    cpus = "/".join(",".join(map(str, g)) for g in args.cpus) or "any"
    mode = ", at the same time" if at_once else ""
    print(f"{args.rounds} rounds{mode}, bench {args.hash} {args.threads} {args.depth}, cpus {cpus}")
    for i, engine in enumerate(engines):
        if args.simd:
            engine = f"{engine} (NAYEEM_SIMD={args.simd[i] or 'unset'})"
        nps = [r[1] for r in results[i]]
        ratios = [a[1] / b[1] for a, b in zip(results[i], results[0])]
        if at_once:
            # One ratio per rotation of the groups, so that faster groups cancel out
            k = len(engines)
            ratios = [statistics.geometric_mean(ratios[j : j + k]) for j in range(0, len(ratios), k)]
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
