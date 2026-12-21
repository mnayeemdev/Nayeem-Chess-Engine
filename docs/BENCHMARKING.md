# Measuring speed and strength

Speed and strength are different questions. More nodes per second can make an engine
stronger, but only a match shows it. Rust, vector code or a newer compiler are not an
improvement of strength by themselves.

## Rules

1. **Say first what you expect.** Write the hypothesis, the baseline, the measurement and the
   criterion into the issue before the measurement starts, and do not change them afterwards.
2. **Compare one change at a time** with the commit before it, built with the same compiler
   and options.
3. **Same conditions**: computer, instruction set, Threads, Hash, network, tablebases,
   positions, time control. No other work on the computer.
4. **Keep the search equal.** A change for speed must not change `bench`. If it does, it is a
   change of the search and needs a match.
5. **Record failures too.** A rejected experiment stays in its issue with the numbers.

## Speed

```bash
python3 tests/speed.py <baseline> <changed engine> --rounds 20
```

The script alternates the engines and gives the median of the ratios within the rounds, with a
95 % interval, and also the start time and the memory. On processors with different kinds of
cores, bind the engines to the same fast ones with `--cpus`. Use `--threads 8 --hash 128` for
several threads, where the node counts vary and the interval is wider.

A change counts as faster if the whole interval is above 1. If it is close, repeat with more
rounds. For the search for bottlenecks, use a sampling profiler on `bench` and state its share
of the time before and after the change.

The state of 21 December 2026 is in [the description of the Rust engine](rust/README.md#speed).

## Strength

Use a match program that plays paired openings, for example
[fastchess](https://github.com/Disservin/fastchess) or Cute Chess.

| Setting | Value |
| --- | --- |
| Openings | Each one twice with exchanged colours, from a published set, in random order with a noted start value |
| Time control | Short: 10 s + 0.1 s with one thread. Then a longer one, or 8 threads. |
| Games at the same time | At most one per fast core, together with the threads of the engines |
| No regression | Sequential test with the bounds -3 and +1 Elo, 5 % error rates |
| Improvement | Sequential test with the bounds 0 and +2 Elo, 5 % error rates, at both time controls |

These bounds are proposals until the owner has confirmed them. Such a test usually needs
thousands to tens of thousands of games.

Report the number of games, wins, losses, draws, pairs, Elo with its interval, time control,
hardware, both commits, and every crash, illegal move and loss on time. A fixed number of games
gives only an estimate with an interval. "No significant difference" does not mean equal.

Changes of the search and of the evaluation are tested separately where possible. They stay in
branches of their own until the test has passed, and never go directly into a release.
Improvements for Stockfish itself belong to the Stockfish project, see
[CONTRIBUTING.md](../CONTRIBUTING.md).

## Stability

```bash
python3 tests/stability.py <C++ engine> <engine> --seconds 3600
```

plays complete games with a clock and checks every move with the C++ engine. It says nothing
about strength.
