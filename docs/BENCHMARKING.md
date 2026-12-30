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

If a harness drops runs because other programs took processor time from them, set the limit for each
engine from its own usual processor time, not one limit for both. With several threads on short
searches Stockfish keeps fewer processors busy than the Rust engine (on 12 bench positions with
8 threads and 1,000,000 nodes, 6.4 against 7.1 of 8). A common limit then keeps mostly
Stockfish's fastest runs (fifteenth round of the
[performance review](rust/PERFORMANCE_REVIEW.md#fifteenth-round-hyperthreads-the-load-rule-and-held-out-positions)).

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

### Matches of 25 December 2026

Issue #78. The owner set a target of **+19.5 Elo head-to-head against official Stockfish**, with
the same network, equal time and equal hardware (3900 × 0.005). An Elo difference depends on the
rating pool, so it is used as a fixed difference, not as a percentage. These matches test the
target; they do not assume it.

**The plan.** It was written down before the first game and changed three times:
- twice before the first game: fewer games at the same time, because agents of this round
  profiled on two of the processors; and, after an independent review of the plan, its own
  opening seed for every run, the candidate for Stockfish fixed in advance, and fastchess's SPRT;
- once after M0 was stopped (see "Segments"), when the interim score of its first part had been
  seen (fastchess prints it every 50 games). This change concerned only how the runs were played:
  segments with their own seeds, and the SPRT of S1 checked after each segment of 100 games with a
  script of the session instead of by fastchess. Sizes, bounds and the choice of the candidate
  stayed as planned.

M0's segments had other sizes than the change named. They are recorded only in a note added to
the plan after all runs, which says they were chosen before each segment from the number of pairs
still missing.

Plan, engines, PGN and logs are in `dist/strength-r7-20261225/`, outside Git; the load record of
the first part of M0 is there too, the later one in `dist/perf-round7-20261225/pair/load-r7a.csv`.

| Setting | Value |
| --- | --- |
| Computer | Intel Core i9-14900HX, Windows 11. Programs of the owner kept running: LM Studio's `llama-server` (25 GB of memory; idle at first, up to 12 logical processors during S1), the WSL virtual machine (14 GB), a ChessBase session; free memory 0.4 to 5 GB. |
| Rust engine | `67afdeb2` (11.0.3-dev), rustc 1.100.1, `-C target-cpu=x86-64-v3 -C target-feature=+avxvnni`, SHA-256 `747d8f1b…` |
| Stockfish | official `eddeb1ef`, GCC 16.2.0, `make profile-build ARCH=x86-64-avxvnni COMP=mingw`, SHA-256 `e5068365…` |
| Network | `nn-c4ea7c94357a.nnue` in both, bench 2812857 |
| Candidates | Rust builds of local experiment branches, each changing the C++ and the Rust engine in the same way (they still search alike, but no longer like Stockfish; checked against the patched C++ engine with `tests/differential.py` for c1 and c3, by the bench of the author's branch for c2): c1 = Stockfish pull request 7438 by Benjamin Rockstad (open), bench 2440827; c2 = branch `blending_node_type3` by Stefan Geschwentner (not merged), bench 2379584; c3 = c1 + c2 + `se-node-count-v2` by Jost Triller + `lmr_ttupper` by Fabian Fichter, bench 2216479. Each passed Fishtest's short time control on its author's base; the four were never tested together. |
| Match program | fastchess 1.8.3-alpha (`d7b47e8`) |
| Openings | `UHO_Lichess_4852_v1.epd`, random order, each opening twice with exchanged colours, its own seed for every run and segment. No book of the engines. |
| Time control | 10 s + 0.1 s, `Move Overhead` 100 ms for both engines, 1 thread, Hash 16 MB, no pondering. With this overhead the engines use almost none of the increment, so the games are shorter than Fishtest's short time control, and changes that act only at higher depth may gain less here. |
| Games at the same time | 5 in the first part of M0 (logical processors 2, 6, 10, 12, 14), then 6 (2, 4, …, 12), one per performance core |
| Adjudication | Only resignation at 10 pawns for 4 moves by both engines; draws only by the rules |

**Segments.** After 277 games the memory guard of the session that ran the matches stopped M0,
together with fastchess and its engines, because the computer was short of memory. From then on
every run was played in segments of about 8 minutes, each started and awaited by the session:
- M0: 66 and 94 games, chosen so that the complete pairs add up to the planned 500;
- the other runs: 100 games.

Each segment has its own opening seed, so another segment can draw the same opening again. Only
complete pairs count: the one game of M0 whose partner was lost is left out. The plan named
segments of 72 games for M0; the sizes actually used are noted in it.

Results, Elo of the first engine with its 95 % interval from the pairs:

| Run | Games | Wins, draws, losses | Pairs with 0, ½, 1, 1½, 2 points | Elo | Speed inside the games |
| --- | --- | --- | --- | --- | --- |
| M0. Rust against Stockfish | 1,000 | 258, 468, 274 | 1, 109, 295, 95, 0 | −5.6 (−15.4 to +4.3) | 0.941 |
| P1. c1 against Rust | 400 | 120, 176, 104 | 1, 40, 101, 58, 0 | +13.9 (−3.2 to +31.1) | 1.008 |
| P2. c2 against Rust | 400 | 111, 182, 107 | 0, 45, 106, 49, 0 | +3.5 (−13.0 to +20.0) | 1.001 |
| P3. c3 against Rust | 400 | 101, 206, 93 | 0, 47, 98, 55, 0 | +6.9 (−10.2 to +24.2) | 1.020 |
| S1. c3 against Stockfish, SPRT 0 against +19.5 | 200 | 46, 101, 53 | 0, 24, 59, 17, 0 | stopped: H0 accepted | 0.953 |

No run had a loss on time, a crash, an illegal move or a disconnection.

- **M0:** the Rust engine is between −15 and +4 Elo of Stockfish at this time control. Inside the
  games it searched 94 % of Stockfish's nodes per second (0.90 to 0.97 in windows of four
  minutes, without a relation to the recorded load). That is less than the 96.4 % measured on positions
  from these games outside the match (see the
  [seventh round of the performance review](rust/PERFORMANCE_REVIEW.md#seventh-round-after-the-update-to-stockfish-eddeb1ef)).
- **Pilots P1 to P3:** each candidate against the unchanged Rust engine, 400 games. They only
  catch gross errors (about ±17 Elo). None was rejected: no failure, and every upper bound is above
  0. None shows a gain either: every interval contains 0.
- **S1:** c3 against Stockfish, the candidate chosen before the pilots. Sequential test with the
  bounds 0 and +19.5 Elo (logistic), 5 % error rates, pentanomial, checked after each segment of
  100 games. After 200 games the log-likelihood ratio was −3.49, below −2.94: **H0 accepted**, so
  the test rejected +19.5 Elo for c3, at its error rates of 5 %. The score of a run stopped by a sequential test is
  biased; for the record it was 48.25 % (−12.2 Elo, −33.9 to +9.5).
- **S2,** the confirmation run of 4,000 games planned in case S1 accepted +19.5, was not played.

**+19.5 Elo against Stockfish was not shown, and was rejected for c3.** None of the candidates is
proven to gain anything. They stay on local experiment branches and outside `master` and the
releases.

Number of games for such questions, estimated in the plan from the pairs of match B of 22
December; the pairs of M0 vary about 12 % less, which lowers these numbers by about as much:
- about 1,000 games to tell 0 from +19.5 with 5 % error rates;
- about 12,300 games to show a lower bound of +19.5 if the true value were +25;
- 38,000 to 62,000 games on average for a sequential test between 0 and +2 Elo, the usual size
  of an accepted search change.

At the rate of these matches, about 700 games an hour with six at a time, that is about 1.5, 18
and 55 to 90 hours of the computer.

### Matches of 25 December 2026, afternoon

Issue #78, second round of the target of +19.5 Elo against Stockfish `eddeb1ef` with the same
network. Stockfish's `master` moved at 13:08 local time (UTC+05:30), 39 minutes before the first
game, to a new default network; the plan records it in a note written after the first game. These
matches stay at `eddeb1ef` and `nn-c4ea7c94357a.nnue`, as #78 defines the target, so every result
here is against Stockfish `eddeb1ef`, not the current Stockfish.

**The plan** was written down before the first game, after a proposal that estimated the
expected gains first.
- **Two corrections before the first game,** after an independent review: the folder the runner
  wrote into, and the rule for interrupted segments (their complete pairs count).
- **Notes after the first game:** one records that Stockfish moved and that the round stays at
  `eddeb1ef`; dated corrections fix times that had been written wrongly in the plan. None changes
  the test.

Plan, engines, PGN and logs are in `dist/strength-r8-20261225/`, outside Git.

**The candidate.**
- **What it is:** one candidate, chosen before any game: `c-combo`, four Stockfish patches that
  are not merged:
  - "Remove minor corrhist" by SanityEclipse000;
  - "Scale reduction compensation with the size of the parent reduction" by CoderProandTester;
  - pull request 7438 by Benjamin Rockstad, which was also in c1 and c3 of the morning;
  - `se-node-count-v2` by Jost Triller, which was also in c3.
- **Why these:**
  - the patches were ranked by their expected gain, estimated from their Fishtest results with a
    correction for tests that stop early (fitted to 160 recent Fishtest tests);
  - three passed a test at Fishtest's long time control (one with non-regression bounds), and the
    fourth was slightly positive in one still running (+0.65 Elo, −0.04 to +1.34);
  - each acts on a different mechanism.
- **Changed in both engines:** in the C++ and the Rust engine alike, checked with
  `tests/differential.py` (400 positions searched, 369 with time) against the patched C++ engine,
  and with `tests/nayeem.py`.
- **Expected:** about +3 Elo against the Rust engine (0 to +6) and about −2 against Stockfish
  (−14 to +10).

| Setting | Value |
| --- | --- |
| Rust engine | `ef2a1f87` (11.0.3-dev, with the code of the seventh performance round), built as in the morning (rustc 1.100.1, `x86-64-v3` + AVX-VNNI), SHA-256 `a626c988…` |
| Stockfish | the same program as in the morning, SHA-256 `e5068365…` |
| Candidate | `c-combo` from the local branch `exp/r8-elo-combo` (`b4840cba`), bench 3205391, SHA-256 `4c881905…` |
| Games at the same time | 6, on logical processors 2, 4, …, 12. Programs of the owner kept running: a ChessBase session with engines, from 14:42 also a backup job, the WSL virtual machine; free memory 2.6 to 5.5 GB |
| Everything else | as in the morning: fastchess 1.8.3-alpha, `UHO_Lichess_4852_v1.epd` with exchanged colours, 10 s + 0.1 s, `Move Overhead` 100 ms, 1 thread, Hash 16 MB, resignation only at 10 pawns for 4 moves by both engines |
| Segments | 100 games each, opening seed 8000100 + segment for P-combo, 8000400 + segment for S |

| Run | Games | Wins, draws, losses | Pairs with 0, ½, 1, 1½, 2 points | Elo | Speed inside the games |
| --- | --- | --- | --- | --- | --- |
| P-combo. c-combo against Rust | 400 | 100, 219, 81 | 0, 38, 105, 57, 0 | +16.5 (+0.1 to +33.0) | 1.012 (1.004 to 1.020) |
| S. c-combo against Stockfish, SPRT 0 against +19.5 | 200 | 48, 98, 54 | 0, 24, 58, 18, 0 | stopped: H0 accepted | 0.955 (0.944 to 0.966) |

No game was lost on time, and there was no crash, illegal move or disconnection.

- **P-combo:** a pilot that could only catch gross errors. Its rules (no failure, upper bound
  above 0) let S run; its score was not to choose anything.
  - The interval just excludes 0, but +16.5 is far above the +3 that the evidence for the four
    patches gives. A pilot of 400 games has an interval of about ±16 Elo.
  - This is not counted as a shown gain; the number of games to show +3 is given below.
- **S:** sequential test against Stockfish with the bounds 0 and +19.5 Elo (logistic), 5 % error
  rates, pentanomial, checked after each segment of 100 games.
  - After 200 games the log-likelihood ratio was −3.13, below −2.94: **H0 accepted**. The test
    rejected +19.5 Elo for c-combo at its error rates of 5 %.
  - The score of a run stopped by such a test is biased; for the record it was 48.5 % (−10.4
    Elo, −32.5 to +11.6).
- **S2,** a confirmation run of 4,000 games in case S accepted +19.5, was not played.
- **No second candidate** was tested against Stockfish, so that no candidate is tested until one
  wins by chance. Over the two rounds, the chance that one of the two tests would have accepted
  +19.5 by mistake, if the true value were 0, was at most about 10 % (5 % for each); the plan's
  simulation of S gives 2.7 % for one test, about 5 % for two. A claim would also have needed the
  confirmation run S2.

**+19.5 Elo against Stockfish was not shown, and was rejected for c-combo as for c3.** Search
patches of this size are expected to give about +1 Elo each at this time control. Measuring such
a gain to ±3 Elo would need about 11,000 games for each patch, and a sequential test between 0 and
+2 Elo 38,000 to 62,000. The candidates stay on local experiment branches and outside `master`
and the releases.

### Matches of 25 December 2026, evening

Issue #78, third round of the target of +19.5 Elo against the matching Stockfish. Both engines
were first updated to Stockfish `081a29c1` with its new network `nn-36f9fbc7c134.nnue` (#83,
#84, #85), so these matches are against official Stockfish `081a29c1`.

**The plan** was saved before any game, after a proposal that estimated the expected gains from
public evidence first. It expected about +3 Elo (0 to +6) for the candidate against the unchanged
Rust engine and 0 to −3 against Stockfish, so the chance that +19.5 was real was far below 1 %.
The round was run to test the best available candidate in a bounded way, not because success
was expected.
- **Two stages, fixed in advance:** stage 1, 600 games of the candidate against the unchanged
  Rust engine; stage 2, a sequential test against Stockfish (0 against +19.5 Elo, 5 % error
  rates, at most 2,000 games), only if stage 1 reached at least +10 Elo. A confirmation run of
  4,000 games would have needed the owner's approval.
- **No fallback candidate** and no exchange of components after the first game.
- **Corrections and notes** in the plan are dated. The first line said that the plan came before
  the candidate was built; its parts were already being built, but no match engine and no game
  existed. The engines, their SHA-256 and the load were added before the first game.

Plan, engines, PGN and logs are in `dist/strength-r9-20261225/`, outside Git.

**The candidate.**
- **What it is:** `c9`, three Stockfish patches that are not merged and were not tested in the
  earlier rounds:
  - "Use quiet history for quiet-check SEE pruning margin" by tobi437a;
  - a bonus in the move ordering for quiet moves that safely attack a more valuable piece
    (attempt 3), by mike-vel (feeling4vibes on Fishtest);
  - "Skip the root re-search after a fail high" by Benjamin Rockstad (Benroc1, Benroc on
    Fishtest, committed as AnvilFx).
- **Evidence:** the first passed Fishtest's short time control with the bounds 0.5 and 2.5
  (+1.60 Elo, +0.55 to +2.66) and was at +0.26 (−0.92 to +1.43, LLR −1.09) in a test at the
  long time control that was still running; the other two were positive in tests at the short
  time control that had not finished (+2.73 and +4.17, with wide intervals; the second had made
  no progress since 24 December). A check just before the build found none of them rejected.
- **Changed in both engines:** the authors' C++ changes unmodified, ported to Rust by hand. After
  each patch the C++ and the Rust bench were equal; two of them, applied alone to Stockfish
  `eddeb1ef` with its network, give the bench of their authors' tests. `tests/differential.py`
  passed every part (with tablebases), `tests/nayeem.py` 25 of 25 for both engines.

| Setting | Value |
| --- | --- |
| Rust engine | built from `0556e29b` (#85), whose code is that of `master` `b71527db` (Stockfish `081a29c1`), rustc 1.100.1, `x86-64-v3` + AVX-VNNI, bench 2753196, SHA-256 `400dcaf6…` |
| Stockfish | official `081a29c1`, GCC 16.2 `profile-build ARCH=x86-64-avxvnni`, bench 2753196, SHA-256 `cee5125e…` |
| Candidate | `c9` from the local branch `exp/r9-elo-c9` (`d17d994c`), bench 1593416, SHA-256 `237cf3a2…` |
| Games at the same time | 6, on logical processors 2, 4, …, 12. Programs of the owner kept running, among them the WSL virtual machine. Its load was sampled only outside the games: 5.4 logical processors at the start of P9 (1.3 two minutes earlier), 4.5 to 5.7 between the runs, 5.5 to 7.4 just after them, and up to 9.5 earlier in the evening. Free memory at the start 5.7 GB |
| Everything else | as in the earlier rounds: fastchess 1.8.3-alpha, `UHO_Lichess_4852_v1.epd` with exchanged colours, 10 s + 0.1 s, `Move Overhead` 100 ms, 1 thread, Hash 16 MB, resignation only at 10 pawns for 4 moves by both engines |
| Segments | 100 games each, opening seed 9000100 + segment for P9, 9000300 + segment for R9 |

| Run | Games | Wins, draws, losses | Pairs with 0, ½, 1, 1½, 2 points | Elo | Speed inside the games |
| --- | --- | --- | --- | --- | --- |
| P9. c9 against Rust | 600 | 149, 306, 145 | 0, 71, 156, 71, 2 | +2.3 (−11.6 to +16.2) | 0.916 (0.908 to 0.924) |
| R9. Rust against Stockfish, for the record | 400 | 107, 186, 107 | 1, 45, 107, 47, 0 | 0.0 (−16.7 to +16.7) | 0.965 (0.956 to 0.973) |

No game was lost on time, and there was no crash, illegal move or disconnection.

- **P9 (stage 1):** none of the rejection rules applied, but +2.3 Elo is below the gate of +10,
  so **stage 2 was not run**. The result agrees with the expected +3, but 600 games cannot tell
  +3 from 0.
  - `c9` searched 8.4 % fewer nodes per second than the Rust engine inside the games. This is
    not necessarily a cost in time: nodes per second also depend on the shape of the search, and
    root-lazyfh drops re-searches whose nodes are cheap. The Fishtest results include the speed
    effect of the authors' C++ patches; whether the Rust port costs more was not measured.
- **R9:** the Rust engine against Stockfish `081a29c1`, planned as a reference that decides
  nothing. Equal score; the interval of ±17 Elo does not show a difference in either direction.
  Inside these games the Rust engine searched 96.5 % of Stockfish's nodes per second.

**+19.5 Elo against Stockfish was not shown.** In three rounds no candidate came close: c3 and
c-combo were rejected by sequential tests, and c9 did not reach the gate for one. On the public
evidence no search patch, alone or combined, is expected to give more than a few Elo, so the
target is very unlikely to be reached this way (the plan put the chance far below 1 %). As the
plan required, the route "search patches against +19.5" is closed for this round. A proposal,
not part of the plan: start a further round only with a candidate whose expected gain against
Stockfish is at least +10 Elo. The candidate stays on a local experiment branch, outside `master`
and the releases.

## Stability

```bash
python3 tests/stability.py <C++ engine> <engine> --seconds 3600
```

plays complete games with a clock and checks every move with the C++ engine. It says nothing
about strength.
