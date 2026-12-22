# Rust port

`rust/` contains Nayeem Chess Engine written in Rust. It is a translation of the C++ engine
in `src/`, which is derived from Stockfish. The translation has the same origin and the same
licence, the [GPL version 3](../../Copying.txt), and the credit for the ideas belongs to the
[Stockfish developers](../../AUTHORS).

**Status: preview.** The engine is complete and searches exactly what the C++ engine
searches. It is about 5 % slower than the C++ engine, and its playing strength has not been
measured in a match. The C++ engine remains the reference and the fallback.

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

The reference is the C++ engine at Stockfish `358d1948`, tag `nayeem-cpp-baseline-20261222`.
The preview v11.0.0-rc.1 was made from the earlier reference, Stockfish `10aa82cd`, tag
`nayeem-cpp-baseline-20261221`, described in [CPP_BASELINE.md](CPP_BASELINE.md). Changes of
Stockfish are collected in the [ledger](../UPSTREAM_SYNC.md).

## Building

Install [Rust](https://rustup.rs). The version in `rust/rust-toolchain.toml` is then
downloaded by itself. The network has to be in `src/`:

```bash
cd src && sh ../scripts/net.sh && cd ../rust
cargo build --release --locked
```

The result is `target/release/nayeem`, or `nayeem.exe` on Windows. It runs on every 64-bit
Intel or AMD processor and uses AVX2 and AVX-VNNI for the network if they exist. For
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
tablebases.

| Check | Result |
| --- | --- |
| `bench` | 2363272 nodes, as in C++, on Windows and Linux (2253975 up to `10aa82cd`) |
| The same with scalar, AVX2 and AVX-VNNI code | 2363272 each |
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
| Damaged tablebase files | Same exit codes for 60 sets of files, no crash or hang |
| Incremental evaluation against a computation from the start | Equal, unit test |
| `tests/nayeem.py`, UCI and opening book | All 25 tests pass |
| Upstream `tests/instrumented.py` | All 104 tests pass |
| Assertions and overflow checks | Unit tests and `bench` pass |
| ThreadSanitizer | No report: `bench` with 4 threads, all instrumented tests, book tests |
| Complete games with a clock, 1 to 4 threads, moves checked by the C++ engine | 107 games and 16,151 plies without crash, illegal move or loss on time |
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

Intel Core i9-14900HX, Windows 11, 21 December 2026. `tests/speed.py`, `bench` with depth 13,
engines in alternating order on the same performance cores. The C++ engine is the baseline
executable, compiled with GCC for this processor and with profile-guided optimization, which
the Rust builds do not have.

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

Where the difference comes from, and what was tried against it: the
[performance review](PERFORMANCE_REVIEW.md) of 22 December 2026.

**Strength:** no match has been played. With one thread and the same number of nodes both
engines choose the same moves. On a clock the Rust engine searches somewhat fewer nodes, so
it should be expected to be slightly weaker, not stronger.

## Differences from the C++ engine

- Threads are not bound to processors, and the network is not copied for each NUMA node.
  `NumaPolicy` is accepted and checked, but has no effect. This matters only on computers with
  several processors or processor groups.
- The network is not shared between several running engines.
- `go` or `ucinewgame` during `go infinite` or `go ponder` stops that search first. The C++
  engine waits for a `stop` that cannot arrive any more.
- After a damaged `EvalFile`, changing back to the default network works. The C++ engine
  then continues with a partly overwritten network.
- On Linux, names of files must be valid UTF-8. On Windows, the code page of the system also
  works, as in C++.
- `Available processors` shows the number of processors instead of a list.
- The environment variable `NAYEEM_SIMD` (`scalar` or `avx2`) limits the vector code, for
  tests.

## Not tested

- Tablebases with 6 or more pieces, and most of those with 5.
- Processors without AVX2. The code for them was run on a newer processor, and the portable
  executable was checked for newer instructions outside of the parts that are chosen at the
  start.
- AMD processors, ARM, macOS and 32-bit systems. There is no AVX-512 and no NEON code.
- Chess programs with a graphical board.

## Unsafe code

Rust needs `unsafe` where the compiler cannot check a condition. All places were reviewed on
21 December 2026, and each one states its condition.

| Place | Why |
| --- | --- |
| `nnue/simd` | AVX2 and AVX-VNNI. Chosen only after the processor was asked. Every variant is compared with the scalar code. |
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
5. No open bug that affects results or stability.
