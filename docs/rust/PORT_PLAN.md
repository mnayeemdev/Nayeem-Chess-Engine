# Rust port: plan and acceptance gates

**Status: planning only. There is no Rust code and no Rust engine in this repository.**
The engine is the C++ program in `src/`. It stays the product and the reference until a
Rust engine has passed all gates below, and replacing it would be a separate decision.

## Reference

The port reproduces one fixed version, the tag `nayeem-cpp-baseline-20261221`, which is
Stockfish `10aa82cd333ff871131e6f5f679ae766868ec93f` with the Nayeem changes. See
[CPP_BASELINE.md](CPP_BASELINE.md). Upstream changes after it are recorded in the
[ledger](UPSTREAM_LEDGER.md) and are not mixed into the port before gate 5.

A fixed reference makes exact comparison possible. The search with one thread is
deterministic, so a correct port gives the same node counts, evaluations and moves, not
only similar ones. Almost every gate is therefore a test for equality.

## Principles

1. `src/` and `tests/` are not changed for the port. Rust code goes into a new Cargo
   workspace in `rust/`.
2. Port behaviour first and speed second. Every SIMD path has a plain scalar version that
   gives the same integers.
3. A gate is passed when its checks run in the CI and are green, not when the code exists.
4. No improvements to search or evaluation during the port. They would hide errors.
5. `unsafe` only where it is needed (SIMD, large pages, memory mapping), in small modules
   with the conditions for its use written down.
6. The port is derived from Stockfish. It is under the GPL version 3, keeps the copyright
   notices, and credits `AUTHORS`. This also applies to translated code.
7. The names "Nayeem" and "Rust" appear together in the engine name of test builds, so that
   results cannot be confused with those of the C++ engine.

## Proposed layout

| Crate in `rust/` | Replaces in `src/` |
| --- | --- |
| `nayeem-core` | `types.h`, `bitboard`, `attacks`, `position`, `movegen`, `zobrist.h`, `perft.h` |
| `nayeem-nnue` | `nnue/`, `evaluate` |
| `nayeem-search` | `search`, `movepick`, `history.h`, `tt`, `timeman`, `thread`, `score` |
| `nayeem-tb` | `syzygy/` |
| `nayeem-uci` | `uci`, `ucioption`, `engine`, `book`, `benchmark`, `main` |

`numa.h`, `shm*.h` and `memory` are needed for speed on large machines and come last. For
orientation: `src/` has about 26000 lines, of which `search.cpp` has 2478, `position.cpp`
1895 and `tbprobe.cpp` 2010.

## Gate 0: foundation

- Cargo workspace, pinned toolchain in `rust-toolchain.toml`, GPL notices.
- CI job for formatting, `clippy` without warnings, and tests, on Linux and Windows. The
  current workflow runs only for pull requests and `master`, so the job must also cover
  work on this branch.
- A comparison tool that runs both engines on a list of positions and reports the first
  difference.

No Rust toolchain was installed on the machine where this plan was written.

## Gate 1: board representation and legal move generation

Facts about the reference: 64-bit bitboards, 16-bit moves (6 bits to, 6 bits from, 2 bits
promotion piece, 2 bits type), castling stored as "king captures rook", and an en passant
square that is set only if a legal capture exists.

| Check | Accept when |
| --- | --- |
| `tests/perft.sh` positions: 7 standard, 13 Chess960 | All 20 node counts are equal |
| Castling, en passant with pinned pawns, promotions, double check | Unit tests, one for each case |
| Differential perft: at least 10000 random positions, half of them Chess960, depth 3 | Same count for every root move as `go perft` of the reference |
| FEN reading and writing, including invalid FEN | Same result, and the same positions are rejected |
| Hash keys, with the constants of `zobrist.h` | Equal to the reference after every move of 1000 random games, and equal to a key computed from scratch |
| Making and undoing moves | The position is restored bit for bit |
| Repetition and 50 move rule | Same answers as the reference in constructed games |

## Gate 2: UCI and search control

| Check | Accept when |
| --- | --- |
| `python3 tests/nayeem.py <rust engine>` | All tests pass. The program works with any engine and needs no change except for the expected name. |
| `tests/instrumented.py --none` | All 104 tests pass |
| Output of `uci` | Same options with the same types, defaults and limits, or a documented reason |
| `stop`, `ponderhit`, `quit`, `go infinite` | One `bestmove` for each `go`, at the right time, in 1000 random sequences |
| Opening book | Same keys, and the same move set and weights for a shared set of books |

The gate can be passed with a trivial search first. The tests for depth and evaluation are
repeated after gate 4.

## Gate 3: NNUE

Format of `nn-f12a5c2e781c.nnue`, checked against the file (138360528 bytes, all
little-endian):

| Part | Content |
| --- | --- |
| Header | Version `6A448AFA`, architecture hash `9A4FCB66`, length and text of the description |
| Layer stack table | Hash `5A7AB1E5`, 192 raw stacks, 92 stored stacks, 192 fallback numbers of 16 bits |
| Feature transformer, hash `A3060B95` | 1024 biases (i16), then i8 weights × 1024 for 59808 threat, 4560 pawn pair and 67584 king-piece features |
| Each of the 92 stacks, 35208 bytes with a 4 byte hash | 1024 → 32, 64 → 32, 128 → 1, each with i32 biases and i8 weights |

The input has 131952 features. The name of the file is the start of its SHA-256.

| Check | Accept when |
| --- | --- |
| Loader | Accepts the file, reads every byte, and rejects wrong version, hash, size and truncated files |
| Active features | Same set for both sides as the reference, 10000 positions |
| Scalar evaluation | **The same integer** as the reference for 100000 positions, covering all 92 stacks |
| Final evaluation with material and 50 move scaling | The same integer for the same positions |
| Incremental update | Equal to a full computation after every move and undo of 1000 random games |
| Each SIMD path | The same integers as the scalar code. A path that was not run on real hardware or an emulator is listed as untested. |

A tolerance is not acceptable. The network uses integers only, so any difference is an
error. The debug command `eval` of the reference prints rounded values. Comparing
integers needs a small test program that links the C++ code, kept outside `src/`.

## Gate 4: search, time management, hash table and threads

Order: hash table, move ordering and histories, search with one thread, time management,
Syzygy, then several threads.

| Check | Accept when |
| --- | --- |
| `bench` | **2253975** nodes |
| Search output, 1000 positions, fixed depth and fixed nodes, one thread | Every `info` line and best move equal, except time and speed |
| MultiPV, `searchmoves`, `go mate`, skill level, Chess960 | Equal output where the reference is deterministic |
| Hash table | Same replacement and aging: clusters of 32 bytes with 3 entries and 21 bit keys. Equal `hashfull` after the same searches. |
| Time management | Same optimum and maximum time for a table of clocks, increments and moves to go. No loss on time in 1000 fast games. |
| Syzygy | Same results as the reference for the tables used by the upstream tests |
| Several threads | No data race reported by ThreadSanitizer. Shared tables use atomics, as the C++ code does with relaxed atomics. No crash or hang in 1000 games with 8 threads. |

With several threads the reference itself is not deterministic. It is compared by games.

## Gate 5: speed and strength

Only meaningful after gate 4, against the reference built with a comparable compiler
setting for the same instruction set.

| Check | Accept when |
| --- | --- |
| Speed, one thread | At least 95 % of the nodes per second of the reference, from at least 20 paired runs in alternating order on a quiet machine, with the interval given |
| Speed, 8 threads | The same |
| Strength | Sequential test for no regression, bounds -3 to +1 Elo, 5 % error rates, at 10 s + 0.1 s with one thread and at 5 s + 0.05 s with 8 threads. Balanced openings played with both colours, equal hash, network and hardware. |
| Stability | No crash, illegal move or loss on time in these games |

95 % and the Elo bounds are proposals. The owner should confirm them before the tests
start, and they must not be changed after seeing results. Such a test usually needs tens
of thousands of games. More speed, a few wins or a short match are not evidence of
strength.

## Risks

| Risk | Handling |
| --- | --- |
| Upstream moves on during the port. Three commits followed the pin on the next day. | The reference stays fixed. The [ledger](UPSTREAM_LEDGER.md) collects changes for after gate 4. |
| Upstream changes the network architecture | A new network needs new code in both engines. Treat it as its own project. |
| Integer overflow: C++ code may rely on conversions that panic in Rust debug builds | Use explicit wrapping or checked operations, and test debug builds |
| The reduction table and time management use `log`, `log10` and `pow` on floating point numbers, truncated to integers. Another math library can round differently and change the bench. | Compare the reduction table with the reference value by value. If needed, store it as constants. |
| Order of equal elements when sorting changes the node count | Port the partial insertion sort of `movepick.cpp`, not a library sort |
| SIMD for many processors | Start with scalar and AVX2. Others only with a way to test them. |

## Next step

Gate 0, then gate 1. Neither has been started.
