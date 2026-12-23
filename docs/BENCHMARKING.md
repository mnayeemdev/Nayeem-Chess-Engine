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

If other programs keep running, the engines one after the other see different loads, and two
identical executables can differ by 3 %. Then run them at the same time, each on its own
processors, with one group per engine separated by `/`:

```bash
python3 tests/speed.py <baseline> <changed engine> --rounds 40 --cpus 0/2
python3 tests/speed.py <baseline> <changed engine> --rounds 20 --threads 4 --hash 64 --cpus 0,2,4,6/8,10,12,14
```

The groups change places every round. Check the method first with two copies of the same
executable: the interval must contain 1.

The code for other processors runs on this one too: `--simd` sets `NAYEEM_SIMD` for each
engine, in the order of the engines. This compares, for example, the scalar and the SSSE3
code of the network in the same executable:

```bash
python3 tests/speed.py nayeem.exe nayeem.exe --simd scalar/ssse3 --rounds 40 --cpus 0/2
```

Use the build without target flags, as in the portable package: a build for AVX-VNNI ignores
`NAYEEM_SIMD`, and a build for AVX2 compiles the other code with AVX2 too. The script checks
with the command `compiler` that each engine uses the code it was given. Such a result holds
for this processor. A processor without AVX2 has other caches and another core, so the ratio
there can differ.

A change counts as faster if the whole interval is above 1. If it is close, repeat with more
rounds. For the search for bottlenecks, use a sampling profiler on `bench` and state its share
of the time before and after the change.

The state of 22 December 2026 is in [the description of the Rust engine](rust/README.md#speed),
the details in the [performance review](rust/PERFORMANCE_REVIEW.md#after-the-update-to-stockfish-358d1948).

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

### Matches of 22 December 2026

Issues #23 and #24. The plan was written down before the first game and changed twice: at
09:20 after A, before any result of B was read (see A), and at 10:40 while C was running,
after its first loss on time had been seen, to add C2 in addition to C (see C). Plan,
engines, PGN, logs and load record are in `dist/match-20261222/`, outside Git.

| Setting | Value |
| --- | --- |
| Computer | Intel Core i9-14900HX, Windows 11. A ChessBase session of the owner kept two engines loaded. They used about 4 logical processors during A, were busy for some minutes of B (see B) and idle otherwise; the load was recorded every 30 seconds. |
| C++ engine | `77b4fd0a` (#42), GCC 16.2.0, `make profile-build ARCH=native COMP=mingw`, SHA-256 `ab21baff…20eda9` |
| Rust engine | `bd484543` (#43), rustc 1.100.1, `x86_64-pc-windows-gnu`, `-C target-cpu=x86-64-v3 -C target-feature=+avxvnni`, SHA-256 `3376d16b…92195` |
| Both | Stockfish `358d1948`, `bench` 2363272, network `nn-f12a5c2e781c.nnue` |
| Match program | fastchess 1.8.3-alpha, built from `d7b47e8` |
| Openings | `UHO_Lichess_4852_v1.epd` of [official-stockfish/books](https://github.com/official-stockfish/books) (SHA-256 `7a7f6470…644a`), random order with the start value 20261222, each opening twice with exchanged colours. No book of the engines. |
| Time control | 10 s + 0.1 s, `Move Overhead` 100 ms (see A) |
| Threads and Hash | 1 thread with 16 MB, 8 threads with 64 MB. No pondering. |
| Games at the same time | One thread: 8, one per performance core (logical processors 0, 2, …, 14). Eight threads: 2; in C not bound, in C2 bound to logical processors 0 to 15 (see C). |
| Adjudication | Only resignation, when both engines report at least 10 pawns for 4 moves. No draw adjudication: draws only by the rules. |

The command of match B; the engine paths must be absolute:

```bash
fastchess -engine cmd=<Rust engine> name=rust -engine cmd=<C++ engine> name=cpp \
  -each tc=10+0.1 option.Threads=1 option.Hash=16 option.OwnBook=false option.Ponder=false \
        "option.Move Overhead=100" \
  -openings file=UHO_Lichess_4852_v1.epd format=epd order=random -srand 20261222 \
  -rounds 500 -repeat -concurrency 8 -use-affinity 0,2,4,6,8,10,12,14 \
  -resign movecount=4 score=1000 twosided=true \
  -pgnout file=B.pgn nodes=true nps=true -log file=B.log level=warn
```

With more than one thread per engine fastchess ignores `-use-affinity`. Then bind fastchess
itself, whose engines inherit the processors: on Windows for example
`start /affinity FFFF /b /wait fastchess.exe …` in `cmd`, which allows logical processors 0
to 15, or `taskset -c 0-15 fastchess …` on Linux. For C2 a small program set its own process
affinity to these processors and then started fastchess, which has the same effect.

Results, Elo of the first engine with its 95 % interval:

| Match | Games | Wins, losses, draws | Pairs with 0, ½, 1, 1½, 2 points | Elo | Losses on time | Crashes, illegal moves |
| --- | --- | --- | --- | --- | --- | --- |
| A. C++ against itself, `Move Overhead` 10 ms | 200 | 52, 53, 95 | 0, 22, 57, 21, 0 | −1.7 ± 22.4 | **2** | 0 |
| A2. C++ against itself | 200 | 58, 59, 83 | 0, 19, 63, 18, 0 | −1.7 ± 20.7 | 0 | 0 |
| B. Rust against C++, 1 thread | 1,000 | 237, 250, 513 | 0, 124, 266, 109, 1 | −4.5 ± 10.5 | 0 | 0 |
| C. Rust against C++, 8 threads, not bound | 100 | 23, 23, 54 | 0, 12, 27, 10, 1 | 0.0 ± 34.8 | **6**: Rust 2, C++ 4 | 0 |
| C2. Rust against C++, 8 threads, bound to logical processors 0 to 15 | 100 | 22, 25, 53 | 0, 12, 30, 7, 1 | −10.4 ± 32.7 | 0 | 0 |

- **A failed.** The C++ engine lost two games on time, by 4 ms and 43 ms, in fast endgames
  while the engines of the ChessBase session were busy; in the second its last move ran at
  179,000 nodes per second, a third of its median of 541,000 in that game. A was kept and is
  reported. Before
  any result of B was read, B was stopped after four minutes, its files deleted unread, and
  `Move Overhead` was raised to 100 ms for both engines in all further matches.
- **A2 passed:** no loss on time, and the interval contains 0. The match runner works.
- **B:** the Rust engine is between −15 and +6 Elo of the C++ engine at this time control.
  That is an estimate, not a decision: it does not exclude a loss of more than 3 Elo. It does
  not show that both are equally strong. The ChessBase engines used 14 to 18 logical
  processors from 09:54:08 to 09:55:38 and 5 to 8 from 09:59:39 to 10:07:09; without the 118
  pairs that overlap 09:53:30 to 10:07:30, B gives −5.0 (−16.7 to +6.7). In A2 they were idle,
  in A they used about 4.
- **C failed:** six losses on time, four of the C++ engine and two of the Rust engine, by 15
  to 125 ms. The plan bound each game to 8 logical processors, but fastchess switches its
  affinity off when an engine has more than one thread (`affinity_manager.hpp`: `if (tpe > 1)
  use_affinity_ = false;`). The engines could therefore run on all 32 logical processors,
  including the efficiency cores. The four lost moves that the PGN records (in two games the
  loss is attached to the opponent's last move) ran at about a quarter of the usual speed,
  and such collapses (a move of at least 0.3 s under 30 % of the engine's median speed in that
  game) hit 301 of 7,395 moves of the C++ engine and 282 of 7,395 of the Rust engine, against
  at most 37 of about 77,000 in B. The ChessBase engines were idle during C. Both engines were
  affected alike, so the cause lies in the setup, not in one engine: the missing binding. How
  exactly it slows the engines was not established; with the same number of engine threads
  the computer was about 35 % busy during C and about 60 % during C2, so the unbound engines
  got less processor time. C is reported as it is; C2 repeats it with the binding.
- **C2 passed:** no loss on time, crash or illegal move, and one collapse of speed in 16,174
  moves. The binding removes the problem of C. With 100 games its Elo, −10.4 ± 32.7, says
  little. Inside its games the Rust engine searched 0.905 (0.892 to 0.919) of the nodes per
  second of the C++ engine.
- Draws in B: 323 by repetition, 94 by insufficient material, 69 by the fifty-move rule, 27
  by stalemate. 484 games were resigned at 10 pawns, 3 ended in mate. Every game had at least
  40 plies after the opening position.
- Inside the games of B the Rust engine searched 0.921 (0.916 to 0.926) of the nodes per
  second of the C++ engine, paired by game; the same measurement gives 1.006 (0.993 to 1.018)
  for the two C++ engines of A2.

**The sequential test for a stable release has not been played.** On 22 December 2026 the
owner decided to release 11.0.0 without it, to keep B as preliminary evidence, and to accept
C2 as the check for crashes and losses on time with eight threads; C stays reported as it
is. For a later test: with the bounds −3 and +1
Elo (logistic) and 5 % error rates, Wald's approximation with the variance of the pairs of B
gives an average of about 9,500 games when the true difference is at a bound and 15,500 near
the middle. At the rate of B, about 960 games an hour, that is 10 to 16 hours of the whole
computer. Stopping rule: stop when the log-likelihood ratio leaves −2.94 to +2.94 (fastchess
`-sprt elo0=-3 elo1=1 alpha=0.05 beta=0.05 model=logistic`; without `model=logistic`
fastchess uses normalized Elo, about twice as large here), and without a result after 30,000
games. Two questions are the owner's (#23):
whether to confirm the bounds, and whether the test is played on equal clocks, which also
counts the lower speed, or with 8.6 % more time for the Rust engine (1 / 0.921), which counts
only the loss "beyond the difference in speed" of the [condition](rust/README.md#before-a-stable-release).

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
