# Rust port

`rust/` contains Nayeem Chess Engine written in Rust. It is a translation of the C++ engine
in `src/`, which is derived from Stockfish. The translation has the same origin and the same
licence, the [GPL version 3](../../Copying.txt), and the credit for the ideas belongs to the
[Stockfish developers](../../AUTHORS).

**Status: released as 11.2.0 on 30 December 2026, at Stockfish `2d917461`, after 11.0.0 (22 December
2026), its speed update 11.0.1 (23 December 2026), 11.0.2 (24 December 2026) and 11.1.0 (27 December
2026). The owner decided to release them before all planned tests were done** (see
[Before a stable release](#before-a-stable-release)). The engine is complete and searches exactly
what the C++ engine searches. 11.0.0 was 3 to 10 % slower than the C++ engine, depending on
positions and threads; with one thread the code of 11.2.0, built for AVX-VNNI, reaches 95.6 to
98.5 % of the speed of official Stockfish `2d917461`, which is built with profile-guided
optimization, depending on the positions (11.1.0: 96.0 to 100.2 % of Stockfish `081a29c1`; 11.0.2:
95 to 97 % of Stockfish `a41917b9`; 11.0.1: 97 to 99 % of Stockfish `358d1948`); the packages of
11.2.0 were not timed. The goal of #19, 1 % more speed than Stockfish, is not reached. A first match
against the C++ engine gave no clear difference, but too few games to exclude a small loss. The C++
engine remains the reference and the fallback.

## What is written in Rust

Everything that runs: board, move generation, search, NNUE evaluation, hash table, threads,
time management, UCI, Syzygy probing and the PolyGlot book. The program contains no C++ code,
calls no C++ code and uses no third-party crate. It calls the operating system for memory,
memory-mapped files and the console. The neural network is data made by the Stockfish project
and is embedded unchanged.

| Module in `rust/src/` | C++ file in `src/` |
| --- | --- |
| `types`, `bitboard`, `attacks`, `zobrist` | `types.h`, `bitboard`, `attacks`, `zobrist.h` |
| `position`, `movegen`, `perft` | `position`, `movegen`, `perft.h` |
| `nnue/`, `evaluate` | `nnue/`, `evaluate` |
| `search`, `movepick`, `history`, `score` | `search`, `movepick`, `history.h`, `score` |
| `tt`, `timeman`, `thread`, `memory` | `tt`, `timeman`, `thread`, `memory` |
| `syzygy` | `syzygy/tbprobe` |
| `uci`, `options`, `engine`, `book`, `bench` | `uci`, `ucioption`, `engine`, `book`, `benchmark` |

The reference is the C++ engine at Stockfish `2f36050f` with the network `nn-68c2eb0df1cd.nnue`
(#67, #70, #76, #77, #84, #85, #93 to #96, #107 to #109, #111 to #113, #115 to #117). 11.2.0 was
made from it at Stockfish `2d917461` with the network `nn-36f9fbc7c134.nnue`; its source is `src/`
of the tag `v11.2.0`. 11.1.0 was made from it at Stockfish `081a29c1`; its source is `src/` of the
tag `v11.1.0`. 11.0.2 was made from the reference at Stockfish `a41917b9` (#54), tag
`nayeem-cpp-baseline-20261224`. 11.0.0 and 11.0.1 were made from the earlier reference, Stockfish
`358d1948`, tag `nayeem-cpp-baseline-20261222`. The preview v11.0.0-rc.1 was made from the earlier
reference, Stockfish `10aa82cd`, tag `nayeem-cpp-baseline-20261221`, described in
[CPP_BASELINE.md](CPP_BASELINE.md). Changes of Stockfish are collected in the
[ledger](../UPSTREAM_SYNC.md).

## Building

Install [Rust](https://rustup.rs). The version in `rust/rust-toolchain.toml` is then
downloaded by itself. The network has to be in `src/`:

```bash
cd src && sh ../scripts/net.sh && cd ../rust
cargo build --release --locked
```

The result is `target/release/nayeem`, or `nayeem.exe` on Windows. It runs on every 64-bit
Intel or AMD processor (on Windows from Windows 10 on, the minimum of Rust's target for
Windows) and uses SSSE3, AVX2 or AVX-VNNI for the network, the best that exists. For
processors with AVX2 and BMI2, which most have since about 2013, this build is a little
faster:

```bash
RUSTFLAGS="-C target-cpu=x86-64-v3" cargo build --release --locked
```

In PowerShell, set `$env:RUSTFLAGS = "-C target-cpu=x86-64-v3"` first.

A build with profile-guided optimization needs another Windows target and is described in
[PGO.md](PGO.md).

## Validation

All results are for the Rust engine against the C++ reference. Exact agreement is possible
because a search with one thread is deterministic. "Equal" means the complete text output,
without times and speeds. The numbers are the sum of several runs, up to Stockfish `10aa82cd`.
After the update to `358d1948` the parts of `tests/differential.py` were run again on 22
December 2026, with no difference: perft, 21,623 positions, the FENs, `eval` of 5,418 positions, 400 searches, 412
with clocks, 100 with Skill Level, the option changes and 2,000 positions with 5-piece
tablebases. After the update to `a41917b9` they were run again on 24 December 2026, with no
difference: perft, 21,721 positions, the FENs, `eval` of 5,305 positions, 400 searches, 424 with
clocks, 100 with Skill Level, the option changes and 2,000 positions with tablebases of up to 4
pieces. For the release of 11.0.2 they were repeated with the release build, with the AVX-VNNI
and with the SSSE3 code, with the same result (#63). For the release of 11.1.0 they were run on
27 December 2026 with the release build against the C++ engine of the same `src/` (Stockfish
`081a29c1`), with the AVX-VNNI and with the SSSE3 code, with no difference: perft, 21,550
positions, the FENs, `eval` of 5,799 positions, 400 searches, 481 with clocks, 100 with Skill
Level, the option changes and 2,000 positions with tablebases of up to 4 pieces (#91). For the
release of 11.2.0 they were run on 30 December 2026 with the release build against the C++ engine of
the same `src/` (Stockfish `2d917461`), with the AVX-VNNI and with the SSSE3 code, with no
difference and the same numbers of positions and searches (#102). For the update to Stockfish
`69c51ed5` they were run on 31 December 2026 with the AVX-VNNI build against the merged C++ engine,
with no difference: perft, 21,606 positions, the FENs, `eval` of 5,308 positions, 400 searches, 394
with clocks, 100 with Skill Level, the option changes and 2,000 positions with tablebases of up to 4
pieces (#107). For the updates to Stockfish `f520c97e` and `2f36050f` they were run on 2 January
2027 in the same way, with no difference and the same numbers (#111, #115).

| Check | Result |
| --- | --- |
| `bench` | 2565935 nodes, as in C++, on Windows and Linux (2828018 from `885b970b` to `f520c97e`, 2753049 at `69c51ed5`, 2753196 from `ab8e6a6d` to `2d917461`, 2812857 from `9cc0b3d5` to `eddeb1ef`, 2363272 up to `358d1948`, 2253975 up to `10aa82cd`) |
| The same with scalar, SSSE3, AVX2 and AVX-VNNI code | 2565935 each |
| Perft, 7 standard and 13 Chess960 positions | Equal, 13,237,177,237 nodes |
| Positions of random games, standard and Chess960: moves, FEN, keys, repetitions, `d` | Equal, 5,412 positions |
| 18 valid and 24 invalid FENs | Equal, also the error exits |
| `eval` with all parts of the evaluation | Equal, 5,263 positions |
| Searches with depth, nodes, MultiPV, `searchmoves`, `mate` | Equal, 380 searches |
| Time management, with `nodestime` | Equal, 1,144 searches with clocks |
| Skill Level and UCI_Elo, up to the random choice of the move | Equal, 500 searches |
| Searches after changes of options | Equal, 13 changes, 78 searches |
| Syzygy, 3 and 4 pieces, with and without DTZ files | Equal, 2,800 positions, with searches for about a third of them |
| Syzygy with 5 pieces, 5 tables with WDL and DTZ, among them KPPvKP | Equal, 4,300 positions. Tested after the preview was built. |
| Syzygy with 5 pieces, 24 tables with WDL and DTZ, 5 of them with pawns on both sides (KBPvKP, KNPvKP, KPPvKP, KQPvKP, KRPvKP), `Syzygy50MoveRule`, `SyzygyProbeLimit` | Equal, 10,000 positions with up to 5 pieces, about half of them from the 24 tables, 22 December 2026 (#15) |
| Damaged tablebase files | Same exit codes for 60 sets of files, no crash or hang |
| Incremental evaluation against a computation from the start | Equal, unit test |
| `tests/nayeem.py`, UCI and opening book | All 26 tests pass |
| Upstream `tests/instrumented.py` | All 110 tests pass (CI, Linux) |
| Assertions and overflow checks | Unit tests and `bench` pass |
| ThreadSanitizer | No report: `bench` with 4 threads, all instrumented tests, book tests |
| Complete games with a clock, 1 to 4 threads, moves checked by the C++ engine | 107 games and 16,151 plies without crash, illegal move or loss on time |
| The same at Stockfish `358d1948`, 20 minutes, 4 games at a time on the performance cores, 22 December 2026 | 1,649 games and 243,995 plies without crash, illegal move or loss on time |
| Random `go`, `stop`, `ponderhit` and option changes | 3,166 searches, one `bestmove` each |

Repeat them with

```bash
cargo test --release
python3 ../tests/nayeem.py target/release/nayeem
python3 ../tests/differential.py <C++ engine> target/release/nayeem --syzygy <tables>
python3 ../tests/stability.py <C++ engine> target/release/nayeem
```

The [workflow](../../.github/workflows/nayeem.yml) runs most of them for every pull request.

## Speed

Intel Core i9-14900HX, Windows 11, 22 December 2026, both engines at Stockfish `358d1948`.
The engines ran one at a time on the same performance cores, in 12 paired rounds. The C++
engine is compiled with GCC for this processor and with profile-guided optimization, which
the Rust build does not have. Speed of the Rust build for AVX-VNNI compared with C++, with the
95 % interval:

| Threads | Bench positions | 40 positions outside the bench |
| --- | --- | --- |
| 1 | 92 % (90 to 95 %) | 97 % (94 to 100.5 %) |
| 4 | 92 % (89 to 94 %) | 97 % (94 to 99 %) |
| 8 | 93 % (89 to 96 %) | 96 % (93 to 99 %) |

These numbers are for 11.0.0. Five later changes, in 11.0.1, make the Rust engine about 2 to 4 %
faster without changing the search: three from the second round of the
performance review (PR #46) and two from the third. They were measured on 23 December 2026
against **official Stockfish `358d1948`** with GCC PGO and the same network, not against the
Nayeem C++ engine of the table above. The other programs on the computer could not be closed,
so each Rust version ran at the same time as Stockfish, on its own processors, which were
swapped every round. With eight threads the two engines shared the performance cores. All Rust
versions were built for AVX-VNNI; "11.0.0" is the same source as the release:

| Threads | Positions | 11.0.0 | With PR #46 | 11.0.1 |
| --- | --- | --- | --- | --- |
| 1 | bench | 94.8 % (94.5 to 95.2 %) | 95.4 % (95.1 to 95.7 %) | 97.4 % (97.1 to 97.7 %) |
| 1 | 40 outside the bench | 95.9 % (95.6 to 96.2 %) | 96.9 % (96.6 to 97.1 %) | 98.8 % (98.4 to 99.1 %) |
| 4 | bench | 93.7 % (93.3 to 94.2 %) | 95.5 % (95.1 to 95.9 %) | 96.6 % (95.9 to 97.2 %) |
| 4 | 40 outside the bench | 96.0 % (95.6 to 96.4 %) | 97.0 % (96.7 to 97.3 %) | 98.3 % (97.9 to 98.7 %) |
| 8 | bench | 93.7 % (93.4 to 94.0 %) | 95.6 % (95.1 to 96.1 %) | 96.8 % (96.5 to 97.1 %) |
| 8 | 40 outside the bench | 96.7 % (96.5 to 96.9 %) | 98.1 % (98.0 to 98.2 %) | 99.4 % (99.3 to 99.5 %) |

The Rust engine is still slower than official Stockfish. Builds of 11.0.1 with the flags of
the packages were also measured against the packages of 11.0.0: 2.0 to 3.9 % faster with the
AVX2 and the AVX-VNNI code, see the [release notes](RELEASE_NOTES.md).

**After the update to Stockfish `a41917b9`** (24 December 2026, the same method, an emulator of
the owner running on the computer), the Rust build for AVX-VNNI against official Stockfish
`a41917b9` with GCC PGO, both with `nn-c4ea7c94357a.nnue`. The code of 11.0.2 differs from the
measured one only in its version:

| Threads | Bench positions | 40 positions outside the bench |
| --- | --- | --- |
| 1 | 95.7 % (95.2 to 96.3 %) | 96.9 % (95.9 to 97.8 %) |
| 4 | 95.2 % (92.8 to 97.0 %) | 97.1 % (95.1 to 99.4 %) |
| 8 | 95.7 % (95.2 to 96.1 %) | 97.0 % (96.9 to 97.1 %) |

The distance grew by 1 to 2 points because Stockfish `2f24354c` makes the code of GCC faster
and does not apply to the Rust engine: with one thread Stockfish `a41917b9` is 1.8 % (0.9 to
2.6 %) faster than `2651b743` on the bench positions and 2.1 % (1.6 to 2.7 %) outside. In the
same session 11.0.1 reached 96.5 % (95.8 to 97.2 %) and 98.3 % (97.9 to 98.7 %) of Stockfish
`358d1948` with one thread. The Nayeem C++ engine built like Stockfish is as fast as it:
100.1 % (99.7 to 100.6 %) and 100.3 % (99.9 to 100.7 %).

**After the update to Stockfish `3d0c5c22`** and the sixth round of the performance review
(24 December 2026, the same method, other programs using about a tenth of the processor), the Rust
build for AVX-VNNI of 11.0.3-dev against official Stockfish `3d0c5c22` with GCC PGO, both with
`nn-c4ea7c94357a.nnue`:

| Threads | Bench positions | 40 positions outside the bench |
| --- | --- | --- |
| 1 | 96.5 % (96.3 to 96.9 %) | 97.9 % (97.7 to 98.2 %) |
| 4 | 98.0 % (95.8 to 100.1 %) | 98.0 % (97.6 to 98.5 %) |
| 8 | 94.9 % (94.2 to 95.5 %) | 97.4 % (97.3 to 97.5 %) |

In the run with four threads on the bench positions both engines were slowed down by other
programs, hence its wide interval. The Rust engine is still slower than Stockfish. The packages
with one thread: the avx2 package with the AVX2 code reaches 96.7 % and 97.9 % of
Stockfish's build for AVX2, the portable package with the SSSE3 code 97.8 % and 99.2 % of its
build for SSE4.1. See the [sixth round](PERFORMANCE_REVIEW.md#sixth-round-after-the-update-to-stockfish-3d0c5c22).

**After the update to Stockfish `eddeb1ef`** and the seventh round of the performance review
(25 December 2026, the same method, other programs of the owner running), the Rust build for
AVX-VNNI of 11.0.3-dev against official Stockfish `eddeb1ef` with GCC PGO, both with
`nn-c4ea7c94357a.nnue`. With one thread the measurement was repeated in a second session (bench
and held-out positions) and a third (bench positions); the table gives the first, the text the
others:

| Threads | Bench positions | 40 positions outside the bench |
| --- | --- | --- |
| 1 | 97.2 % (96.5 to 97.7 %) | 98.7 % (98.5 to 99.0 %) |
| 4 | 97.2 % (95.6 to 99.0 %) | 98.9 % (98.0 to 100.0 %) |
| 8 | 96.8 % (96.4 to 97.3 %) | 98.5 % (98.2 to 98.8 %) |

The other sessions gave 96.8 % and 97.0 % on the bench positions and 98.5 % outside, and 97.7 %
on 60 positions from match games. The Rust engine is still slower than Stockfish. With one
thread the avx2 package with the AVX2 code reaches 97.7 % and 99.3 % of Stockfish's build for
AVX2, and the portable package with the SSSE3 code 98.4 % and 100.3 % (99.95 to 100.6 %) of its
build for SSE4.1. Inside match games the Rust engine searched about 94 % of Stockfish's nodes per
second. See the [seventh round](PERFORMANCE_REVIEW.md#seventh-round-after-the-update-to-stockfish-eddeb1ef).

**After the update to Stockfish `081a29c1`** and the ninth round of the performance review
(25 December 2026, the same method, measured before the owner's WSL virtual machine took up to
9.5 logical processors), the Rust build for AVX-VNNI of 11.0.3-dev against official Stockfish
`081a29c1` with GCC PGO, both with `nn-36f9fbc7c134.nnue`, Student t intervals:

| Threads | Bench positions | 40 positions outside the bench |
| --- | --- | --- |
| 1 | 98.1 % (96.4 to 99.8 %) | 100.0 % (99.2 to 100.9 %) |
| 4 | 97.1 % (94.1 to 100.1 %) | 99.6 % (97.9 to 101.3 %) |
| 8 | 97.2 % (96.2 to 98.3 %) | 99.1 % (98.5 to 99.6 %) |

With one thread it was 98.9 % on 40 middle games and 96.1 % on 40 endgames from match games, and
inside the games of a match 96.5 %. The Rust engine is still slower than Stockfish, except on the
held-out positions with one thread, where it is at parity. The packages for AVX2 and SSSE3 were
not measured in this round. See the [ninth round](PERFORMANCE_REVIEW.md#ninth-round-after-the-update-to-stockfish-081a29c1).

The tenth round (26 December 2026) measured the same programs again with more pairs. As a share
of Stockfish's nodes per second, the Rust engine reached:
- with one thread, 98.3 % on the bench positions, 99.5 % and 99.7 % on two sets of held-out
  positions, 98.7 % on middle games and 96.0 % on endgames;
- with four threads, 97.4 % on the bench positions and 100.0 % and 98.9 % on the held-out sets;
- with eight threads, 98.3 %, 98.9 % and 98.8 %.

The round kept no change. The carried state was clearly faster only in the default code layout.
The branchless rows of the network were 0.3 to 0.5 % faster on the bench positions with one
thread in every layout, but 0.6 % slower with eight threads on held-out positions. See the
[tenth round](PERFORMANCE_REVIEW.md#tenth-round-code-placement-controls).

The eleventh round (26 and 27 December 2026) profiled endgames, positions from real games and
several threads, and screened two more changes; neither was faster. It measured four and eight
threads again after a check that the owner's virtual machine was nearly idle, but the virtual
machine used more processor time during every such set, so the figures are not from a quiet
computer. As a share of Stockfish's nodes per second the Rust engine reached 97.3 % and 97.6 % on
the bench positions and 98.5 % and 98.8 % on held-out positions with four and eight threads, and
96.5 % on the bench positions with eight threads when each engine had four whole cores. With eight
threads and the engines sharing each core, the branchless rows lost 0.4 to 0.5 % on held-out
positions in all three code layouts; they stay rejected. See the [eleventh
round](PERFORMANCE_REVIEW.md#eleventh-round-endgames-threads-and-the-layout-of-the-state). The
twelfth round rejected its candidates as well, so the eighth to twelfth rounds changed no engine
code. See the [twelfth
round](PERFORMANCE_REVIEW.md#twelfth-round-what-pgo-does-the-state-index-and-hyperthreads).

**11.1.0** (27 December 2026, both engines at the same time, their processors swapped every round).
The Rust build for AVX-VNNI, whose code differs from that of 11.1.0 only in its version, against
official Stockfish `081a29c1` built with GCC 16.2 and PGO, both with `nn-36f9fbc7c134.nnue`. Other
programs were running: the owner's WSL virtual machine, a browser, and for a while another program's
engine match; a pair of rounds counted only if both engines used the processor time expected for
their threads, and a set only if 70 % of its pairs did. Pooled over two sessions, each with 10 pairs
of rounds for each set with one thread and 8 with four and eight threads, 95 % intervals:

| Threads | Bench positions | 40 positions outside the bench | 40 endgames | 43 positions of real games after move 30 |
| --- | --- | --- | --- | --- |
| 1 | 98.0 % (97.8 to 98.3 %) | 100.2 % (99.9 to 100.4 %) | 96.0 % (95.8 to 96.3 %) | 96.9 % (96.7 to 97.1 %) |
| 4 | 96.7 % (95.0 to 98.4 %), session 2 only | 99.1 % (97.9 to 100.4 %) | not measured | not measured |
| 8, the engines sharing each core | 96.9 % (96.7 to 97.1 %), session 1 only | 99.1 % (99.0 to 99.2 %) | not measured | not measured |
| 8, each engine on four whole cores | 96.4 % (95.9 to 96.9 %) | did not count | not measured | not measured |

With four and eight threads the bench positions are 12 positions of the bench with 1,000,000 nodes
each, and the 40 other positions are searched with 500,000 nodes each, with a hash of 64 MB. Each
set that did not count got one repeat. The one-thread sets of the first session count only in their
repeat, and two sets with several threads counted in only one session, as marked. The other
positions with eight threads on whole cores did not count in any of four attempts (97.4 to 98.3 %
over all pairs of rounds). The one-thread runs that failed got too little processor time; with
several threads most failed runs got more than the upper limit allows. By the stricter rule of the
previous round, none of the sets with several threads was run on a quiet computer: the virtual
machine used 1.1 to 2.9 logical processors on average during them.

The goal of #19, 1 % faster than the matching Stockfish, is not reached. With one thread the Rust
engine is about 2 % slower than Stockfish on the bench positions, 4 % on the endgames and 3 % on the
positions of real games, and at parity on the positions outside the bench; with eight threads 3 to
4 % slower on the bench positions and 1 % on the others (engines sharing each core). Nothing is
claimed about playing strength: no games were played for it.

The published packages of 11.1.0 were measured after the release, against Stockfish built for the
same instructions; their figures are on the [release
page](https://github.com/mnayeemdev/Nayeem-Chess-Engine/releases/tag/v11.1.0).

**11.2.0** (released on 30 December 2026). Since 11.1.0, Stockfish `bdd7e18e` and `2d917461` came
into both engines, and most page faults were removed from the Rust engine's searches (#97).
Measured the same way against official Stockfish `2d917461` in the fourteenth round (29 and 30
December 2026), with the code of `master` `87cd77e9`, which is the code of 11.2.0 except the
version, two sessions pooled, 95 % intervals, 20 pairs of rounds with one thread and 16 with
several unless given. The packages of 11.2.0 were not timed.

| Threads | Bench positions | 40 positions outside the bench | 40 endgames | 43 positions of real games after move 30 |
| --- | --- | --- | --- | --- |
| 1 | 97.3 % (96.9 to 97.7 %) | 98.5 % (98.3 to 98.8 %) | 95.6 % (95.2 to 95.9 %) | 96.1 % (95.8 to 96.4 %) |
| 4 | 97.2 % (96.4 to 98.1 %), one session, 8 pairs | 97.9 % (97.6 to 98.3 %) | not measured | not measured |
| 8, the engines sharing each core | did not count | 96.8 % (96.6 to 97.0 %) | not measured | not measured |
| 8, each engine on four whole cores | did not count | 96.3 % (96.1 to 96.5 %), 15 pairs | not measured | not measured |

The control of the same sessions, the engines of 11.1.0, gave 98.3 % on the bench positions and
95.9 % on the endgames, about as in the twelfth round (98.0 and 96.0 %). With one thread #97 made
the Rust engine 0.3 to 1.0 % faster in three code layouts (pooled point estimates; in one layout the
interval reaches no change), and no set was slower with eight threads. On the positions outside the
bench, Stockfish's `3c56285f` made Stockfish 5.2 % faster and its port made the Rust engine 4.3 %
faster with one thread, 4.5 and 2.4 % with eight. Before that commit Stockfish's code did more work
per row of the network than the Rust code, which probably explains part of the difference with one
thread (inferred); the difference with eight threads is not explained.
See the
[fourteenth round](PERFORMANCE_REVIEW.md#fourteenth-round-the-port-of-3c56285f-97-in-three-layouts-and-a-new-baseline)
and the
[thirteenth round](PERFORMANCE_REVIEW.md#thirteenth-round-the-endgames-and-two-updates-of-stockfish).

**After 11.2.0** (`master`, 11.3.0-dev, not released). Builds of `master` report the version
11.3.0-dev (#104). Since 31 December 2026 both engines follow Stockfish `69c51ed5` with the network
`nn-68c2eb0df1cd.nnue` (#107), and since 2 January 2027 `f520c97e` (#111, bench 2828018) and then
`2f36050f` (#115, bench 2565935), so `master` searches differently from 11.2.0. The seventeenth
round (2 January 2027) measured `master` `bcfbd132`, after the sync with `f520c97e`, against
official Stockfish `f520c97e`, two sessions pooled, 95 % intervals, with four sets held out from all
work of the agents (three of opening positions, one of 40 middle games); nothing was merged for
speed:

| Threads | Bench positions | 40 positions outside the bench | 40 endgames | 43 positions of real games after move 30 | 3 real games, 100,000 nodes per move | 4 held-out sets |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 97.3 % (97.1 to 97.4 %) | 98.5 % (98.2 to 98.8 %) | 95.4 % (95.2 to 95.6 %) | 96.2 % (96.0 to 96.5 %) | 96.3 % (96.1 to 96.5 %) | 98.0 % (97.9 to 98.1 %) |
| 1, the two engines on the two hyperthreads of one core | 94.8 % (94.6 to 95.0 %) | 95.3 % (95.1 to 95.5 %) | not measured | not measured | not measured | not measured |
| 4 | 96.4 % (95.7 to 97.1 %) | 98.1 % (97.6 to 98.5 %) | not measured | not measured | not measured | not measured |
| 8, the engines sharing each core | 96.2 % (95.8 to 96.6 %) | 96.1 % (95.9 to 96.4 %) | not measured | not measured | not measured | not measured |
| 8, each engine on four whole cores | 94.5 % (94.1 to 95.0 %) | 95.5 % (95.4 to 95.7 %) | not measured | not measured | not measured | not measured |

With four and eight threads the bench positions are 12 positions of the bench with 1,000,000 nodes
each. Where the two engines share a core, a copy of the engine that ends first keeps its core busy
until the other ends; without it, as in earlier rounds, the engine that ends last has the core to
itself at the end, which moves the ratio toward 1. Counted with Intel's emulator, the Rust engine
executes 8 to 11 % more instructions per node than Stockfish, all of them outside the network.
Intel VTune, which could measure the stalls, needs administrator rights and was not installed. The
sixteenth round had measured `master` `e4893940` against Stockfish `69c51ed5` with similar results
on one thread. See the
[seventeenth round](PERFORMANCE_REVIEW.md#seventeenth-round-stockfish-f520c97e-shared-cores-with-a-filler-and-no-hardware-counters)
and the
[sixteenth round](PERFORMANCE_REVIEW.md#sixteenth-round-stockfish-69c51ed5-instruction-counts-and-the-state-layout).

**Processors without AVX2.** Up to 11.0.0 the portable package used the scalar code of the
network on processors without AVX2. 11.0.1 uses SSSE3 code there, with the same results. On this
processor, with the code selected by `NAYEEM_SIMD`, it is 3.4 times as fast as the scalar code
with one thread and about as fast as a build of official Stockfish for SSE4.1; it was not
measured on a processor without AVX2. Processors without SSSE3 keep the scalar code. See
[the fourth round of the performance review](PERFORMANCE_REVIEW.md#fourth-round-processors-without-avx2).

See [the third round of the performance review](PERFORMANCE_REVIEW.md#third-round-1101), and
[the second round](PERFORMANCE_REVIEW.md#second-round-against-official-stockfish) for the
measurement of PR #46 alone.

Inside the match games the Rust engine searched 92 % of the nodes per second of the C++ engine
with one thread and 91 % with eight. Before the update, on 21 December 2026 with
`tests/speed.py` and `bench` with depth 13:

| Build | Threads | Speed compared with C++ | 95 % interval |
| --- | --- | --- | --- |
| Rust AVX2 | 1 | 94 % | 92 to 96 % |
| Rust portable | 1 | 93 % | 87 to 94 % |
| Rust for AVX-VNNI only | 1 | 95 % | 93 to 97 % |
| Rust for AVX-VNNI only | 8 | 92 % | 90 to 97 % |

| | C++ | Rust |
| --- | --- | --- |
| Start until `readyok`, 1 thread | 237 ms | 150 ms |
| Largest memory use, 1 thread, 16 MB hash | 410 MB | 315 MB |
| From `stop` to `bestmove`, median | 0.3 ms | 0.3 ms |
| From `stop` to `bestmove`, longest | 110 ms | 110 to 120 ms |

Where the difference comes from, what was tried against it, and all numbers of the new
measurement: the [performance review](PERFORMANCE_REVIEW.md) of 22 December 2026.

**Strength.** With one thread and the same number of nodes both engines choose the same
moves, so on a clock only the speed and the use of time can make a difference. Matches of 22
December 2026 against the C++ engine, both at Stockfish `358d1948`, 10 s + 0.1 s, paired
openings, [details](../BENCHMARKING.md#matches-of-22-december-2026):

| Threads | Games | Rust: wins, losses, draws | Elo of Rust, 95 % | Losses on time, crashes, illegal moves |
| --- | --- | --- | --- | --- |
| 1 | 1,000 | 237, 250, 513 | −4.5 (−15.0 to +6.0) | none |
| 8, not bound to processors | 100 | 23, 23, 54 | 0.0 (−34.8 to +34.8) | 6 losses on time: Rust 2, C++ 4 |
| 8, bound to the performance cores | 100 | 22, 25, 53 | −10.4 (−43.1 to +22.2) | none |

This is an estimate, not proof of equal strength: the interval includes a loss of more than 3
Elo. The Rust engine should still be expected to be slightly weaker, not stronger. Inside
the games it searched 0.921 (0.916 to 0.926) of the nodes per second of the C++ engine with
one thread and 0.905 (0.892 to 0.919) with eight.

With eight threads and without binding to processors both engines lost games on time on this
computer: single moves ran at a quarter of the usual speed, as often for the C++ engine as for
the Rust engine. A `Move Overhead` of 100 ms did not prevent it. The cause is the missing
binding; how exactly it slows the engines was not established. Bound to the performance
cores, neither engine lost on time.

The 20 blitz games of the preview against Stockfish that the owner played in Fritz on 22
December 2026 (and 10 of the C++ engine the day before) were all ended by Fritz with agreed
draws between ply 24 and 102, at evaluations of 0.00 or within 0.04 pawns of it. They say
nothing about strength.

## Differences from the C++ engine

- Threads are not bound to processors, and the network is not copied for each NUMA node.
  `NumaPolicy` is accepted and checked, but has no effect. This matters only on computers with
  several processors or processor groups.
- The network is not shared between several running engines.
- Until Stockfish `69c51ed5` there were two more: after `go infinite` or `go ponder`, the C++
  engine waited in `go` or `ucinewgame` for a `stop` that could not arrive any more, and after a
  damaged `EvalFile` and a change back to the default network it continued with a partly
  overwritten one. Stockfish corrected both (`af27ffb2`, `46043880`, #108).
- On Linux, names of files must be valid UTF-8. On Windows, the code page of the system also
  works, as in C++.
- `Available processors` shows the number of processors instead of a list.
- `NumaPolicy` checks only that each processor number is below the count that Rust's
  `available_parallelism` gives: on Linux the processors of the affinity mask, reduced by cgroup
  quotas; on Windows at most one processor group, without the affinity. The C++ engine checks that
  each number is a processor of the system. On a computer with 8 processors under `taskset -c 4-7`,
  the Rust engine rejects `4-7` and accepts `0-3`; the C++ engine accepts both.
- On x86-64 Linux the Rust executable is position independent, the C++ engine no longer is
  (Stockfish `2d204f96`, #108). Whether `-C relocation-model=static` would make the Rust engine
  faster there was not measured (#19).
- On Windows the lines of output end with LF, those of the C++ engine with CR LF. UCI allows
  both.
- The environment variable `NAYEEM_SIMD` (`scalar`, `ssse3` or `avx2`) limits the vector
  code, for tests.

## Not tested

- Tablebases with 6 or more pieces, and the 5-piece tables other than the 24 tested.
- Processors without AVX2 (deferred by the owner, #17). The code for them was run on a newer
  processor. Outside of the parts that are chosen at the start, the portable executable of
  11.0.0 uses only SSE2, the SSE3 that Rust's target for 64-bit Windows 10 and later includes
  (three instructions), `tzcnt` in the form `rep bsf`, which older processors execute as
  `bsf`, and `xgetbv` in the detection of the processor (checked by disassembly, 22 December
  2026). In 11.0.1 the same check found only one new instruction, the 72 `pmaddubsw` of the
  SSSE3 code, which is also chosen at the start (23 December 2026).
- AMD processors (deferred by the owner, #17), ARM, macOS and 32-bit systems. There is no
  AVX-512 and no NEON code.
- Runs of more than 20 minutes in one process: the stability test of 8 hours (#28) was
  deferred by the owner.
- Chess programs with a graphical board other than Fritz, where the owner used the preview
  v11.0.0-rc.1 (#29); 11.0.0 and the later versions were not run in Fritz. Fritz showed "kN" for the engine on
  the owner's computer. The `nps` that the engine reports equals `nodes` × 1000 / `time` in
  461 lines of the 11.0.0 source and 936 lines of rc.1 and of the source before the update,
  and agrees with a separate clock; the PGN that Fritz wrote gives kN/s for both engines.
  According to the ChessBase help a click (Fritz 18) or right-click (Fritz 19) on the display
  switches between speed and total nodes; that this explains it was not checked in Fritz.

## Unsafe code

Rust needs `unsafe` where the compiler cannot check a condition. All places were reviewed on
21 December 2026, and each one states its condition.

| Place | Why |
| --- | --- |
| `nnue/simd` | SSSE3, AVX2 and AVX-VNNI. Chosen only after the processor was asked. Every variant is compared with the scalar code. |
| `memory` | Zeroed large tables, in large pages where the system allows it |
| `syzygy` | Memory-mapped files. All reads from them are checked against the size. |
| `movegen`, `movepick`, `nnue/features` | Lists of fixed size that are not initialized first |
| `attacks`, `tt`, `history` | One AVX2 function, prefetching, and markers for types that may be zero |

Tables that threads use together consist of atomic integers with relaxed order, as in C++.

## Before a stable release

1. A match against the C++ engine with paired openings, enough games to exclude a loss of
   more than 3 Elo beyond the difference in speed, and no crash or loss on time.
2. A test in Fritz and at least one other chess program.
3. At least 20 tables with 5 pieces.
4. A test on a processor without AVX2 and on an AMD processor.
5. A long stability test.
6. No open bug that affects results or stability.

State on 22 December 2026: conditions 3 and 6 are met, 1, 4 and 5 are not, and 2 only
partly. **The owner decided to release 11.0.0 nevertheless**, with these decisions:

- The sequential match of condition 1 is deferred. The 1,000 games with one thread on equal
  clocks are kept as preliminary evidence. They do not show that the engines are equally
  strong, and nothing shows that the Rust engine is stronger.
- The 100 games with eight threads bound to the performance cores count as the check for
  crashes and losses on time with eight threads. The six losses on time of the same match
  without binding stay in the report.
- The tests on an AMD processor and on a processor without AVX2, and the stability test of
  eight hours, are deferred.
- The owner tested the preview v11.0.0-rc.1 in Fritz; 11.0.0 itself was not run there. A
  second program was not tested; that stays open.

11.0.1, released on 23 December 2026, changes only the speed, with the same search, adds
SSSE3 code for processors without AVX2 and reports its full version in its name. It leaves
every condition as it was for 11.0.0, and 11.0.1 was not run in Fritz either. The owner decided
to release it nevertheless.

11.0.2, released on 24 December 2026, follows Stockfish `a41917b9` with its new network, so it
searches differently from 11.0.1 (`bench` 2812857). The differential test against the C++ engine
at the same commit found no difference, but no games were played with 11.0.2 other than the
short test with a clock in the [release notes](RELEASE_NOTES.md), and it was not run in Fritz.
It leaves conditions 1 to 5 as they were for 11.0.0. Condition 6 has one reservation: three
small bugs that Stockfish corrected after `a41917b9` are in both engines of 11.0.2 (#64). The
owner decided to release it as a stable version nevertheless. They are fixed in both engines
of 11.1.0 (#67, #70); 11.0.2 itself still has them.

11.1.0, released on 27 December 2026 (#91), follows Stockfish `081a29c1` with its new network,
so it searches differently from 11.0.2 (`bench` 2753196). The differential test against the C++
engine of the same source found no difference, but no games were played with 11.1.0 other than
the test with a clock in the [release notes](RELEASE_NOTES.md), and it was not run in Fritz. It
leaves conditions 1 to 5 as they were for 11.0.0. For condition 6 it fixes the three bugs of
11.0.2 and has one new reservation: Stockfish commits after `081a29c1` are not in 11.1.0 (#89),
among them `7974e961`, which makes a search with `go movetime` run over less often when the root
position is in the tablebases. The owner decided to release it as a stable minor version
nevertheless.

11.2.0, released on 30 December 2026 (#102), follows Stockfish `2d917461` with the network and the
bench of 11.1.0; the Stockfish commits since `081a29c1` are all marked "No functional change"
upstream, and they include `7974e961`. The differential test against the C++ engine of the same
source found no difference, but no games were played with 11.2.0 other than the test with a clock in
the [release notes](RELEASE_NOTES.md), and it was not run in Fritz. It leaves conditions 1 to 5 as
they were for 11.0.0. For condition 6 it removes the reservation of 11.1.0 and has a new one: the
nine Stockfish commits of 29 December 2026 after `2d917461` are not in it. The owner asked to
release it as a stable minor version nevertheless. Up to 31 December there are 20 such commits
(#107), and one of them corrects a hang that is in both engines of 11.2.0 (condition 6).

| Condition | State | Issue |
| --- | --- | --- |
| 1. Match | Not met, deferred by the owner. 1,000 games with one thread: −4.5 ± 10.5 Elo, preliminary; the sequential test was not played. No crash or illegal move in 1,200 games; losses on time only with eight threads without binding, for both engines. | #23, #24 |
| 2. Fritz and another program | Partly: the owner tested the preview in Fritz; no second program. The UCI output of 11.0.0 is correct, also `nps`. | #29 |
| 3. Tables with 5 pieces | Met: 24 tables; 10,000 positions, about half from these tables, without difference | #15 |
| 4. Without AVX2 and AMD | Not tested, deferred by the owner. No such computer was available. | #17 |
| 5. Long stability test | Not met, deferred by the owner. 20 minutes passed, see [Validation](#validation) | #28 |
| 6. No open bug | Met for 11.0.1. For 11.0.2 with one reservation: three bugs that Stockfish corrected after `a41917b9` are in both engines of 11.0.2. A search with a node limit can search a few hundred nodes more than asked if another search came before it (648 instead of 1 after `go movetime 50`); repeated spaces in option values such as paths are lost; `export_net` uses only the first word of a file name. Fixed in both engines of 11.1.0. For 11.1.0 with one reservation: Stockfish commits after `081a29c1` are not in it. One of them, `7974e961`, keeps `go movetime` from running over when the root position is in the tablebases; with 50 ms per move and tables not yet in memory, 88 of 2,809 moves of Stockfish took more than 100 ms before it and 26 after. It is in 11.2.0. For 11.2.0 with one reservation: the Stockfish commits after `2d917461` are not in it, nine at its release, 20 up to `69c51ed5` (31 December 2026, #107), 25 up to `f520c97e` (1 January 2027, #111) and 30 up to `2f36050f` (1 January 2027, #115). Six of them correct bugs of the C++ engine of 11.2.0: `18e20e16` (a network shared with a different build at the same path), `7a1e84b3` (a data race in the copies of the network for NUMA nodes), `46043880` (the state after a failed load of a network), `fac16825` (a handle left open on Windows when the process lacks the right to lock pages in memory), `af27ffb2` and `6eb009e9`. The Rust engine has none of the first four. `af27ffb2` corrects a hang: `ucinewgame` or `go` after a search that only `stop` can end waits for ever. The C++ engine of 11.2.0 hangs after `go infinite`, `go ponder`, `go`, `go mate N` and a clock of the opponent only, its Rust engine after the last three. Both engines of `master` are corrected (#108, #109). `6eb009e9` rejects a `NumaPolicy` with a malformed entry, such as `0,zzz`, `0:zzz` or `0,3-1`, which both engines of 11.2.0 accepted while ignoring the entry; both engines of `master` reject it (#112, #113). | #64, #67, #70, #89, #102 |
