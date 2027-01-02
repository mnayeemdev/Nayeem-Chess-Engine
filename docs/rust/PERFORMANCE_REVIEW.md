# Performance review of the Rust engine

Issue #19, issue #20 for profile-guided optimization, and issue #49 for processors without AVX2.
Measured on 22 and 23 December 2026 on one computer. Where the time goes, what was tried, and what
remains. The numbers hold for this processor and these builds.

## Summary

- **The gap is reproduced.** With one thread the Rust engine reaches 0.934 (95 %: 0.920 to
  0.949) of the speed of the C++ baseline executable. With eight threads there are two
  separate experiments with different workloads: the first gave 0.944 (0.926 to 0.962, 8
  rounds of `bench 64 8 1000000 default nodes`), the second, the run before the change in the
  final comparison, 0.928 (0.914 to 0.942, 16 rounds of 12 bench positions with 1 million
  nodes each). The [description of the Rust engine](README.md#speed) gave 94 % with one
  thread (95 % for the build for AVX-VNNI, which is the one measured here) and 92 % with
  eight. With one thread 94 % is inside the interval and 95 % just above it. 92 % is **not**
  inside the interval of the first eight-thread experiment, only inside that of the second.
- **Against GCC, much of it is profile-guided optimization.** GCC's PGO makes the C++
  baseline 3.3 % faster with one thread and 6.1 % with eight. Against the same C++ without PGO
  the Rust engine reaches 0.965 and 1.001.
- **The compiler back end does not explain the rest.** Clang, which uses LLVM like rustc,
  compiles the C++ code faster than GCC without PGO. Against that build the Rust engine
  reaches 0.938 with one thread and 0.907 with eight: with the same back end it searches 6 to
  9 % fewer nodes per second.
- **The extra time is not in the network.** NNUE takes the same time or less in Rust. The
  extra time, about 8 % of the run, is spread over search, making moves, move ordering, the
  history tables and small helpers. The largest single difference, the sorting of the moves,
  is about 2 % of the run.
- **One change is kept:** sorting the moves as the C++ engine does. Three other attempts were
  rejected. The gain is small and limited:
  - about 1 % with one thread on the tested benchmark: 1.013 (1.005 to 1.019) in 40 rounds of
    `tests/speed.py`, 1.010 (1.000 to 1.020) in the final comparison;
  - no clear gain with eight threads: 0.999 (0.972 to 1.015) and 1.001 (0.984 to 1.018);
  - on 40 held-out positions outside the bench the wall-clock result is inconclusive: 1.003
    (0.988 to 1.019);
  - no gain in playing strength is shown: no games were played.
- **Most of the gap remains.** After the change the Rust engine reaches 0.944 (0.934 to 0.955)
  of the C++ baseline executable with one thread and 0.929 (0.915 to 0.941) with eight.
- **PGO for Rust needs another Windows target than the packages and gives no measurable
  gain:** `x86_64-pc-windows-gnullvm` with PGO against the same without, 1.001 (0.988 to 1.015) with
  one thread and 0.996 (0.983 to 1.010) with eight, the same on held-out positions. See
  [profile-guided optimization](#profile-guided-optimization).
- **After the update to Stockfish `358d1948`**, measured the same day: the Rust engine reaches
  0.92 to 0.93 of the speed of the C++ engine on the bench positions with 1, 4 and 8 threads,
  and 0.96 to 0.97 on held-out positions. See [after the update](#after-the-update-to-stockfish-358d1948).
- **Second round, against official Stockfish `358d1948`:**
  - The goal of a Rust engine 1 % faster than Stockfish was **not reached**.
  - Three changes are kept, each without a change of the search:
    - no stack probes in the network code;
    - no clearing of the network input for every evaluation;
    - `Position` on cache lines of its own, against false sharing with eight threads.
  - Together they make the Rust engine 1.020 (1.002 to 1.039) times as fast with one thread on
    the bench, and 1.021 and 1.029 with four and eight threads. On the held-out positions they
    give 1.010, 1.011 and 1.023.
  - Against official Stockfish with GCC PGO the Rust engine now reaches:
    - 0.957 with one thread, 0.951 with four and 0.933 with eight on the bench positions;
    - 0.97 on the held-out positions.
  - Seven other attempts were rejected.
  - See [the second round](#second-round-against-official-stockfish).
- **Third round, for 11.0.1 (23 December 2026):**
  - The goal of 1 % faster than official Stockfish was again **not reached**.
  - Two changes are kept, each without a change of the search:
    - the ranked sort with a table instead of 64-bit comparisons;
    - the prefetch of the history tables from the local keys.
  - Against PR #46 they give:
    - 1.015 to 1.018 with one thread;
    - 1.011 on the bench and 1.016 on the held-out positions with four threads;
    - 1.018 and 1.016 with eight threads.
  - Against official Stockfish with GCC PGO the Rust engine now reaches:
    - 0.974 with one thread on the bench and 0.988 on the held-out positions;
    - 0.966 and 0.983 with four threads;
    - 0.968 and 0.994 with eight.
  - Nine other attempts were rejected.
  - Other programs kept the computer busy, so both engines ran at the same time on their own
    processors.
  - See [the third round](#third-round-1101).
- **Fourth round, processors without AVX2 (23 December 2026):**
  - After a report of low speed on Playchess, the portable package was found to use the scalar
    code of the network on processors without AVX2, at about a quarter of the speed.
  - New SSSE3 code for them, with the same results: on this processor, with the code selected
    for the test, 3.4 times as fast as the scalar code with one thread, 3.0 with four and 2.2
    with eight, and about as fast as Stockfish's build for SSE4.1.
  - The AVX2 and AVX-VNNI code is as fast as before, except with eight threads on the
    held-out positions: 0.4 % slower with AVX2 and 0.2 % with AVX-VNNI. Two identical
    programs differed by 0.2 % there.
  - Whether this explains the report is not known: the tester's processor and settings are
    not known, and one thread instead of several would give a similar ratio.
  - See [the fourth round](#fourth-round-processors-without-avx2).
- **Sixth round, after the update to Stockfish `3d0c5c22` (24 December 2026):**
  - The goal of 1 % faster than official Stockfish was again **not reached**.
  - One change is kept, without a change of the search: three helpers of the search that LLVM
    kept as functions of their own are inlined. Against the build before it gives 1.006 on the
    bench and 1.008 on the held-out positions with one thread and 1.001 to 1.004 in the package
    builds. With eight threads it gives 1.002 on the held-out positions and stays inside the
    noise on the bench positions; with four threads the measurements were too noisy to show it.
  - Against official Stockfish with GCC PGO the Rust engine now reaches:
    - 0.965 with one thread on the bench and 0.979 on the held-out positions;
    - 0.980 and 0.980 with four threads, the first from a disturbed run, with an interval
      from 0.958 to 1.001;
    - 0.949 and 0.974 with eight.
  - Three other attempts were rejected. Hardware counters were not available.
  - See [the sixth round](#sixth-round-after-the-update-to-stockfish-3d0c5c22).
- **Seventh round, after the update to Stockfish `eddeb1ef` (25 December 2026):**
  - The goal of 1 % faster than official Stockfish was again **not reached**.
  - Two changes are kept, each without a change of the search: `gives_check` inlined for the usual
    moves, and the rows of the changed threats collected as Stockfish does. Together they make the
    build for AVX-VNNI 0.9 to 1.7 % faster with 1, 4 and 8 threads; with one thread the AVX2 code
    gains 1.3 to 1.8 % and the SSSE3 code 0.5 to 0.8 %. A second session repeated the build for
    AVX-VNNI with one thread: 0.9 to 1.4 %.
  - Against official Stockfish `eddeb1ef` with GCC PGO the build for AVX-VNNI now reaches:
    - 0.968 to 0.972 with one thread on the bench positions, 0.985 to 0.987 on the held-out
      positions and 0.977 on positions from games;
    - 0.972 and 0.989 with four threads, 0.968 and 0.985 with eight.
  - Inside games of 10 s + 0.1 s the Rust engine searched 94 % of Stockfish's nodes per second,
    less than outside the games; the cause is not known.
  - One candidate was rejected, one could not be measured. Hardware counters were not available.
  - See [the seventh round](#seventh-round-after-the-update-to-stockfish-eddeb1ef).
- **Eighth round, speed inside games (25 December 2026):**
  - The goal was again **not reached**, and nothing was changed: seven candidates were rejected or
    not adopted.
  - Against Stockfish `eddeb1ef`: 0.980 and 0.991 with one thread (bench and held-out positions),
    0.966 and 0.994 with four, 0.940 and 0.973 with eight, 0.971 on endgames from games.
  - Replays of real games give 0.956 to 0.966 with the engines taking turns on a processor as in a
    match. The Rust engine is relatively slowest in endgames; several suspected causes were ruled
    out.
  - See [the eighth round](#eighth-round-speed-inside-games).

## Versions

| | |
| --- | --- |
| Rust source | `f95ed20bfb1ebce9f79eb1f01f9e390bdc6b7008` (master; `rust/` unchanged since `773df497`) |
| C++ reference | tag `nayeem-cpp-baseline-20261221`, `6c6711a8a0c12cde1ae12a12cf38643d3d7ee897`; `src/` is identical in `f95ed20b` |
| Stockfish | `10aa82cd333ff871131e6f5f679ae766868ec93f`, see [the C++ baseline](CPP_BASELINE.md) |
| Network | `nn-f12a5c2e781c.nnue`, SHA-256 `f12a5c2e781cc2a11751a2773ecf4be9eb5e83b0c6512e03df6b971bda76c982` |
| Bench | 2253975 for every build below |
| Rust | rustc 1.100.1 (`20ddd0171`, 2026-11-25), LLVM 23.1.5, `x86_64-pc-windows-gnu` |
| GCC | 16.2.0, MSYS2 MINGW64 |
| Clang | 23.1.8, MSYS2 CLANG64 |
| Processor | Intel Core i9-14900HX: 8 performance cores with two threads each (logical processors 0 to 15), 16 efficiency cores (16 to 31). AVX2, AVX-VNNI, BMI2, no AVX-512 |
| System | Windows 11 Home 10.0.26300, laptop on mains power, power plan "Silent" (not changed) |

## Builds

| Name | Compiler | Options | PGO | LTO |
| --- | --- | --- | --- | --- |
| C++ GCC PGO | g++ 16.2.0 | the baseline executable `nayeem-x86-64-avxvnni.exe`, `make profile-build ARCH=native` (x86-64-avxvnni) | yes | yes |
| C++ GCC | g++ 16.2.0 | `make build ARCH=x86-64-avxvnni COMP=mingw` | no | yes |
| C++ Clang | clang++ 23.1.8 | `make build ARCH=x86-64-avxvnni COMP=clang` | no | yes |
| C++ Clang PGO | clang++ 23.1.8 | `make profile-build ARCH=x86-64-avxvnni COMP=clang` | yes | yes |
| Rust | rustc 1.100.1 | `RUSTFLAGS="-C target-cpu=x86-64-v3 -C target-feature=+avxvnni"`, release profile: opt-level 3, fat LTO, one codegen unit, `panic = "abort"` | no | yes |
| Rust package | rustc 1.100.1 | the AVX2 executable of the Rust preview, `-C target-cpu=x86-64-v3` | no | yes |

Both engines use AVX2, AVX-VNNI and BMI2, and the same magic tables for sliding pieces. In the
C++ build `USE_PEXT` only turns on the prefetch of the next tile in the accumulator update,
which the Rust engine also does.

**Rust PGO is not possible with this toolchain.** `-Cprofile-generate` fails with
`error[E0463]: can't find crate for profiler_builtins`: the Rust packages for
`x86_64-pc-windows-gnu` have no profiler runtime. With `x86_64-pc-windows-gnullvm` it works,
but gives no measurable gain; see [profile-guided optimization](#profile-guided-optimization)
below and [PGO.md](PGO.md) (issue #20).

## Method

- **One engine at a time.** Every run starts the engine suspended, binds it to the chosen
  logical processors and only then lets it run, so it never runs elsewhere.
- **One thread on one performance core**, logical processor 4. **Eight threads on the eight
  performance cores**, one logical processor each: 0, 2, 4, 6, 8, 10, 12, 14. No comparison
  mixes performance and efficiency cores.
- **Paired rounds.** Every round runs each engine once, in a random order from a recorded
  seed. One warm-up round is not counted. The ratio of two engines is taken within each round;
  the tables give the geometric mean of these ratios and a 95 % bootstrap interval.
- **Clock.** The processor changes its clock with temperature and load. Each run records the
  average "% Processor Performance" of its processors (100 % = 2.2 GHz): about 170 % with one
  thread, about 107 % with eight. "Per cycle" divides the speed by this value and removes most
  of the variation between runs. The temperature could not be read without administrator
  rights.
- **Other load.** Other programs were not stopped. During the runs they used on average 2 to
  5 logical processors, recorded for each run. This is part of the variation.
- **Fixed work.** One thread: `bench 16 1 13` (Hash 16 MB, the 50 bench positions, depth 13);
  the number of nodes is the same in every engine. Eight threads: `bench 64 8 1000000 default
  nodes` or 12 of the bench positions with 1 or 4 million nodes; the number of nodes then
  varies slightly. No tablebases, no opening book.
- **Positions outside the bench:** 40 positions drawn with a fixed seed from the opening set
  `UHO_Lichess_4852_v1.epd`, depth 13.
- **Tools.** `tests/speed.py` for the acceptance of a change, as the issue requires. A local
  harness with the suspended start, the random order and the clock for everything else.
  Profiles are separate runs, never mixed with time measurements.

## The gap before any change

One thread, `bench 16 1 13`, 31 rounds:

| Engine | Nodes/second, median | Variation | To C++ GCC PGO | Per cycle |
| --- | ---: | ---: | --- | --- |
| C++ GCC PGO | 1,282,854 | 4.0 % | 1 | 1 |
| C++ GCC | 1,229,664 | 2.9 % | 0.968 (0.953 to 0.986) | 0.961 (0.953 to 0.971) |
| Rust | 1,198,285 | 4.6 % | 0.934 (0.920 to 0.949) | 0.938 (0.931 to 0.945) |
| Rust package | 1,215,736 | 2.7 % | 0.953 (0.939 to 0.966) | 0.944 (0.938 to 0.951) |

Eight threads, first experiment, `bench 64 8 1000000 default nodes`, 8 rounds (`raw/base-8t.jsonl`):

| Engine | Nodes/second, median | To C++ GCC PGO | Per cycle |
| --- | ---: | --- | --- |
| C++ GCC PGO | 6,403,018 | 1 | 1 |
| C++ GCC | 6,075,948 | 0.943 (0.919 to 0.963) | 0.940 (0.913 to 0.960) |
| Rust | 6,022,051 | 0.944 (0.926 to 0.962) | 0.934 (0.920 to 0.951) |

The second eight-thread experiment, with another workload and 16 rounds, is the "Rust before"
row of the [final comparison](#before-and-after): 0.928 (0.914 to 0.942). The two intervals
overlap from 0.926 to 0.942. The earlier figure of 92 % is below the first interval and inside
the second.

Against Clang, one thread 30 rounds, eight threads 6 rounds:

| Engine | 1 thread, to C++ Clang | 8 threads, to C++ Clang |
| --- | --- | --- |
| C++ Clang | 1 (1,288,366 nodes/s) | 1 (6,713,824 nodes/s) |
| C++ Clang PGO | 1.011 (0.984 to 1.037) | 0.973 (0.942 to 0.998) |
| C++ GCC | 0.946 (0.922 to 0.970) | |
| Rust | 0.938 (0.920 to 0.957), per cycle 0.927 | 0.907 (0.888 to 0.924), per cycle 0.905 |

The gap does not come from the start of each search: with eight threads and 12 positions,
C++ Clang is 8.4 % faster per cycle both with 1 and with 4 million nodes per position
(9 rounds each). On the 40 UHO positions the C++ baseline executable is 5.3 % faster
(1.041 to 1.065, 12 rounds).

The AVX2 package of the Rust preview, the same source built without AVX-VNNI, was 2.1 %
faster than the measured Rust build (1.005 to 1.037), per cycle 0.7 % (0.999 to 1.015).
Differences of 1 to 2 % between builds can come from build options and the placement of code,
not only from the source.

**Move generation is faster in Rust:** `bench 16 1 5 default perft`, 3 rounds, Rust 296.8
million nodes/s, C++ GCC PGO 269.6 million, C++ GCC without PGO 256.6 million.

## Where the time goes

A sampling profiler written for this review (no administrator rights, so no hardware
counters): about every 0.5 ms it stops the busy threads and records the instruction pointer.
The profiled builds have line tables and the same code as the measured builds (C++: identical
machine code; Rust: 214 of 134,239 instruction lines differ). Addresses are resolved with
`addr2line`, including inlined functions. A sample counts for the innermost function of the
engine's own sources. Both engines ran `bench 16 1 16` on logical processor 4, twice each in
the order A B B A; the milliseconds are estimates from the shares.

| Part | Rust | Rust | C++ Clang | C++ Clang |
| --- | ---: | ---: | ---: | ---: |
| Whole run, ms | 8597 | 8494 | 7815 | 8179 |
| NNUE: accumulator updates | 2024 | 2006 | 1913 | 2037 |
| NNUE: layers | 893 | 895 | 1086 | 1089 |
| NNUE: feature transformer output | 269 | 262 | 216 | 198 |
| NNUE: changed features | 512 | 486 | 620 | 683 |
| NNUE: accumulator management | 262 | 239 | in the updates | in the updates |
| Everything else | 4516 | 4495 | 3806 | 4002 |

Against C++ built with GCC without PGO the picture is the same: NNUE about 3,940 ms in Rust
and 4,190 ms in C++, the rest about 4,490 ms and 4,125 ms.

The rest by source file (Rust and C++ Clang, ms, mean of the two runs):

| Rust | ms | C++ | ms |
| --- | ---: | --- | ---: |
| `search.rs` | 1119 | `search.cpp` | 856 |
| `position.rs` | 1054 | `position.cpp`, `position.h` | 904 |
| `movepick.rs` | 558 | `movepick.cpp` | 576 |
| `history.rs` | 367 | `history.h` | 177 |
| `types.rs` | 314 | `types.h` | 229 |
| `tt.rs` | 273 | `tt.cpp` | 237 |
| `attacks.rs` | 248 | `attacks.h` | 245 |
| `bitboard.rs` | 189 | `bitboard.h` | 72 |
| `movegen.rs` | 166 | `movegen.cpp` | 150 |
| `memory.rs`, `zobrist.rs`, compiler builtins, slice iterators | 162 | | |

`misc.h` in C++ (376 ms outside NNUE) holds the atomic loads, the prefetches and the value
lists that are in `history.rs`, `types.rs` and `memory.rs` in Rust.

Share of the samples by function before the change, the 25 largest in each engine (mean of the two
runs; the C++ network code is split into more, smaller functions):

| Rust: file, function | % | C++ (Clang): file, function | % |
| --- | ---: | --- | ---: |
| simd.rs `pair<true>` | 8.8 | simd.h `SIMD::m256_add_dpbusd_epi32` | 8.7 |
| simd.rs `add_products_vnni` | 7.2 | search.cpp `Search::Worker::search<0>` | 7.3 |
| search.rs `search<0>` | 6.9 | nnue_accumulator.cpp `Tile apply_feature_pair<1>` | 4.7 |
| simd.rs `pair<false>` | 6.4 | nnue_accumulator.cpp `Tile apply_feature_pair<-1>` | 4.4 |
| simd.rs `apply` | 3.0 | nnue_accumulator.cpp `Tile apply_features_but_odd<1, std::__1::array` | 3.6 |
| movepick.rs `partial_insertion_sort` | 2.9 | misc.h `prefetch<0, 3>` | 3.5 |
| search.rs `do_move` | 2.7 | nnue_feature_transformer.h `FeatureTransformer::transform_perspective` | 2.5 |
| simd.rs `transform` | 2.4 | attacks.h `Attacks::both_attacks_bb` | 2.3 |
| attacks.rs `both_attacks_bb` | 2.4 | tt.cpp `TranspositionTable::probe` | 2.2 |
| position.rs `do_move_impl<true, nayeem::search:` | 2.4 | movepick.cpp `MovePicker::generate_and_score<1>` | 2.2 |
| simd.rs `difference` | 2.0 | full_threats.cpp `Features::FullThreats::append_changed_indices_` | 1.9 |
| simd.rs `{closure#1}` | 1.7 | affine_transform_sparse_input.h `Layers::AffineTransformSparseInput<1024u, 32u>` | 1.7 |
| tt.rs `probe` | 1.7 | nnue_accumulator.cpp `apply_feature_diff` | 1.6 |
| simd.rs `propagate_vnni` | 1.6 | position.cpp `Position::do_move` | 1.6 |
| simd.rs `prefetch_next` | 1.6 | position.cpp `Position::see_ge` | 1.5 |
| bitboard.rs `lsb` | 1.4 | movepick.cpp `MovePicker::next_move` | 1.5 |
| position.rs `see_ge` | 1.4 | nnue_accumulator.cpp `Tile apply_features_but_odd<-1, std::__1::arra` | 1.4 |
| movepick.rs `next` | 1.3 | nnue_accumulator.cpp `Tile apply_features_but_odd<-1, std::__1::arra` | 1.3 |
| features.rs `push` | 1.2 | misc.h `ValueList<unsigned short, 256ull>::push_back_i` | 1.2 |
| history.rs `get<30000>` | 1.2 | bitboard.h `lsb` | 1.1 |
| features.rs `threat_index` | 1.0 | nnue_accumulator.cpp `load_tile` | 1.0 |
| position.rs `st` | 0.9 | movepick.cpp `partial_insertion_sort` | 1.0 |
| simd.rs `single<true>` | 0.9 | nnue_accumulator.cpp `Tile apply_feature_single<1>` | 0.9 |
| position.rs `gives_check` | 0.8 | bitboard.h `pop_lsb` | 0.9 |
| features.rs `prefetch` | 0.8 | search.cpp `Search::Worker::qsearch<0>` | 0.8 |

What was found in the code:

- **Sorting of the moves.** The Rust engine sorted with an insertion sort, 2.9 % of the
  samples. The C++ engine collects the first 32 moves without branches and places each by
  counting the moves before it, 1.0 %. This was the largest single difference.
- **Making a move.** `Position::do_move_impl` changed the carried state (keys, material,
  castling, counters) in a local copy and copied it into the new state at the end, with
  32-byte loads of what had just been written with 4- and 8-byte stores. A load like that
  cannot take its data from the store buffer and waits, about 1 % of the samples. The C++
  engine copies first and changes the new state in place.
- **Stack probes.** `AccumulatorStack::evaluate`, `forward` and `CacheEntry::bring_to` have
  stack frames above 4 KB and call `___chkstk_ms` on every call, about 0.5 % of the samples.
  The cause is `Rows`, an array of 288 references (2,304 bytes), four of them in
  `update_both`. The C++ engine uses lists of 16-bit indices (512 bytes). No hot C++ function
  probes the stack.
- **Bounds checks.** The whole executable has 343 calls of a panic function for indices and
  slices, few of them in hot code (12 in `AccumulatorStack::evaluate`, 8 in the hash table, 5
  in `MovePicker::next`). Each is a comparison and a branch that is not taken. They were not
  examined further.
- **Prefetching** is the same in both engines: the hash table, the pawn history, four
  correction histories and three continuation correction histories.
- **Vector code.** The loop of the accumulator update has 24 `vpmaddubsw` and no spilled
  registers or calls.
- **Several threads.** Against the same back end the gap is slightly larger with eight threads
  (0.91) than with one (0.93). Eight threads were not profiled.

## Changes

Each change was made alone against the original Rust code, with the same build options and
the same measurement.

### 1. Ranked sort, first version: rejected

Hypothesis: the C++ sort of the first 32 moves avoids the hard-to-predict branches of the
insertion. Change: the same counting in safe Rust, the moves in an array of 32 `ScoredMove`.
`bench` unchanged, unit test against the old sort.

Result, 30 rounds: 0.981 (0.972 to 0.989), per cycle 0.981 (0.977 to 0.985). **Slower.** The
profile shows why: the function was not inlined, saves ten vector registers on every call
(callee-saved on Windows), and filled the 32 `ScoredMove` with 64 single stores because of the
padding in the structure. Together about 200 samples more than the insertion sort.

### 2. The same with early exits for up to two moves: rejected

Result, 24 rounds: 0.988 (0.976 to 1.002), per cycle 0.990 (0.985 to 0.996).

### 3. Carried state changed in place: rejected

Hypothesis: copying the carried state first and changing it in the new state, as in C++,
removes the wait for the store buffer. `bench` unchanged.

Result, 32 rounds: 1.000 (0.994 to 1.006), per cycle 1.002 (0.999 to 1.005). **No gain.** The
profile shows the wait gone, 159 samples less in `do_move_impl`, but the run took as long: the
processor had overlapped the wait with other latency. A stall in the samples is not
necessarily time that can be saved.

### 4. Ranked sort as in the C++ engine: kept

Change in `rust/src/movepick.rs`: the first 32 moves that reach the limit are collected
without branches, their values and moves in two separate arrays; if every move qualifies (the
first sort of each move picker: captures, or evasions in check) they are copied without a
partition. Each one is put at its place by counting the higher values and the equal values of
earlier moves, a loop that LLVM turns into vector compares (`vpcmpgtd`, `vmovmskps`,
`popcnt`). The rest goes through the insertion sort as before. Safe code, no `unsafe`. The
values of moves are always greater than `i32::MIN`, which the counting needs, as in C++: they
are sums of 16-bit histories with small factors, at most `1 << 28` plus a piece value for a
capture in check (asserted in debug builds).

Two unit tests compare the result, values and moves in order, with the old insertion sort:
40,000 random lists of 0 to 100 moves with many equal values, with and without a limit; and
every length from 0 to 70 with equal, ascending, descending and extreme values
(`i32::MIN + 1`, `i32::MAX`) and 14 limits, so that every number of qualifying moves around
8, 16 and 32 occurs. Against deliberately broken copies the tests fail for a wrong rule for
equal values and for a wrong choice among the sizes 8, 16 and 32. Removing the reset of
`values[sorted]` is not detected because it changes nothing: the value left there belongs to
a move below the limit, so it is below every ranked value and never counted. The reset is
kept as in the C++ engine.

The hypothesis, the decision rule and the results were written into issue #19:

| Measurement | Ratio to the original | 95 % |
| --- | --- | --- |
| Harness, 24 rounds, one thread | 1.016 | 1.007 to 1.025 |
| `tests/speed.py --rounds 20 --cpus 4` | 1.024 | 0.995 to 1.037 |
| `tests/speed.py --rounds 40 --cpus 4`, the decisive run | 1.013 | 1.005 to 1.019 |
| `tests/speed.py --rounds 20 --threads 8 --hash 128`, performance cores | 0.999 | 0.972 to 1.015 |
| 40 UHO positions, 12 rounds | 1.003 | 0.988 to 1.019; per cycle 1.009 (1.006 to 1.012) |

The profile explains only part of it: sorting and `MovePicker::next` together take about
0.5 % of the samples less. The rest of the gain may come from fewer mispredicted branches,
which also slow down the code after them, or from the placement of code.

What the measurements show, and what they do not:

- **About 1 % with one thread on the tested benchmark**, `bench 16 1 13`: the decisive run
  1.013 (1.005 to 1.019), the final comparison below 1.010 (1.000 to 1.020).
- **No clear gain with eight threads:** 0.999 (0.972 to 1.015) and 1.001 (0.984 to 1.018).
- **Inconclusive outside the bench:** on the 40 held-out UHO positions the wall-clock ratio is
  1.003 (0.988 to 1.019). Only per clock cycle, 1.009 (1.006 to 1.012), is the interval above 1.
- **No gain in playing strength is shown.** No games were played; the search is unchanged, so
  any effect could only come from the speed, about 1 % with one thread.

## Before and after

Without the profiler, all four engines in every round, in random order. The eight-thread
runs here are the second eight-thread experiment: their workload and number of rounds differ
from the first one in the table of the gap before any change, so the two "Rust before" values
with eight threads, 0.944 there and 0.928 here, come from different experiments.

One thread, `bench 16 1 13`, logical processor 4, 20 rounds:

| Engine | Nodes/second, median | Variation | To C++ GCC PGO | Per cycle |
| --- | ---: | ---: | --- | --- |
| C++ GCC PGO | 1,377,315 | 1.7 % | 1 | 1 |
| C++ Clang | 1,386,634 | 1.6 % | 1.005 (0.997 to 1.013) | 1.016 (1.010 to 1.023) |
| Rust before | 1,285,050 | 1.9 % | 0.934 (0.925 to 0.944) | 0.938 (0.932 to 0.944) |
| Rust after | 1,304,384 | 2.1 % | 0.944 (0.934 to 0.955) | 0.951 (0.945 to 0.957) |

Rust after against Rust before: 1.010 (1.000 to 1.020), per cycle 1.014 (1.009 to 1.019).
Against C++ Clang: before 0.929 (0.921 to 0.942), after 0.939 (0.929 to 0.950).

Eight threads, 12 of the bench positions with 1 million nodes each, the eight performance
cores, 16 rounds:

| Engine | Nodes/second, median | Variation | To C++ GCC PGO | Per cycle |
| --- | ---: | ---: | --- | --- |
| C++ GCC PGO | 6,598,359 | 2.1 % | 1 | 1 |
| C++ Clang | 6,657,432 | 2.0 % | 1.018 (1.005 to 1.032) | 1.013 (1.001 to 1.026) |
| Rust before | 6,067,410 | 2.7 % | 0.928 (0.914 to 0.942) | 0.927 (0.910 to 0.943) |
| Rust after | 6,065,579 | 2.6 % | 0.929 (0.915 to 0.941) | 0.934 (0.920 to 0.948) |

Rust after against Rust before: 1.001 (0.984 to 1.018). Against C++ Clang: before 0.911
(0.895 to 0.926), after 0.912 (0.895 to 0.928).

The 40 UHO positions outside the bench, one thread, 12 rounds: Rust after against Rust
before 1.003 (0.988 to 1.019), per cycle 1.009 (1.006 to 1.012); the C++ baseline executable
against Rust before 1.053 (1.041 to 1.065).

Perft, `bench 16 1 5 default perft`, 3 rounds, unchanged by this work: Rust 296.8 million
nodes/s before and 296.7 million after, C++ GCC PGO 269.6 million, C++ GCC 256.6 million.

## Correctness

On the final head of the pull request, which adds the second unit test:

| Check | Result |
| --- | --- |
| `cargo fmt --check` | passed |
| `cargo clippy --release --all-targets --locked -- -D warnings` | passed |
| `cargo test --release --locked` | 18 passed, including the two comparisons with the insertion sort |
| `cargo test --profile checked --locked`, with debug assertions and overflow checks | 18 passed |
| `bench 16 1 8` in the `checked` profile | finished without an assertion |
| `bench` of the release build and of the AVX-VNNI build, each also with `NAYEEM_SIMD=scalar` | 2253975 in all four |
| `tests/nayeem.py`: UCI and opening book | 25 of 25 passed |
| `tests/instrumented.py --none` | not run locally: it needs the Python package `requests` and downloads; the workflow runs it on Linux (104 of 104 on the first head) |
| `tests/differential.py` against the C++ baseline executable, every part, search, clock and strength with `--count 300`, tablebases with up to 5 pieces | no difference: perft 20 positions (13,237,177,237 nodes), 21,721 positions, 42 FENs, evaluation of 5,094 positions, 300 searches, 354 searches with a clock, 300 with reduced strength, 13 option changes, 300 positions with tablebases |
| Fixed-depth search with one thread, Rust before, Rust after and C++ | equal node counts: 2253975 on the bench positions, 1873856 on the 40 UHO positions |
| The measured executable | the AVX-VNNI build of the final head is the measured "Rust after" byte for byte, apart from the link time and the checksum in the header (5 bytes) |

Move generation, NNUE and the multithreaded search are not changed. Searches with several
threads ran in every measurement with eight threads without an error.

## Profile-guided optimization

Issue #20, measured on 22 December 2026 after the merge of the kept change (`3f058408`).
How to build it is in [PGO.md](PGO.md).

**Why it failed.** The Rust packages for `x86_64-pc-windows-gnu` contain no profiler runtime:
Rust stopped building it for the MinGW targets in June 2024 because it was broken and untested
there ([rust-lang/rust#122613](https://github.com/rust-lang/rust/pull/122613)). In the
packages of Rust 1.100.1 `rust-std` for `windows-gnu` has no `libprofiler_builtins`, those for
`windows-gnullvm` and `windows-msvc` have it. A profile from another target does not help the
`windows-gnu` build: the symbol names contain a hash that depends on the target, and the
compiler found no profile for 391 functions of the engine.

**Route.** `x86_64-pc-windows-gnullvm` with the same rustc 1.100.1 (LLVM 23.1.5), the linker of
MSYS2 CLANG64 and `llvm-profdata` of the toolchain (`llvm-tools`). The MSVC target also works,
on GitHub's runners (no profile warning, `bench`, UCI tests), but its speed was not measured:
it needs the Visual Studio Build Tools, which are not installed here (administrator rights and
the Visual Studio licence). Training: `scripts/rust_pgo.py`, self-play games, a game
with eight threads on a clock, Chess960, perft and evaluation. No bench position was searched,
but two of the five perft positions are bench positions. The 40 UHO positions below were not
used for training.

**Builds**, all of the same source and with the same options for AVX-VNNI as in this review:

| Name | Target | PGO |
| --- | --- | --- |
| Rust GNU | `x86_64-pc-windows-gnu`, as the packages | no |
| Rust gnullvm | `x86_64-pc-windows-gnullvm` | no |
| Rust gnullvm PGO | `x86_64-pc-windows-gnullvm` | yes |
| C++ GCC PGO | the baseline executable | yes |

All four in every round, in random order, as in the [method](#method). PGO against the same
target without PGO:

| Workload | Rounds | Ratio | Per cycle |
| --- | --- | --- | --- |
| One thread, `bench 16 1 13` | 20 | 1.001 (0.988 to 1.015) | 1.000 (0.987 to 1.012) |
| One thread, the 40 held-out UHO positions, depth 13 | 20 | 1.020 (1.001 to 1.041) | 0.999 (0.991 to 1.008) |
| Eight threads, 12 bench positions with 1 million nodes | 20 | 0.996 (0.983 to 1.010) | 0.997 (0.982 to 1.011) |
| Eight threads, the 40 held-out positions with 500,000 nodes | 16 | 0.996 (0.985 to 1.006) | 0.997 (0.986 to 1.007) |
| `tests/speed.py --rounds 20 --cpus 4` | 20 | 1.004 (0.971 to 1.033) | |
| `tests/speed.py --rounds 20 --threads 8 --hash 128`, performance cores | 20 | 1.004 (0.981 to 1.027) | |

**No measurable gain.** The one interval above 1, with one thread on the held-out positions,
comes from the clock: per cycle it is 0.999. The change of target alone makes no clear
difference either: Rust GNU against Rust gnullvm 1.018 (0.995 to 1.040) with one thread, per
cycle 0.997, and 0.992 (0.980 to 1.005) with eight. The C++ baseline executable against Rust
gnullvm PGO: 1.039 (1.019 to 1.060) with one thread on the held-out positions, 1.077 (1.054 to
1.099) and 1.058 (1.049 to 1.067) with eight. With one thread on `bench` two C++ runs met
bursts of other load (11 and 17 logical processors), so its interval there is wide: 0.990
(0.876 to 1.073), median of the rounds 1.062.

This agrees with the C++ engine: Clang's PGO, which is LLVM's like rustc's, gave it no gain
either, 1.011 (0.984 to 1.037) with one thread and 0.973 (0.942 to 0.998) with eight (see
above), while GCC's PGO gives 3 to 6 %.

Conditions: two chess engines of a running ChessBase session, not stopped, kept other
programs at 6 to 7 logical processors on average, and the clock at about 137 % with one thread
instead of about 170 % in the morning. Paired rounds and the ratio per cycle limit the effect.

**Correctness of the PGO build:** `bench` 2253975 and no profile warning (a deliberately
mismatched profile gave 11); the unit tests pass for the target, 18 of 18, also with
assertions (they run in a build without PGO); `tests/nayeem.py` 25 of 25; `tests/differential.py` against the C++ baseline executable, every
part, tablebases up to 5 pieces: no difference; `tests/stability.py` for 150 seconds: 98
games with changing threads, hash and pondering, no crash, illegal move or loss on time. The
executable imports only Windows libraries and the Universal C Runtime and runs from an empty
folder with only the Windows folders on the path.

**Reproducibility:** two trainings give different profiles, because the game on a clock
with eight threads depends on timing, and different code: a line diff of the two
disassemblies has 30,817 changed lines, of about 146,500 instructions each. Both have the
same `bench`. Without PGO, two builds of the same source differed only in the link time and
checksum of the header (see [correctness](#correctness)).

## After the update to Stockfish 358d1948

Measured on 22 December 2026 after the matches, with the method above: 12 paired rounds and one
warm-up, the four engines in random order within each round (seeds 2026122211 and 2026122213
to 2026122217).
The engines of the owner's ChessBase session were not running; other programs used on average
3.6 logical processors (0.9 to 11.1).

| Name | Build |
| --- | --- |
| Rust before | `3f058408` (merge of #40), Stockfish `10aa82cd`, the flags above |
| Rust after | `bd484543`, Stockfish `358d1948`, the same flags; `rust/` is identical on `master` |
| C++ before | the baseline executable `nayeem-cpp-baseline-20261221`, AVX-VNNI |
| C++ after | `77b4fd0a`, `make profile-build ARCH=native COMP=mingw`, GCC 16.2.0; `src/` is identical on `master`. A separate PGO build from the one before, with its own profile |

| Workload | Threads, processors |
| --- | --- |
| Bench | 1 on processor 4: `bench 16 1 13`. 4 on 0, 2, 4, 6 and 8 on 0, 2, …, 14: 12 bench positions with 1 million nodes each, Hash 64 MB |
| Held out | The 40 positions outside the bench: depth 13 with 1 thread; 500,000 nodes each with 4 and 8 threads |

**Rust against C++**, speed (nodes per second) within each round, with the same Stockfish
version on both sides, with the 95 % interval and the same per cycle:

| Workload | After the update | Before the update |
| --- | --- | --- |
| 1 thread, bench | **0.924** (0.901 to 0.946), per cycle 0.936 (0.927 to 0.945) | 0.954 (0.924 to 0.983), per cycle 0.963 (0.948 to 0.981) |
| 1 thread, held out | **0.974** (0.944 to 1.005), per cycle 0.972 (0.952 to 0.993) | 0.951 (0.903 to 0.995), per cycle 0.963 (0.932 to 0.991) |
| 4 threads, bench | **0.920** (0.894 to 0.944), per cycle 0.919 (0.898 to 0.937) | 0.897 (0.878 to 0.915), per cycle 0.901 (0.888 to 0.913) |
| 4 threads, held out | **0.966** (0.941 to 0.992), per cycle 0.955 (0.935 to 0.975) | 0.931 (0.903 to 0.960), per cycle 0.929 (0.906 to 0.950) |
| 8 threads, bench | **0.929** (0.893 to 0.962), per cycle 0.935 (0.900 to 0.969) | 0.927 (0.889 to 0.970), per cycle 0.936 (0.892 to 0.987) |
| 8 threads, held out | **0.962** (0.933 to 0.991), per cycle 0.958 (0.930 to 0.988) | 0.907 (0.859 to 0.953), per cycle 0.910 (0.862 to 0.959) |

For the same work the Rust engine needs 1.08 times the time of the C++ engine on the bench
positions (1 to 8 threads) and 1.03 to 1.04 times on the held-out positions. With one thread
both search exactly the same nodes; with several threads the medians of the counts differ by
less than 0.1 %, single rounds by up to 1.3 %.

**Each engine after the update against itself before**, speed within each round:

| Workload | Rust | C++ |
| --- | --- | --- |
| 1 thread, bench | 0.924 (0.908 to 0.940) | 0.953 (0.935 to 0.973) |
| 1 thread, held out | 1.011 (0.969 to 1.062) | 0.988 (0.941 to 1.041) |
| 4 threads, bench | 0.995 (0.967 to 1.021) | 0.970 (0.946 to 0.995) |
| 4 threads, held out | 1.003 (0.977 to 1.034) | 0.967 (0.947 to 0.987) |
| 8 threads, bench | 0.983 (0.930 to 1.026) | 0.980 (0.951 to 1.013) |
| 8 threads, held out | 0.999 (0.967 to 1.034) | 0.942 (0.912 to 0.971) |

Medians of the 12 rounds; the variation is the coefficient of variation of the speed:

| Workload | Engine | Nodes | Time, ms | Nodes per second | Variation |
| --- | --- | --- | --- | --- | --- |
| 1 thread, bench | Rust before | 2,253,975 | 1,732 | 1,301,034 | 2.7 % |
| | Rust after | 2,363,272 | 1,956 | 1,208,529 | 3.3 % |
| | C++ before | 2,253,975 | 1,639 | 1,375,508 | 3.8 % |
| | C++ after | 2,363,272 | 1,814 | 1,302,797 | 2.1 % |
| 1 thread, held out | Rust before | 1,873,856 | 1,988 | 942,348 | 7.8 % |
| | Rust after | 1,807,200 | 1,906 | 948,418 | 6.1 % |
| | C++ before | 1,873,856 | 1,896 | 988,068 | 7.3 % |
| | C++ after | 1,807,200 | 1,844 | 979,798 | 6.2 % |
| 4 threads, bench | Rust before | 12,017,236 | 3,694 | 3,251,715 | 4.0 % |
| | Rust after | 12,019,848 | 3,708 | 3,241,020 | 3.9 % |
| | C++ before | 12,016,554 | 3,264 | 3,681,248 | 3.1 % |
| | C++ after | 12,017,078 | 3,454 | 3,480,326 | 4.0 % |
| 4 threads, held out | Rust before | 20,051,648 | 7,524 | 2,665,656 | 4.7 % |
| | Rust after | 20,051,618 | 7,590 | 2,642,134 | 3.9 % |
| | C++ before | 20,053,450 | 7,078 | 2,832,940 | 3.5 % |
| | C++ after | 20,050,007 | 7,261 | 2,761,792 | 5.1 % |
| 8 threads, bench | Rust before | 12,034,116 | 2,214 | 5,441,948 | 4.9 % |
| | Rust after | 12,036,823 | 2,244 | 5,357,422 | 8.8 % |
| | C++ before | 12,030,518 | 2,071 | 5,807,010 | 6.8 % |
| | C++ after | 12,033,445 | 2,136 | 5,646,345 | 6.1 % |
| 8 threads, held out | Rust before | 20,135,644 | 4,808 | 4,186,202 | 12.3 % |
| | Rust after | 20,113,128 | 4,733 | 4,252,398 | 9.7 % |
| | C++ before | 20,097,512 | 4,511 | 4,463,365 | 5.9 % |
| | C++ after | 20,111,712 | 4,690 | 4,290,030 | 9.2 % |

What this shows:

- **The Rust engine stays slower:** 0.92 to 0.93 of the speed of the C++ engine on the bench
  positions with 1, 4 and 8 threads, 0.96 to 0.97 on the held-out positions. It is not faster
  than the C++ engine in any workload.
- **The update changes the search, so speeds before and after are not the same measurement.**
  `bench` searches 4.8 % more nodes, and both engines search the bench positions with one
  thread more slowly per node: the C++ engine 0.953 (0.935 to 0.973), the Rust engine 0.924
  (0.908 to 0.940). The wall time of `bench 16 1 13` grows by 10 % in C++ and 13.5 % in Rust.
  On the held-out positions and with several threads the speed of the Rust engine is unchanged
  (0.98 to 1.01).
- **The C++ engine became slower with 4 and 8 threads** (0.94 to 0.97 in three of the four
  workloads). Its two executables are separate PGO builds, so the update and the build are
  not separated here, and this is not attributed to either. It is why Rust against C++ is
  higher than before with 4 threads and on the held-out positions with 8: the reference became
  slower, not the Rust engine faster.
- **One shift against the C++ engine:** with one thread on the bench positions the gap per
  cycle grew from 0.963 to 0.936, and the intervals do not overlap. Here the Rust engine lost
  more per node through the update than the C++ engine (0.924 against 0.953). The held-out
  positions do not show it. If the ported code itself were slower in Rust, the held-out
  positions would likely show it too. Possible causes are that the bench positions now spend
  more of their nodes in parts where the Rust engine is relatively slower, or the difference
  between the two C++ builds. This was not investigated further (#19).

## Second round: against official Stockfish

Issue #19 again, measured on 22 December 2026 in the evening, with the method above. The goal was
to make the Rust engine 1 % faster than official Stockfish of the same version. **It was not
reached.**

| Name | Build |
| --- | --- |
| Rust baseline | `ccaafe40` (`master`, the source of v11.0.0), the flags above |
| Rust after | `3ead15c4`, three commits on `ccaafe40`, the same flags |
| Stockfish | official `358d1948`, the same network `nn-f12a5c2e781c.nnue`, `make profile-build ARCH=x86-64-avxvnni COMP=mingw` with GCC 16.2.0 |
| Stockfish, Clang | the same source, `make build ARCH=x86-64-avxvnni COMP=clang RTLIB=compiler-rt`, Clang 23.1.8, for the profiles with `-g` |

Rust 1.100.1 with LLVM 23.1.5. The workloads are those of the previous section: `bench 16 1 13` on
logical processor 4, 12 bench positions with 1 million nodes on 4 and 8 performance cores, and
the 40 held-out positions.

### Baseline

Rust `ccaafe40` against official Stockfish, 12 paired rounds and one warm-up (seeds 2026122221
to 2026122226). Other programs used 2.3 to 5.7 logical processors on average.

| Workload | Speed | Per cycle | Median time, Rust and Stockfish |
| --- | --- | --- | --- |
| 1 thread, bench | 0.944 (0.901 to 0.988) | 0.953 (0.944 to 0.964) | 1,940 and 1,855 ms |
| 1 thread, held out | 0.946 (0.925 to 0.967) | 0.967 (0.958 to 0.974) | 1,858 and 1,738 ms |
| 4 threads, bench | 0.944 (0.925 to 0.967) | 0.932 (0.918 to 0.950) | 3,466 and 3,313 ms |
| 4 threads, held out | 0.958 (0.946 to 0.975) | 0.950 (0.941 to 0.960) | 7,798 and 7,434 ms |
| 8 threads, bench | 0.911 (0.882 to 0.941) | 0.914 (0.883 to 0.946) | 2,139 and 1,935 ms |
| 8 threads, held out | 0.944 (0.929 to 0.959) | 0.941 (0.925 to 0.959) | 4,739 and 4,490 ms |

On the one-thread bench, the Nayeem C++ engine (`77b4fd0a`, the same `src/`) reaches 1.042 (1.008
to 1.083) of official Stockfish, per cycle 1.006 (0.995 to 1.020); Stockfish built with Clang
1.023 (0.992 to 1.058), per cycle 1.014 (1.000 to 1.030). The Rust engine against the Clang build:
0.923 (0.875 to 0.966), per cycle 0.940 (0.924 to 0.955). So the 1 % target meant a gain of
about 5 to 11 % (1.01 divided by 0.911 to 0.958).

### Profiles

Two profiles of each engine with one thread (`bench 16 1 16`) and one with eight threads (12
bench positions with 4 million nodes), with the sampling profiler above. Milliseconds per run of
about 10 s, Rust against Stockfish with Clang:

| Part | 1 thread | 8 threads |
| --- | --- | --- |
| Network: updates of the accumulators | 2,490 against 2,546 | 1,833 against 1,861 |
| Network: propagation | 1,034 against 1,250 | 848 against 1,011 |
| Network: transformation | 306 against 230 | 234 against 181 |
| Network: features | 603 against 760 | 535 against 634 |
| Network: management of the accumulators | 332 (in the updates in C++) | 271 |
| Everything else | 5,603 against 4,951 | 5,718 against 5,102 |

The C++ build also has 26 and 19 ms (the two profiles with one thread) and 16 ms (eight threads)
of other network code. In total the network takes about the same time in both engines: with one
thread 4,765 against about 4,810 ms, with eight threads 3,721 against 3,703 ms. Everything else is about 650 ms, 6 % of the run, slower. By
source file the largest differences seem to be `search.rs` (+260 ms) and `history.rs` (+280 ms), but
most of this is attribution: the C++ engine books the wait for the prefetch of the hash table
and the atomic loads of the history tables in `misc.h`. By compiled function, the updates of the
history tables take the same time (191 against 189 ms), and `search` without the prefetch wait
takes 1,157 against 1,118 ms. What remains is spread over making moves (about +240 ms with the
prefetches), the sorting of the moves (about +150 ms), the stack probes and memory clearing in the
network code (about 1 %) and many small differences.

With eight threads one difference was new. The samples on the instructions after the increment
and decrement of `game_ply` in `do_move` and `undo_move` rose from 4 of 11,782 in the profile
with one thread to 164 of 26,143 with eight.
`game_ply` is the last field of the 151 KB `Position` that each thread allocates on the shared
heap, so another thread's data can share its cache line (false sharing).

Three read-only audits checked the search side, the low-level code and the network and build
settings. They used the profiles and the disassembly of both engines, and each proposed changes
with evidence. The profiles, the disassembly notes and the patches are in
`dist/perf-19-20261222/`.

### Changes

Each change was built alone on `ccaafe40` (1b and 1c on 1), gave `bench` 2363272, and was
measured against the unchanged baseline with `tests/speed.py` on logical processor 4 (one
thread), with the number of rounds given. Changes 1 and 2 were also measured in 30 paired rounds
of the harness (20 on the held-out positions), in the same rounds as the baseline. With eight threads `tests/speed.py` searches a different number of nodes in each
run and its intervals were 4 to 12 % wide, so the multi-thread effects were measured with the
fixed node counts of the baseline.

| # | Change | Result | Decision |
| --- | --- | --- | --- |
| 1 | Ranked sort: compare positions as `i32`. With `usize` LLVM used 64-bit lanes and 3 to 4 times the instructions of the C++ build for 16 and 32 moves | 1.007 (0.996 to 1.016), 1.006 (0.994 to 1.015) in 40 rounds each, 1.002 (0.996 to 1.009) in 100. Paired rounds: bench 1.012 (0.992 to 1.031), held out 1.004 (0.990 to 1.017), per cycle 1.008 (1.000 to 1.015) and 1.007 (1.003 to 1.012) | Rejected: positive in every run, but no interval of the wall-clock time entirely above 1 |
| 1b | On 1: up to two moves before the call of the sort, which saves 10 vector registers first | against 1: 0.994 (0.980 to 1.009), 60 rounds | Rejected |
| 1c | On 1: `ScoredMove` without padding, copied as 8 bytes | against 1: 0.996 (0.974 to 1.016), 60 rounds | Rejected |
| 2 | Accumulator updates: one list of at most 151 rows per side instead of two of 288, so no stack probes in `evaluate`, `forward` and `bring_to`; no zeroed temporary accumulation | 1.007 (1.001 to 1.012), 40 rounds. Paired rounds: bench 1.007 (0.988 to 1.025), held out 1.010 (0.995 to 1.023), per cycle 1.007 (0.998 to 1.015) and 1.005 (0.999 to 1.012) | **Kept** (`d0604312`), on the one run of `tests/speed.py` |
| 3 | One transformed input per accumulator stack instead of clearing 1 KB per evaluation | 1.006 (0.991 to 1.019) in 40 rounds, 1.011 (1.002 to 1.019) in 100 | **Kept** (`755fc259`) |
| 4 | Move generation: the length of the list stored once per bitboard instead of per move | 0.994 (0.982 to 1.000), 40 rounds | Rejected |
| 5 | `Position` aligned to 128 bytes, against false sharing | one thread, in the first final run (see below): 1.003 (0.978 to 1.018), 40 rounds. On 2 and 3, against 2 and 3: 8 threads 1.035 (1.011 to 1.060), 20 rounds; 4 threads 1.014 (1.006 to 1.022), 16 rounds | **Kept** (`3ead15c4`) |
| 6 | `compute_threats` returns one value instead of the array | 0.998 (0.989 to 1.018), 40 rounds | Rejected |
| 7 | `StateInfo` aligned to 64 bytes (320 instead of 296 bytes) | 0.998 (0.990 to 1.006), 100 rounds | Rejected |
| 8 | Build: `-C target-cpu=x86-64` with the same 19 features instead of `x86-64-v3`. Removes 212 of 215 `xor` instructions that LLVM puts before `tzcnt`, `lzcnt` and `popcnt` for older processors | 1.004 (0.993 to 1.014), 100 rounds | Rejected |

Change 5 was measured on top of 2 and 3. Alone against the baseline with eight threads it gave
1.012 (0.990 to 1.038) in 16 rounds of the first final run, which is not conclusive. That run was
disturbed with one and four threads. The eight-thread rounds were not: other programs used 6.7
logical processors (median), 9.5 at most. The profile of the result confirms
the cause: with eight threads, the samples after the updates of `game_ply` fell from 6.3 to 0.7
per thousand. Changes 1 and 2 had similar evidence. Change 1 was positive in every run and per cycle in the
paired rounds, but in none of its three runs of `tests/speed.py` was the interval entirely above
1, so it stays out. Change 2 passed the criterion in its one run of `tests/speed.py`, with a lower
bound of 1.001, while its paired rounds were inconclusive. The result of all three kept changes
together is shown below.

Not tried: issuing the prefetches of the history tables before the new state is written
(expected 0 to 0.7 %, low confidence), splitting `see_ge` at its early exits, narrower fields in
`DirtyPiece`, the inlining threshold that Stockfish's Makefile passes to Clang, and code
alignment.

### Result

`3ead15c4` against the baseline and against official Stockfish, in the same rounds: 16
paired rounds (12 for the held-out positions with 4 and 8 threads) and one warm-up (seeds
2026122261 to 2026122266). Other programs used 2.5 to 5.8 logical processors (median).

| Workload | After against before | After against Stockfish | Before against Stockfish |
| --- | --- | --- | --- |
| 1 thread, bench | **1.020** (1.002 to 1.039), per cycle 1.013 (1.006 to 1.022) | 0.957 (0.931 to 0.979) | 0.938 (0.919 to 0.957) |
| 1 thread, held out | **1.010** (0.995 to 1.025), per cycle 1.011 (1.004 to 1.017) | 0.973 (0.957 to 0.987) | 0.963 (0.949 to 0.978) |
| 4 threads, bench | **1.021** (1.008 to 1.037), per cycle 1.026 (1.015 to 1.039) | 0.951 (0.942 to 0.959) | 0.931 (0.916 to 0.944) |
| 4 threads, held out | **1.011** (1.005 to 1.017), per cycle 1.017 (1.014 to 1.022) | 0.971 (0.965 to 0.977) | 0.961 (0.955 to 0.968) |
| 8 threads, bench | **1.029** (1.002 to 1.057), per cycle 1.035 (1.007 to 1.064) | 0.933 (0.918 to 0.948) | 0.907 (0.886 to 0.929) |
| 8 threads, held out | **1.023** (1.006 to 1.041), per cycle 1.025 (1.009 to 1.042) | 0.970 (0.958 to 0.982) | 0.948 (0.939 to 0.958) |

`tests/speed.py`, `3ead15c4` against `ccaafe40`, one thread on processor 4, 100 rounds: **1.018
(1.004 to 1.029)**.

Medians:

| Workload | Engine | Nodes | Time, ms | Nodes per second | Variation |
| --- | --- | --- | --- | --- | --- |
| 1 thread, bench | Rust before | 2,363,272 | 1,888 | 1,251,402 | 5.2 % |
| | Rust after | 2,363,272 | 1,842 | 1,282,646 | 4.5 % |
| | Stockfish | 2,363,272 | 1,778 | 1,328,801 | 4.7 % |
| 1 thread, held out | Rust before | 1,807,200 | 1,780 | 1,015,566 | 2.7 % |
| | Rust after | 1,807,200 | 1,766 | 1,023,330 | 2.4 % |
| | Stockfish | 1,807,200 | 1,726 | 1,047,348 | 1.7 % |
| 4 threads, bench | Rust before | 12,015,938 | 3,432 | 3,501,411 | 2.3 % |
| | Rust after | 12,016,756 | 3,396 | 3,538,296 | 1.2 % |
| | Stockfish | 12,016,540 | 3,226 | 3,725,907 | 1.2 % |
| 4 threads, held out | Rust before | 20,048,049 | 7,352 | 2,726,756 | 0.8 % |
| | Rust after | 20,053,729 | 7,266 | 2,759,250 | 0.6 % |
| | Stockfish | 20,052,280 | 7,052 | 2,842,722 | 1.0 % |
| 8 threads, bench | Rust before | 12,034,995 | 2,178 | 5,525,666 | 4.0 % |
| | Rust after | 12,037,153 | 2,112 | 5,702,216 | 3.6 % |
| | Stockfish | 12,032,954 | 1,978 | 6,086,178 | 3.9 % |
| 8 threads, held out | Rust before | 20,104,234 | 4,596 | 4,374,296 | 1.6 % |
| | Rust after | 20,117,637 | 4,516 | 4,451,142 | 1.9 % |
| | Stockfish | 20,104,791 | 4,382 | 4,590,584 | 1.3 % |

These are the results of a repeat. A first run of the same comparison, an hour earlier, was
disturbed by a build of another project on the same computer (up to 29 logical processors
busy). Its 4-thread results varied by up to 38 % and are not used. The others are less clear
than the repeat:
- one thread: 1.007 (0.984 to 1.032) on the bench and 0.985 (0.957 to 1.012) on the held-out
  positions; `tests/speed.py` 1.005 (0.989 to 1.028) in 40 rounds;
- eight threads: 1.029 (1.002 to 1.058) on the bench and 0.996 (0.968 to 1.018) on the
  held-out positions; `tests/speed.py` 1.025 (0.976 to 1.045) in 20 rounds.

What this shows:

- **The Rust engine became faster by about 1 to 2 % with one thread and 1 to 3 % with four and
  eight**, with the same search: the same nodes with one thread, and `bench` 2363272. All
  intervals are above 1, except for the held-out positions with one thread in wall-clock time,
  0.995 to 1.025; per cycle that is 1.004 to 1.017.
- **It is still slower than official Stockfish:**
  - with one thread 0.957 on the bench and 0.973 on the held-out positions;
  - with four threads 0.951 and 0.971;
  - with eight threads 0.933 and 0.970.

  **The goal of 1 % faster than Stockfish was not reached.** Even the same speed would need
  another 3 to 7 %, and the goal 4 to 8 %.
- **No claim about playing strength.** A higher speed with the same search can only matter in
  games with a clock; no games were played.

### Correctness

On `3ead15c4`, and the formatting, clippy and the tests again on `696d186b`. That commit
derives both pointers of the in-place update from one `*mut` and corrects comments; the machine
code of the AVX-VNNI build is byte for byte that of `3ead15c4`.
- `cargo fmt --check`, `cargo clippy --release --all-targets --locked -- -D warnings`: no
  findings (log in `validation/`).
- `cargo test --release`: 18 of 18. These include the perft suite, incremental against full
  evaluation, and agreement of the scalar, AVX2 and AVX-VNNI variants of the network.
- `tests/differential.py` against the C++ engine `77b4fd0a`, all parts except tablebases: no
  difference. That is perft on 20 positions (13,237,177,237 nodes), 21,606 positions, 42 FENs,
  5,308 evaluations, 400 searches, 394 searches with the clock, 100 with reduced strength, and
  78 after changes of options.
- `tests/nayeem.py`, UCI and opening book: 25 of 25 on the portable build and on the build with
  `-C target-cpu=x86-64-v3`, the flags of the two Windows packages. Both give `bench` 2363272.
- Multi-thread search: the differential searches and `tests/stability.py`.

`tests/stability.py` for 120 seconds, games with a clock against the C++ engine as referee,
with 1, 2 or 4 threads, alternately with the released 11.0.0 for AVX2 and the same build of the
branch:
- **Quiet computer:** two runs of each, no crash, illegal move or loss on time. The branch
  played 314 and 325 games, 11.0.0 327 and 316.
- **During the build of another project**, with up to 29 logical processors busy, both lost
  games on time:
  - 11.0.0 in one of two runs (0.020 s used with 0.019 s left);
  - the branch in two of three (0.110 s with 0.028 s left, and 0.172 s with 0.124 s left, the
    latter with 6 games at the same time).

  An overloaded processor delays the answers of both versions in the same way. This is not a
  difference between them. Losses on time of both the Rust and the C++ engine had already been
  seen on this processor with 8 threads that were not bound to the performance cores, see the
  [package README](../../packaging/README-windows.txt).

## Third round: 11.0.1

Issue #19 once more, measured on 23 December 2026 for version 11.0.1. The goal was again a
Rust engine 1 % faster than official Stockfish `358d1948`. **It was not reached.** Two changes
are kept. The Rust engine now reaches 0.97 to 0.99 of the speed of official Stockfish.

| Name | Build |
| --- | --- |
| 11.0.0 | `ccaafe40`, the source of the release |
| PR #46 | `be2b1a37`, the code of `master` at `f817f364` |
| After | `72886fe9`, two commits on `f817f364` |
| Stockfish | official `358d1948`, the same build as in the second round: GCC 16.2.0 with PGO |

All Rust builds are made as above: Rust 1.100.1 with LLVM 23.1.5, `-C target-cpu=x86-64-v3
-C target-feature=+avxvnni`, fat LTO, one code generation unit, no PGO. All engines use the same
network. The workloads are those of the second round:
- one thread: `bench 16 1 13`, and the 40 held-out positions to depth 13;
- four and eight threads: the 12 bench positions with 1 million nodes each, and the 40 held-out
  positions with 500,000 nodes each, 64 MB hash.

### Method on a busy computer

Other programs were running throughout. Where the load was recorded, from 01:20 to 03:00, they
used 3.4 to 4.6 logical processors on average and up to 8, and the performance cores were never
quiet. Run one after the other, as in the earlier rounds:
- two copies of the same machine code, which differed only in the file, gave 0.968 (0.942 to
  0.996) in 20 rounds;
- single runs varied by 4 to 8 % (standard deviation).

Differences of 1 or 2 % could not be measured that way.

So the two engines of a comparison ran **at the same time**, each bound to its own processors,
and the processors were swapped every round:

| Threads | Processors of the two engines |
| --- | --- |
| 1 | 0 and 2 |
| 4 | 0, 2, 4, 6 and 8, 10, 12, 14 |
| 8 | 0, 2, …, 14 and 1, 3, …, 15: every performance core runs one thread of each engine |

- **Samples.** Two consecutive rounds, with the processors swapped, make one sample: the mean of
  the two logarithmic ratios of the nodes per second. The intervals are 95 % bootstrap intervals
  over these samples.
- **Control.** Two copies of the same machine code gave 0.9993 (0.9969 to 1.0014) on the bench and
  1.0011 (0.9976 to 1.0047) on the held-out positions. A sample varies by 0.5 to 0.7 %.
- **Four threads.** Processors 0, 2, 4 and 6 gave both engines about 25 % fewer nodes per second
  than 8, 10, 12 and 14. The cause was not investigated; the swap cancels it within each
  sample.
- **Eight threads.** Two engines share every core, which is not how the engine is used. The
  results compare the engines under that load, not the speed of one engine alone.
- **Speeds in this section** are therefore lower than those of one engine alone.
- **Output.** The harness read the output of A before that of B. B would have waited if its
  output had filled the pipe of 4 KB, but no output was larger than 3,825 bytes.
  `tests/speed.py` reads all outputs at the same time.

`tests/speed.py` can now measure this way, with `--cpus 0/2` for example. It then computes one
ratio per rotation of the processors. See [Benchmarking](../BENCHMARKING.md#speed).

### Candidates

Five agents each investigated one area, read-only. They used new profiles of PR #46 (two with one
thread, 10,624 and 10,594 samples, and one with eight threads, 20,123 samples) and the machine
code of both engines:
- the sorting and ordering of the moves;
- the history tables and their prefetches;
- the early exits of `see_ge`;
- the layout of `DirtyPiece`;
- making and unmaking moves.

Two areas turned out to be at parity:
- **`see_ge`:** Stockfish built with Clang saves the same registers, and `see_ge` takes 2.3 to 2.6 %
  of the run in Rust against 2.7 to 2.8 % in Stockfish.
- **`DirtyPiece`:** its whole layout costs at most 0.4 %.

The agents found one wait in two ways: `do_move` collects the carried state in a local copy with
narrow stores, then copies it to the new state with 32-byte loads. The processor cannot forward
narrow stores into a wide load, and the prefetch of the history tables read its keys back from
the new state.

Each of the 11 patches was built alone on `e896c339`, which has the same code as PR #46. Each gave
`bench` 2363272 and passed `cargo test`, clippy and rustfmt. Each was measured against PR #46 with
one thread in 20 pairs of rounds on the bench. With 11 comparisons a few small results above 1
are expected by chance, so every change whose interval was entirely above 1 was measured again
on top of the kept changes.

| Area | Change | Against PR #46 | Decision |
| --- | --- | --- | --- |
| Sorting | Ranked sort: the −1 for earlier moves comes from a constant table instead of a comparison of positions. 20 instead of 58 instructions in the loop for 16 moves, 31 instead of 90 for 32 | 1.0113 (1.0083 to 1.0146); held out 1.0089 (1.0062 to 1.0118) | **Kept** (`6cd7f4ad`) |
| History | Prefetch of the shared histories from the local keys instead of from the new state | 1.0047 (1.0021 to 1.0074); held out 1.0037 (0.9980 to 1.0089); on top of the sort, see below | **Kept** (`72886fe9`) |
| History | The carried state changed in the new state, as in C++ (in the second round: 1.000) | 1.0047 (1.0016 to 1.0078); on top of the kept changes 0.9945 (0.9914 to 0.9978), held out 0.9935 (0.9905 to 0.9965) | Rejected |
| Ordering | The check squares read once before the quiet moves are scored | 1.0036 (1.0013 to 1.0060); on top of the kept changes 1.0004 (0.9980 to 1.0025), held out 1.0007 (0.9971 to 1.0036) | Rejected |
| `see_ge` | Early exits inlined, the exchange in a function of its own, and a shortcut for an undefended target from the cached threats | 1.0031 (1.0004 to 1.0059); on top of the kept changes 1.0011 (0.9983 to 1.0042), held out 1.0008 (0.9979 to 1.0034) | Rejected |
| `see_ge` | Only the shortcut | 0.9969 (0.9939 to 0.9999) | Rejected |
| `see_ge` | Only the function of its own | 1.0006 (0.9976 to 1.0036) | Rejected |
| Making moves | The carried state changed with constant indices, so that it stays in registers | 0.9996 (0.9970 to 1.0020) | Rejected |
| Making moves | `compute_threats` stores each entry from a register | 0.9974 (0.9953 to 1.0000) | Rejected |
| `DirtyPiece` | The length of the list kept in a register | 0.9995 (0.9967 to 1.0020) | Rejected |
| `DirtyPiece` | Bytes in the order of C++ | 1.0010 (0.9988 to 1.0034) | Rejected |

An independent review of the two kept commits found them correct:
- the table gives the same rank as the comparison for every size used (8, 16 and 32 moves);
- the keys are those that `pawn_key()` and the other accessors return after the move, for every
  kind of move, so the same entries are prefetched.

### Result

The two kept changes together (`72886fe9`) against PR #46. The prefetch change was also measured
on top of the sort alone:

| Workload | After against PR #46 | Prefetch on top of the sort |
| --- | --- | --- |
| 1 thread, bench | **1.0176** (1.0154 to 1.0199); repeat 1.0146 (1.0118 to 1.0173) | 1.0089 (1.0066 to 1.0113) |
| 1 thread, held out | **1.0150** (1.0129 to 1.0171); repeat 1.0185 (1.0149 to 1.0219) | 1.0085 (1.0057 to 1.0109) |
| 4 threads, bench | **1.0106** (1.0043 to 1.0170) | 1.0074 (1.0001 to 1.0151) |
| 4 threads, held out | **1.0156** (1.0129 to 1.0186) | 1.0082 (1.0049 to 1.0113) |
| 8 threads, bench | **1.0181** (1.0147 to 1.0218) | 1.0122 (1.0082 to 1.0163) |
| 8 threads, held out | **1.0156** (1.0147 to 1.0165) | 1.0113 (1.0106 to 1.0121) |

With one thread there are 30 pairs of rounds on the bench and 15 on the held-out positions; the
repeat and the right column have 20 each. With four and eight threads there are 15.

`tests/speed.py --cpus 0/2` with one thread, 40 rounds each. The first column is the version of
commit `3b1889ea`, the second the final one, which reads all outputs at the same time and rotates
the order of the starts:

| Comparison | First version | Final version |
| --- | --- | --- |
| After against PR #46 | **1.016** (1.013 to 1.018) | **1.017** (1.011 to 1.020) |
| The sort alone against PR #46 | | **1.012** (1.009 to 1.016) |
| The prefetch on top of the sort | | **1.007** (1.002 to 1.010) |
| Two copies of PR #46 | 1.000 (0.996 to 1.003) | 1.005 (0.998 to 1.009) |

So each kept change passed the criterion of the issue alone: the whole interval is above 1.

With four and eight threads `tests/speed.py` searches a different number of nodes in each run
and was inconclusive: 1.020 (0.962 to 1.046) and 1.019 (0.998 to 1.046) in 20 rounds.

Against official Stockfish, each Rust version in pairs of its own with Stockfish:

| Workload | 11.0.0 | PR #46 | After |
| --- | --- | --- | --- |
| 1 thread, bench | 0.948 (0.945 to 0.952) | 0.954 (0.951 to 0.957) | **0.974** (0.971 to 0.977) |
| 1 thread, held out | 0.959 (0.956 to 0.962) | 0.969 (0.966 to 0.971) | **0.988** (0.984 to 0.991) |
| 4 threads, bench | 0.937 (0.933 to 0.942) | 0.955 (0.951 to 0.959) | **0.966** (0.959 to 0.972) |
| 4 threads, held out | 0.960 (0.956 to 0.964) | 0.970 (0.967 to 0.973) | **0.983** (0.979 to 0.987) |
| 8 threads, bench | 0.937 (0.934 to 0.940) | 0.956 (0.951 to 0.961) | **0.968** (0.965 to 0.971) |
| 8 threads, held out | 0.967 (0.965 to 0.969) | 0.981 (0.980 to 0.982) | **0.994** (0.993 to 0.995) |

This table has 20 pairs of rounds with one thread and 15 with four and eight.

PR #46 against 11.0.0 directly:

| Threads | Bench | Held out |
| --- | --- | --- |
| 1 | 1.014 (1.011 to 1.017) | 1.010 (1.007 to 1.013) |
| 4 | 1.011 (1.004 to 1.018) | 1.015 (1.011 to 1.020) |
| 8 | 1.020 (1.016 to 1.025) | 1.017 (1.014 to 1.020) |

Medians in the runs against Stockfish. With another engine on the neighbouring core they are
lower than for one engine alone. With four threads the faster processors raise one half of the
runs, so the medians there say little:

| Workload | Engine | Nodes | Time, ms | Nodes per second |
| --- | --- | --- | --- | --- |
| 1 thread, bench | 11.0.0 | 2,363,272 | 2,300 | 1,027,509 |
| | PR #46 | 2,363,272 | 2,258 | 1,046,622 |
| | After | 2,363,272 | 2,227 | 1,061,190 |
| | Stockfish | 2,363,272 | 2,162 | 1,092,842 |
| 1 thread, held out | 11.0.0 | 1,807,200 | 2,203 | 820,335 |
| | PR #46 | 1,807,200 | 2,192 | 824,264 |
| | After | 1,807,200 | 2,165 | 834,734 |
| | Stockfish | 1,807,200 | 2,128 | 849,048 |
| 4 threads, bench | 11.0.0 | 12,016,924 | 4,594 | 2,637,515 |
| | PR #46 | 12,017,473 | 4,534 | 2,680,118 |
| | After | 12,018,549 | 4,349 | 2,811,777 |
| | Stockfish | 12,022,111 | 4,238 | 2,876,001 |
| 4 threads, held out | 11.0.0 | 20,057,162 | 9,577 | 2,128,434 |
| | PR #46 | 20,060,490 | 9,580 | 2,130,385 |
| | After | 20,060,344 | 9,551 | 2,135,034 |
| | Stockfish | 20,071,360 | 9,318 | 2,189,962 |
| 8 threads, bench | 11.0.0 | 12,034,350 | 3,500 | 3,437,338 |
| | PR #46 | 12,032,608 | 3,422 | 3,513,520 |
| | After | 12,031,274 | 3,354 | 3,586,884 |
| | Stockfish | 12,034,037 | 3,272 | 3,678,900 |
| 8 threads, held out | 11.0.0 | 20,100,592 | 7,625 | 2,636,292 |
| | PR #46 | 20,099,226 | 7,467 | 2,691,470 |
| | After | 20,097,610 | 7,360 | 2,729,995 |
| | Stockfish | 20,099,647 | 7,342 | 2,738,968 |

What this shows:

- **The Rust engine became faster by 1 to 2 % against PR #46**, with the same search: `bench`
  2363272, and the same nodes with one thread. This holds with 1, 4 and 8 threads, on the bench
  and on the held-out positions. Against 11.0.0 that makes about 2 to 4 %, computed from the
  ratios above.
- **It is still slower than official Stockfish with GCC PGO.** It reaches:
  - with one thread, 0.974 on the bench and 0.988 on the held-out positions;
  - with four threads, 0.966 and 0.983;
  - with eight, 0.968 and 0.994.

  **The goal of 1 % faster than Stockfish was not reached.** Equal speed would need another
  0.6 to 3.6 %, the goal 1.6 to 4.6 %.
- **Different compilers.** Stockfish is built with GCC and profile-guided optimization, the Rust
  engine without, because PGO gave Rust nothing measurable (see [above](#profile-guided-optimization)).
- **No claim about playing strength.** A higher speed with the same search can only matter in
  games with a clock, and no games were played.

### Correctness

All checks ran on `3b1889ea`, which has the two changes and the change of `tests/speed.py`. The
logs are in `validation/`.
- `cargo fmt --check` and `cargo clippy --release --all-targets --locked -- -D warnings`: no
  findings.
- `cargo test --release`: 18 of 18. Among them are the perft suite, incremental against full
  evaluation, the agreement of the scalar, AVX2 and AVX-VNNI network code, and the sort compared
  with an insertion sort.
- `tests/differential.py` against the C++ engine `77b4fd0a`, all parts except tablebases: no
  difference. That is:
  - perft on 20 positions (13,237,177,237 nodes);
  - 21,606 positions and 42 FENs;
  - 5,308 evaluations;
  - 400 searches, 394 searches with the clock, 100 with reduced strength;
  - 78 searches after changes of options.
- `tests/nayeem.py`, UCI and opening book: 25 of 25 on the portable build and 25 of 25 on the build
  with `-C target-cpu=x86-64-v3`, the flags of the two Windows packages. Every build gives `bench`
  2363272.
- `tests/stability.py` for 120 seconds against the C++ engine, with the AVX2 build: 320 games,
  no crash, illegal move or loss on time.
- The AVX-VNNI build of these checks has the same machine code (`.text`) as the build that was
  measured.

## Fourth round: processors without AVX2

Issue #49, measured on 23 December 2026 for version 11.0.1. A tester reported on Playchess that
Nayeem showed 220 to 300 kN/s, against 900 to 1,500 kN/s for the engines he usually runs there.
His processor, package and settings are not known, so the report itself could not be reproduced.

**What was checked.**
- The engine's own output was already verified for 11.0.0: `nps` equals `nodes * 1000 / time`
  in every full `info` line at 1, 4 and 8 threads, and agrees with a separate clock (#29).
- The ChessBase help does not say whether the kN/s display is computed by the program or taken
  from `info nps`. It says that a click switches between total nodes and nodes per second, and
  that the number of threads set by the user for a UCI engine is used as it is ("Smart CPU
  usage" in the [Playchess help](https://help.chessbase.com/playchess/7/eng/000571.htm)).
  Nayeem starts with `Threads` 1, as Stockfish does. An engine with one thread shows far
  fewer nodes per second than one with all cores.
- **On processors without AVX2 the portable package used the scalar code of the network.** On
  the i9-14900HX, the 11.0.0 portable package with `NAYEEM_SIMD=scalar` reached 0.218 of its
  normal speed (248,765 against 1,138,926 nodes per second, one unpaired run of the bench), and
  the network took 88 % of the time, 62 % in its first layer. Stockfish has builds for SSE4.1
  and SSE2. Nayeem had nothing between AVX2 and scalar code.

Either cause fits the report. Which one applies there is not known. The package README now
explains both and how to see them: the engine writes `info string Using 1 thread` and
`info string NNUE evaluation using ... (..., SSSE3)` at the start of each search.

**The change.** A third variant of the network code, `Isa::Ssse3`, uses 128-bit vectors with SSE2
and the SSSE3 instruction `pmaddubsw`, which Intel processors have since the Core 2 and AMD
processors since Bobcat and Bulldozer (2011). Older AMD processors of the K8 and K10 families,
such as Athlon 64, Athlon II, Phenom, Sempron, Turion and the first A- and E2-series, lack it
and keep the scalar code. It is chosen at the start like AVX2. With 128-bit vectors the
instructions keep the order of the values, so the network is stored as for the scalar code. It
gives the same integers as the other variants. In the portable build its 72 `pmaddubsw` are the
only new instructions above SSE2 outside the AVX code. The others were there before: `tzcnt`, which older processors
execute as `bsf`, three SSE3 instructions of Rust's target for Windows, and `xgetbv` for the
feature detection.

**Method.** Measured with both engines at the same time, as in the third round, on this processor
with the code selected by `NAYEEM_SIMD`. The Rust builds are the portable build without target
flags, as in the package, so that the code is compiled as a processor without AVX2 gets it.
Stockfish `358d1948` was built with GCC 16.2.0 and PGO (`make profile-build`) for
`x86-64-sse41-popcnt` and for `x86-64` (SSE2), the official builds for processors without AVX2.
A processor without AVX2 has other caches and another core, so these ratios hold for this
processor only. No processor without AVX2 was available (#17).

| Name | Build |
| --- | --- |
| 11.0.0 | the published packages, `ccaafe40` |
| Before | `fb019174`, `master` with #46 and #47 |
| SSSE3 | `211c7695`, the new code on `fb019174` |

Results (nodes per second, 95 % intervals). One thread: 10 pairs of rounds; four and eight: 5.
With eight threads the two engines share the performance cores, one thread of each per core.

| Workload | SSSE3 against Before with scalar | Against Stockfish SSE4.1 | Against Stockfish SSE2 |
| --- | --- | --- | --- |
| 1 thread, bench | **3.405** (3.379 to 3.434) | 1.009 (1.006 to 1.012) | 1.302 (1.298 to 1.306) |
| 1 thread, held out | **3.364** (3.345 to 3.382) | 1.028 (1.026 to 1.030) | 1.348 (1.343 to 1.354) |
| 4 threads, bench | **2.997** (2.964 to 3.026) | 1.016 (0.991 to 1.047) | 1.262 (1.251 to 1.275) |
| 4 threads, held out | **3.023** (2.921 to 3.131) | 1.017 (1.000 to 1.037) | 1.288 (1.282 to 1.294) |
| 8 threads, bench | **2.163** (2.121 to 2.206) | 1.001 (0.998 to 1.005) | 1.166 (1.156 to 1.176) |
| 8 threads, held out | **2.147** (2.140 to 2.154) | 1.021 (1.018 to 1.023) | 1.191 (1.188 to 1.194) |

The comparison with Stockfish's SSE2 build with four and eight threads was made with the final
build `aeb35dc1`.

The 11.0.0 portable package with the scalar code against the new portable build with SSSE3, one
thread: 3.447 (3.414 to 3.483) on the bench and 3.439 (3.381 to 3.492) held out.

So on this processor the SSSE3 code is about as fast as Stockfish's build for SSE4.1, which also
uses `popcnt`: 1.001 to 1.028, and one interval (four threads, bench) contains 1. Stockfish's
build for SSE2 has no SSSE3 and is slower. That is no claim about a real processor without
AVX2.

**The code for processors with AVX2.** This processor has AVX-VNNI, so every build chooses
AVX-VNNI at the start unless `NAYEEM_SIMD=avx2` selects the AVX2 code. The new code against
`fb019174`:

| Build and code | Threads | Bench | Held out |
| --- | --- | --- | --- |
| portable, AVX-VNNI | 1 | 0.998 (0.995 to 1.001) | 0.998 (0.997 to 1.000) |
| portable, AVX2 | 1 | 1.011 (1.005 to 1.018) | 1.002 (0.998 to 1.006) |
| `x86-64-v3` (the avx2 package), AVX-VNNI | 1 | 1.001 (0.998 to 1.003) | 1.002 (0.999 to 1.006) |
| `x86-64-v3`, AVX2 | 1 | 1.001 (0.998 to 1.004) | 1.005 (1.000 to 1.011) |
| `x86-64-v3`, AVX2 | 4 | 1.008 (0.998 to 1.020) | 1.000 (0.983 to 1.014) |
| `x86-64-v3`, AVX2 | 8 | 0.998 (0.994 to 1.001) | **0.996 (0.995 to 0.998)** |
| AVX-VNNI build | 1 | 0.999 (0.994 to 1.006) | 0.998 (0.993 to 1.002) |
| AVX-VNNI build | 8 | 1.000 (0.998 to 1.002) | **0.998 (0.997 to 0.999)** |
| A/A: two identical copies of the final `x86-64-v3` build, AVX2 | 8 | 1.001 (0.998 to 1.003) | 0.998 (0.994 to 1.000) |

One thread: 10 pairs of rounds, four threads: 5, eight threads: 15. The rows with AVX-VNNI and
one thread are `211c7695`, the others the final build `aeb35dc1`.

**Two intervals lie entirely below 1**, both with eight threads on the held-out positions. In the
AVX-VNNI build the new code is never run and the program differs by 192 bytes. A difference of
0.2 % there therefore comes from where the code lies in memory, and two identical programs
differed as much. For the AVX2 code, a first run with 5 pairs of rounds gave 0.995 (0.995 to
0.996). **Criterion 3 of #49 (no interval entirely below 1) is therefore not met in these two
cases.** In every other workload the AVX2 and AVX-VNNI code is as fast as before. The owner
accepted the two cases as an exception to criterion 3 on 23 December 2026.

**Rejected:** keeping the compiler from inlining the SSSE3 code into the update of the
accumulator in the `x86-64-v3` build (`#[inline(never)]`, branch `exp/1101-sse-noinline`).
There SSSE3 is enabled for the whole program, and the update contained the SSSE3 code next to
the AVX2 code. Against the final build it gained 1.003 (1.002 to 1.004) with AVX2, eight
threads and the held-out positions, but lost 0.997 (0.995 to 0.999) with AVX-VNNI, one thread
and the held-out positions. It moved the loss to another workload.

`tests/speed.py --simd scalar/ssse3 --cpus 0/2` with Before and the final build `aeb35dc1`, one
thread, 40 rounds: **3.393** (3.343 to 3.613). During part of this run another program used up
to 9 cores, which lowered both speeds.

**Against the packages of 11.0.0.** Builds of the new code with the flags of the two packages
against the published packages of 11.0.0, both at the same time. Both packages choose AVX-VNNI on
this processor; the rows with AVX2 select it with `NAYEEM_SIMD`. The AVX-VNNI rows with one and
four threads are `211c7695`; with eight threads that run was repeated with `aeb35dc1`, because
another program started during the first one (1.033 and 1.031 there). The other rows are
`aeb35dc1`:

| Package and code | Threads | Bench | Held out |
| --- | --- | --- | --- |
| avx2, AVX-VNNI | 1 | 1.026 (1.023 to 1.029) | 1.021 (1.015 to 1.027) |
| avx2, AVX-VNNI | 4 | 1.030 (1.025 to 1.036) | 1.039 (1.024 to 1.052) |
| avx2, AVX-VNNI | 8 | 1.026 (1.018 to 1.037) | 1.035 (1.030 to 1.040) |
| avx2, AVX2 | 1 | 1.021 (1.019 to 1.023) | 1.020 (1.017 to 1.024) |
| avx2, AVX2 | 4 | 1.031 (1.019 to 1.043) | 1.025 (1.019 to 1.032) |
| avx2, AVX2 | 8 | 1.021 (1.019 to 1.024) | 1.027 (1.026 to 1.028) |
| portable, AVX-VNNI | 1 | 1.034 (1.032 to 1.037) | 1.029 (1.024 to 1.034) |
| portable, AVX2 | 1 | 1.034 (1.030 to 1.038) | 1.030 (1.027 to 1.033) |
| portable, scalar against SSSE3 | 1 | 3.447 (3.414 to 3.483) | 3.439 (3.381 to 3.492) |

**Against official Stockfish with AVX-VNNI**, the final AVX-VNNI build `aeb35dc1` against the
Stockfish build of the second and third round. A first attempt ran while another program used
about 9 cores, with a spread of 7 to 10 % per pair of rounds with one thread, and is not used:

| Workload | Final build against Stockfish |
| --- | --- |
| 1 thread, bench | 0.973 (0.968 to 0.977) |
| 1 thread, held out | 0.985 (0.981 to 0.990) |
| 4 threads, bench | 0.969 (0.957 to 0.983) |
| 4 threads, held out | 0.984 (0.973 to 0.994) |
| 8 threads, bench | 0.966 (0.958 to 0.974) |
| 8 threads, held out | 0.994 (0.991 to 0.995) |

These agree with the third round within the intervals: the Rust engine is still 0.6 to 3.4 %
slower than official Stockfish, and the goal of 1 % faster was not reached.

**Rejected:** 16 vectors per tile instead of 8 in the accumulator update: 0.971 (0.968 to 0.974)
on the bench, 0.971 (0.969 to 0.974) held out. x86-64 has 16 vector registers, so the tile and
the temporaries do not fit (branch `exp/1101-sse-regs16`).

### Correctness

All checks ran on `aeb35dc1`, the new code with the corrections of the review, except the list
of instructions, which was made with the build of `211c7695` and repeated with the same counts
on the portable package of the release candidate. The logs are in `validation/`.
- `cargo fmt --check`, `cargo clippy --release --all-targets --locked -- -D warnings`: no
  findings. `cargo test --release`: 18 of 18, among them the agreement of the scalar, SSSE3,
  AVX2 and AVX-VNNI network code on 92 stacks of evaluations, and incremental against full
  evaluation for each variant.
- Each of the three builds (portable, `x86-64-v3` as the avx2 package, AVX-VNNI) names the code
  that `NAYEEM_SIMD` selects (the AVX-VNNI build always uses its own) and gives `bench` 2363272
  with every one of them.
- `tests/differential.py` against the C++ engine `77b4fd0a`, all parts except tablebases, once
  with the portable build and `NAYEEM_SIMD=ssse3`, once with the AVX-VNNI build: no difference.
  Each time perft on 20 positions (13,237,177,237 nodes), 21,606 positions, 42 FENs, 5,308
  evaluations, 400 searches, 394 with the clock, 100 with reduced strength and 78 after changes
  of options.
- `tests/nayeem.py`: 25 of 25 on the portable build, on the portable build with
  `NAYEEM_SIMD=ssse3`, and on the `x86-64-v3` build.
- `tests/stability.py` for 120 seconds against the C++ engine, portable build with
  `NAYEEM_SIMD=ssse3`: 307 games, no crash, illegal move or loss on time.
- The instructions above SSE2 in the portable build were listed by function (`objdump`); the
  only new ones are the 72 `pmaddubsw` of the SSSE3 code.

## Fifth round: after the update to Stockfish a41917b9

24 December 2026, Rust `721cdc6c` against official Stockfish `a41917b9` with GCC PGO, both with
`nn-c4ea7c94357a.nnue` and bench 2812857. After the update the Rust engine reached 95.2 to
97.1 % of Stockfish at 1, 4 and 8 threads (see [the Rust README](README.md#speed)), 1 to 2 points
less than 11.0.1 against its Stockfish, because Stockfish `2f24354c` makes the code of GCC about
2 % faster. That change works around a weakness of GCC (each accumulator register was carried
twice); upstream found Clang's code unchanged, and Rust is compiled by LLVM like Clang, so there
is nothing to port.

### Profiles

Two profiles of each engine with the sampling profiler, `bench 16 1 16` on logical processor 4,
in the order Rust, Stockfish, Stockfish, Rust: 9.5 s for Rust and 8.95 s for Stockfish, about
0.94. The Stockfish build had line tables (`CXXFLAGS=-g`; `EXTRACXXFLAGS` is replaced by
`profile-build`), with 64 bytes more code than the measured build. `addr2line` gives files and
lines for it but no function names, so compiled functions were taken from the symbol table.

GCC and LLVM inline differently, so the time was counted in three ways. By compiled function,
search, move ordering and position queries together are equal (3,020 against 3,047 ms); the
whole difference of about 550 ms is in the network and in making moves, which GCC partly inlines
into each other. Counting each sample for the innermost frame in a main source file, with
helpers (types, bitboards, attacks, `misc.h`, `position.h`) counted for their caller:

| Area | Stockfish, ms | Rust, ms | Difference |
| --- | ---: | ---: | ---: |
| Network | 4,520 | 4,695 | +175 |
| Position | 1,492 | 1,664 | +172 |
| History tables | 247 | 423 | +176 |
| Search | 1,242 | 1,284 | +42 |
| Move ordering | 703 | 635 | −68 |
| Move generation | 313 | 346 | +33 |
| Hash table | 300 | 253 | −47 |
| Other | 134 | 200 | +66 |
| Total | 8,951 | 9,500 | +549 |

Inside the network, the accumulator updates with their bookkeeping are equal (2,533 against
2,520 ms; Stockfish has both in one file). The rest is spread: changed features +89 ms (620
against 709), layers +54 (1,118 against 1,172), transformation +47 (248 against 295). The
transformation and the record of non-zero inputs use the same instructions in both engines.
By logical function of `position.cpp` and `position.rs`, with inlined helpers, position differs
by only 62 ms, 95 of them in the helpers that Stockfish keeps in `position.h`. The history
difference is mostly where the wait after a prefetch is booked: Stockfish books 272 ms on its
prefetch instruction (`misc.h:127`), Rust on the loads in `history.rs`. As in the earlier rounds
the gap is spread over many places of 30 to 90 ms; there is no single cause.

### Candidates

Each was built alone on `721cdc6c`, gave bench 2812857 and was measured against the unchanged
build with the concurrent paired method, 20 pairs of rounds with one thread. An A/A comparison of
two builds of the same code (`f462bf7c` and `721cdc6c`) gave 1.0031 (0.9991 to 1.0071) and 1.0023
(0.9966 to 1.0090), wider than in the third round: the emulator used more of the processor.

| Change | Build | Threads | Bench positions | Held out | Decision |
| --- | --- | --- | --- | --- | --- |
| `Changes::add` and `remove` check their capacity with `debug_assert!` instead of `assert!`, as Stockfish's `ValueList` does; the index stays bounds-checked | AVX-VNNI | 1 | 0.9971 (0.9937 to 1.0006) | 1.0053 (1.0007 to 1.0104) | Rejected |
| `-C llvm-args=-inline-threshold=500`, the value Stockfish's Makefile passes to Clang; 21 % more code | AVX-VNNI | 1 | 1.0051 (1.0010 to 1.0096) | 1.0090 (1.0048 to 1.0131) | |
| | AVX-VNNI, repeated | 1 | 1.0032 (0.9977 to 1.0081) | 1.0086 (0.9993 to 1.0193) | |
| | AVX-VNNI | 4 | 1.0087 (0.9975 to 1.0219) | 1.0131 (1.0058 to 1.0205) | |
| | AVX-VNNI | 8 | 1.0072 (1.0044 to 1.0111) | 1.0036 (1.0004 to 1.0062) | |
| | portable package | 1 | 1.0053 (1.0003 to 1.0095) | 1.0103 (1.0040 to 1.0180) | |
| | portable, SSSE3 code | 1 | 1.0111 (1.0060 to 1.0165) | 1.0068 (1.0014 to 1.0117) | |
| | avx2 package | 1 | 0.9955 (0.9893 to 1.0018) | 1.0010 (0.9957 to 1.0071) | |
| | avx2 package, repeated | 1 | 0.9945 (0.9859 to 1.0020) | 0.9984 (0.9934 to 1.0035) | |
| | avx2 package | 8 | 1.0039 (0.9994 to 1.0085) | 0.9983 (0.9964 to 1.0001) | Not adopted |

The inline threshold makes the AVX-VNNI build and the portable package 0.3 to 1.3 % faster, but
not the avx2 package, which most processors with AVX2 use. Builds of the same code with
different placement in memory have differed by 1 to 2 % in the earlier rounds, and the flag
changes the placement of almost everything. A gain that appears in some builds and not in others
of the same size may come from placement, and may disappear with the next change to the code.
It stays out until a change in the code itself, for example inlining hints for the functions that
profit, shows the same gain in every package.

The profiles, scripts, builds and measurements are in `dist/perf-round5-20261224/`.

## Sixth round: after the update to Stockfish 3d0c5c22

24 December 2026, Rust `master` (`49fc4bb0`, 11.0.3-dev) against official Stockfish `3d0c5c22`
built with GCC 16.2.0 and PGO (`make profile-build`), both with `nn-c4ea7c94357a.nnue` and bench
2812857. The update from `a41917b9` to `3d0c5c22` changed no code that runs during a search in
either engine.

**Computer.** The same i9-14900HX laptop. Its power plan was "Silent" (the owner's setting, not
changed), and other programs used about two to six logical processors: a backup scan, the WSL
virtual machine and a device driver agent. The concurrent paired method of the third round
cancels such load in the ratios, but the absolute speeds are not comparable with earlier
rounds. Two builds of the same code (`e4b5ee84` and `49fc4bb0`, which differ only in the version)
gave 1.0007 (0.9974 to 1.0042) on the bench positions and 0.9981 (0.9948 to 1.0012) on the
held-out positions with one thread (20 pairs of rounds each).

**No hardware counters.** The shell had no administrator rights, which Windows needs for the
counters of the processor (WPR with PMC sources), and the owner's WSL was not to be used. Branch
and cache misses were therefore not measured. The profiles come from the sampling profiler, and
the machine code of the two engines was compared with the symbol tables and `objdump`.

### Profiles

Two profiles of each engine, `bench 16 1 16` on logical processor 4, in the order Rust,
Stockfish, Stockfish, Rust. The load of the other programs made them noisy: the two Stockfish
runs took 15.7 and 12.4 s, the Rust runs 14.0 and 13.7 s. Counted by compiled function, the two
engines spent the same time within this noise, so the profiles could not place the gap of 3 to
5 %; about 600 ms per run of Stockfish's samples also fell outside its symbol table. The symbol
tables did show which hot functions LLVM keeps apart where GCC inlines:

| Rust function | ms per run | In Stockfish |
| --- | ---: | --- |
| `Position::set_extra_bitboards`, called by `do_move` | 243 | `set_extra_bitboards`: 13 ms in its own copy, inlined where it is hot |
| `Search::correction_value` | 169 | `correction_value`: 2 ms in its own copy, inlined where it is hot |
| `Position::upcoming_repetition` | 86 | a function of its own (41 ms) |
| `Network::evaluate` and `layer_stack` | 448 | part of `Network::evaluate` |

Of the functions that take time in a search, the flag `-inline-threshold=500` of the fifth
round inlines exactly these and the vector code of the accumulator updates (`avx2::apply`); the
others it inlines are called rarely.

### Candidates

Each candidate was built alone on `49fc4bb0`, gave bench 2812857 and passed the unit tests, and
was measured against the unchanged build with 20 pairs of rounds with one thread; the kept one
also with 10 pairs with four and eight threads. Its builds are of `0fd7c5d1`, whose code is that
of the pull request apart from comments; the symbol table of that build has none of the three
helpers as a function of its own.

| Change | Build | Threads | Bench positions | Held out | Decision |
| --- | --- | --- | --- | --- | --- |
| The rows of the changed threats are added to the list without a branch, as Stockfish's `push_back_if_lt` does | AVX-VNNI | 1 | 1.0021 (1.0001 to 1.0042) | 1.0014 (0.9992 to 1.0036) | |
| | AVX-VNNI, repeated | 1 | 1.0007 (0.9989 to 1.0026) | 0.9978 (0.9941 to 1.0015) | Rejected |
| The same for the active threats of a refresh, and the pawn attacks by shifting all pawns at once, as Stockfish does | AVX-VNNI | 1 | 0.9990 (0.9967 to 1.0011) | 0.9957 (0.9943 to 0.9973) | Rejected |
| `set_extra_bitboards`, `correction_value` (its closure written as a small method) and `upcoming_repetition` inlined | AVX-VNNI | 1 | 1.0056 (1.0021 to 1.0090) | 1.0070 (1.0039 to 1.0100) | |
| | AVX-VNNI, repeated | 1 | 1.0078 (1.0062 to 1.0094) | 1.0077 (1.0057 to 1.0093) | |
| | AVX-VNNI | 4 | 1.0130 (1.0014 to 1.0243) | 1.0138 (0.9953 to 1.0358) | |
| | AVX-VNNI | 8 | 1.0022 (0.9957 to 1.0075) | 1.0033 (1.0016 to 1.0047) | |
| | avx2 package, AVX2 code | 1 | 1.0024 (1.0005 to 1.0041) | 1.0020 (1.0005 to 1.0037) | |
| | avx2 package, AVX2 code | 4 | 1.0050 (0.9960 to 1.0136) | 0.9973 (0.9923 to 1.0020) | |
| | avx2 package, AVX2 code | 8 | 1.0033 (1.0002 to 1.0058) | 1.0020 (1.0008 to 1.0034) | |
| | portable package, SSSE3 code | 1 | 1.0020 (1.0000 to 1.0042) | 1.0014 (1.0004 to 1.0026) | |
| | portable package, code chosen at start (AVX-VNNI here) | 1 | 1.0042 (1.0017 to 1.0070) | 1.0026 (1.0006 to 1.0047) | Kept |
| `Network::evaluate` and `layer_stack` inlined | AVX-VNNI | 1 | 1.0018 (0.9978 to 1.0058) | 1.0030 (1.0002 to 1.0074) | Not kept |

The inlining of the three search helpers is the only change whose intervals were above 1 in the
repeat on both position sets. With one thread it is faster in every build measured, by 0.6 to
0.8 % in the build for AVX-VNNI and by 0.1 to 0.4 % in the package builds; with eight threads
by 0.2 to 0.3 % where the interval excludes 1. With four threads the intervals are wide, as in
the earlier rounds; the one value below 1, 0.9973 for the held-out positions of the avx2
package, has an interval that contains 1. No setting is slower beyond the noise of the A/A
controls, so the change is kept. Unlike the flag of the fifth round, it changes three functions
and not the placement of all code, and it helps the avx2 package as well. A gain of this size can
still depend on the placement of the code and may shrink with later changes. Inlining the
network evaluation gave no clear gain and was not kept.

### Result

The final measurement used the build of the pull request (`perf/rust-round6`, `4f53b18e` on
`master` `12048a31`, whose Rust code differs from `49fc4bb0` only in the reading of UCI commands)
and the build of `49fc4bb0`, in one session in the evening of 24 December 2026. The other programs
used about a tenth of the processor: the load of all 32 logical processors minus the share of the
engines' threads had a median of 10 to 12 % in the phases with one, four and eight threads. Each
engine's processor time was 96 to 99 % of its wall time with one thread and about 90 % of four or
eight processors with four and eight threads.

The change against the build before, measured directly against each other in this session:

| Threads | Bench positions | Held out |
| --- | --- | --- |
| 1 | 1.0063 (1.0027 to 1.0101) | 1.0082 (1.0060 to 1.0104) |
| 4 | 1.0066 (0.9918 to 1.0215) | 0.9999 (0.9910 to 1.0076) |
| 8 | 1.0021 (0.9978 to 1.0062) | 1.0025 (1.0017 to 1.0034) |
| A/A, 1 | 0.9997 (0.9983 to 1.0013) | 1.0004 (0.9987 to 1.0022) |
| A/A, 4 | 1.0085 (1.0024 to 1.0138) | 1.0022 (0.9955 to 1.0098) |
| A/A, 8 | 0.9990 (0.9955 to 1.0023) | 0.9993 (0.9981 to 1.0005) |

The A/A rows compare `49fc4bb0` with `e4b5ee84`, the same code with another version string.
With four threads even this control differed by 0.85 % on the bench positions, so the
four-thread pairs neither show nor exclude a gain of this size. With one thread the gain is
clear, with eight threads it is 0.2 % on the held-out positions and inside the noise on the
bench positions.

Speed of the Rust build for AVX-VNNI relative to official Stockfish `3d0c5c22` with GCC PGO
(below 1: Rust is slower), 20 pairs of rounds with one thread and 10 with four and eight:

| Threads | Positions | Before (`49fc4bb0`) | After (`4f53b18e`) |
| --- | --- | --- | --- |
| 1 | bench | 0.9542 (0.9512 to 0.9572) | 0.9654 (0.9625 to 0.9685) |
| 1 | held out | 0.9713 (0.9651 to 0.9777) | 0.9789 (0.9765 to 0.9819) |
| 4 | bench | 0.9626 (0.9551 to 0.9700) | 0.9795 (0.9578 to 1.0007) |
| 4 | held out | 0.9727 (0.9653 to 0.9816) | 0.9803 (0.9759 to 0.9849) |
| 8 | bench | 0.9519 (0.9479 to 0.9554) | 0.9491 (0.9417 to 0.9552) |
| 8 | held out | 0.9702 (0.9681 to 0.9723) | 0.9740 (0.9728 to 0.9752) |

Differences between the two columns are less exact than the direct pairs above, because
Stockfish's speed also varies from run to run: with eight threads on the bench positions the
column after the change is even lower. With four threads on the bench positions the interval is
wide: in that run both engines were about 6 % slower than in the run before it. Against the
Nayeem C++ engine built like Stockfish (`make profile-build`, AVX-VNNI, `bb3fdfb1`, whose `src/`
is that of `master`), the build after the change reached 0.9616 (0.9584 to 0.9648) on the
bench positions and 0.9772 (0.9757 to 0.9787) on the held-out positions with one thread, about
as much as against Stockfish.

The package builds after the change, each against the official Stockfish build for the same
instructions with GCC PGO:

| Build | Code | Threads | Stockfish | Bench positions | Held out |
| --- | --- | --- | --- | --- | --- |
| avx2 package | AVX2 | 1 | `x86-64-avx2` | 0.9673 (0.9650 to 0.9698) | 0.9789 (0.9765 to 0.9813) |
| avx2 package | AVX2 | 8 | `x86-64-avx2` | 0.9594 (0.9520 to 0.9657) | 0.9765 (0.9745 to 0.9785) |
| portable package | SSSE3 | 1 | `x86-64-sse41-popcnt` | 0.9776 (0.9756 to 0.9795) | 0.9922 (0.9904 to 0.9939) |
| portable package | chosen at start: AVX-VNNI | 1 | `x86-64` (SSE2) | 1.6996 (1.6961 to 1.7030) | 1.8008 (1.7971 to 1.8047) |

The last row compares different instructions: it shows what a user of the portable package gets
on this processor against Stockfish's portable build, not a difference in the code. With SSSE3
the Rust engine was as fast as Stockfish for SSE4.1 at `358d1948` (fourth round); at `3d0c5c22`
it reaches 0.978 and 0.992 of it.

Speeds in this session with one thread, Rust after the change and Stockfish: 1122 and 1161 kN/s
on the bench positions, 837 and 855 kN/s on the held-out positions; one search of the 16 bench
positions to depth 13 took 2.7 s. Both engines searched the same nodes with one thread (2812857
and 1738294); with more threads the node counts differ from run to run, and the ratios use nodes
per second. The peak memory of `bench` with a hash of 16 MB was 317 MiB of working set and
182 MiB of private bytes for the Rust engine, 319 and 189 MiB for Stockfish. Builds: Rust 1.100.1
with `-C target-cpu=x86-64-v3 -C target-feature=+avxvnni`, the avx2 package with
`-C target-cpu=x86-64-v3`, the portable package without flags; Stockfish and the C++ engine with
GCC 16.2.0 `make profile-build ARCH=...`.

The goal of #19, 1 % faster than the matching Stockfish, is not reached. After this round the
Rust build for AVX-VNNI is 2 to 3.5 % slower than Stockfish with one thread, 2 % with four and
2.6 to 5 % with eight; it needs 3 to 6 % more.

The patches of the candidates, the profiles, builds, scripts and measurements are in
`dist/perf-round6-20261224/`.

## Seventh round: after the update to Stockfish eddeb1ef

25 December 2026, Rust `master` (`67afdeb2`, 11.0.3-dev) against official Stockfish `eddeb1ef`
built with GCC 16.2.0 and PGO (`make profile-build`), both with `nn-c4ea7c94357a.nnue` and bench
2812857. Stockfish `eddeb1ef` adds a few comparisons to its search; its builds are 0.3 % slower
than those of `3d0c5c22` with one thread (0.9972 to 0.9973 on the bench positions, 0.9968 to
0.9972 on the held-out positions, for the builds for AVX-VNNI and AVX2).

**Computer.** The same i9-14900HX laptop, power plan "Silent". The other programs changed during
the night and could not be closed:
- LM Studio's `llama-server` used up to 12 logical processors at times and held about 25 GB
  of memory;
- the WSL virtual machine held about 14 GB;
- ChessBase and engine processes outside the measurements used up to one logical processor at
  times.

Free memory went between 0.4 and 5 GB. Two builds of the same code (identical copies of `67afdeb2`)
gave 0.9998 (0.9983 to 1.0012) on the bench positions and 1.0007 (0.9993 to 1.0021) on the
held-out positions with one thread at the start. In the second session they gave 1.0020 (0.9886
to 1.0156) and 0.9970 (0.9902 to 1.0023), with the engines getting 86 to 96 % of their processor
time. In three later runs other programs left the engines only 72 to 83 % of it; those runs are
named below and not used for conclusions.

**No hardware counters,** for the same reason as in the sixth round: the shell had no
administrator rights.

**A third set of positions.** Besides the bench positions and the 40 held-out positions, 60
positions were taken from the games of the match M0 of this round (one position at a random move
of each of 60 games, `game60.fen`), each searched to 100,000 nodes. They contain middle games and
endgames, which the two other sets have few of.

### Profiles

Two profiles of each engine, `bench 16 1 16` on logical processor 12, and the profiles of the
sixth round, were compared per 100 samples in the network code, which takes the same time in both
engines. The Rust engine needed 199.6 samples in the program for 194.5 of Stockfish's, about
2.6 % more, all of it outside the network:
- **Network:** the accumulator updates, the first layer (9.6 % of the samples against 10.3 %),
  the later layers (1.9 against 2.2 %) and the transformation (2.83 against 2.76 %) were at parity.
  `avx2::apply` compiles to the same instructions as Stockfish's `apply_combined`.
- **At parity or better** on the search side: `see_ge`, `set_extra_bitboards`, the probe of the
  transposition table, `correction_value`, the history updates, the sorting of the moves, the waits
  after the prefetches in `do_move`, and the search functions without the helpers they inline.
- **Two functions that LLVM kept apart and GCC inlines into Stockfish's searches:**
  - `MovePicker::next`: 631 instructions with eight saved registers and a frame of 728 bytes,
    called for every move; its entry and exit alone took 0.83 % of the samples;
  - `Position::gives_check`: five saved registers and a `vzeroupper` on every call, even when
    the first test decides; 2.38 samples per 100 network samples against Stockfish's 1.44.
- **The loop over the changed threats** of a move took 3.33 % of the samples against Stockfish's
  3.01 %: each row checked the free space of its list and the bounds of the vector of rows.

### Candidates

Each was built alone on `67afdeb2`, gave bench 2812857 with the AVX-VNNI, AVX2, SSSE3 and scalar
code and passed the unit tests, and was measured against the unchanged build with 20 pairs of
rounds with one thread.

| Change | Bench positions | Held out | Decision |
| --- | --- | --- | --- |
| `MovePicker::next` inlined for the stages that only take the next scored move; generation, scoring and sorting stay in a function of their own, as GCC splits Stockfish's `next_move` | 0.9989 (0.9978 to 1.0001) | 0.9998 (0.9985 to 1.0010) | Rejected |
| `gives_check` inlined for direct and discovered checks and normal moves; promotions, en passant and castling stay in a function of their own | 1.0071 (1.0050 to 1.0093) | 1.0115 (1.0083 to 1.0150) | Kept |
| The rows of the changed threats as in Stockfish's `append_changed_indices`: the index from the packed fields of `DirtyThreat`, the lengths of the lists in registers with their free space checked once per move, and the rows of the network in an array of known length | 1.0024 (1.0001 to 1.0049) | 1.0080 (1.0067 to 1.0093) | Kept |
| The weights of the network in memory with large pages, as Stockfish allocates them | | | Not adopted |

- **Large pages:** Windows refused large pages on this computer (error 1450, also for 2 MB), so
  both engines ran with 4 KB pages and the change could not be measured.
- **Two open pull requests of Stockfish** that speed up its threat code were checked:
  - 7505 changes only code for AVX-512, which this processor, the measured builds and the Rust
    engine do not have;
  - the Rust engine already does what 7476 does, apart from one branch of about 0.03 % of the time.
- **Inlining the threat updates of quiet moves** into `do_move`, as GCC does in `move_piece`, was
  not finished: LLVM inlined `do_move` worse in three attempts, for an expected 0.2 %.

The new list of rows checks once per move that the rows of all changed threats fit. A list holds
at most 4 rows of pieces before the threats, a move changes at most 96 threats
(`MAX_DIRTY_THREATS`), and the list has room for 4 + 96 + 3 × `MAX_PAIRS_PER_PAWN` rows, so the
check cannot fail; each row still has a `debug_assert!`.

### Result

The two kept changes are the pull request (`perf/rust-round7`). Its code was measured as two
builds: `c2316ec2`, a merge of the two candidates, in the first session (04:30 to 05:48 local
time, UTC+05:30), and the pull request itself, `e4ddb8a2`, in a second session (09:03 to 09:34).
The two have the same source; only the paths of the folders they were built in differ.

Against the build before, measured directly against each other:

| Session | Build | Threads | Bench positions | Held out | From the games |
| --- | --- | --- | --- | --- | --- |
| first | AVX-VNNI | 1 | 1.0126 (1.0109 to 1.0143) | 1.0165 (1.0136 to 1.0196) | |
| first | AVX-VNNI | 4 | 1.0129 (1.0050 to 1.0207) | 1.0175 (1.0124 to 1.0225) | |
| first | AVX-VNNI | 8 | 1.0095 (1.0049 to 1.0137) | 1.0139 (1.0130 to 1.0149) | |
| first | avx2 package, AVX2 code | 1 | 1.0133 (1.0120 to 1.0147) | 1.0179 (1.0164 to 1.0196) | |
| first | portable package, SSSE3 code | 1 | 1.0050 (1.0031 to 1.0069) | 1.0082 (1.0052 to 1.0112) | |
| second | AVX-VNNI | 1 | 1.0095 (1.0039 to 1.0150) | 1.0139 (1.0061 to 1.0205) | 1.0103 (1.0069 to 1.0133) |

The change is faster in every build and with every number of threads measured, by 0.5 to 1.8 %,
and the second session reproduced the first with one thread.

Speed relative to official Stockfish `eddeb1ef` with GCC PGO (below 1: Rust is slower):

| Build | Threads | Positions | Before (`67afdeb2`) | After |
| --- | --- | --- | --- | --- |
| AVX-VNNI | 1 | bench | 0.9615 (0.9568 to 0.9660) | 0.9716 (0.9652 to 0.9769), 0.9684 (0.9642 to 0.9726), 0.9701 (0.9656 to 0.9736) |
| AVX-VNNI | 1 | held out | 0.9762 (0.9695 to 0.9829) | 0.9873 (0.9845 to 0.9903), 0.9854 (0.9808 to 0.9900) |
| AVX-VNNI | 1 | from the games | 0.9640 (0.9616 to 0.9672) | 0.9768 (0.9708 to 0.9829) |
| AVX-VNNI | 4 | bench | | 0.9725 (0.9557 to 0.9905) |
| AVX-VNNI | 4 | held out | | 0.9888 (0.9797 to 1.0004) |
| AVX-VNNI | 8 | bench | | 0.9680 (0.9641 to 0.9725) |
| AVX-VNNI | 8 | held out | | 0.9851 (0.9815 to 0.9884) |
| avx2 package, AVX2 code | 1 | bench | | 0.9773 (0.9756 to 0.9791), against `x86-64-avx2` |
| avx2 package, AVX2 code | 1 | held out | | 0.9931 (0.9909 to 0.9954), against `x86-64-avx2` |
| portable package, SSSE3 code | 1 | bench | | 0.9839 (0.9817 to 0.9860), against `x86-64-sse41-popcnt` |
| portable package, SSSE3 code | 1 | held out | | 1.0029 (0.9995 to 1.0064), against `x86-64-sse41-popcnt` |

How to read this table:
- **Several values in one cell** come from different sessions: the first, the second and a
  third one (09:34 to 09:43), which followed the second directly. In the held-out column only the
  first two count.
- **"Before"** with one thread on the bench and held-out positions is from the third session; on
  the positions from the games it is from the first, with 10 pairs of rounds. Its repeat in the
  second session was disturbed by other programs (the engines got 72 to 76 % of their processor
  time): 0.9592 (0.9471 to 0.9698) and 0.9646 (0.9538 to 0.9760).
- **A disturbed run, left out:** the held-out run of the pull request in the third session gave
  0.9930 (0.9835 to 1.0033), with 83 % of the processor time.
- **With four and eight threads,** "before" against Stockfish was not measured in this round. The
  direct pairs above give it as about 0.960 and 0.972 with four threads and 0.959 and 0.972 with
  eight.
- **An invalid measurement, discarded:** without `NAYEEM_SIMD=avx2` the avx2 package runs the
  AVX-VNNI code on this processor, which Stockfish's build for AVX2 does not have. A first
  measurement made that way gave 1.032 and 1.052 against Stockfish's AVX2 build and compares
  different instructions. The rows above force the AVX2 code.

**Time for identical work.** With one thread both engines search exactly the same nodes, so the
time of a search is the inverse of its speed: against Stockfish the Rust build after the change
needs 2.9 % more time on the bench positions, 1.3 % more on the held-out positions and 2.4 % more
on the positions from the games. A whole run of the program, start-up included, took 1.0 % longer
than Stockfish's on the bench positions and 0.8 % less on the held-out positions, because the Rust
program needs less time outside the search (start-up and end). This says nothing about the speed
of the search. With four and eight threads the work is not identical (the numbers of nodes
differ from run to run), and the ratios use nodes per second.

**Speed inside games.** In the match M0 of this round (1001 games of `67afdeb2` against Stockfish
`eddeb1ef`, 10 s + 0.1 s, one thread, five or six games at a time, see
[the strength matches](../BENCHMARKING.md#strength)), the Rust engine searched 94.1 % of
Stockfish's nodes per second. That is less than the 96.4 % on the positions from the same games
measured outside the match. In windows of four minutes the in-game ratio varied from 0.90 to
0.97. The load of the computer, recorded every 30 seconds, does not explain this: the lowest
window (0.90) had an ordinary total load of 31 %, the engines included, and windows with more
load gave up to 0.96. Whether the Rust engine has a larger fixed cost per search
was not settled: a timing of 100 short searches through UCI, repeated after the round, was too
noisy on the busy computer. The cause of the difference was not found; hardware counters could
show whether caches or memory are involved.

The goal of #19, 1 % faster than the matching Stockfish, is not reached. After this round the
Rust build for AVX-VNNI is 2.8 to 3.2 % slower than Stockfish on the bench positions and 1.3 to
1.5 % slower on the held-out positions with one thread, 1.1 to 2.8 % with four and 1.5 to 3.2 %
with eight; it needs about 4 % more on the bench positions and 2.5 % on the held-out positions.

The patches of the candidates, the profiles, builds, scripts and measurements are in
`dist/perf-round7-20261225/`.

## Eighth round: speed inside games

25 December 2026, afternoon. Rust `master` (`ef2a1f87`, 11.0.3-dev, the Rust code of the seventh
round) against official Stockfish `eddeb1ef` built with GCC 16.2.0 and PGO for AVX-VNNI, both with
`nn-c4ea7c94357a.nnue` (SHA-256 `c4ea7c94357a467cbdf5b658634a7318b37dff6ff58c6cc2185e7e21199fb96f`)
and bench 2812857. Stockfish's `master` moved during the round, at 13:08 local time (UTC+05:30),
to `081a29c1`: a new default network (`ab8e6a6d`, Bench 2753196) and a prefetch of the network
rows (`081a29c1`, see below). This round stays at `eddeb1ef`; bringing in the new commits is the
task of the [upstream procedure](../UPSTREAM_SYNC.md).

**Computer.** The same laptop. Programs of the owner kept running: ChessBase with engines (about
1.5 logical processors), a backup job from 14:42 (about 1.5), the WSL virtual machine and an idle
LM Studio. Free memory went between 1.3 and 7.7 GB. No hardware counters: the shell had no
administrator rights.

**Intervals.** An independent review of this round found that the percentile bootstrap over 8 to
12 pairs of rounds, used in the tables of the earlier rounds, gives intervals 15 to 22 % too
narrow. The intervals below are Student t intervals over the pairs of rounds.

### Against Stockfish before any change

| Threads | Positions | Rust / Stockfish | Pairs |
| --- | --- | --- | --- |
| 1 | bench | 0.980 (0.964 to 0.997) | 12 |
| 1 | held out | 0.991 (0.969 to 1.013) | 12 |
| 1 | 40 middle games of the match M0 | 0.989 (0.979 to 0.999) | 8 |
| 1 | 40 endgames of the match M0 | 0.971 (0.953 to 0.989) | 8 |
| 1 | 42 positions after move 50 of M0's games | 0.954 (0.941 to 0.967) | 8 |
| 4 | bench | 0.966 (0.937 to 0.997) | 5 |
| 4 | held out | 0.994 (0.945 to 1.046) | 5 |
| 8 | bench | 0.940 (0.929 to 0.951) | 3 |
| 8 | held out | 0.973 (0.962 to 0.983) | 3 |

How to read this table:
- **One thread, bench and held out:** during these runs logical processor 2 was 8 to 15 %
  slower than processor 4 (other programs). The pairs cancel this on average, but the intervals
  are wide. They contain the values of the seventh round (0.968 to 0.972 and 0.985 to 0.987).
- **Eight threads:** only three pairs, and lower than in the seventh round (0.968 and 0.985).
- **Positions from the games:** each searched to 100,000 nodes.

**Time for identical work.** With one thread the Rust engine needs more search time:

| Positions | More search time |
| --- | --- |
| bench | 2.0 % |
| held out | 0.9 % |
| middle games | 1.1 % |
| endgames | 3.0 % |
| late positions | 4.8 % |

Whole runs, start-up included, took about as long as Stockfish's: 0.2 % less on the bench
positions (2.0 % less to 1.6 % more) and 1.4 % less on the held-out positions (3.5 % less to
0.7 % more). With four and eight threads the whole runs took 0.6 % more to 0.6 % less; only one of
the four intervals excludes parity.

### Speed inside games

In the match M0 of the seventh round the Rust engine (`67afdeb2`) searched 94.1 % of Stockfish's
nodes per second, against 96.4 % on positions from the same games measured outside the match.

**New tools.** Two new harnesses replay real games of M0 through UCI (`position fen ... moves
...`, then `go`), with the hash and the histories kept between moves:
- each engine on its own logical processor;
- both engines on one logical processor, taking turns as in a fastchess match, with six games at
  once on processors 2 to 12.

In two rounds every engine searches the same positions, so with a node limit the work is
identical (the node counts agreed in every sample).

| Condition, Rust `ef2a1f87` against Stockfish | Rust / Stockfish |
| --- | --- |
| Own processor, 100,000 nodes per move, one pair | 0.972 by wall time, 0.968 by processor time (3 samples) |
| Own processor, three pairs at once (processor time) | 0.965 (0.943 to 0.988) |
| Taking turns, six games at once, the same two games on every processor | 0.956 (0.952 to 0.960); two copies of the Rust engine: 0.999 (0.989 to 1.008) |
| Taking turns, a different game on every processor (two runs) | 0.960 (0.946 to 0.974) and 0.966 (0.958 to 0.974) |
| Taking turns, the clocks of the games instead of a node limit | 0.957 (0.944 to 0.970); both used the same time (667.6 and 665.2 s) |
| Taking turns, long games, all moves | 0.948 (0.933 to 0.963) |
| Taking turns, long games, plies 100 and later | 0.918 (0.910 to 0.925) |
| In the matches of this round (`c-combo`, built on `ef2a1f87`, which searches differently) | 0.962 (0.948 to 0.978) and 0.948 (0.931 to 0.965) per game in the two segments, 0.955 (0.944 to 0.966) over all 200 games |

**Ruled out as causes of the difference:**
- the `position` command with long move lists: 0.6 ms for the Rust engine against 0.4 ms for
  Stockfish at 240 moves;
- a fixed cost per search: a fit over M0's 1001 games gives the Rust engine -1.0 ms (-3.4 to
  +1.4 ms) against Stockfish; the first output of a search came after 0.44 ms in both engines;
- the time management: both engines used the same time;
- the history of the game: 42 late positions searched with their moves (0.954) and as FEN
  (0.950) gave the same ratio;
- a sharing of the network between processes as a cause of more than about 1 %, see below.

**Not shown,** within about ±2 %: an effect of more engines running at once (one or three pairs
gave the same ratio in processor time).

What was found:
- **Endgames.** The Rust engine is relatively slowest there: 0.971 on endgames against 0.989 on
  middle games, 0.92 after ply 100 in the replays, and also in M0 by ply. Two sampling profiles
  of the 40 endgames disagreed on the network (at parity in one, 5 % slower in the other); both
  found extra time in making moves, generating and picking moves, and the search.
- **Middle games in games.** Inside games the ratio is already about 0.95 before ply 90, against
  0.989 on fixed middle-game positions from the same games. This was not explained.
- **Taking turns on one processor** cost the Rust engine about 1 % more than Stockfish. That is
  plausible but not shown: the interval of the difference contains 0, and the runs were at
  different times.
- **Older code in M0.** M0 used the code before the seventh round, which is 0.9 to 1.7 % slower.

**Sharing of the network between processes.**
- Stockfish puts its embedded network into shared memory (`69a01b88` by Tomasz Sobczyk,
  `06a13f35` by Joost VandeVondele, `f8b11a84` by Joey). Engines of the same program running at
  the same time then have one copy of the 135 MB of weights. The Rust engine has one per process.
- A Rust port of it (Windows only) measured about 2 % faster in replays where all six processors
  replayed the same games in lockstep: 0.967 and 0.976 against 0.956 and 0.949, in the order ABBA.
  With the four runs as units that is not significant (p about 0.07). It is the best case for
  shared caches.
- With a different game on every processor, as in a match, it gave nothing: 0.956 and 0.958
  against 0.960 and 0.966, a difference of -0.6 % (-2.0 to +0.8 % with the four runs as units).
- An independent review also found a defect in the port: the name of the shared memory did not
  identify the build or the size of the data, so different builds could have used the same
  memory. Rejected.

**Memory.**
- The large tables (weights, transposition table, histories, the caches of the accumulators,
  the attack and threat tables) have the same size and layout in both engines.
- The Rust engine allocates the rows of the network from the heap, at an offset that puts every
  fourth row of 1024 bytes on two pages of 4 KB. A search of 100,000 nodes in a game touched
  5,582 pages of network rows against Stockfish's 5,113, and 12,011 pages in all against
  11,396. Rows aligned to pages touched 5,029, but were not measurably faster.

### Candidates

Each candidate was built alone on `ef2a1f87`, gave bench 2812857 and passed the unit tests. Each
was measured against the unchanged build with 8 pairs of rounds with one thread (logical
processors 0 and 2), and a promising one again with 12 pairs (processors 2 and 4).

| Change | Bench positions | Held out | Decision |
| --- | --- | --- | --- |
| Move generation keeps the length of the list in a register | 0.984 (0.973 to 0.995) | 1.004 (0.995 to 1.013) | Rejected |
| The length of the list of changed threats in a register | 1.000 (0.994 to 1.007) | 0.987 (0.973 to 1.002) | Rejected |
| `MovePicker::select` with locals; generation, scoring and sorting in a function of their own | 1.002 (0.980 to 1.025) | 1.002 (0.971 to 1.034) | Rejected |
| Four cache lines of every row of the network prefetched as soon as it is known, piece-square rows included | first 1.011 (0.996 to 1.027), then 1.008 (1.001 to 1.015) | first 1.011 (1.000 to 1.021), then 1.005 (0.988 to 1.022) | Not adopted in this round |
| The same, and the rows of a refresh prefetched before its cache entry is updated | 1.005 (0.991 to 1.020) | 1.000 (0.981 to 1.019) | Rejected |
| Rows of the network aligned to pages | 0.999 (0.984 to 1.013) | 1.010 (0.994 to 1.028) | Rejected |
| The network shared between processes (see above) | | | Rejected |

Two files of the same program gave 0.994 (0.978 to 1.009) and 0.997 (0.993 to 1.002) in the same
setting as the second measurement. Their code is identical (they differ in 12 bytes), so this
control shows the noise of the method, not the effect of where code lies in memory, which earlier
rounds found to reach 1 to 2 %.

**The prefetch of the rows**
- **Stockfish has it now.** It is Stockfish's commit `081a29c1` by Joey (pull request 7516),
  which came after `eddeb1ef` during this round.
- **Not shown faster.** In the second measurement only the bench positions were above 1, and
  earlier rounds required both sets.
- **Not ported now.** Ported now, it would run ahead of the order of Stockfish's commits that the
  [upstream procedure](../UPSTREAM_SYNC.md#rust-engine) requires. It is kept on a branch for that
  update.
- **It does not close the gap** to the matching Stockfish:
  - on this computer Stockfish `eddeb1ef` with `081a29c1` reached 0.992 (0.985 to 0.999) of
    `eddeb1ef` without it on the bench positions (its commit message gives 1.4 % fewer cycles for
    the bench with the bmi2 build and 1.7 % with avx512icl on an i7-11700F);
  - the Rust engine with the prefetch reached 0.969 (0.958 to 0.980) of that build.
  - These last two measurements were made later, under other load, and do not chain with the
    baseline above: 0.969 × 0.992 is 0.961, while 0.980 × 1.008 would be 0.988. The ratios of the
    Rust engine to Stockfish moved by 2 to 3 % between sessions. The conclusion holds either way.

**Not tried:**
- `undo_move` inlined into the search, an idea for a later round;
- storing the threats of `compute_threats` differently, already tried in the third round
  (0.9974).

The profiles of this round found a pattern in many hot loops: LLVM reloads the length of a list
from memory after every element it stores, where GCC keeps it in a register. Fixing this in three
places (the first three candidates) gained nothing measurable, and the move generation was 1.6 %
slower on the bench positions, so the pattern is not shown to cost time.

### Result

No change of the Rust engine in this round. The goal of #19, 1 % faster than the matching
Stockfish, is not reached. With one thread the Rust build for AVX-VNNI is 2 to 3 % slower than
Stockfish `eddeb1ef` on the bench positions (seventh round and this one), 1 to 1.5 % on the
held-out positions, about 1 % on middle games and 3 % on endgames. With four and eight threads
it is 3 to 6 % slower on the bench positions and 0.6 to 2.7 % on the held-out positions. Inside
replayed games, with the engines taking turns as in a match, it is 3.4 to 4.4 % slower, 5.2 % in
long games and 8 % after ply 100.

The scripts, the measurements, the notes of the reviews and the candidate branches are in
`dist/perf-round8-20261225/`.

## Ninth round: after the update to Stockfish 081a29c1

25 December 2026, evening. The Rust engine of `master` `b71527db` (built from `0556e29b` of #85,
same code) against official Stockfish `081a29c1` built with GCC 16.2.0 and PGO for AVX-VNNI
(`make profile-build ARCH=x86-64-avxvnni COMP=mingw`). Both use `nn-36f9fbc7c134.nnue` (SHA-256
`36f9fbc7c134e5ab557ab187d80c688d64079380a2994bc875cd9733206df261`) and give bench 2753196. The
Rust build is the one of the earlier rounds: rustc 1.100.1, `x86-64-v3` with AVX-VNNI.

**Computer.** The same laptop. From about 17:00 the owner's WSL virtual machine used up to 9.5
logical processors, mostly 4 to 8. The agents' gated attempts from 17:35 to 21:00 found it below
one processor only once, for a few minutes at 18:08, and above four processors at every attempt
after 18:11. From 22:28 it fell below two processors, and a last gated attempt of the lead
measured two candidates from 22:31 to 22:54 (see the candidates). The baseline below was measured
before the load, from 16:24 to 16:38; there is no reading of the WSL load during it, so this rests
on the processor time of its runs. No hardware counters: the shell had no administrator rights.

**Rule for the load.** A session with one thread counted only if every run got at least 85 % of
its wall time as processor time; with four and eight threads the processor time had to be in the
range of the baseline (2.9 to 3.65 and 6.7 to 7.6 processors). Sessions that failed this rule
could only drop clear losers; nothing was accepted from them.

### Against Stockfish 081a29c1 before any change

In the same session, the Rust engine of the eighth round (`ef2a1f87`) against Stockfish
`eddeb1ef`, both with their earlier network `nn-c4ea7c94357a.nnue`, for comparison. Student t
intervals over pairs of rounds.

| Threads | Positions | Rust / Stockfish 081a29c1 | Eighth round's pair | Pairs |
| --- | --- | --- | --- | --- |
| 1 | bench | 0.981 (0.964 to 0.998) | 0.969 (0.960 to 0.977) | 5 |
| 1 | held out | 1.000 (0.992 to 1.009) | 0.993 (0.981 to 1.006) | 5 |
| 1 | 40 middle games of the match M0 | 0.989 (0.984 to 0.994) | 0.982 (0.967 to 0.997) | 5 |
| 1 | 40 endgames of the match M0 | 0.961 (0.951 to 0.972) | 0.952 (0.933 to 0.971) | 5 |
| 4 | bench | 0.971 (0.941 to 1.001) | 0.965 (0.936 to 0.996) | 4 |
| 4 | held out | 0.996 (0.979 to 1.013) | 0.988 (0.981 to 0.995) | 4 |
| 8 | bench | 0.972 (0.962 to 0.983) | 0.964 (0.932 to 0.996) | 3 |
| 8 | held out | 0.991 (0.985 to 0.996) | 0.986 (0.978 to 0.995) | 3 |

- **The same program against itself** gave 0.998 (0.980 to 1.016) on the bench positions and
  1.004 (0.998 to 1.010) on the held-out positions: the noise of this session.
- **Load:** with one thread every run of the Rust engine against Stockfish `081a29c1` got 92 % or
  more of its wall time as processor time. In the eighth round's pair two endgame runs got 81 and
  84 %, below the rule (without their two pairs its endgame ratio is 0.950 instead of 0.952), and
  the A/A runs 87 % or more.
- **Slots:** with the Rust engine on logical processor 2 the ratio was 3 to 5 % lower than with it
  on processor 4 (processor 2 about 2 % slower), which the exchanged slots cancel; the A/A runs
  showed no such difference.
- **Compared with the eighth round's pair** the ratio is 0.4 to 1.3 % higher in every row, but no
  single row shows it beyond its interval. The new network and the prefetch of the network rows
  (`081a29c1`, in both engines) came together, so this cannot be split between them.
- **With one thread** the Rust engine is at parity on the held-out positions and 1 to 2 % slower
  on the bench positions and the middle games, 4 % slower on the endgames.

### Profiles

**One thread** (agents of this round, profiles of 2,000 to 13,000 samples, Rust and Stockfish
alternated on one logical processor; single profiles vary by about 2 %; only agent A's profiles
of 16:44 were taken on the quiet machine):
- **Endgames, by area,** in a profile under the WSL load (17:19; runs of 5.9 s instead of about
  3 s; ms per run of 5,850 against 5,600): network +106, `position` +81, search +65, history and
  move picker together +49, move generation +44, transposition table −39, outside the program
  −94. There the network is about 40 % of the difference. In the profile on the quiet machine
  (16:44; 3,075 against 3,050 ms) the network was 59 ms faster in Rust and the search side 108 ms
  slower, so the share of the network is not settled. In a profile of positions after move 50,
  also under load, the network was at parity, and `position` and the history were larger.
- **The network in endgames:** both engines make the same decisions, so the same number of
  refreshes, incremental and hybrid updates; 65 % of the evaluations in endgames refresh one side.
  The Rust engine makes two passes over the accumulator per refresh where Stockfish makes one,
  and four per hybrid update where Stockfish makes two. In the profile under load, accumulator
  work was about 4 % more expensive in Rust (about 1 % of the time), the affine layers at parity
  and the transform 10 % slower (about 0.4 % of the time).
- **Stockfish `22d76427`** ("SIMDTiling" lane type) changes nothing on this target: with AVX2 and
  AVX-VNNI Stockfish uses 8 registers per tile, as the Rust engine does.
- **Making and taking back moves** is where the Rust engine consistently spends more, in the
  profiles on the quiet machine:
  `do_move` +42 ms of 3,075 (endgames) and +90 of 11,400 (bench), `undo_move` +8 and +15, the
  history updates +19 and +14. The transposition table and the sorting of moves are faster in
  Rust. The machine code shows three places where the Rust engine stores small values and soon
  reads them back with one wide load, which the processor cannot forward from the pending stores:
  the copy of the carried state in `do_move` (1.3 % of an endgame run), the array returned by
  `compute_threats` and the packing of the board after a move. `undo_move` is a call in Rust;
  GCC inlines it into Stockfish's move loop.
- **Stockfish pull requests 7505 and 7476:** the first changes only code for AVX-512, which the
  Rust engine and this processor do not have; the position part of the second is already how the
  Rust engine computes blockers and pinners. Its network part was not examined.

**Several threads** (code compared item by item, diagnostic builds with timestamps, profiles
with four threads taken under the WSL load):
- **Same layout and use** of the transposition table, the shared histories, the node counters,
  the stop flag and the time checks. One difference: the Rust engine writes a transposition-table
  entry also when nothing in it changes, where Stockfish writes nothing; this is 1 to 3 % of the
  writes.
- **The start of a search** costs both engines the same: 0.6 to 1.0 % of the processor time with
  eight threads and 0.1 to 0.2 % with four, mostly single helper threads that the Windows
  scheduler wakes 2 to 20 ms late. In Rust the helpers copy the root position under one lock, one
  after the other; copying without the lock moved the time to the wake-up and changed the total
  by less than the scatter.
- **Threads not running** during the baseline: the same share in both engines (11 to 17 % with
  four threads, 5 % with eight), a property of the method with other programs running.
- **History tables shared by all threads** grow from one to four threads in both engines, at the
  same lines; no line of the Rust engine alone grows. Measured per unit of network time, the time
  per node of the Rust engine grows 1.090 times from one to four threads against 1.072 times for
  Stockfish, a difference within the uncertainty of the attribution.
- **Scaling, in disturbed sessions:** by processor time the ratios with 1, 2, 4, 8 and 16 threads
  were 0.948 to 0.995 over all placements on the cores (0.976 to 0.995 with both engines running
  side by side, one thread per core). Between two such sessions the same runs moved by 1 to 3
  points, and no pattern by the number of threads or their placement was found again. Processor
  time favours the Rust engine slightly, because Stockfish's start-up costs more of it.

### Candidates

Each candidate was built on `0556e29b` (the hybrid update on top of the one-pass refresh) and gave
bench 2753196; all but `exp/r9a-threats` and the root-copy patch also passed `cargo fmt`,
`cargo clippy`, the unit tests and `tests/nayeem.py`. Each was to be measured against the
unchanged build in a session that met the rule for the load. Only two of them got such sessions,
late in the evening (below). The values in the table come from disturbed sessions before that and
are given only to show that no candidate was a clear loser or a clear gain.

Values are ratios of nodes per second of processor time, candidate against the unchanged build
(the hybrid update against the one-pass refresh), with Student t intervals; one thread unless
stated.

| Change (branch) | Bench positions | Held out | Endgames | Decision |
| --- | --- | --- | --- | --- |
| Carried state copied into the next state and changed there, as in C++ (`exp/r9a-search`) | 1.012 (0.989 to 1.037) | 1.012 (0.981 to 1.044) | 1.013 (0.990 to 1.037) | Not accepted, see the late sessions |
| `compute_threats` stores each entry into the state (`exp/r9a-threats`) | 1.002 (0.991 to 1.013) | 1.003 (0.972 to 1.036) | 0.994 (0.982 to 1.006) | Not accepted: no sign of a gain |
| `undo_move` inlined into the move loop (`exp/r9a-undo`) | not measured | | | Not accepted |
| The board packed after the extra bitboards, as in C++ (`exp/r9a-pack`) | not measured | | | Not accepted |
| A refresh in one pass over the accumulator, as in C++ (`exp/r9c-nnue`) | 0.993 (0.977 to 1.008) | 0.995 (0.967 to 1.023) | 0.982 (0.967 to 0.998) | Rejected, see the late sessions |
| A hybrid update in one pass, on top of the previous one (`exp/r9c-hybrid`) | 1.015 (0.993 to 1.037) | 1.002 (0.972 to 1.034) | 1.003 (0.990 to 1.016) | Not accepted |
| Changed threat rows listed without branches (`exp/r9c-rows`) | 0.995 (0.970 to 1.021) | 1.007 (0.981 to 1.034) | 1.006 (0.989 to 1.022) | Not accepted |
| A transposition-table entry not written when nothing changes, as in C++ (`exp/r9b-tt`), four threads | 1.000 (0.971 to 1.029) | 1.004 (0.981 to 1.028) | | Not accepted |
| The same, eight threads | 0.992 (0.983 to 1.001) | 1.000 (0.988 to 1.011) | | |
| The root position copied by the helpers without the lock (patch, no branch) | | | | Not pursued: no change in the timing of the start |

- **The refresh in one pass** also had one part of a session that nearly met the rule (its lowest
  run got 84.6 % of its wall time as processor time): 1.003 (0.985 to 1.021) on the held-out
  positions by wall time, 1.002 (0.991 to 1.013) by processor time. Another disturbed session
  gave 1.012, 0.996 and 1.013, so on the endgames the two disturbed sessions disagree in sign.
- **The branchless rows** are an idea of a branch of Stockfish by Viren6 (commit `70175f42`, not
  in official Stockfish), which reported 1.8 to 3.1 % on other processors; nothing like it showed
  here.
- **The carried state** had been tried in the second and third rounds without a gain. The profile
  on the quiet machine shows the store-forwarding wait it is meant to remove (1.3 % of an endgame
  run). In a profile under load the waiting instruction was gone: the own time of `do_move_impl`
  fell from 3.9 to 2.5 % of the samples, making a move as a whole only from 7.4 to 7.2 %. Its
  disturbed screen is no evidence either way. It was measured first on the quieter computer,
  because its expected effect (0.5 to 1 %) is the largest.
- **`compute_threats`** was tried in another form in the third round (0.9974); this round's form
  stores each entry straight into the state, so that no array is copied.

**Late sessions** (22:31 to 22:54; the WSL virtual machine used about 0.3 processors at the start
of each session and up to 1.7 in samples during the first (`notes/late-wsl-samples.txt`); ratios
of nodes per second by wall time, 10 pairs of rounds each, Student t intervals):

| Session | Candidate | Bench positions | Held out | Endgames | Lowest processor time of a run |
| --- | --- | --- | --- | --- | --- |
| 1 | A refresh in one pass | 0.999 (0.994 to 1.003) | 0.999 (0.995 to 1.002) | 1.001 (0.999 to 1.003) | 87 % |
| 1 | Carried state | 1.003 (1.000 to 1.007) | 1.005 (1.003 to 1.008) | 1.001 (0.998 to 1.005) | 94 %, 83 %, 73 % |
| 2 | Carried state | 1.004 (1.003 to 1.005) | 1.001 (0.995 to 1.007) | 1.003 (0.999 to 1.007) | 95 %, 84 %, 87 % |
| 3 | Carried state | 1.000 (0.997 to 1.004) | 1.005 (1.001 to 1.009) | 1.006 (1.003 to 1.009) | 91 %, 93 %, 94 % |

- **The refresh in one pass** met the rule for the load in one session and gained nothing (0.999,
  0.999 and 1.001): the 0.5 % expected on the endgames is outside its interval, although single
  sessions of the carried state moved by up to 0.5 % on the same set. **Rejected.**
- **The carried state** did not meet the rule in session 1 (two sets below 85 %). Before any
  further run a rule was written down: two more sessions, both meeting the rule for the load on
  every set, and in both the intervals of the bench and the held-out positions above 1. Session 2
  missed the load rule on the held-out positions (84 %), and its interval there includes 1;
  session 3 met the load rule, but its interval on the bench positions includes 1. **Not
  accepted.** All nine values lie between 1.000 and 1.006, the three session means between 1.0026
  and 1.0038: the change is probably about 0.3 % faster. That is below the 0.5 to 1 % expected,
  and of a size that the placement of code in memory alone can cause, which these sessions cannot
  separate from the change.

### Speed inside games

In the reference match R9 of the
[strength matches of this evening](../BENCHMARKING.md#matches-of-25-december-2026-evening)
(400 games at 10 s + 0.1 s, one thread, six games at a time), the Rust engine searched 96.5 %
(95.6 to 97.3 %) of Stockfish `081a29c1`'s nodes per second. The WSL virtual machine was busy
during the match; both engines share each processor in turn, so the load slows both. In the
seventh round's match M0 the Rust engine of that round searched 94.1 %, and the replays of the
eighth round gave 95.6 to 96.6 %. These measurements differ in code, network and load and are not
a controlled comparison.

### Result

No change of the Rust engine in this round. The goal of #19, 1 % faster than the matching
Stockfish, is not reached. With one thread the Rust engine is at parity with Stockfish
`081a29c1` on the held-out positions, 1.9 % slower on the bench positions, 1.1 % on middle games
and 3.9 % on endgames. With four and eight threads it is 2.8 to 2.9 % slower on the bench
positions and 0.4 to 0.9 % on the held-out positions. Inside the games of this evening it is
3.5 % slower. To reach 1.01 it needs about 1 % more on the held-out positions with one thread and
1.5 to 2 % with four and eight, 3 % on the bench positions with one thread and 4 % with several,
2 % on middle games, and 5 % on endgames and inside games.

The scripts, the measurements, the notes and the patches of the candidate branches are in
`dist/perf-round9-20261225/`.

## Tenth round: code-placement controls

26 December 2026, 05:10 to 11:00. The code, the builds and the reference are those of the ninth
round: the Rust engine of `master` `c96bc57f` (Rust code identical to `0556e29b`; a new build of
`master` differs from the measured one only in the embedded commit id) against official Stockfish
`081a29c1` with GCC 16.2.0 PGO for AVX-VNNI, both with `nn-36f9fbc7c134.nnue`, bench 2753196.
Upstream was still at `081a29c1`. The plan, with its acceptance rules, was written and its SHA-256
recorded before the first measurement. Changes of the procedure came later; they are recorded in
it with their times and described below.

**What was new.** A candidate that reached the confirmation was built in three code layouts:
- the default flags;
- `-C llvm-args=-align-all-functions=6` (f6);
- f6 plus `-align-all-nofallthru-blocks=5` (b5).

Each build was measured against the unchanged program built the same way. The same program in
another layout is the control for where the code lies in memory, which the eighth round's A/A
runs with identical programs could not give. A candidate was accepted only if:
1. the bench positions and ho40 count (load rule below) in at least two sessions;
2. the interval of all layouts and sessions together lies above 1 on the bench positions and on
   ho40;
3. in each layout the point estimate is above 1 on the bench positions and on ho40;
4. no other set has its interval entirely below 1: the endgames (all layouts together), the
   middle games, the older held-out set and the replays (default layout), four and eight threads;
5. the checks pass.

Before that, a screening in the default layout decided which candidates went on (below).

There was also a new held-out set (ho40: 40 lines of the UHO book not in the older set, drawn
with a fixed seed, never used to develop or profile a candidate) and replays of three games of
the ninth round's match against Stockfish with 100,000 nodes per move, the hash and the histories
carried over between the moves as in a game.

**Computer and load.** The same laptop.
- From about 05:35 to 05:41 the owner's ChessBase ran an analysis with 29 threads on 20 to 25
  logical processors.
- The owner's WSL virtual machine used up to 11 logical processors in phases. From about 07:00
  to 08:00 it used 4.5 to 10 at every check.
- A gate checked the load before each chunk of measurements. From 05:20 it checked only the
  virtual machine (below one logical processor in three samples of 2 seconds). From 05:40 it also
  checked the owner's engines (below half of one) and the free memory (at least 2.5 GB). From 07:30
  it took 16 seconds, with the virtual machine below one logical processor on average and never
  above 2.5. The baseline, the first session of the carried state and the first three screenings
  ran under the weaker gates.
- A gate sees only the start of a chunk; the load can rise during it. The load rule below catches
  the runs that this disturbs.
- During every chunk a monitor recorded this load and the clock of the measured processors.
- The temperature of the processor cannot be read without administrator rights.

**Rule for the load.** As in the ninth round per run: with one thread at least 85 % of the wall
time as processor time; with four and eight threads 2.9 to 3.65 and 6.7 to 7.6 processors. New,
fixed at 05:27 and 05:40, after the first chunks of the baseline and before any data of a
candidate existed (they also apply to the baseline):
- **Per pair:** the rule is applied per pair instead of per set. A pair counts if its four runs
  pass, and a set counts if at least 70 % of its pairs do; only those pairs are used. In the
  first chunk a few disturbed runs had made whole sets of ten pairs worthless: three runs in two
  pairs on the bench positions, three in two pairs on the middle games, and every run on logical
  processor 2 on the endgames.
- **One repeat:** a set that does not count may be repeated once in the same session.

Later, with four threads, the upper limit of 3.65 processors excluded runs that got slightly more
(up to 3.71): the first attempt of the carried state on the bench positions and both attempts of
the threat rows there. The rule stayed as written.

### Against Stockfish 081a29c1, again

The baseline of the ninth round rested on 5, 4 and 3 pairs. Rust engine against Stockfish
`081a29c1`, Student t intervals over the pairs that count:

| Threads | Positions | Tenth round | Pairs | Ninth round |
| --- | --- | --- | --- | --- |
| 1 | bench | 0.983 (0.976 to 0.990) | 8 | 0.981 (0.964 to 0.998) |
| 1 | held out (uho40) | 0.995 (0.984 to 1.006) | 10 | 1.000 (0.992 to 1.009) |
| 1 | new held-out set (ho40) | 0.997 (0.990 to 1.005) | 10 | |
| 1 | 40 middle games | 0.987 (0.975 to 0.999) | 8 | 0.989 (0.984 to 0.994) |
| 1 | 40 endgames | 0.960 (0.953 to 0.967) | 10 | 0.961 (0.951 to 0.972) |
| 1 | replays of three match games | 0.972 (0.970 to 0.974) | 5 | |
| 4 | bench | 0.974 (0.944 to 1.004) | 5 | 0.971 (0.941 to 1.001) |
| 4 | held out (uho40) | 1.000 (0.981 to 1.020) | 6 | 0.996 (0.979 to 1.013) |
| 4 | new held-out set (ho40) | 0.989 (0.969 to 1.010) | 5 | |
| 8 | bench | 0.983 (0.977 to 0.989) | 6 | 0.972 (0.962 to 0.983) |
| 8 | held out (uho40) | 0.989 (0.983 to 0.995) | 6 | 0.991 (0.985 to 0.996) |
| 8 | new held-out set (ho40) | 0.988 (0.985 to 0.991) | 5 | |

- **Endgames:** the first two attempts did not count. In the first, the engine on logical
  processor 2 got only 60 to 74 % of a processor in every round, whichever engine it was; the
  second ran during ChessBase's analysis. The third attempt goes beyond the one repeat and is
  shown for information.
- **The same program against itself:**
  - with one thread 1.001 (0.998 to 1.003) on the bench positions and 0.999 (0.995 to 1.002) on
    ho40;
  - with four threads 1.000 (0.979 to 1.020).
- **Inside games:** the ninth round's 0.965 (0.956 to 0.973) inside its 400-game match was
  recomputed from the PGN files and confirmed. The replays of three of its games, each engine on
  its own processor, give 0.972. The eighth round also found the replays faster than the match
  games, by 1.7 to 3.1 points with other code; here the difference is 0.7 points.
- **Against the ninth round:** the intervals of the two rounds overlap in every row. With one
  thread the Rust engine is at parity on the held-out sets, 1 to 2 % slower on bench positions
  and middle games, and 4 % slower on endgames.

### The carried state with three layouts

The candidate of the ninth round (`exp/r9a-search`, one file: the carried part of the state is
changed in the next state instead of a copy on the stack) in three sessions, at 06:02, 08:12 and
09:03, against the unchanged program in the same layout. Each session had 10 pairs per set and
layout. Every set counted, the four-thread bench set only in its repeat.

| Positions | Default | f6 | b5 | All |
| --- | --- | --- | --- | --- |
| bench | 1.0066 (1.0024 to 1.0109) | 1.0009 (0.9970 to 1.0047) | 0.9995 (0.9960 to 1.0030) | 1.0023 (1.0000 to 1.0045) |
| ho40 | 1.0036 (0.9994 to 1.0078) | 1.0002 (0.9965 to 1.0039) | 1.0004 (0.9963 to 1.0046) | 1.0013 (0.9991 to 1.0036) |
| 40 endgames | 1.0041 (0.9970 to 1.0112) | 1.0024 (0.9991 to 1.0058) | 1.0019 (0.9990 to 1.0050) | 1.0028 (1.0001 to 1.0055) |

- **Only in the default layout:**
  - one thread: 40 middle games 1.0054 (1.0029 to 1.0079), the older held-out set 1.0054
    (1.0025 to 1.0084), the replays 1.0083 (1.0014 to 1.0153);
  - four threads (session 1, bench and ho40): 1.0099 (0.9926 to 1.0275, 5 pairs) and 1.0021
    (0.9788 to 1.0260, 6 pairs);
  - eight threads (session 1): 1.0041 (0.9965 to 1.0118, 6 pairs) and 1.0008 (0.9974 to 1.0042,
    5 pairs).
- **The layout alone:** the unchanged program in layout f6 against the default gave 0.988
  (0.977 to 0.999) on the bench positions and 0.997 (0.987 to 1.008, 9 pairs) on ho40. In b5 it
  gave 1.002 (0.995 to 1.008) and 0.998 (0.989 to 1.006). Where the code lies moves the speed
  by up to 1.2 %, more than the effect sought.
- **Decision:** not accepted. Rule 3 fails on the bench positions, where the point estimate of
  layout b5 is below 1. Rule 2 fails on ho40, where the interval of all layouts includes 1.
- **Interpretation:** the clear gain appears only in the default layout. That fits an effect of
  where the code lies, which alone moves the speed by up to 1.2 %; the data cannot separate it
  from an interaction of the change with the layout. The ninth round's late sessions, about
  0.3 %, used the default layout. Over all layouts, the bench positions and the endgames are 0.2
  to 0.3 % faster, with intervals at the edge of 1.
- **Agent A's profiles, with a hypothesis:** on the bench positions (two and three profiles) the
  stall line of the copy is gone (112.5 ms of a run of 12,300 ms; on the endgames 34.6 ms of
  3,075 ms). But the share of making moves stays the same (7.68 against 7.67 %), because
  `update_piece_threats` grows from 3.55 to 4.17 % of the samples, on the table loads of the
  slider rays. Agent A's interpretation: while the processor waited for the copy, it had already
  started loads that are paid anyway. So few profiles cannot separate this from the variation
  between runs.

### Other candidates

Screening in one session (default layout, one thread, bench, ho40 and endgames, 10 pairs each).
A candidate went on only if the mean of the three ratios was at least 1.003 and no interval lay
entirely below 1.

| Candidate | bench | ho40 | 40 endgames | Result |
| --- | --- | --- | --- | --- |
| Target gnullvm without PGO, against rs9 (reference only) | 0.9920 (0.9856 to 0.9985) | 0.9971 (0.9900 to 1.0044) | 1.0005 (0.9932 to 1.0078) | |
| PGO (gnullvm, training of `scripts/rust_pgo.py`) against the same build without | 0.9865 (0.9778 to 0.9952; 9) | 0.9806 (0.9757 to 0.9856) | 1.0026 (0.9982 to 1.0070) | rejected: slower |
| States aligned to 512 bytes, so that a shift replaces a multiplication by 296 (repeat; the first was disturbed) | 0.9928 (0.9880 to 0.9977) | 0.9929 (0.9861 to 0.9997) | 0.9937 (0.9869 to 1.0006) | rejected: slower |
| `undo_move` inlined into the move loop (`exp/r9a-undo`) | 0.9963 (0.9848 to 1.0078) | 0.9893 (0.9653 to 1.0139; 8) | 0.9951 (0.9890 to 1.0012; 7) | rejected |
| `compute_threats` stores into the state (`exp/r9a-threats`) | 1.0025 (0.9981 to 1.0070) | 1.0025 (0.9938 to 1.0112; 9) | 0.9999 (0.9968 to 1.0029) | rejected |
| Changed threat rows without branches (`exp/r9c-rows`) | 1.0076 (1.0033 to 1.0119; 9) | 1.0034 (0.9959 to 1.0110; 8) | 0.9984 (0.9959 to 1.0010; 8) | confirmation |

Ten pairs unless a smaller number of pairs that count is given.

- **Transposition-table writes:** the entry was not written when nothing changes (`exp/r9b-tt`).
  It was screened with four threads, 0.994 (0.981 to 1.008) on the bench positions and 0.999
  (0.991 to 1.007) on ho40, and with eight, 0.999 (0.996 to 1.002) and 0.999 (0.996 to 1.002),
  6 or 7 pairs. Rejected. Agent B's counts explain it: it skips 1.0 to 2.2 % of the writes with
  one thread (0.009 to 0.016 per node) and 3.2 % with four.
- **Not screened:**
  - inlining the sort of the moves, which PGO does: only if PGO had been faster;
  - packing the board after `set_extra_bitboards`: its stall is gone in the profile, but the time
    moves to the code before it;
  - the hybrid update of the ninth round: it is built on the rejected one-pass refresh.
- **Upstream:** Stockfish PR 7505, a speedup without functional change, is only for
  processors with AVX-512 (all of it is inside `#ifdef USE_AVX512ICL`); this computer has none.

**Threat rows without branches.** The idea is from Viren6's speed branch of Stockfish (`70175f42`),
which is not in official Stockfish. The sixth round had rejected a branch-free push of these rows
as not reproducible, on code that the seventh round rewrote. Two further sessions at 09:36 and
10:35 in the three layouts:

| Positions | Default | f6 | b5 | All |
| --- | --- | --- | --- | --- |
| bench | 1.0048 (1.0017 to 1.0079) | 1.0047 (1.0021 to 1.0073) | 1.0028 (1.0002 to 1.0053) | 1.0041 (1.0026 to 1.0056) |
| ho40 | 1.0029 (1.0006 to 1.0053) | 1.0062 (1.0029 to 1.0095) | 1.0000 (0.9968 to 1.0033) | 1.0031 (1.0013 to 1.0048) |
| 40 endgames | 1.0018 (0.9989 to 1.0046) | 1.0010 (0.9984 to 1.0037) | 0.9961 (0.9938 to 0.9984) | 0.9996 (0.9981 to 1.0012) |

- **One thread, default layout:** 40 middle games 1.0035 (1.0005 to 1.0066), the older held-out
  set 1.0029 (0.9980 to 1.0078), the replays 1.0042 (1.0010 to 1.0075).
- **Eight threads:** with the two engines on the two logical processors of the same cores, ho40
  gave 0.9938 (0.9929 to 0.9947, 6 pairs). The first attempt had 3 of 6 pairs outside the range
  of processor time and gave 0.9949 (0.9922 to 0.9976) over all pairs. The bench positions gave
  0.992 (0.981 to 1.003, 5 pairs).
- **Load:** the four- and eight-thread sets ran while the virtual machine used 1.2 to 2.5 logical
  processors (median of a chunk; up to 7). Their pairs passed the load rule.
- **Four threads:** ho40 gave 0.983 (0.950 to 1.018). The bench set did not count twice, because
  its runs got more than 3.65 processors; over all pairs it gave 1.011 and 1.006.
- **Decision:** not accepted. Rules 1 to 3 pass. Rule 4 fails, because of the significant loss
  with eight threads. With one thread the bench positions are 0.3 to 0.5 % faster in every
  layout, ho40 0.0 to 0.6 %, and the endgames are not faster (b5 0.4 % slower). Rule 4 judges the
  endgames over all layouts together (0.9996), so b5 alone did not decide it.
- **A possible explanation, not tested:** the change trades branch misses for more work (every
  row is written twice and prefetched, also when it is no feature). With eight threads the two
  engines run on the two logical processors of the same cores. There the other thread can use the
  time of a branch miss, but the extra work costs both. The carried state, measured the same way,
  gave 1.001 there. Since these sets ran under the load above, the rows would need a measurement
  with eight threads on a quiet computer before they are tried again.
- **Correctness:** the change passes the local checks: `cargo fmt`, clippy, the unit tests, the
  bench, `tests/nayeem.py` and the differential test against the C++ engine of `master` (without
  its tablebase part). It did not run in the CI. It stays on its branch.

### Profiles

Agents A and B profiled under the same lock as the measurements; agent C worked from listings
and the profiles of the ninth round. Single profiles vary by about 2 %.
- **Endgames against Stockfish (agent B)**, ms per run on the 40 endgames and on the 42 late
  positions of the eighth round:
  - the network +27 / +34;
  - making moves (position and the search's wrapper) +63 / +67;
  - the move picker +29 / +18;
  - move generation +16 / +25;
  - the search's own lines +19 / +16;
  - the correction values +9 / +11;
  - the history updates +13 / +3;
  - `update_piece_threats` and `see_ge` at parity;
  - the transposition table 13 / 17 ms faster in Rust.

  Of the differences found in the machine code, one was new: the index of each state is
  multiplied by its size, 296 bytes. The alignment to 512 bytes above tested it. The others were
  tried before:
  - the length of the move list is reloaded after each store (eighth round);
  - the same in the list of changed threats (23 December);
  - the frame of `MovePicker::next` (seventh and eighth rounds).

  No branch where Stockfish has none was found.
- **Bounds checks (agent C):** 245 calls of `panic_bounds_check` and 111 of `slice_index_fail`
  in the program. Every check made per node is one compare and branch on values already in
  registers (or on a length loaded from the first-level cache), never taken. In the listings
  agent C found none that prevents vectorisation or forces a reload. Together they are estimated
  below 0.1 %.
- **What PGO changes (agent C):** it inlines the sort of the moves into the move picker, the
  network's evaluation into the search's `evaluate`, and four small helpers into the search. The
  engine's code shrinks from 341,280 to 323,918 bytes. The result is slower (above). The gnullvm
  target alone gives the hot functions the same size as the gnu target.

### Result

No change is accepted; the measured program stays that of `master`. Against Stockfish
`081a29c1`, the Rust engine reaches (from the baseline above):
- with one thread, 0.983 on bench positions, 0.995 and 0.997 on the two held-out sets, 0.987 on
  middle games, 0.960 on endgames and 0.972 in replays of match games;
- with four threads, 0.974 on bench positions and 1.000 / 0.989 on the held-out sets;
- with eight threads, 0.983 and 0.989 / 0.988;
- inside games, 0.965.

To reach 1.01 it still needs:
- about 1.3 to 1.5 % on held-out positions with one thread, 1 to 2.1 % with four threads, and
  2.1 to 2.2 % with eight;
- 2.7 to 3.7 % on bench positions;
- 2.3 % on middle games;
- 5.2 % on endgames;
- 3.9 % in the replays and 4.7 % inside games.

Two lessons for later rounds:
- **Placement:** with one layout, effects below about 1 % cannot be told apart from where the code
  lies.
- **Branch-free code:** it should also be measured with two threads sharing a core, on a quiet
  computer.

The scripts, the measurements, the notes and the patches of the candidate branches are in
`dist/perf-round10-20261226/`.

## Eleventh round: endgames, threads and the layout of the state

26 December 2026, 16:45, to 27 December, 02:00. The code, the builds and the reference are those of
the tenth round: the Rust engine of `master` `581c4b85` (Rust code identical to `0556e29b`) against
official Stockfish `081a29c1` with GCC 16.2.0 PGO for AVX-VNNI, both with `nn-36f9fbc7c134.nnue`,
bench 2753196. Upstream Stockfish moved on this day to `2ff5946d`: "Check movetime after every
iteration" and a change of its build script. Neither carries a new bench, so the measurements stayed
on `081a29c1`, the Stockfish that matches the Rust code. The plan, with its rules, was written and
its SHA-256 recorded at 16:52, before the first measurement. Changes of the procedure came later;
they are recorded in it with their times and described below.

**What was new.**
- **A quiet gate.** The branchless threat rows had lost 0.6 % with eight threads in the tenth
  round while the owner's WSL virtual machine used 1.2 to 2.5 logical processors. Measurements
  with four and eight threads, the rows' recheck and the baseline were therefore to run only when
  the virtual machine was idle: below half a logical processor on average and never above 1.5 in
  16 seconds before a chunk, the owner's engines below a fifth of one, at least 2.5 GB free, and
  the virtual machine below half a logical processor on average and never above 2 during each set.
- **A second layout with eight threads.** Besides the tenth round's layout, where the two engines
  share each core, each engine got four whole cores of its own (logical processors 0 to 7 and 8
  to 15).
- **The same work with one thread.** ho40 with 500,000 nodes per position, as with four and eight
  threads, so that a loss that appears only with several threads can be told apart from the
  length of the searches.

The gate also required the total load to be at most 10 %. In 17 checks from 16:53 to 17:43 it was
never below 18 %, also with the virtual machine nearly idle, because of the owner's browser (about
two logical processors), a backup job and the virus scanner. At 17:50, before any data that needed
the gate existed, the limit was raised to 25 %; the conditions on the virtual machine stayed. A
quiet computer in this round therefore means an idle virtual machine, not an idle computer.

The limit of half a logical processor for the virtual machine turned out to be its floor when idle:
from about 22:05 it idled at 0.44 to 0.57 logical processors in the gate's 16 seconds. From 18:00 to
22:00 its mean was at most half a processor in 1 of 230 checks. At 22:20, before the first chunk
that needed the gate, both limits on its mean, before a chunk and during a set, were raised to 0.75
logical processors; the limits on single samples stayed, and the end of the measurements was moved
from 23:50 to 02:00. At 23:30 the second session of the rows and their third session with one thread
were dropped (below), and at 02:00 the measurements ended with two chunks of the baseline not run:
the second half of ho5 and the baseline with one thread.

**Computer and load.** The same laptop.
- The owner's virtual machine used 1.7 to 7.5 logical processors most of the afternoon. From 18:44
  to 20:15 its mean in the gate's checks was 3.8 to 10.5 (single samples up to 11.9), and from
  20:15 to 21:00 0.5 to 5. From 22:00 to 02:00 its mean in the gate's checks was 0.44 to 3.2
  logical processors, and at most 0.75 in 75 of 130 checks.
- The free memory fell to about 1 GB at times (the virtual machine held 9 GB of 32).
- At about 17:43, while the computer was short of memory, Claude Code stopped two of the lead's
  background jobs: the waiting queue of the quiet measurements and a screening in its first set.
  The records of the interrupted set were set aside and the set was measured again in full. From
  then on the chunks ran from calls in the foreground. Claude Code moves such a call to the
  background after 10 minutes, and at about 00:17 Claude Code's memory guard stopped one there
  during the last round of the first ho5 set. That set was set aside too. ho5 was then split into
  two halves of five pairs, of which only the first ran, and a lock that gives up after 30 seconds
  without 2.5 GB free kept later calls within the time.

### Profiles of endgames and real games (agent A)

Profiles of the Rust engine (`rs9-g`) and Stockfish (`sf9-vnni-g`), 12 runs of each on each set,
interleaved, on one logical processor: the 40 endgames, and a new set of 43 positions from five
games of the ninth round's match after ply 60 (glate43; the three games of the timed replays were
left out). The computer was busy (runs 17 to 90 % slower than in the tenth round), so the times
below hold only for that slower clock. Each run was scaled to the mean time of its engine inside
the program, so that the changing speed of the computer drops out. Inside the program the Rust
engine needed 1.9 % more time on the endgames and 2.9 % more on glate43, about 21 and 35
nanoseconds more per node at that clock.

| Selected areas, Rust minus Stockfish, ms per run (± standard error) | 40 endgames | glate43 |
| --- | --- | --- |
| making moves (position) | +68 ± 10 | +51 ± 8 |
| the search's wrapper of making and taking back moves | +8.6 ± 5.7 | +15.8 ± 7.7 |
| move picker, next move | +31 ± 4.5 | +38 ± 5.4 |
| search, own lines | +20 ± 8 | +25 ± 10 |
| network code without line information | +17 ± 1.7 | +23 ± 1.7 |
| move generation | +15 ± 6 | +26 ± 7 |
| move picker, start | +13.5 ± 1.6 | +13.2 ± 1.7 |
| correction values | +9.5 ± 4 | +5 ± 5 |
| history updates | +7 ± 6 | +16 ± 7 |
| network, other | +9 ± 22 | -12 ± 14 |
| transposition table | -42 ± 8 | -25 ± 6 |
| sorting the moves | -23 ± 6 | -23 ± 5 |
| check information and threats | -21 ± 5.5 | -1 ± 4.5 |

Left out: the accessors of the position (+7 and +7), the scoring in the move picker (-11 and +7)
and the search's wrapper of the evaluation (-7 and -11).

- The hottest lines that only the Rust engine has were all known: the copy of the carried state
  (56.5 ms per run), the copy of the threats out of `compute_threats` (16.5 ms), the start and
  dispatch of `MovePicker::next` (about 54 ms, against 50 ms for all of Stockfish's `next_move`)
  and the packing of the board (13 and 8 ms on the endgames and glate43, against 1.3 and 3.4 in
  Stockfish). The changes against each of them
  were rejected in earlier rounds.
- The move generation is 61 to 74 % larger in the Rust engine, but its push loops cost the same as
  Stockfish's (34 against 37 ms); the extra time is spread, no address above 2 ms.
- **Tables.** Every table that the hot code of endgames reads (attacks, rays, lines, between,
  zobrist, all histories) has the same size, element type and layout as in Stockfish; none is split
  or larger, and no access touches two cache lines. Lookups and computations are the same.
- **A flaw of both engines.** A bundle of correction values has 10 bytes. Both engines prefetch its
  start, but the entry that is read lies in the next cache line in 2, 3 or 4 of every 32 bundles.
  In both engines the loads of the two non-pawn entries carry 75 to 85 % of the wait of the four
  correction loads. That fits the split lines, but also late prefetches: the non-pawn keys change
  on most moves, so their bundles are more often in lines that are not yet in the cache. A
  candidate prefetched the line of the entry that is read (below). In its profile the wait of
  the correction code fell by about 5 ms per run (about 0.15 %), most of it at those loads: part
  of the wait, not most of it.

### Threads (agent B)

No cost per node that only the Rust engine has with several threads was found. The profiles ran
while other programs used 14 to 38 % of the processor; only shares are compared.
- Neither engine has a locked instruction per node. Their shared data per node are the same (the
  transposition table, the shared continuation history, the pawn history and the correction
  values, with the same sizes and prefetches), and both write their node counter with a plain
  store. The counters of the Rust engine's threads lie in lines of their own (128 bytes).
- Profiles with one and eight threads on the same work (bench12 with 1,000,000 nodes and the older
  held-out set with 500,000 per position) shift in the same way in both engines: the network's share
  falls by 7 to 9 points. Rust's change minus Stockfish's is within ±0.5 points for all areas on
  the held-out set and within 1.2 points on bench12 (the network -1.15, the transposition table
  +0.78, move generation -0.74, search +0.67), with a sampling error of about 0.4 to 1 point. The
  move picker as a whole grew by about 0.85 points more in Rust on both sets; that grouping was
  chosen after seeing the data, and no cause was found in the code.
- With eight threads both engines' processes kept 7.75 to 7.82 processors busy in the tenth round's
  pairs.
- Rust's code that holds 90 % of the samples is smaller than Stockfish's (403 to 439 lines of 64
  bytes against 461 to 515).
- **A fixed cost per search.** The Rust engine copies its position (512 states, about 152 KB)
  several times per `go` and fills it on every `position` command: about 36 microseconds per search
  with one thread against about 4 in Stockfish. With very short searches its helper threads start
  later. Estimated effect 0.02 to 0.06 %; the ninth round's copy without the lock measured no
  change. Not built.

### Code and data layout (agent C)

- **Footprint of the hot code**, a stand-in for the instruction cache: the Rust engine needs 6 to 16
  % fewer lines of 64 bytes than Stockfish for 90 % of the samples (bench 443 against 530, endgames
  459 against 489) and 3.5 to 9 % fewer for 99 %. It needs about as many pages of 4 KB at 90 %, and
  slightly more at 99 % (27 to 32 against 23 to 25). Code for panics and other
  rare paths is 0.7 to 0.9 % of the hot bytes, so there is nothing to gain by moving it out.
- **Inlining:** what LLVM keeps apart and GCC inlines was all tried before (the network's
  evaluation, `MovePicker::next`, `undo_move`, the sort).
- **Alignment:** no hot vector access to the transposition table, the histories or the network's
  data can split a cache line. Both engines align the table and the histories to pages; the
  network's data Stockfish aligns to pages, the Rust engine to 64 bytes. The attack tables are
  read only with scalar 8-byte loads. A rare split load in `write_ranked` gets under 0.05 % of the
  samples.
- **Prefixes that change the length of an instruction** (16-bit constants, which slow down the
  decoder): 26 in the Rust engine, none in code with samples; 182 in Stockfish's GCC build, 40 of
  them in its search and in making moves. What they cost Stockfish was not measured.
- **The state:** with 296 bytes each state access multiplies its index by 296, and in 6 of 8 states
  some 32-byte accesses touch two cache lines, because the states start at changing offsets
  within a line. A candidate
  made the state 256 bytes on whole cache lines, without more memory (below).

### Candidates

Screening in the default layout, one thread, 10 pairs each, under the tenth round's gate (the
computer was not quiet). A candidate went on only if the mean of the three ratios was at least
1.003 and no interval lay entirely below 1.

| Candidate | bench | ho40 | 40 endgames | Result |
| --- | --- | --- | --- | --- |
| The prefetch takes the line of the correction entry that is read (`exp/r11a-corrpf`) | 1.0009 (0.9911 to 1.0108; 8) | 0.9946 (0.9840 to 1.0054; 8) | 0.9974 (0.9934 to 1.0015; 9) | rejected |
| States of 256 bytes on whole cache lines; the packed board in a ring of its own (`exp/r11c-s256`) | did not count twice (4 and 0 of 10 pairs; all pairs 0.9943 and 1.0015) | 0.9991 (0.9907 to 1.0075) | 0.9891 (0.9759 to 1.0025; 8) | rejected |

Pairs that count in brackets where fewer than 10.
- Both are speed-only changes: the bench stays 2753196 and, for the state, the consistency checks
  after every move pass with the same node counts. Both passed `cargo fmt`, clippy, the unit tests
  and `tests/nayeem.py`; the state also passed the differential test against the C++ engine (perft,
  positions, search, time). The differential test and the consistency checks ran on the state's
  first version (`54f45699`). The screened version (`681cc41c`) changes only the order of the
  fields of `Position`; it passed the other checks and gave the same bench in all three layouts.
- The agents' profiles had estimated 0.1 to 0.2 % for the prefetch and 0.1 to 0.4 % for the state.
  With intervals of ±0.4 to 1.3 %, the screenings were too coarse to show a gain of that size, and
  their point estimates gave no sign of one. The state's 0.9891 on the endgames is not
  significant, but it gives no reason to go on; the tenth round's 512-byte version was also slower.
- They stay on their branches.

### The quiet recheck of the rows, and the baseline

**How quiet it got.** After 17:50 the gate let 39 of 364 checks pass, 36 of them after 22:20. From
22:20 to 01:48, 15 chunks with four, eight or one thread ran to the end; a sixteenth was cut off
(above).

**No set with several threads was quiet.** During every set with four or eight threads the
virtual machine's mean was 0.94 to 2.64 logical processors, with single samples up to 6.2, while
it was often 0.5 to 0.75 in the gate's checks just before. Only the first half of ho5, with one
thread, was quiet (0.66 on average). These counters cannot tell whether the virtual machine
worked more during the sets, or whether its usual work took more processor time while the
engines filled the performance cores. By the plan, the parts that needed quiet sets are
therefore not done. The figures below were measured after a passed gate and pass the load rule
per pair, but they are not quiet. A supplementary condition was declared at 22:38, after the first
two chunks: it keeps the chunks where the gate's check right before and the first check after both
show the virtual machine at 0.75 logical processors or less on average. It is shown for
information and decides nothing.

**The branchless rows (`exp/r9c-rows`), session Q1.** The rows against the unchanged program built
the same way, 8 pairs per set; pairs that count in brackets where fewer than 8:

| Threads, positions | d | f6 | b5 | All layouts |
| --- | --- | --- | --- | --- |
| 8 on sibling processors, bench12 | 1.0112 (1.0011 to 1.0215) | 0.9954 (0.9885 to 1.0024) | 0.9998 (0.9916 to 1.0081) | 1.0021 (0.9971 to 1.0072) |
| 8 on sibling processors, ho40 | 0.9958 (0.9932 to 0.9983) | 0.9965 (0.9936 to 0.9994; 7) | 0.9950 (0.9926 to 0.9974) | 0.9957 (0.9944 to 0.9970; 23) |
| 8 on whole cores, bench12 | 0.9952 (0.9881 to 1.0024) | 0.9959 (0.9910 to 1.0009) | 0.9978 (0.9915 to 1.0041) | 0.9963 (0.9933 to 0.9994) |
| 8 on whole cores, ho40 | did not count (3) | did not count (2) | 0.9966 (0.9932 to 1.0000; 7) | 0.9966 (0.9932 to 1.0000; 7) |
| 4, bench12 | 1.0020 (0.9889 to 1.0152) | 1.0028 (0.9873 to 1.0186) | did not count (4) | 1.0024 (0.9935 to 1.0113; 16) |
| 4, ho40 | did not count (3) | did not count (3) | 1.0018 (0.9909 to 1.0128; 6) | 1.0018 (0.9909 to 1.0128; 6) |

- In the sets that did not count, the runs outside the rule mostly got more processor time than
  it allows (up to 3.68 and 7.65 processors); b5 with four threads on bench12 got less (down to
  2.75).
- The loss on ho40 with eight threads on sibling processors is back in every layout: 0.4 to 0.5 %
  (tenth round: 0.6 % in layout d). The supplementary condition, which keeps the chunks d and f6
  for this set, gives 0.9961 (0.9944 to 0.9977; 15 pairs). With whole cores the bench positions
  also lose 0.4 % over all layouts.
- With one thread nothing new was measured. The tenth round's rules 1 to 3 hold over its two
  sessions: bench 1.0041 (1.0026 to 1.0056), ho40 1.0031 (1.0013 to 1.0048), 60 pairs each.
- At 23:30 the second session Q2 and the third session with one thread were dropped. No set of Q1
  had been quiet, the gate stayed shut for long stretches, and the loss on ho40 with eight threads
  was back. Without quiet sets the plan's rule for several threads (no set's interval, pooled
  over the quiet sets, entirely below 1) could not pass. The time went to the third layout and the
  baseline.
- **Decision:** not accepted. The plan foresaw that without quiet sets the rows stay rejected as
  in the tenth round. Its condition for rejecting them for good, a quiet ho40 with eight threads
  entirely below 1, was not formally reached, since no set was quiet. The loss appeared in all
  three layouts and under the supplementary condition, so a recheck without a changed version of
  the code is not worth the time.

**Baseline against Stockfish `081a29c1`** (Rust engine of `master` against Stockfish, the same
builds as in the tenth round; Student t intervals over the pairs that count):

| Threads | Positions | Eleventh round | Pairs | Tenth round |
| --- | --- | --- | --- | --- |
| 1 | ho40 with 500,000 nodes per position (ho5), first half | 0.992 (0.978 to 1.006) | 5 | |
| 4 | bench12 | 0.973 (0.961 to 0.986) | 9 | 0.974 (0.944 to 1.004) |
| 4 | ho40 | 0.985 (0.973 to 0.996) | 10 | 0.989 (0.969 to 1.010) |
| 8 on sibling processors | bench12 | 0.976 (0.971 to 0.980) | 10 | 0.983 (0.977 to 0.989) |
| 8 on sibling processors | ho40 | 0.988 (0.985 to 0.990) | 10 | 0.988 (0.985 to 0.991) |
| 8 on whole cores | bench12 | 0.965 (0.961 to 0.969) | 10 | |
| 8 on whole cores | ho40 | did not count (6 of 10 pairs; all pairs 0.981, 0.979 to 0.982) | | |

- Only ho5 is quiet. The sets with four and eight threads are not, but all three of their chunks
  meet the supplementary condition.
- The replays did not count: in 4 of 5 pairs a run got less than 85 % of its processor.
- **Identical programs:** the same program against itself on ho40 with eight threads gave 0.9987
  (0.9946 to 1.0028; 5 pairs) on sibling processors. On whole cores the set did not count (4 of 6
  pairs; all pairs 0.9972, 0.9906 to 1.0038). So neither slot is favoured by more than about half a
  percent on sibling processors; on whole cores the interval allows 0.9 %.

**One thread against several.** On the same work per position (ho40 with 500,000 nodes),
the ratio with four threads divided by the ratio with one is 0.9926 (0.9765 to 1.0090), and with
eight on sibling processors 0.9959 (0.9816 to 1.0103) (Welch). No loss with more threads is
shown. With only 5 pairs with one thread the intervals are ±1.5 % wide, so a loss of up to 2.4 %
with four threads or 1.8 % with eight could still hide in them. By the plan, which counted only
quiet sets, this analysis is not done.

**The two layouts with eight threads** (an observation after the data, not planned). The Rust
engine is further behind Stockfish when each engine has four whole cores than when the two engines
share each core. The ratio of the two ratios is 0.989 (0.983 to 0.995) on bench12 and 0.992
(0.989 to 0.994) on ho40. On ho40 this uses the 6 pairs that count of a set that did not count;
over all its pairs it is 0.993 (0.990 to 0.996).
- On whole cores both logical processors of a core run threads of the same engine. On sibling
  processors each Rust thread shares its core with a Stockfish thread.
- One possible reading: the Rust engine gains less than Stockfish from a second thread of its own
  on the same core. This was not tested. The runs with identical programs show no bias of the
  slots that would explain it.
- Whole cores resemble one engine running alone on both logical processors of its cores.

### Result

No change is accepted; the measured program stays that of `master`. Rejected in this round: the
prefetch of the correction entry that is read and the state of 256 bytes (screenings), and again
the branchless rows. Against Stockfish `081a29c1`, the Rust engine reaches the figures below. They
come from the eleventh round where it measured (four and eight threads, not quiet, and the half
set ho5 with 5 pairs), otherwise from the tenth:
- with one thread, 0.983 on bench positions, 0.995 and 0.997 on the two held-out sets, 0.987 on
  middle games, 0.960 on endgames and 0.972 in replays of match games (tenth round), and 0.992 on
  ho40 with 500,000 nodes per position (ho5);
- with four threads, 0.973 on bench12 and 0.985 on ho40 (tenth round: 1.000 on the older held-out
  set);
- with eight threads on sibling processors, 0.976 and 0.988 (tenth round: 0.989 on the older
  held-out set); on whole cores 0.965 on bench12 (ho40 did not count; over all pairs 0.981);
- inside games, 0.965 (tenth round).

To reach 1.01 it still needs:
- 1.3 to 1.8 % on held-out positions with one thread (1.8 % from ho5);
- with four threads, 1 % on the older held-out set (tenth round) and 2.6 % on ho40; with eight on
  sibling processors 2.1 % and 2.2 %; on whole cores about 3 %, from a set that did not count;
- 2.7 % on bench positions with one thread, 3.8 % with four threads, and 3.5 % and 4.7 % with
  eight;
- 2.3 % on middle games, 5.2 % on endgames, 3.9 % in the replays and 4.7 % inside games.

Two lessons for later rounds:
- **A quiet computer** could not be had for sets with several threads while the owner's virtual
  machine ran. It used half a logical processor even when idle, and more during every such set.
  Such measurements need either a time when its owner has shut it down, or a rule that accepts
  its load and records it.
- **Whole cores** are a new lead. With both logical processors of a core running its own threads,
  the Rust engine fell further behind. Profiles of one engine on logical processors 0 to 7 against
  the same on 0, 2, ... 14 could show which part grows.

The scripts, the measurements, the notes, the agents' reports and the patches of the candidate
branches are in `dist/perf-round11-20261226/`.

## Twelfth round: what PGO does, the state index and hyperthreads

27 December 2026, before the release of 11.1.0, with the pins of the tenth and eleventh rounds:
the Rust code of `master` `56ea09f6` (identical to `0556e29b`, build `rs9`) against official
Stockfish `081a29c1` built with GCC 16.2 and PGO (`sf9-vnni`). The plan with its rules was
written and hashed before the first timed run (`dist/perf-round12-20261227/notes/PLAN.txt`). Three
agents profiled and read the code on questions the earlier rounds had left open. The paired runs
that decide were made only by the lead; the agents' profiles and diagnostic timings used the same
lock, with one slip of 2 seconds by agent C during a job of agent A that only built and counted
nodes.

The computer was busy all day: the owner's virtual machine used 0.4 to 4.8 logical processors, a
browser 1.2 to 2.8, and for a while another program's engine match 2 to 2.6. Every chunk ran under
the tenth round's gate (the virtual machine below one processor on average over 16 seconds). The
eleventh round's quiet gate was logged before each chunk but did not decide. By the eleventh round's
rule per set no set with several threads was quiet (the virtual machine used 1.1 to 2.9 processors
on average during them); of the one-thread sets that count, bench was quiet in both sessions, ho40
and glate43 only in session 2, and the endgames in neither. The per-pair load rule decided which
sets count. A first one-thread baseline at 11:00 did not count in any set, and a screening was
stopped by Claude Code's memory guard and measured again from the start.

### What profile-guided optimization does for Stockfish (agent A)

Stockfish `081a29c1` built without PGO (same flags otherwise, bench 2753196) against the PGO
build, profiled in turns on one processor while a browser was running, needed 6.0 % more time
inside the program on the endgames and 5.2 % on bench12. The largest savings of PGO, in ms per
run on the endgames and bench12: the network 94 and 72, the move picker's next move 44 and 44,
the check information and threats 43 and 22, move generation 41 and 25, the search's own code 26
and 53. GCC with PGO inlines `Worker::do_move`, `next_move`, `gives_check`, the move picker's
constructor, `probe` and `correction_value` into the search, shrinks `next_move` from 4096 to
608 bytes (without PGO it unrolls the selection eight times), turns divisions into shifts and
conditional moves, and lays out the quiet-move branches of the search as the path that falls
through.

LLVM's code for the Rust engine already looks like the PGO build in most of this: it inlines the
small helpers, does not unroll these short loops, and folds the divisions (2 `idiv` in the
search against 17 in Stockfish's PGO build). It looks like the build without PGO only where
functions stay apart (`MovePicker::next`, the network's evaluation, `undo_move`), and inlining
them was rejected before. One difference is new: the share of time in blocks that are entered
only by a taken jump. On the endgames, in functions with at least 25 ms, it is 6.5 % in the
Rust engine (6.2 % on glate43) against 2.5 % in Stockfish's PGO build and 2.8 % without PGO; in
the search alone 126 of 786 ms against 37 of 911. The largest such blocks in the Rust engine are
the quiet branch of the statistics score (24.5 ms), a detour of the replacement in the
transposition table (16.8 ms, which GCC's PGO build lays out the same way), the quiet branch of
the pruning at small depths (9.7 and 9.0 ms) and the normal move in `capture_stage` behind two
jumps (7.8 ms).

### The cost per node in endgames and real games (agent B)

- The "network code without line information" of the eleventh round is not separate code: it
  is instructions of the network's update (`apply`) whose inline chain names only library
  functions. The network as a whole shows no stable difference (+113 ± 14, −66 ± 18 and +37 ± 25
  ms per run on the endgames, glate43 and bench); its update waits on the first reads of the
  weight rows, with the same tiles as Stockfish.
- The excess of the search's wrapper around making moves is the wait after the prefetch of the
  transposition table (the page walk), 84, 98 and 122 ms against 81, 90 and 96, not the wrapper.
- The excess of making moves is the known store-forwarding stall of the carried state, the copy
  out of `compute_threats` and the reloads of list lengths, all with rejected changes.
- **The state index.** Every access to the current state loads the index, masks it and
  multiplies it by the 296 bytes of a state, where Stockfish follows its `st` pointer: 179 such
  multiplications in the code, 20 to 40 of these chains per node, about 19 cycles against 10.
  Samples on the ends of the chains give an upper bound of 1.0 to 1.4 % of the time.

### Hyperthreads (agent C)

- The eleventh round's observation is consistent with shared code, but its cause is not
  resolved. Two programs on the two hyperthreads of a core can share the cached lines of their
  code only if they run the same file (an inference): a sibling that ran the
  same file made each engine faster by about 6.8 % than a byte-identical copy in another file
  (Rust 1.068, 1.045 to 1.092; Stockfish 1.067, 1.055 to 1.080). The ratio of the two gains is
  1.00 ± 2.5 %: both engines gain alike, which by itself predicts no difference between the
  layouts, and a difference of 1 % on the Rust side lies within it. In the twelfth round's
  baseline whole cores were again lower on bench12 (0.9643 against 0.9689 in session 1, 0.9638
  pooled over both sessions), but not significantly. When the two engines
  share each core, both lose this gain; with whole cores both keep it. Neither engine harms its
  sibling more than the other (0.999, 0.978 to 1.020).
- Per-thread data (histories of about 2.9 MB, the accumulator stack, the 512 states of the
  position, frames of 2920 against 2680 to 3160 bytes per ply) and shared data have the same
  design, sizes and alignment in both engines; no line is written by several threads per node.
  The transposition table differs only in details that cost nothing measurable or were rejected
  before (`exp/r9b-tt`).
- These were diagnostics on a heavily loaded computer, compared by processor time (by wall time
  the intervals were ±2 to 16 %); no candidate.

### Candidates

Screening as planned: layout d against `rs9`, one thread, 10 pairs each; a candidate goes on only
if the mean of the three ratios is at least 1.003 and no interval lies entirely below 1; a set
that does not count gets one repeat.

| Candidate | bench | ho40 | 40 endgames | Result |
| --- | --- | --- | --- | --- |
| `capture_stage` with the rare kinds of moves in a cold function, so that the normal move falls through (`exp/r12a-cold`, `187f7c8f`) | 1.0027 (1.0005 to 1.0049), repeat | 1.0027 (0.9995 to 1.0059), repeat | 1.0024 (0.9962 to 1.0087; 8 pairs) | mean 1.0026: rejected |
| The current state addressed by its byte offset, without the multiplication (`exp/r12b-stoffsq`, `6fdd3c22`) | 0.9985 (0.9970 to 1.0000) | 0.9979 (0.9941 to 1.0018) | 1.0043 (1.0011 to 1.0076) | mean 1.0002: rejected |
| `cold_path` in the capture branches of the search, so that the quiet branches fall through (`exp/r12a-qcold`, `ecd8f04d`) | 0.9967 (0.9938 to 0.9997) | 0.9971 (0.9956 to 0.9987) | 0.9984 (0.9959 to 1.0008) | slower: rejected |

- The first runs of `capture_stage` on bench and ho40 did not count (3 of 10 pairs each; 1.0070 and
  0.9962 over all pairs).
- All three keep the bench at 2753196, also with `-align-all-functions=6`, and passed `cargo fmt`,
  the unit tests and `tests/nayeem.py`. Two passed clippy; `cold_path` needs Rust 1.95, newer than
  the `rust-version` 1.93 of the crate, so clippy passes it only with `-A
  clippy::incompatible_msrv`. The state offset adds unsafe code with a written invariant.
- `capture_stage` had point estimates of +0.24 to +0.27 % in all three sets, significant only on
  bench; the state offset gained 0.4 % on the endgames but nothing on the other two sets. Neither
  reached the threshold, so neither went on to the layouts and sessions of the confirmation. They
  stay on their branches.

### Against Stockfish 081a29c1, again

Two sessions as planned, `rs9` against `sf9-vnni`, 10 pairs per set with one thread and 8 with four
and eight threads; session 2 began 30 minutes after session 1 ended. Below, pooled over the sets
that count; each set that did not count got one repeat (tag `-r2`). The last two repeats of session
2 ran after a restart of the computer.

| Threads | bench (bench12 with 4 and 8) | ho40 | 40 endgames | glate43 |
| --- | --- | --- | --- | --- |
| 1 | 0.9803 (0.9779 to 0.9827; 20) | 1.0018 (0.9992 to 1.0044; 20) | 0.9603 (0.9577 to 0.9629; 20) | 0.9686 (0.9667 to 0.9705; 20) |
| 4 | 0.9668 (0.9500 to 0.9839; 8, session 2) | 0.9915 (0.9788 to 1.0043; 16) | | |
| 8, siblings | 0.9689 (0.9666 to 0.9713; 8, session 1) | 0.9909 (0.9897 to 0.9920; 16) | | |
| 8, whole cores | 0.9638 (0.9585 to 0.9691; 16) | did not count (0.9736 to 0.9829 over all pairs) | | |

- Per session, one thread: bench 0.9798 and 0.9809, ho40 1.0001 and 1.0034, endgames 0.9585
  and 0.9621, glate43 0.9680 and 0.9693. The one-thread sets of session 1 count only in their
  repeat: the first attempt at 11:00 did not count in any set.
- With several threads, which sets counted depended on the session. With four threads bench12
  counted only in session 2, and ho40 only in the repeats of both sessions; with eight on siblings
  bench12 did not count in session 2, also not in its repeat. ho40 on whole cores did not count in
  any of four attempts. Of the 77 runs with several threads that were outside the limits, 60 used
  more processor time than the upper limits of 3.65 and 7.6 allow (up to 3.72 and 7.72; the tenth
  round noted that 3.65 excluded runs of up to 3.71, and kept the rule), and 17, all with eight
  threads in session 2, less than the lower limit (down to 5.50). The 40 one-thread runs that failed
  were all in the first attempt at 11:00 and got too little.
- None of the sets with several threads was quiet by the eleventh round's rule: the virtual
  machine used 1.1 to 2.9 processors on average during them.
- Against the tenth round: 0.983, 0.997 and 0.960 with one thread on bench, ho40 and the
  endgames.

### Result

No change. The Rust code of 11.1.0 is the code measured in the tenth to twelfth rounds. With one
thread it is 2.0 % slower than Stockfish on the bench positions, at parity on the held-out
positions, 4.0 % slower on the endgames and 3.1 % on positions of real games; with eight threads
3.1 % (siblings) to 3.6 % (whole cores) slower on bench12 and 0.9 % on ho40 (siblings). The goal
of #19, 1 % faster than Stockfish, needs 3.0 % on the bench positions, 0.8 % on the held-out
positions, 5.2 % on the endgames and 4.3 % on positions of real games with one thread, and 1.9 to
4.8 % with eight threads.

## Thirteenth round: the endgames, and two updates of Stockfish

28 and 29 December 2026. The question of the round was why the Rust engine is 2 points further
behind Stockfish on endgames than on the bench positions (round 12: 0.960 against 0.980 with one
thread). The plan with its rules was written and hashed before the first timed run
(`dist/perf-round13-20261228/notes/PLAN13.txt`). An addendum was written and hashed on 29 December,
also before its runs (`PLAN13-addendum.txt`), after Stockfish moved during the round, and a second
one before the information run with #97 (`PLAN13-addendum2.txt`). Three agents
profiled and read the code, and two more ported Stockfish commits. The paired runs that decide were
made only by the lead. All CPU-heavy work, also the agents' profiles and builds, went one job at a
time through a shared lock with a fair queue. One agent once stopped the lead's waiting driver by
mistake; no data was lost.

The computer was busy almost all the time. The owner's WSL virtual machine used up to 6 logical
processors (0.6 to 3 on average during the sets), and other programs' engines and tests ran. Free
memory fell as low as 1.1 GB. Claude Code's memory guard stopped the driver several times; the two
sets it cut off were set aside and measured again. From 28 December the driver also checked, before
each chunk and besides the gate on the virtual machine, that enough memory was free and the whole
processor load was low (finally 4.5 GB and 30 %; the first limits were stricter), so that a refusal
did not hold the lock. About half of the sets met the per-pair load rule until the morning of 29 December,
and from 08:24 to 11:30 that day the pre-check refused every chunk. The baseline against Stockfish
and the eight-thread confirmation of the candidates ran from 11:30 to 14:10, when the computer was
quieter.

### Where the extra endgame gap comes from

**Hypothesis H13, rejected.** In endgames the king moves more often, so the accumulator is refreshed
from its cache more often. If the Rust refresh cost more than Stockfish's, the gap would grow with
the share of refreshes. A round-12 profile seemed to show this: 87 ms for Rust's `refresh` against
23 ms for Stockfish's `update_accumulator_refresh_cache` per end40 run.

- The two figures are not the same work. Rust's `refresh` does not include `bring_to`,
  `active_threats`, the prefetch, `changed_squares` and the rows added in the shared `avx2::apply`.
  Stockfish's 23 ms are only the own lines of a function whose compiled body holds the whole
  refresh: 398 ms per run.
- All 23 counters of the accumulator are identical in both engines (instrumented builds,
  deterministic). Refreshes per 1,000 nodes: ho40 12.9, bench12 95.6, glate43 155.8, end40 219.2. In
  end40 a refresh adds only 7.6 rows but happens 0.65 times per evaluation.
- The shares of the run were timed with rdtsc at the same places in both engines. With round 12's
  time ratios, Rust's refresh costs 1.057, 1.029 and 1.086 times Stockfish's per call on end40,
  bench12 and glate43. That is +0.65 ± 0.16, +0.13 ± 0.16 and
  +0.67 ± 0.23 points of Rust's run. Rust's incremental updates are faster: −0.59, −0.83 and
  −1.29 points. All accumulator work together is at parity: +0.05, −0.70 and −0.61 points.
- A candidate that keeps the list length in a register while listing rows (`exp/r13a-rows`,
  `5b76cdf4`) did not lower the stamped refresh time: 12.03 ± 0.10 % of the end40 run with the
  candidate against 11.94 ± 0.05 % without. Rejected.

**The rest of the network.** The layers after the accumulator cost the same per call in both
engines, 0.975 to 1.029 times, with the sign changing between two sessions. The ratio does not
depend on the number of nonzero inputs, which is the same in endgames as in the bench positions.
The walk to the last usable accumulator is equivalent, and Rust's layout is better: one cache line
per step against two. Most of the remaining "glue" is booking, because the two compilers put the
update control in different functions.

**The search code.** All 30 counters of the search are identical in both engines. Outside the
network, Rust's excess per node is about constant: +45, +34 and +32 ns per node (± 15 to 17 ns) on
bench12, end40 and glate43. Stockfish's node gets cheaper in endgames, at 0.70 times a bench12 node
on end40, because there are fewer evaluations (337 against 461 per 1,000 nodes) and cheaper
updates. The same
nanoseconds are then a larger share of a cheaper node. Inferred from round 12's timed gaps, this
base effect accounts for about 0.8 to 1.2 of the 2 points. About 1 point is not explained by any
component found; no single function holds it. The only part of the search that grows,
`compute_threats` (+0.2 to 0.4 points), was rejected in round 9.

**The method.**
- The Rust engine paid page faults inside the timed searches that Stockfish does not pay. It
  allocated the hash table without writing it: 5,925 faults in one end40 run against 288. The C++
  engine clears the table when it is resized. A second source: every `go` copied the 152 KB root
  position into new memory, 37 faults per search.
- Two gaps in the method stay. Code layout moves bench by about ±0.5 to 1 %. Only Stockfish has
  profile-guided optimization, which could explain up to 0.8 of the extra endgame points (inferred
  from one disturbed measurement of round 12); it is a legitimate part of the gap.
- A new set of 40 held-out endgames from real games (13.1 men on average) gave the same ratio as
  end40 (0.963 and 0.964) in one loaded diagnostic that would not count by the load rule (8 pairs,
  intervals of about ±2 %). This suggests that the gap is general to endgames.

### Two updates of Stockfish

Stockfish `bdd7e18e` came in first: #93 (C++) with #94 (Rust ports), merged on 29 December as
`a6cd7208`. Of its seven commits, `3c56285f` is the one meant to change the speed (the others were
not timed): one function for all accumulator
updates, with the weights stored with an offset of 128. It made official Stockfish faster on this
processor too: `bdd7e18e` against `288d1d9f`, which differ only by `3c56285f` and an exit on an
invalid `NumaPolicy` value, one thread. On 28 December only end40 counted; bench, ho40 and glate43
counted in their repeat at 12:32 to 12:36 on 29 December.

The Rust port of `3c56285f` against the Rust engine before it, one thread:

| Session | bench | ho40 | glate43 | end40 |
| --- | --- | --- | --- | --- |
| 1 (28 December, 14:00 to 14:43) | 1.0362 (1.0202 to 1.0526; 7) | 1.0360 (1.0316 to 1.0405; 7) | 1.0303 (1.0139 to 1.0470; 8) | did not count |
| 2 (29 December, 01:36 to 01:42) | did not count | 1.0339 (1.0281 to 1.0397; 9) | 1.0206 (1.0127 to 1.0285; 7) | did not count |

With eight threads (29 December 08:09 to 08:13): bench 1.0189 (1.0120 to 1.0257; 7 of 8 pairs
count), ho40 1.0233 (1.0170 to 1.0296; 8). No set is slower; the sets that did not count had point
estimates above 1 over all pairs. The port was merged as upstream made it, by the one-thread part
of the plan's rule:
#94 into the branch of #93 after session 1, and #93 into `master` at 01:57 on 29 December. The
eight-thread sets ran only after that, and the repeats that the plan asks for were not run for bench
and end40 of session 2. In figures of one session, the number of pairs that count is given only
where it is less than all (10 with one thread, 8 with several).

The same change upstream and in the port, one thread, pooled over the pairs that count:

| Set | Stockfish `3c56285f` | Rust port |
| --- | --- | --- |
| bench | 1.0398 (1.0301 to 1.0495; 10) | 1.0362 (1.0202 to 1.0526; 7) |
| ho40 | 1.0599 (1.0500 to 1.0698; 9) | 1.0348 (1.0314 to 1.0382; 16) |
| glate43 | 1.0325 (1.0226 to 1.0424; 10) | 1.0258 (1.0170 to 1.0346; 15) |
| 40 endgames | 1.0161 (1.0105 to 1.0218; 10) | did not count in three attempts |

On ho40 the change gained Stockfish about 2.4 % more than it gained the Rust engine (1.0599 /
1.0348); on bench and glate43 the difference lies within the intervals. Each Stockfish set counted
in one session only. The stage's eight-thread sets could not run: the pre-check and the gate on the
virtual machine refused them on 28 December and from 14:16 to 15:02 on 29 December, when the
attempts stopped. By the nodes per second of processor time instead of wall-clock time, the ho40
difference is smaller: 1.035 (1.025 to 1.046) against 1.027 (1.019 to 1.036). Why the port gains
less was not examined in this round.

On 28 December Stockfish moved on to `2d917461`, with two commits meant to make it faster and a
fallback for NUMA: `d0c57b66` puts the weights of a threat or pawn pair for both sides next to each
other, and `ad93a86e` avoids work when making and searching moves. They came in through #95 and #96.

Together they made official Stockfish faster on this processor (2d917461 against bdd7e18e, one
thread, 29 December 06:48 to 06:53, every set counts), and the Rust ports made the Rust engine
faster by almost the same amounts (#96 head against `master` `a6cd7208`, one thread):

| Set | Stockfish | Rust, session 1 (05:51 to 06:27) | Rust, session 2 (07:44 to 07:49) | Rust, both sessions |
| --- | --- | --- | --- | --- |
| bench | 1.0290 (1.0214 to 1.0367) | 1.0276 (1.0123 to 1.0431; 9) | 1.0223 (1.0119 to 1.0329) | 1.0248 (1.0166 to 1.0331; 19) |
| ho40 | 1.0348 (1.0239 to 1.0457) | 1.0315 (1.0236 to 1.0395) | 1.0411 (1.0329 to 1.0495) | 1.0363 (1.0306 to 1.0420; 20) |
| glate43 | 1.0175 (1.0105 to 1.0246) | 1.0163 (1.0109 to 1.0217) | 1.0119 (1.0044 to 1.0193) | 1.0141 (1.0098 to 1.0184; 20) |
| 40 endgames | 1.0126 (1.0057 to 1.0197) | 1.0116 (1.0052 to 1.0180) | 1.0065 (1.0014 to 1.0116) | 1.0090 (1.0051 to 1.0129; 20) |

So the ports gain about as much as upstream does, and the distance between the engines stays. With
eight threads (08:19 to 08:24) the ratios were 1.025 (1.019 to 1.030) and 1.035 (1.029 to 1.041)
on bench and ho40 over all pairs, but neither set counted (2 of 8 pairs each), and they were not
repeated. By the rule of the addendum (no one-thread set and no counting eight-thread set slower in
the pooled sessions), the ports were merged: #96 into the branch of #95 (`8a65b57a`), and #95 into
`master` (`a2735f0f`). CI passed on both pull requests (one of ten jobs skipped) and on `master`.
That completed #89.

### Candidates

Two candidates remove most of the page faults found by the method review: an estimated 430 remain
in the timed part of an end40 run, against 5,925 before and 288 in Stockfish. Both keep the bench
at 2753196, also with `-align-all-functions=6`, and pass fmt, clippy, the unit tests,
`tests/nayeem.py` and the bench with AVX2, SSSE3 and scalar code.

- `exp/r13c-ttclear` (`1c02d6f9`): the hash table is cleared when it is allocated or resized, as
  `TranspositionTable::resize` does in C++. The same zeros are written, at the time the C++ engine
  writes them: `setoption name Hash value 1024` takes about as long as in C++ (median of 4: 445
  against 490 ms with one thread, 225 against 225 ms with four).
- `exp/r13c-rootcopy` (`c5e4f17f`): the thread pool owns the root position, allocated once, and
  each search assigns it with `clone_from` after all threads have stopped.

Screening and confirmation against the Rust engine of 11.1.0, one thread, 10 pairs per set and
session. The first confirmation session of ttclear did not count in any set (3 to 5 of 10 pairs);
its repeat counted. Pooled over the pairs that count:

| Candidate | bench | ho40 | 40 endgames | glate43 | Mean of the sets | All pairs |
| --- | --- | --- | --- | --- | --- | --- |
| ttclear | 1.0031 (0.9976 to 1.0086; 19) | 1.0039 (0.9983 to 1.0096; 19) | 1.0044 (1.0000 to 1.0089; 20) | 1.0028 (0.9972 to 1.0086; 10) | 1.0036 | 1.0037 (1.0012 to 1.0062; 68) |
| rootcopy | 1.0026 (0.9981 to 1.0071; 18) | 1.0039 (0.9967 to 1.0112; 19) | 1.0021 (0.9985 to 1.0057; 20) | 1.0039 (0.9968 to 1.0110; 10) | 1.0031 | 1.0030 (1.0004 to 1.0056; 67) |

By the plan, a candidate is accepted if the pooled mean is at least 1.003 and no set is
significantly slower. Both pass: ttclear clearly, rootcopy by a hair. Of the single sets only
ttclear's endgames have an interval above 1, barely; otherwise only the intervals over all pairs lie
above 1. The method review estimated rootcopy at 0.1 to 0.2 %, less than measured.

These gains are within what the code layout alone can give. The method review's estimate that a
candidate without effect passes only 1 to 1.5 % of the time assumed a confirmation in three code
layouts, but this round confirmed each candidate in one build. Under the same assumptions such a
candidate passes both stages about 12 to 18 % of the time, and the intervals do not include the
variance of the layout. What stands independently of the speed figures is the mechanism: the faults
are counted, and most of them are no longer paid inside the timed searches.

The eight-thread part of the confirmation could run only on 29 December from 12:15 to 12:27, after
the merge; merging before it departed from the plan. Every set counts and none is slower, so the
rule of the plan holds with eight threads too; a gain with eight threads is not shown:

| Candidate | bench12, eight threads | ho40, eight threads |
| --- | --- | --- |
| ttclear | 1.0026 (0.9956 to 1.0096; 8) | 1.0013 (0.9981 to 1.0044; 8) |
| rootcopy | 0.9991 (0.9907 to 1.0076; 8) | 1.0000 (0.9978 to 1.0021; 8) |

Both are in #97, merged into `master` as `63c6e410`, with all eight CI jobs passing. An independent
review found no blockers. Its one should-fix
item was that on Linux and macOS the allocator of `memory.rs` already writes the zeros, so the clear
wrote the table twice there; `be71da96` clears only on Windows, where the measured code is
unchanged. The gain of ttclear is parity with the reference rather than a faster search: the
same zeros are written, at the time the C++ engine writes them, and the timed searches no longer
pay the faults that the C++ engine never pays there.

### Against Stockfish

The round's baseline is the Rust engine after the sync and before #97 (`r14-final`, the head of
#96, whose Rust code is that of `master` `a2735f0f`) against official Stockfish `2d917461`
(`sf14-vnni`, GCC 16.2 with PGO). There were two sessions, as planned: 29 December 11:32 to 12:09,
and 12:40 to 14:10. Pooled over the sets that count:

| Threads | bench (bench12 with 4 and 8) | ho40 | 40 endgames | glate43 |
| --- | --- | --- | --- | --- |
| 1 | 0.9677 (0.9591 to 0.9763; 18) | 0.9849 (0.9806 to 0.9893; 20) | 0.9524 (0.9455 to 0.9593; 20) | 0.9585 (0.9525 to 0.9644; 20) |
| 4 | 0.9630 (0.9576 to 0.9685; 16) | 0.9791 (0.9750 to 0.9832; 16) | | |
| 8, siblings | did not count (0.9635 and 0.9512 over all pairs) | 0.9628 (0.9593 to 0.9664; 15) | | |
| 8, whole cores | did not count (0.9413 and 0.9431 over all pairs) | 0.9616 (0.9592 to 0.9641; 15) | | |

- Per session, one thread: bench 0.9666 (8 pairs) and 0.9685, ho40 0.9831 and 0.9868, endgames
  0.9538 and 0.9509, glate43 0.9609 and 0.9561. Four threads: bench12 0.9628 and 0.9633, ho40
  0.9771 and 0.9810. Eight threads, ho40: 0.9640 (7) and 0.9618 on siblings, 0.9616 (7) and 0.9617
  on whole cores. With bench12 and eight threads, every pair of both sessions had a round that used
  less than the 6.7 processors required (down to 5.7); the repeats that the plan asks for were not
  run.
- The control of round 12, the Rust engine of 11.1.0 (`rs9`) against Stockfish `081a29c1`
  (`sf9-vnni`), one thread, ran three times. At 06:56 to 07:00, with the measurement of Stockfish
  `2d917461` above: bench 0.9787 (0.9703 to 0.9872) and endgames 0.9519 (0.9458 to 0.9580). In the
  two sessions: bench 0.9719 (9) and 0.9800, endgames 0.9582 (9) and 0.9553, pooled bench 0.9762
  (0.9694 to 0.9830; 19) and endgames 0.9566 (0.9524 to 0.9609; 19). Round 12 measured 0.9803 and
  0.9603.

After the sync the ratios are lower than the control of the same sessions, by 0.9 % on bench and
0.4 % on the endgames. Both differences lie within their intervals (bench 0.991, 0.981 to 1.002;
endgames 0.996, 0.987 to 1.004), and the engines compared are different builds, whose layout alone
can move bench by 0.5 to 1 %. The comparisons of upstream and port above predict 0.9762 × 1.0362 /
1.0398 × 1.0248 / 1.0290 = 0.969 on bench, with an uncertainty of about ±0.02; 0.968 was measured.
The other sets had no control this round. Against round 12 they are lower too: ho40 1.0018 →
0.9849 with one thread, 0.9915 → 0.9791 with four and 0.9909 → 0.9628 with eight on siblings, and
glate43 0.9686 → 0.9585. On ho40 with one thread, the weaker gain of the port of `3c56285f` (about
2.4 %) is about the size of the drop (1.7 %). Part of the drops can be the computer: it measured the
control 0.4 % lower than round 12 did.

For information only, one session at 12:58 to 13:03, as the second addendum fixed before the run:
`master` `63c6e410` with #97 (`r14-perf2`, built from `be71da96`, the same tree) against the same
Stockfish, one thread: bench 0.9739 (0.9673 to 0.9805; 10), ho40 0.9881 (0.9785 to 0.9977; 9),
endgames 0.9590 (0.9534 to 0.9647; 10), glate43 0.9649 (0.9586 to 0.9713; 10). That is 0.3 to
0.7 % above the baseline, within the intervals of the differences; the control moved by 0.8 %
between the two sessions of the baseline. This run does not measure the candidates.

### Result

- **Kept:** the ports of Stockfish `bdd7e18e` (#94) and `2d917461` (#96), each with its C++ update
  (#93, #95), and the two page-fault changes (#97). The bench stays at 2753196, and the search is
  unchanged.
- **Rejected:** H13 and the row-listing candidate `exp/r13a-rows`. The accumulator, the rest of the
  network and the walk to the last usable accumulator are at parity. The extra endgame gap is
  consistent with a base effect of a constant excess per node outside the network (inferred, about
  0.8 to 1.2 of the 2 points). About 1 point is not explained by any component found; Stockfish's
  PGO (inferred, up to 0.8 points) may account for part of it.
- **Before and after, against Stockfish, one thread:** with the code of 11.1.0 against `081a29c1`
  in this round's sessions, bench 0.976 and endgames 0.957 (round 12: bench 0.980, ho40 1.002,
  endgames 0.960, glate43 0.969). After the sync, against `2d917461`: 0.968, 0.985, 0.952 and 0.958.
  With #97, for information: 0.974, 0.988, 0.959 and 0.965.
- **The ports follow Stockfish but do not close the gap.** `3c56285f` gained official Stockfish
  more on ho40 than its port gained the Rust engine (by wall-clock time; Stockfish measured in one
  session). The commits of `2d917461` together gained both engines about alike.
- **The goal of #19, 1 % faster than Stockfish, is not reached.** From the baseline it needs 4.4 %
  on bench, 2.5 % on ho40, 6.0 % on the endgames and 5.4 % on glate43 with one thread; 4.9 % on
  bench12 and 3.2 % on ho40 with four; and 4.9 % (siblings) and 5.0 % (whole cores) on ho40 with
  eight. From the information run with #97: 3.7, 2.2, 5.3 and 4.7 % with one thread.

## Fourteenth round: the port of `3c56285f`, #97 in three layouts, and a new baseline

29 and 30 December 2026, with the code of `master` `87cd77e9` (since #100 the development version
11.2.0-dev) against official Stockfish `2d917461`, which was still the newest Stockfish commit. The
plan with its reading rules was written and hashed before the first timed run
(`dist/perf-round14-20261229/notes/PLAN14.txt`); one addendum, also hashed before its run, added the
candidate of agent B. Two agents read code, counted and profiled: A the port of `3c56285f`, B the
endgames, the cost per node outside the network and the threads. The paired runs that decide were
made only by the lead, one chunk at a time under the shared lock. Their list was shuffled with a
fixed seed, but the driver ran the first chunk that fitted the time left in its call and passed the
pre-check, so some chunks ran out of the drawn order: the layout check of the Rust gain, for
example, ran before the comparisons of #97.

The engines were built as before. Stockfish: `make profile-build ARCH=x86-64-avxvnni COMP=mingw`
with GCC 16.2.0 (MSYS2), so with profile-guided optimization. Rust: the stable toolchain with
`RUSTFLAGS="-C target-cpu=x86-64-v3 -C target-feature=+avxvnni"` and the release profile of
`rust/Cargo.toml`, without PGO. Both use the AVX-VNNI code of the network.

From 19:45 to 21:01 on 29 December the pre-check refused every chunk: the owner's WSL virtual
machine used 1.0 to 2.8 logical processors on average, with peaks up to 8.9, and free memory fell to
2.3 GB. From 21:03 to 00:31 the chunks ran, with pauses; from 23:31 to 23:52 the pre-check refused
again, with free memory as low as 1.7 GB. During the chunks with one thread the virtual machine used
0.4 to 1.15 logical processors (median of each chunk's monitor record), during those with four and
eight threads 1.1 to 4.6, with peaks up to 5.8. The list of chunks was first written with Windows
line ends, which the driver read as an unmet condition, so from 19:35 to 19:44 it ran nothing; the
line ends were corrected without changing the order.

### Why the port of `3c56285f` gains less

In round 13, `3c56285f` had made Stockfish 6.0 % faster on ho40, measured in one loaded session, and
its port had made the Rust engine 3.5 % faster, pooled over two sessions. This round measured both
again with the same engines in two sessions (29 December 22:45 to 23:06 and 30 December 00:02 to
00:31): Stockfish `bdd7e18e` against `288d1d9f`, and the Rust engine at `993ced9f` against
`52515b1b`. D is the ratio of the two gains, Rust's over Stockfish's, with its interval from those
of the two gains. Pooled over the sets that count:

| Threads, set | Stockfish `3c56285f` | Rust port | D |
| --- | --- | --- | --- |
| 1, bench | 1.0426 (1.0387 to 1.0465) | 1.0343 (1.0300 to 1.0387) | 0.992 (0.987 to 0.998) |
| 1, ho40 | 1.0520 (1.0472 to 1.0569) | 1.0433 (1.0370 to 1.0496) | 0.992 (0.984 to 0.999) |
| 1, glate43 | 1.0336 (1.0297 to 1.0376) | 1.0240 (1.0221 to 1.0259) | 0.991 (0.986 to 0.995) |
| 1, 40 endgames | 1.0206 (1.0181 to 1.0231) | 1.0176 (1.0154 to 1.0198) | 0.997 (0.994 to 1.000) |
| 8, ho40 | 1.0450 (1.0423 to 1.0476) | 1.0237 (1.0222 to 1.0251) | 0.980 (0.977 to 0.982) |
| 8, bench12 | did not count in four attempts | 1.0219 (1.0191 to 1.0247) | |

Every one-thread set has 20 pairs, every eight-thread set 16. Rust's glate43 counted in its repeat
of session 2. The plan allowed one repeat of a set that did not count only in its first phase; the
lead extended that rule to this phase at 00:24 on 30 December, after the results of both sessions
were known. Without the repeat, glate43 gives D 0.991 (0.986 to 0.996), the same reading. With
bench12 and eight threads, Stockfish's runs used fewer than the 6.7 processors the rule requires in
at least half of the pairs of both sessions and both repeats.

By the plan's reading the port gains less on bench, ho40 and glate43 with one thread and on ho40
with eight; on the endgames the interval reaches 1. With one thread the difference is much smaller
than in round 13: 0.8 instead of 2.4 % on ho40. By processor time the difference there is also 0.8 %
(1.031 against 1.023). With eight threads it is 2 %. Built with `-align-all-functions=6`, the port
gained 4.6 % on ho40 and 3.8 % on bench in one session (22:01 to 22:04), about as much as the better
of the default layout's two sessions (4.1 and 4.6 % on ho40, 3.7 and 3.2 % on bench), with
overlapping intervals: no effect of the layout is shown.

Agent A compared the work, the machine code and the time at the same places:
- **Equal work** (measured). In eight instrumented builds, Rust and Stockfish each before the
  commit, after it and at `2d917461` (and one with a timer in the kernel), every count is identical
  between the engines: calls of each update path, rows per call, kernel calls. On ho40 there are
  1,439 kernel calls per 1,000 nodes, with 11.9 rows each.
- **Equivalent machine code after the port** (measured). Per pair of rows both kernels have 8
  `vmovdqa`, 8 `vpunpck`, 8 `vpmaddubsw`, 8 `vpaddw` and 4 prefetches, 43 instructions in all
  against 42 in Stockfish, in tiles of 8 registers without spills. Only the position of the
  prefetches differs, and Rust has a separate path for an empty list.
- **Stockfish probably had more to gain** (machine code measured, cost inferred). Before the commit,
  Stockfish loaded the 16-bit index of every threat row in each of its 8 tiles and turned it into an
  address again, and it had four copies of the function that combines rows: 27.5 KB of accumulator
  code against 18.2 KB in Rust, which already listed addresses once and had one kernel. The commit
  cut Stockfish's accumulator code by 49 %, the port cut Rust's by 6 %.
- **Shares of the run** (measured on ho40, 7 runs per engine in two sessions, timers at the same
  places). All accumulator work took 41.3 % of Stockfish's run before the commit and 38.5 % after
  it, against 39.4 and 38.3 % of Rust's. If only that work had changed, the commit would gain
  Stockfish 4.8 % and the port Rust 1.8 % (inferred, within each engine). At `2d917461` the
  accumulator work is at parity within about ±0.7 points of the run.

So agent A found nothing in the port that is less efficient than upstream, and built no candidate.
On ho40 the shares predict a larger difference than the paired runs found with one thread (D about
0.972 against 0.992 measured): the Rust engine gained about 2.5 points more than its accumulator
time explains, Stockfish about 0.4. On the other sets the predictions (0.985 ± 0.017 on bench,
0.986 ± 0.012 on glate43, 1.000 ± 0.011 on the endgames) agree with the measured D within their
errors. Where that part of Rust's gain comes from, and why the difference is 2 % with eight threads,
is not known. The agent's timed runs had heavy load, so only shares were used.

### Endgames, the rest of the node and threads

Agent B counted and profiled the current pins, `master` `87cd77e9` against Stockfish `2d917461`. All
its runs had heavy load, so it used shares of the run and paired differences, never totals.
- **Equal work** (measured). All 43 counters are identical in both engines on bench, bench12, end40,
  ho40 and glate43, also those of the paths added by `ad93a86e`. Per 1,000 nodes on bench, end40 and
  ho40: check information computed 423, 467 and 417 times; key after the hash move derived 6.4, 12.1
  and 4.7 times; an accumulator still on the stack reused 1.85, 1.66 and 2.45 times.
- **The excess per node** (inferred: shares of 12 pairs of profiles times the timed gap of round 13,
  before #97, with an assumed 0.3 % for #97). Outside the network: +29.8 ± 3.6 ns per node on end40,
  +14.7 ± 3.1 on ho40; inside it +5.2 ± 3.6 and +0.8 ± 3.1. So 85 to 95 % of the gap lies outside
  the network, spread over the move picker (+7.1 and +2.8 ns), history and correction (+4.9 and
  +5.8), move generation (+4.8 and +1.9), `compute_threats` (+3.6 and +3.1), `do_move`,
  `gives_check` (+2.8 and +3.6) and smaller parts; the transposition table is cheaper in Rust (−4.4
  and −3.4). Part of the history excess may be booking: Stockfish inlines two functions that Rust
  keeps apart. The endgame excess of the picker sits at the entry of `MovePicker::next`, the frame
  whose change was rejected before.
- **A cost on Stockfish's side** (measured). Since `3c56285f`, the hot network functions of
  Stockfish have stack frames of 4.6 to 5.9 KB and call `___chkstk_ms` on Windows: 0.65 % of
  Stockfish's samples on end40 and 0.22 % on ho40. The Rust engine has no such probes (removed in
  the second round). This favours the Rust engine and does not explain the smaller gain of the port.
- **Threads.** The cost per `go` is not larger in Rust: Rust minus Stockfish −0.30 ± 0.76 ms per
  position with one thread, −0.22 ± 0.32 with four, −0.39 ± 0.38 with eight (measured, 2,000 nodes
  per position). With eight threads all helpers are equally busy in both engines. From one to eight
  threads, Rust's time per node outside the system grows 2.1 ± 1.3 to 2.6 ± 1.8 % more than
  Stockfish's (inferred, assuming the network's time per node stays the same), spread over move
  generation, the picker, `do_move`, the history and the legality test; a review of the code found
  no write, lock or reference count per node that only Rust has. This fits the lower ratio with
  eight threads but does not locate it.

**Candidate X1** (`exp/r14b-gc`, `c26fa9fc`): `gives_check` tests the usual case first, as Stockfish
does since `ad93a86e`: a normal move of a piece that blocks no line to the enemy king can only give
a direct check; everything else goes to the special case in the old order. It gives the same result
for every move (new unit test) and passed `cargo fmt`, clippy, the unit tests, `tests/nayeem.py` and
the bench signature with three instruction sets; no differential or perft run is recorded. Screened
against `master`, one thread (29 December 21:44 to 21:49): bench 0.9940, ho40 1.0023 (9 pairs),
glate43 0.9946, endgames 1.0014; pooled 0.9980 (0.9950 to 1.0009; 39 pairs). Rejected: the plan
requires 1.003.

### #97 in three code layouts

#97 had been confirmed in one build only. This round compared `master` `87cd77e9` with #97 against
`master` `a2735f0f` before it, both built in the default layout and with the two alignment settings
of round 10 (`-align-all-functions=6`, and with it `-align-all-nofallthru-blocks=5`), on 29 December
from 22:05 to 22:44:

| Layout | One thread, four sets pooled | bench12, eight threads | ho40, eight threads |
| --- | --- | --- | --- |
| default | 1.0062 (1.0041 to 1.0084; 39) | 1.0058 (0.9972 to 1.0145) | 1.0039 (0.9999 to 1.0078) |
| f6 | 1.0098 (1.0076 to 1.0120; 37) | 1.0068 (0.9998 to 1.0139) | 1.0033 (1.0008 to 1.0059) |
| f6b5 | 1.0029 (0.9999 to 1.0059; 39) | 1.0029 (0.9952 to 1.0107) | 1.0011 (0.9970 to 1.0053) |

The mean of the three layouts with one thread is 1.0063, and every layout is at least 1.000, so by
the plan #97 is a gain confirmed across layouts, of 0.3 to 1.0 % with one thread. With eight threads
no set is slower; most intervals include 1.

### Against Stockfish

The baseline of this round, `master` `87cd77e9` (`m14`) against Stockfish `2d917461` (`sf14-vnni`),
two sessions: 29 December 21:03 to 21:59 and 23:07 to 23:58. Pooled over the sets that count:

| Threads | bench (bench12 with 4 and 8) | ho40 | 40 endgames | glate43 |
| --- | --- | --- | --- | --- |
| 1 | 0.9730 (0.9695 to 0.9766; 20) | 0.9854 (0.9831 to 0.9876; 20) | 0.9556 (0.9522 to 0.9590; 20) | 0.9613 (0.9584 to 0.9642; 20) |
| 4 | 0.9724 (0.9638 to 0.9810; 8, session 1) | 0.9793 (0.9759 to 0.9827; 16) | | |
| 8, siblings | did not count (four attempts) | 0.9678 (0.9655 to 0.9701; 16) | | |
| 8, whole cores | did not count (four attempts) | 0.9628 (0.9610 to 0.9647; 15) | | |

- Per session, one thread: bench 0.9775 and 0.9686, ho40 0.9869 and 0.9838, endgames 0.9607 and
  0.9505, glate43 0.9636 and 0.9589. Four threads: bench12 0.9724 and did not count (4 of 8 pairs:
  some Rust runs used more than the upper limit of 3.65 processors; in the repeat some runs used
  fewer than 2.9), ho40 0.9771 and 0.9815. Eight threads, ho40: 0.9705 and 0.9651 on siblings,
  0.9624 and 0.9634 (7) on whole cores. With bench12 and eight threads, no session and no repeat
  counted (0 to 2 of 8 pairs): the runs used fewer than 6.7 processors.
- The control, 11.1.0 (`rs9`) against Stockfish `081a29c1` (`sf9-vnni`) with one thread, in both
  sessions: bench 0.9845 and 0.9811, endgames 0.9576 and 0.9594; pooled 0.9828 (0.9801 to 0.9855)
  and 0.9585 (0.9550 to 0.9620). Round 12 measured 0.9803 and 0.9603, round 13 0.9762 and 0.9566.
- Against round 13's baseline before #97 (other sessions): one thread 0.9677 → 0.9730, 0.9849 →
  0.9854, 0.9524 → 0.9556, 0.9585 → 0.9613; four threads 0.9630 → 0.9724 and 0.9791 → 0.9793; eight
  threads on ho40 0.9628 → 0.9678 and 0.9616 → 0.9628. That fits #97's gain in the layout table, but
  round 13's control was also lower than this round's, by 0.7 % on bench and 0.2 % on the endgames.

### Result

- **Kept:** no speed change in this round. #97 is now confirmed in three code layouts. The version
  of `master` is 11.2.0-dev (#99, #100); the search is unchanged.
- **Rejected:** candidate X1 (`gives_check` in Stockfish's order), 0.9980.
- **Explained in part:** the port of `3c56285f` probably gains less in part because Stockfish's code
  before the commit did more work per row than the Rust code (inferred); the port's machine code and
  work equal Stockfish's. With one thread the timed difference is 0.8 % on ho40, smaller than in
  round 13 and than the shares predict there; with eight threads it is 2 %, not explained.
- **Before and after, against Stockfish `2d917461`:** nothing was merged for speed, so before and
  after are the baseline above: one thread 0.973, 0.985, 0.956 and 0.961 (bench, ho40, endgames,
  glate43); four threads 0.972 (one session) and 0.979; eight threads on ho40 0.968 (siblings) and
  0.963 (whole cores).
- **The goal of #19, 1 % faster than Stockfish, is not reached.** It needs 3.8 % on bench, 2.5 % on
  ho40, 5.7 % on the endgames and 5.1 % on glate43 with one thread; 3.9 % on bench12 (one session)
  and 3.1 % on ho40 with four; 4.4 % (siblings) and 4.9 % (whole cores) on ho40 with eight.

## Fifteenth round: hyperthreads, the load rule and held-out positions

30 December 2026, after the release of 11.2.0 (#102), with the code of `master` `76fc5f8b` (the
development version 11.3.0-dev, the code of 11.2.0) against official Stockfish `2d917461`. Stockfish
had nine newer commits of 29 December, all marked "No functional change"; they were not ported, so
the matching Stockfish stayed `2d917461`. The plan and four addenda were written and hashed before
the timed runs they govern (`dist/perf-round15-20261230/notes/`). Agent C reviewed the plan before
the first run, agents A and B read code, profiled and measured diagnostics, and only the lead's
paired runs decide.

### What changed in the method

Agent C's review changed the method before any timed run:

- **The load rule with several threads.** Up to round 14, a run with four threads counted only with
  2.9 to 3.65 processors busy per second, and with eight only with 6.7 to 7.6. But on bench12 with
  eight threads Stockfish's median was 6.42 against the Rust engine's 7.10 (round 14, all runs):
  Stockfish's helpers wait more on these short searches. So mostly Stockfish's busier, faster runs
  passed, and the sets did not count. Now a run fails if its processor time per second falls below
  0.92 times its own engine's round-14 median for the set; there is no upper limit. Read again
  with this rule after the fact, round 14's records give bench12 with eight threads 0.956 (0.948
  to 0.963) with the engines sharing each core and 0.948 (0.943 to 0.952) on whole cores, pooled
  over both sessions. This is a re-analysis, not a result of round 14's plan.
- **A control of identical programs** (`m15` against a byte-identical copy, one thread, four sets)
  in each session: a session whose control interval excludes 1 decides nothing.
- **Held-out positions.** uho40 (openings) and mid40 (middle games of a match), unused in rounds 14
  and 15, and fresh40, 40 new positions of the UHO book drawn with a fixed seed and excluding every
  position of the other sets. No agent ran or profiled them.
- **Sets that do not count** get one repeat per session, decided from the counts of passing pairs
  alone; if the repeat fails too, the set is undecided and shown with its ratio over all pairs.
- Pools give each set the same weight; both sessions are shown for each set; session 2 swaps the
  roles of the engines; the chunks run strictly in the drawn order.

Two further changes came from the conditions. From 10:30 to 12:41 the pre-check refused every chunk:
at the end the computer as a whole was 9 to 11 % busy, but the owner's WSL virtual machine alone
averaged 0.8 to 1.4 logical processors, around the gate's limit of 1.0. Addendum 4, written before
any timed run (file and hash at 12:42:20, the first chunk at 12:42:54; its text gives 12:44 by
mistake), raised the gate's limits for the virtual machine from a mean of 100 % and peaks of 250 %
to 150 % and 300 %; all other checks stayed. And, as in round 14, the list of chunks was first
written with Windows line ends, which the driver read as an unmet condition; the line ends were
removed without changing the order.

### Hardware counters and the environment

The session that ran this round had no administrator rights, and the owner's WSL virtual machine,
the only Linux system on the computer, is not used for measurements. So Linux `perf` was not
available. On Windows, agent B tested what can be read without elevation:

- `rdpmc` in user mode faults (0xC0000096): the operating system does not enable it.
- `EnableThreadProfiling` accepts a request for hardware counters but returns none, because the
  system has none configured. Configuring them needs the system-profile privilege or an elevated
  WPR, xperf or tracelog. VTune is not installed, and its sampling needs a driver.
- `QueryThreadCycleTime` works, but it counts time-stamp-counter ticks while the thread runs, not
  core cycles.
- The account holds the right to lock pages in memory, but every allocation of large pages failed
  with error 1450 (no free 2 MB pages). Neither engine had large pages in any region of its memory,
  so they compete on equal terms.

Cycles, branch misses and cache misses per node therefore remain unmeasured. The agents measured
time per node, sampled shares, machine code, and the effect of controlled load on the sibling
hyperthread.

### Agent A: cycles per node outside the network

Paired runs of both engines on separate performance cores measured processor time per node. The
round ran under heavy load from the owner's programs, so only the ratios count. Rust/Stockfish time
per node: bench 1.019 ± 0.019, end40 1.054 ± 0.031, ho40 1.016 ± 0.035, glate43 1.048 ± 0.039. This
agrees with the round-14 baseline.

Sampled shares, multiplied by the round-14 gap, give the excess per node outside the network on
end40: +29.7 ± 2.8 ns, about 111 core cycles at 3.74 GHz (inferred). The largest parts are the move
picker (+7.3 ns), the history and correction updates (+4.6), move generation (+4.3), `do_move`
(+4.3) and `compute_threats` (+3.2). The transposition table is cheaper in Rust (−3.6).

In the machine code the call boundaries are the same in both engines except one: Stockfish's
build inlines the selection step of `next_move` into the search. Each part has differences that
can be traced to a source construct:

- `compute_threats` returns an array through memory and reads it back at once;
- `do_move` copies part of the state and writes it back;
- the picker keeps its counters in memory and checks bounds twice per move;
- loads of the shared history tables are atomic 16-bit loads, which LLVM does not combine with the
  sign extension as GCC does.

Changes of this kind were rejected four times in earlier rounds, with at most 0.2 to 0.3 %. Agent
A concludes that the sampled share of such a wait is an upper bound on what a local change can
recover, not an estimate of it, because the processor overlaps much of it (inferred). No
candidate.

### Agent B: why the ratio falls with eight threads

With eight threads, the round-14 ratio on ho40 was 0.968 (siblings) and 0.963 (whole cores),
against 0.985 with one. Agent B ran eight independent single-thread processes per engine on the
same logical processors as one eight-thread process:

| Layout | 8 processes × 1 thread | 1 process × 8 threads |
| --- | --- | --- |
| Siblings | 0.966 | 0.955 |
| Whole cores | 0.965 to 0.984 | 0.959 to 0.967 |

The ratio falls just as far without any shared search. The threading code costs at most about 1 %
(8 threads against 8 processes: 0.988, 0.977 to 1.000, by wall time). Eight busy cores against
one did not lower it either (1.004, 0.995 to 1.012), so the third-level cache and the memory are
not the cause. The drop appears as soon as two threads share one physical core: with Rust and
Stockfish on the two hyperthreads of one core the ratio was 0.963, against 0.979 on separate
cores (paired 0.983, 0.974 to 0.993).

To find the resource, each engine ran alone on its own core with the same synthetic load on its
sibling hyperthread:

| Load on the sibling | Rust/Stockfish |
| --- | --- |
| 32 KB of reads and writes (first-level cache) | 0.973 |
| 1 MB of reads and writes (second-level cache) | 0.970 |
| one chain of multiplications | 0.966 |
| four independent integer chains (issue and execution) | 0.937 to 0.940 |
| taken jumps in 1 KB (front end) | 0.934 |
| 64 KB of jumps (instruction cache) | 0.933 to 0.940 |
| a loop of no-operations (allocation slots) | 0.908 |

Paired, the no-operation load against the multiplication chain gave 0.939 (0.927 to 0.951).
Inferred: the Rust engine needs more micro-operations or taken branches per node than Stockfish.
Alone on a core it hides this with a higher rate per cycle. A busy sibling halves the bandwidth of
the core's front end and allocation, and exposes it.

The per-thread data has the same size and alignment in both engines. Examples:

- histories: 3,047,426 bytes in both;
- the Position: 152,064 bytes against 144,432, with states of 296 against 280 bytes;
- the search frame: 2,992 against 2,752 bytes per ply.

Both engines touch their per-thread data first on their own thread. No hot cache line is shared
between threads apart from the transposition table and the shared histories, which are the same
in both. After the first search, an eight-thread search caused 7 page faults in Rust and 27 in
Stockfish. No candidate: the drop with eight threads has no cause of its own beyond the cost per
node with one thread (inferred).

All timings of the agents were made under load and are diagnostics, not results of this round.

### The candidate: LLVM's hot/cold splitting

Agents A and B handed over no change of the source. Agent A suggested a test at the level of the
build: LLVM's static hot/cold splitting (`-C llvm-args=-hot-cold-split=true`), which moves code that
is rarely run out of the hot functions. The build of `master` with it searched the same (bench
2753196) and split off parts of `MovePicker::next` and `update_all_histories`. It was registered
with addendum 3 before its run, without a numerical estimate, and screened once against `m15` with
one thread. bench and ho40 counted, at 0.9987 (0.9941 to 1.0034) and 0.9971 (0.9875 to 1.0069).
glate43 and end40 did not count, even in their repeat, because the owner's programs took processor
time from the engines. Over all pairs, glate43 gave 0.9967 and 0.9974 and end40 1.0002 and 0.9969.
Its ratios were printed in the same step as its counts; the repeat followed from the counts alone.
So the candidate is undecided by the rules and not accepted. No set shows the gain of 0.3 % that the
screening asks for.

### Baseline of the fifteenth round

`m15` (master `76fc5f8b`) against `sf14-vnni` (Stockfish `2d917461` with GCC PGO), both built for
AVX-VNNI, two sessions pooled, 95 % intervals. The controls of identical programs gave 1.0004
(0.9985 to 1.0023) and 1.0016 (0.9987 to 1.0045), so both sessions count.

| Threads | Positions | Rust/Stockfish | Sessions |
| --- | --- | --- | --- |
| 1 | bench | 0.9736 (0.9716 to 0.9756) | 0.9742, 0.9730 |
| 1 | ho40 | 0.9828 (0.9791 to 0.9865) | 0.9822, 0.9834 |
| 1 | glate43 | 0.9603 (0.9551 to 0.9655) | 0.9595, 0.9612 |
| 1 | end40 | 0.9566 (0.9513 to 0.9620) | 0.9567, 0.9566 |
| 1 | held out: uho40 | 0.9871 (0.9833 to 0.9908) | 0.9825, 0.9917 |
| 1 | held out: mid40 | 0.9785 (0.9754 to 0.9817) | 0.9772, 0.9796 |
| 1 | held out: fresh40 | 0.9832 (0.9798 to 0.9867) | 0.9805, 0.9859 |
| 4 | bench12 | 0.9643 (0.9581 to 0.9706) | 0.9706, 0.9570 |
| 4 | ho40 | 0.9746 (0.9694 to 0.9799), session 2 only | undecided, 0.9746 |
| 8, the engines sharing each core | bench12 | 0.9522 (0.9462 to 0.9583) | 0.9569, 0.9475 |
| 8, the engines sharing each core | ho40 | 0.9648 (0.9622 to 0.9674) | 0.9655, 0.9642 |
| 8, each engine on four whole cores | bench12 | 0.9508 (0.9466 to 0.9551) | 0.9547, 0.9470 |
| 8, each engine on four whole cores | ho40 | 0.9610 (0.9595 to 0.9625) | 0.9624, 0.9596 |

Pooled with equal weights, the four development sets with one thread give 0.9683 (0.9662 to
0.9703) and the three held-out sets 0.9829 (0.9810 to 0.9848). With four threads, ho40 did not count
in session 1, also not in its repeat (over all pairs 0.9857 and 0.9723). With four threads on
bench12, on uho40 and in the pool of the held-out sets the two sessions differ by more than the
interval; for them the range of the sessions is the better measure of the uncertainty: 0.957 to
0.971, 0.983 to 0.992 and 0.980 to 0.986.

Load, mean per set from the monitor (virtual machine included in the other load):

| Threads | Owner's virtual machine | Other load | Clock |
| --- | --- | --- | --- |
| 1 | 0.7 to 1.9 logical processors, peaks up to 4.8 | 3.3 to 11.6 | 118 to 141 % of nominal |
| 4 | 1.2 to 3.3, peaks up to 6.1 | 4.2 to 12.4 | 88 to 103 % |
| 8 | 1.5 to 3.5, peaks up to 5.7 | 5.1 to 8.7 | 75 to 86 % |

These figures are for the baseline sets that counted; during the controls the virtual machine used
0.5 to 2.5 logical processors. Ten attempts of sets did not count in this phase, all because of the
load. The round-14 baseline, measured on the same code in other sessions, is shown beside, not
pooled. One thread, bench, ho40, end40 and glate43: 0.973, 0.985, 0.956 and 0.961. Four threads:
bench12 0.972 (one session; 0.973 with the new load rule) and ho40 0.979, now 0.964 and 0.975. Eight
threads on ho40: 0.968 and 0.963; on bench12, with the new rule, 0.956 and 0.948. Every set agrees
within about 0.5 points, except bench12 with four threads (0.9 points). The held-out sets are
slightly closer to Stockfish than the development sets. Two of them are opening positions like ho40
(0.9828), so this does not show that the development sets were tuned.

### Conclusion of the fifteenth round

Nothing was merged, so the baseline above is also the state after the round. The Rust engine is
slower than Stockfish on every set: by 1.3 to 2.1 % on the three held-out sets, 2.6 % on the
bench positions and about 4.3 % on endgames with one thread, by 2.5 and 3.6 % with four (ho40, one
session, and bench12), and by 3.5 to 4.9 % with eight. The goal of #19 needs 2.3 to 5.6 % more
speed with one thread, 3.6 and 4.7 % with four and 4.7 to 6.2 % with eight.

The fall from one to eight threads now has a likely explanation (agent B, diagnostics under load;
the cause is inferred). It appears as soon as two threads share a core and not with more busy cores,
so the third-level cache and the memory are not the cause, and the threading code costs at most
about 1 %. It is probably the same excess as with one thread, more micro-operations per node, made
visible when a sibling competes for the core (inferred). The remaining lever is to reduce the
instructions per node in the move picker, the history updates, move generation, `do_move` and
`compute_threats`. Source changes of that kind gained at most 0.3 % in earlier rounds. Counting
instructions and micro-operations per function, for example with Intel's Software Development
Emulator in user mode, would show where they go without administrator rights.

## Sixteenth round: Stockfish 69c51ed5, instruction counts and the state layout

31 December 2026 and 1 January 2027. Both engines were first brought to Stockfish `69c51ed5` of 31
December (#107, #108, #109). Of the 20 Stockfish commits after `2d917461`, four change the search:
a new network, `nn-68c2eb0df1cd.nnue`, and three changes of the search and the move picker. Seven
were ported by hand to Rust, each reproducing upstream's bench, and the bench is now 2753049. So the
matching Stockfish is `69c51ed5`, and this round measures `master` `e4893940` (`m16`) against it.
The plan and three addenda were written and hashed before the timed runs they govern, and their
hashes were posted on #19 before those runs (`dist/perf-round16-20261231/notes/`). Agent D reviewed
the plan twice before the first run. Agents A, B and C read code, counted instructions and measured
diagnostics; only the lead's paired runs decide.

### What changed in the method

- **Pins.** Official Stockfish `69c51ed5`, built here with `make profile-build
  ARCH=x86-64-avxvnni COMP=mingw` (GCC 16.2), and the Rust engine of `master` after the sync, built
  for AVX-VNNI without PGO.
- **A fourth held-out set**, new40: 40 positions of the UHO book that are in no earlier set, drawn
  with a fixed seed. With uho40, mid40 and fresh40, it was timed only by the lead, in chunks of its
  own.
- **Real games.** The replay of three games at 100,000 nodes per move is part of the baseline
  again. Its nodes per second come from the harness (nodes divided by search time), not from the
  engine; the two engines searched the same nodes in every round.
- **Agent D's review** found four blockers before any run, two in the plan and two in the harness,
  all fixed:
  - the hashes did not exist;
  - rules of round 15's addenda were missing from the copied plan;
  - sets could run across midnight, which loses their load record;
  - a failed set was logged as done, and a cut-off set could still count.

  Its second review found a fifth, the time budget of the driver, also fixed before the first run.

  Further changes: a second, engine-specific load floor reported beside the first; the counts of
  each chunk logged before any of its ratios is read, with every reading of ratios logged too; and
  equal node counts checked in every one-thread set.
- **The CPU lock.** Agent B found that the shared lock's release step could delete a lock that
  another job had just taken: on 31 December at 21:47:42, before any timed run, a check of the
  lead's and a profile of agent B ran at the same time. A new lock script releases only a lock
  carrying its own token. All timed chunks ran under it, and the lock log shows no overlap.

### Instruction counts per node

Agent A used Intel's Software Development Emulator 10.17.0 in user mode (no installation, no
administrator rights). Both engines searched the same nodes; per node = (full run − one-node run)
divided by the difference of the nodes. These are emulated counts, not time, and the emulator has
no model of micro-operations, so instruction classes are reported instead.

| Positions | Rust | Stockfish | Ratio | Network, Rust/Stockfish | Rest, Rust/Stockfish |
| --- | --- | --- | --- | --- | --- |
| bench, depth 13 | 7,121 | 6,581 | 1.082 | 3,896 / 3,918 | 3,225 / 2,663 (+21 %) |
| end40, 20,000 nodes each | 5,510 | 5,009 | 1.100 | 2,589 / 2,633 | 2,922 / 2,377 (+23 %) |
| glate43, 100,000 nodes each | 5,869 | 5,320 | 1.103 | 2,791 / 2,825 | 3,079 / 2,495 (+23 %) |

The network of the Rust engine executes slightly fewer instructions than Stockfish's. Outside the
network the Rust engine executes 545 to 583 more instructions per node, more than the whole excess
of 501 to 549, with the same shape on all three sets: there is no endgame-specific excess of
instructions. On end40 and glate43, about three quarters (72 to 76 %) of the extra memory accesses
go to the stack. Where the excess lies (counts measured, causes inferred from the machine code):

- the body of the search, +209 to +223: spills and values kept on the stack across the move loop,
  LLVM's register allocation of a large function, not one construct of the source;
- the move picker, +95 to +119: `MovePicker::next` is a call per move, which Stockfish inlines
  with PGO; inlining or splitting it was rejected in the twelfth round;
- `update_piece_threats`, about +37: two copies, called out of line about twice per node;
- the history and correction updates +48 to +56, `gives_check` +19 to +24, the TT +23 to +26.

The counts do not explain the time (inferred). The Rust engine executes 8 to 10 % more instructions
per node, but with one thread it needs only 2.5 to 5.2 % more time per node on the timed bench,
glate43 and end40 sets (end40 was timed with 100,000 nodes per position, not 20,000), so many of the
extra instructions probably cost little; which ones, the counts do not show. Sampled profiles give
the time per function, but why a function takes longer would need hardware counters of cycles and
stalls (memory, store forwarding, mispredicted branches), which the emulator does not model.

### The network and the machine code

The network is at parity again with the new network, as in the seventh round. Agent B infers this
from two measurements:
- the inner loop of the accumulator update has 43 instructions per pair of rows in Rust and 42 in
  Stockfish, with the same loads, prefetches and no spills;
- the network's share of the profile is equal within the noise on all four development sets
  (41.95 against 42.45 % on end40, for example).

Over the whole program, on end40 with 20,000 nodes per position, the Rust engine has per node:
- 34.7 against 18.2 unconditional jumps;
- 278 against 212 loads from the stack, and 200 against 153 stores to it; the search alone has 114
  loads and 85 stores against 82 and 58 (Stockfish's search includes its inlined move
  selection).

The stack accesses are spread over the move loop: no single stack site in the search runs more than
1.4 times per node. The move picker's jump table for its stages runs 1.86 times per node, against
1.66 for Stockfish's equivalent. Agent B found no source change worth 0.3 %. A Rust build with PGO
is not a fair measure for #19: the project does not ship it, and its training is not deterministic.

### Eight threads

Agent C repeated the diagnostics of round 15 with the new pins (ho40, paired, under load):

| Setup | Rust/Stockfish |
| --- | --- |
| 1 thread, separate cores | 0.9825 |
| 1 thread, the two engines on the two hyperthreads of one core | 0.9693 |
| 8 threads, the engines sharing each core | 0.9639 |
| 8 threads, whole cores | 0.9581 |

The fall again appears as soon as a core is shared; at most about 1 % is specific to eight threads.
The atomics, node counters, stop flag and shared history tables match Stockfish. The Rust engine
always stores a TT entry where Stockfish skips an unchanged one; that is 0.01 to 0.02 extra stores
per node, too few to matter. With 10 % more instructions per node, the counts agree with round 15's
inference that a busy sibling exposes the excess per node (inferred).

One cost specific to Rust was found: each helper thread copies the 135 KB root position twice, while
holding a lock, so the helpers start one after another. A search with eight threads starts about
0.2 ms later than Stockfish's. A fix (copy once, under a shared read lock, so the helpers copy at
the same time) saves 0.19 ms per search. On the timed sets with eight threads it would give an
estimated 0.1 to 0.25 % on ho40 and 0.05 to 0.13 % on bench12 (inferred), below the screening line,
and it needs an `unsafe` `Sync`; it was not screened.

### The candidate: the state in four cache lines

Upstream `8af363cd` shrank Stockfish's `StateInfo` to 256 bytes, aligned to 64, four cache lines.
The Rust port reached 264 bytes, because some fields are `usize`. Agent A laid the Rust state out as
Stockfish's:
- 256 bytes aligned to 64, with the copied part in the first cache line, the key at 64 and the check
  squares at 128;
- `u8` fields and constant assertions, and no unsafe code.

This saves 47 instructions per node (−0.66 % on bench, −0.85 % on end40). The estimate stated
before timing was +0.1 to +0.3 %. It was screened once anyway, to settle the question without a
bundle: round 11 had rejected the layout together with a packed board.

**Rejected:** one thread, four development sets, against `m16`, 0.9988 (0.9963 to 1.0013). Per set:
- bench 0.9942;
- ho40 1.0014;
- glate43 0.9981;
- end40 1.0015.

The same result holds with the second load floor. Fewer instructions of address arithmetic do not
make the engine faster here.

### Baseline of the sixteenth round

`m16` against `sf16-vnni`, two sessions pooled, 95 % intervals. The controls of identical programs
gave 0.9992 (0.9974 to 1.0011) and 0.9995 (0.9980 to 1.0010), so both sessions count. Every set
counted in both sessions. With four threads, ho40 counted in session 1 only in its repeat: the first
attempt had no pair with every run above the load floor (the owner's virtual machine used 3.7
logical processors on average there).

| Threads | Positions | Rust/Stockfish | Sessions |
| --- | --- | --- | --- |
| 1 | bench | 0.9753 (0.9722 to 0.9783) | 0.9742, 0.9763 |
| 1 | ho40 | 0.9859 (0.9826 to 0.9893) | 0.9836, 0.9883 |
| 1 | glate43 | 0.9597 (0.9573 to 0.9621) | 0.9602, 0.9592 |
| 1 | end40 | 0.9510 (0.9480 to 0.9540) | 0.9512, 0.9508 |
| 1 | three real games, 100,000 nodes per move | 0.9658 (0.9637 to 0.9679) | 0.9642, 0.9673 |
| 1 | held out: uho40 | 0.9878 (0.9844 to 0.9912) | 0.9902, 0.9853 |
| 1 | held out: mid40 | 0.9815 (0.9797 to 0.9833) | 0.9807, 0.9824 |
| 1 | held out: fresh40 | 0.9874 (0.9836 to 0.9911) | 0.9892, 0.9855 |
| 1 | held out: new40 | 0.9885 (0.9850 to 0.9921) | 0.9902, 0.9869 |
| 4 | bench12 | 0.9732 (0.9665 to 0.9800) | 0.9751, 0.9714 |
| 4 | ho40 | 0.9797 (0.9756 to 0.9838) | 0.9807 (repeat), 0.9786 |
| 8, the engines sharing each core | bench12 | 0.9616 (0.9539 to 0.9694) | 0.9558, 0.9675 |
| 8, the engines sharing each core | ho40 | 0.9674 (0.9644 to 0.9704) | 0.9685, 0.9662 |
| 8, each engine on four whole cores | bench12 | 0.9536 (0.9490 to 0.9582) | 0.9553, 0.9519 |
| 8, each engine on four whole cores | ho40 | 0.9612 (0.9590 to 0.9635) | 0.9584, 0.9641 |

Pooled with equal weights:
- the four development sets with one thread give 0.9679 (0.9665 to 0.9693);
- the four held-out sets give 0.9863 (0.9848 to 0.9878);
- four threads give 0.9764 (0.9726 to 0.9803);
- eight threads give 0.9645 (0.9604 to 0.9686) with the engines sharing each core and 0.9574
  (0.9549 to 0.9599) on whole cores.

On ho40 on whole cores the sessions differ by more than the interval; the range of the sessions,
0.958 to 0.964, is the better measure there. The second load floor gives the same numbers for every
set.

Load during the counted sets:
- the owner's virtual machine used 0.6 to 3.5 logical processors on average, with peaks up to 6.5;
- other programs, the virtual machine included, used 3.8 to 9.2;
- the clock was 124 to 141 % of nominal with one thread and 75 to 98 % with several.

Before the last chunks of session 2, the pre-check refused six times from 00:06 to 00:14 on 1
January: twice for the load of the virtual machine (a mean of 1.84 and 1.77 logical processors over
the window, against a limit of 1.5) and four times because less than 4,500 MB of memory was free
(3,350 to 4,497 MB).

Round 15, with both pins older (the code of 11.2.0 against Stockfish `2d917461`), is shown beside,
not pooled:
- one thread: bench 0.9736, ho40 0.9828, glate43 0.9603, end40 0.9566; held out 0.9785 to 0.9871;
- four threads: bench12 0.9643 and ho40 0.9746 (one session);
- eight threads: 0.9522 and 0.9648 with shared cores, 0.9508 and 0.9610 on whole cores.

The other sets differ by 0.5 points or less. Three moved by more:
- bench12 with four threads and with eight threads on shared cores is about 0.9 points closer to
  Stockfish;
- end40 is 0.6 points further away.

Both programs changed between the rounds, so these differences are not gains or losses of the Rust
code.

### Conclusion of the sixteenth round

Nothing was merged for speed; the merged sync changed both engines. The Rust engine is slower than
the matching Stockfish on every set:
- with one thread, by 1.1 to 1.8 % on the four held-out sets, 1.4 % on ho40 and 2.5 % on the bench
  positions; by 3.4 % in real games, 4.0 % on positions of real games after move 30 and 4.9 % on
  endgames;
- by 2.7 and 2.0 % with four threads (bench12 and ho40);
- by 3.3 to 4.6 % with eight.

The goal of #19 needs:
- with one thread, 2.2 to 2.9 % more speed on the held-out sets, 2.4 % on ho40, 3.6 % on the bench
  positions, 4.6 % in real games, 5.2 % on glate43 and 6.2 % on endgames;
- 3.8 and 3.1 % with four threads;
- 4.4 to 5.9 % with eight.

The instruction counts now say where the excess is: all of it outside the network, mostly spills in
the search and the out-of-line move picker. They also suggest that the time does not follow the
instructions (inferred): removing 47 instructions per node of cheap arithmetic gained nothing
measurable. Without hardware counters (not available without administrator rights, or without
installing a profiler), the stalls that probably make up the rest of the gap cannot be measured
here.

## Seventeenth round: Stockfish f520c97e, shared cores with a filler, and no hardware counters

2 January 2027. Both engines were first brought to Stockfish `f520c97e` of 1 January (#111, #112,
#113). Of its five commits after `69c51ed5`, two change the search of both engines: a simpler bonus
for the correction history after a multi-cut (`885b970b`, bench 2828018) and 36 prefetches of the
history tables before ProbCut (`f520c97e`). The network is unchanged. So the matching Stockfish is
`f520c97e`, and this round measures `master` `bcfbd132` (`m17`) against it. The plan and its
addendum were written and hashed before the first timed run, and the hashes were posted on #19
before it (`dist/perf-round17-20270102/notes/`). Agent D reviewed the plan twice before the first
run. Agents A, B and C read code, counted instructions and measured diagnostics; only the lead's
paired runs decide.

### Hardware counters: Intel VTune needs administrator rights

The owner approved installing Intel VTune locally, without administrator rights, system drivers
or changes to Windows security. The official offline installer for Windows, VTune 2026.8.1 (build
11, 21 December 2026, 799 MB), was downloaded from Intel's download page. Its SHA-384 matched the
one the page gives, and its Authenticode signature, by Intel Corporation, is valid. It cannot run
without elevation:
- its manifest requests `requireAdministrator`, and starting it without elevation fails with error
  740 ("The requested operation requires elevation");
- Intel's documentation says that the sampling driver, needed for every hardware event (cycles,
  stalls, cache and branch misses), needs administrator rights to install; without it VTune offers
  only user-mode sampling (about 10 ms, software timers) and threading analyses;
- virtualization-based security with memory integrity (hypervisor-enforced code integrity) runs on
  this computer, and Intel documents that with it the non-architectural counter registers (for
  example offcore and uncore events) fault; Intel's workaround turns it off, which the owner's rules
  exclude.

So VTune was not installed: not by unpacking the installer, and not by starting it in a way that
skips its request for elevation, because both would bypass the supported installation. The
installer stays outside the repository. This round again has no hardware counters. What the agents
used instead: sampled profiles of thread contexts, Intel SDE 10.17.0 (instruction counts, code and
data footprint, cache-line crossings), the disassembly, and llvm-mca 23.1.8 (MSYS2 packages,
unpacked into the scratch folder) for static throughput estimates of hot blocks.

### What changed in the method

- **Pins.** Official Stockfish `f520c97e`, built here with `make profile-build
  ARCH=x86-64-avxvnni COMP=mingw` (GCC 16.2), and the Rust engine of `master` after the sync, built
  for AVX-VNNI without PGO.
- **Shared cores, with a filler.** Agent D found a bias in the harness of earlier rounds. Both
  engines search the same positions; when one ends, the other has the core to itself for the rest
  of its run and runs faster there. Where the two engines share a physical core, the measured ratio
  therefore lies closer to 1 than the ratio with the core shared throughout. From round 16's data,
  agent D estimated (inferred) that the 0.9693 that agent C measured with the two engines on the two
  hyperthreads of one core would be about 0.952 without this effect. The eight-thread sets on
  sibling hyperthreads of rounds 10 to 16 have the same effect, of unknown size. This round adds a
  filler: before each round, one idle copy of each engine waits on that engine's processors, and
  when the first engine ends, its copy searches until the other engine ends. The one-thread set on
  the two hyperthreads of one core and the eight-thread sets on siblings use it; the sets on
  separate cores (one and four threads, eight threads on whole cores) do not, as the engines share
  only the L3 cache, memory and package power there.
- **The start of the runs** is not corrected. Both benches start their clocks after their setup,
  and the setups differ: in the timed sets with eight threads, Stockfish's wall time exceeds its
  bench time by 0.35 to 0.37 s, the Rust engine's by 0.18 to 0.19 s; with one thread it is the other
  way round. So one engine searches for a while next to the other's setup, not its search. Each
  shared-core set reports these start offsets and agent D's upper bound beside its ratio.
- **New sets.** One thread each, on the two hyperthreads of one core (bench and ho40), reported
  alone and not part of the goal, with a control of identical programs on the same two
  hyperthreads.
- **The rest** is round 16's method: paired concurrent runs with the slots swapped, the load rule
  and its second floor, counts logged before ratios, two sessions with the roles of the engines
  swapped, and four held-out sets (uho40, mid40, fresh40, new40) that no agent ran.

### Agent A: where the time goes outside the network

Agent A combined sampled time shares per region (six runs per engine and set) with the time per node
of paired cycle runs and with SDE's instruction counts per region, using one map of regions for both
engines. Instructions per node, Rust/Stockfish (measured): bench 6,886/6,354 (1.084), end40
5,248/4,732 (1.109), glate43 5,968/5,428 (1.099); the network 0.986 to 0.995, the rest 1.205 to
1.231. The Rust engine spends less time per instruction than Stockfish on every set. In agent A's
paired cycle runs (diagnostics under load) it needed 2.5, 3.0 and 3.1 % more time per node than
Stockfish on bench, end40 and glate43; the timed baseline below gives 2.8, 4.8 and 3.9 %, so the
table divides agent A's gap, not the larger timed gap on the endgame sets.

The time excess per region, in % of Stockfish's time per node (bench / end40 / glate43; inferred
from measured shares and times, diagnostics under load):

| Region | Excess |
| --- | --- |
| `do_move` | +0.8 / +0.5 / +1.0 |
| History and correction updates | +0.4 / +0.6 / +0.6 |
| `compute_threats` | +0.1 / +0.5 / +0.5 |
| Wrapper of do and undo | +0.2 / +0.3 / +0.5 |
| `gives_check` | +0.3 / +0.2 / +0.1 |
| Draw and repetition | about +0.2 |
| TT | −0.4 / −0.7 / −0.5 |
| Search body, move picker | about 0, despite about +211 and +100 instructions per node |

Two places lose more time than their instructions explain:
- `do_move` runs as many instructions as Stockfish's (about 220 per node) but takes 10 to 11 ns more
  per node, on the 32-byte reloads of the copied part of the state after narrower stores, a
  store-forwarding pattern;
- on end40 and glate43, the copy returned by `compute_threats` (eight scalar stores, then 32-byte
  reloads) costs about 5 ns per node.

Both were fixed before and rejected: the copied state four times (kept in registers: 0.9996) and the
copy of `compute_threats` three times (best 1.0025). The samples there are probably waits that the
core overlaps with other work (inferred). The rest of the excess is spread over many items of two
to five instructions each, every one below 0.1 %. Stockfish's new prefetches compile to the same 36
prefetch instructions in Rust. Agent A handed over no candidate.

### Agent B: the machine code and the caches

On end40 (measured with SDE, per node, Rust against Stockfish):
- 5,243 against 4,729 instructions; 25,975 against 22,070 bytes of code fetched (+17.7 %), as the
  Rust instructions are longer (4.95 against 4.67 bytes on average; stack accesses with 32-bit
  offsets 264 against 164);
- 683 against 609 cache lines of code executed at least once per node; the lines holding 90 % of
  the instructions: 468 against 408, in 22 against 16 pages. Only 74.9 % of the bytes of Rust's hot
  lines are hot, against 82.7 % for Stockfish, whose PGO build packs its hot code into about 65 KB
  and moves cold paths out (192 cold parts);
- 336 against 303 conditional branches, 27.3 against 14.8 unconditional jumps, 16.7 against 12.8
  calls, 214 against 165 pushes and pops, 4.6 against 2.4 indirect jumps;
- 2.6 reads and 2.9 writes crossing a cache line against 1.3 and 1.3, mostly the 32-byte copies of
  the state in `do_move`, `compute_threats` and the stack of the search;
- 0.88 against 0.09 likely store-forwarding failures in executed code (a static scan), 0.83 of them
  the return of `compute_threats`;
- equal prefetches (92.9), equal first touches of data lines, and no mix of legacy SSE and AVX code.

Without counters these counts cannot be turned into cycles. Agent B infers that the front end (the
first-level instruction cache, the micro-operation cache, decoding) is the most plausible source of
stalls that the counts point to: both engines' code per node exceeds the instruction cache, and the
Rust engine needs 12 to 16 % more lines and 18 % more bytes. LLVM's hot/cold splitting, the
closest step tested so far, was undecided and not accepted in round 15 (0.9987 and 0.9971 on the two
sets that counted); the other items were already rejected or are below 0.1 %. No candidate.

### Agent C: eight threads and memory

Agent C's diagnostics (ho40, paired, under load; without the filler of the timed runs):

| Setup | Rust/Stockfish |
| --- | --- |
| 1 thread, separate cores | 0.9705 (0.958 to 0.983) |
| 1 thread, the two engines on the two hyperthreads of one core | 0.9649 (0.954 to 0.976) |
| 8 threads, the engines sharing each core | 0.9635 (0.952 to 0.976) |
| 8 threads, whole cores | 0.9497 (0.943 to 0.957) |

As in rounds 15 and 16, the fall comes with a shared core, and at most about 1 % is specific to
eight threads. The sync changed none of the threading code: tables, atomics, alignment and first
touches are as in round 16, and Stockfish's new prefetches are the same in both. Neither engine
binds its threads on this computer (Stockfish sees one L3 domain). The start of a search with eight
threads costs the Rust engine about 0.15 ms more than Stockfish; round 16's fix, brought to the new
code (`exp/r17c-start2`, with a further step `exp/r17c-start3`), removes it, but on the timed sets
it would give about 0.05 to 0.2 %, below the screening line. No candidate.

### Baseline of the seventeenth round

`m17` against `sf17-vnni`, two sessions pooled, 95 % intervals. The controls of identical programs
gave 1.0005 (0.9992 to 1.0019) with one thread on separate cores and 1.0003 (0.9997 to 1.0009) on
the two hyperthreads of one core; both intervals include 1 in each session, so both sessions count.
Every set counted in both sessions, in its first attempt, with every pair above both load floors
except one: with four threads on bench12, the second floor keeps 14 of 16 pairs.

| Threads | Positions | Rust/Stockfish | Sessions |
| --- | --- | --- | --- |
| 1 | bench | 0.9725 (0.9708 to 0.9743) | 0.9728, 0.9723 |
| 1 | ho40 | 0.9849 (0.9821 to 0.9877) | 0.9855, 0.9843 |
| 1 | glate43 | 0.9622 (0.9599 to 0.9646) | 0.9631, 0.9613 |
| 1 | end40 | 0.9538 (0.9518 to 0.9558) | 0.9528, 0.9549 |
| 1 | three real games, 100,000 nodes per move | 0.9630 (0.9610 to 0.9649) | 0.9638, 0.9621 |
| 1 | held out: uho40 | 0.9813 (0.9778 to 0.9848) | 0.9813, 0.9813 |
| 1 | held out: mid40 | 0.9762 (0.9744 to 0.9781) | 0.9748, 0.9777 |
| 1 | held out: fresh40 | 0.9806 (0.9780 to 0.9831) | 0.9816, 0.9796 |
| 1 | held out: new40 | 0.9827 (0.9806 to 0.9848) | 0.9822, 0.9832 |
| 1, the two engines on the two hyperthreads of one core | bench | 0.9481 (0.9465 to 0.9497) | 0.9488, 0.9473 |
| 1, the two engines on the two hyperthreads of one core | ho40 | 0.9528 (0.9507 to 0.9548) | 0.9510, 0.9545 |
| 4 | bench12 | 0.9640 (0.9568 to 0.9712) | 0.9617, 0.9662 |
| 4 | ho40 | 0.9806 (0.9764 to 0.9849) | 0.9813, 0.9800 |
| 8, the engines sharing each core | bench12 | 0.9621 (0.9581 to 0.9662) | 0.9614, 0.9628 |
| 8, the engines sharing each core | ho40 | 0.9615 (0.9587 to 0.9643) | 0.9632, 0.9598 |
| 8, each engine on four whole cores | bench12 | 0.9455 (0.9408 to 0.9502) | 0.9439, 0.9471 |
| 8, each engine on four whole cores | ho40 | 0.9555 (0.9540 to 0.9569) | 0.9556, 0.9553 |

Pooled with equal weights:
- the four development sets with one thread give 0.9683 (0.9672 to 0.9694);
- the four held-out sets give 0.9802 (0.9790 to 0.9814);
- the two sets on one core's two hyperthreads give 0.9504 (0.9491 to 0.9517);
- four threads give 0.9723 (0.9682 to 0.9764), 0.9729 (0.9685 to 0.9774) with the second floor,
  where bench12 gives 0.9652 (0.9572 to 0.9734);
- eight threads give 0.9618 (0.9595 to 0.9642) with the engines sharing each core and 0.9504
  (0.9480 to 0.9529) on whole cores.

The second load floor gives the same numbers for every other set. On no set do the sessions differ
by more than the pooled interval.

**Shared cores.** On the same positions and depth, the Rust engine reaches 0.9481 of Stockfish's
speed on bench and 0.9528 on ho40 when the two engines share one core, against 0.9725 and 0.9849 on
separate cores: next to Stockfish on the same core, it loses 2.5 and 3.3 % more than on a core of
its own (the quotients 0.9748 and 0.9674, inferred from two measured sets; the start offsets below
may move them by up to 0.6 to 0.8 %). Round 16's diagnostic without the filler had given 0.9693 on
ho40 with round 16's pins; agent D's correction of it (about 0.952, inferred) agrees with the
measured 0.9528. With eight threads on sibling hyperthreads, the sets with the filler gave 0.9621
and 0.9615; round 16's sets without it gave 0.9616 and 0.9674, with other pins, so the two do not
measure the filler.

The start offsets (wall time minus bench time, means over the rounds) and agent D's upper bound of
their effect (assuming an idle partner; the real effect is smaller, because the partner is busy with
its setup):
- one thread on one core: the Rust engine's offset (setup and exit) is 0.042 to 0.057 s longer than
  Stockfish's, so Stockfish probably searches first next to the Rust engine's setup; the bound, 0.6
  to 0.8 %, works against the Rust engine;
- eight threads on siblings: Stockfish needs 0.163 to 0.181 s longer, so the bound works for the
  Rust engine: 3.0 and 3.1 % on bench12 (3.3 s of search per run), 1.3 and 1.4 % on ho40 (7.0 s);
- the controls of identical programs: no difference.

The filler started 0.1 to 0.4 ms after the first engine's exit. In 3 of the 20 rounds of each
control set on one core in session 2, both engines ended together and no filler ran.

Load during the counted sets:
- the owner's virtual machine used 0.4 to 2.6 logical processors on average, with peaks up to 5.2;
- other programs used 2.2 to 10.9 (the highest, 9.8 and 10.9, in the first chunk);
- the clock was 100 to 153 % of nominal with one thread and 89 to 105 % with several;
- free memory stayed at 3,390 MB or more.

Before chunks, between 03:50 and 05:15, the pre-check refused 124 times because less than 4,500 MB
of memory was free (down to 458 MB), 25 times because the total load was 30 % or more (up to 39 %),
and once because of the owner's virtual machine (a mean of 1.96 logical processors, a peak of 3.38).
At about 05:15, with less than 1 GB free, Claude Code stopped the waiting driver; no chunk was
running. After that, the driver was called only when at least 4,700 MB were free and the load was
low (a wait that decides nothing; the driver's own pre-check and gate still decided), so no further
refusal was logged; programs of others, which were not touched, held the memory meanwhile. The
ratios of session 1 were read at 06:23, after all its counts and before session 2 began (reads.log);
nothing was changed after that reading.

Round 16, with both pins older (`69c51ed5`), is shown beside, not pooled:
- one thread: the development pool 0.9679 against 0.9683 now, every set within 0.5 points;
- held out: 0.9863 against 0.9802 now, each of the four sets 0.5 to 0.7 points lower now;
- four threads: 0.9764 against 0.9723 (bench12 0.9732 against 0.9640);
- eight threads: 0.9645 against 0.9618 with shared cores (the method changed), 0.9574 against 0.9504
  on whole cores.

Both programs changed between the rounds, so these differences are not gains or losses of the Rust
code.

### Conclusion of the seventeenth round

Nothing was merged for speed; the merged sync changed both engines. No candidate reached the
screening line in the agents' estimates, so none was timed. The Rust engine is slower than the
matching Stockfish on every set:
- with one thread, by 1.5 % on ho40, 1.7 to 2.4 % on the four held-out sets, 2.7 % on the bench
  positions, 3.7 % in real games, 3.8 % on positions of real games after move 30 and 4.6 % on
  endgames;
- by 3.6 % (3.5 % with the second floor) and 1.9 % with four threads (bench12 and ho40);
- with eight, by 3.8 and 3.9 % with the engines sharing each core and 5.5 and 4.5 % on whole cores.

The goal of #19 needs:
- with one thread, 2.5 % more speed on ho40, 2.8 to 3.5 % on the held-out sets, 3.9 % on the bench
  positions, 4.9 % in real games, 5.0 % on glate43 and 5.9 % on endgames;
- 4.8 % (4.6 %) and 3.0 % with four threads;
- 5.0 % on both sets with the engines sharing each core, 6.8 and 5.7 % on whole cores.

With the filler, sharing a core is measured without the advantage that the engine ending last had
before, and it costs the Rust engine 2.5 to 3.3 % more than Stockfish (the start offsets could move
this by up to 0.6 to 0.8 %). The agents' counts point to
the same cause as in round 16: more instructions and more code per node, all outside the network,
and stalls on the reloads of copied state that earlier fixes did not turn into speed. Without
hardware counters, whether the front end, the store buffer or the copies limit the Rust engine
cannot be measured on this computer.

## What remains

- **Processors without AVX2** were never tested on a real one (#17). Processors without SSSE3
  (older AMD processors of the K8 and K10 families) still use the scalar code.
- **Eight threads on the held-out positions:** the AVX2 and the AVX-VNNI code of `aeb35dc1` was
  0.4 and 0.2 % slower than before the SSSE3 code, about as much as two identical programs
  differed. Most likely this comes from where the code lies in memory. Hardware counters could
  confirm that, see below. Criterion 3 of #49 is not met there; the owner accepted this as an
  exception on 23 December 2026.
- **Against official Stockfish with GCC PGO** at Stockfish `f520c97e` after the seventeenth round,
  with the code of `master` after the sync (`bcfbd132`, 11.3.0-dev): 2.7 % slower on the bench
  positions, 1.5 % on ho40, 4.6 % on endgames, 3.8 % on positions of real games and 3.7 % in real
  games with one thread, and 1.7 to 2.4 % on the four held-out sets; 5.2 and 4.7 % (bench and ho40)
  with the two engines on the two hyperthreads of one core; 3.6 % on bench12 and 1.9 % on ho40 with
  four threads; with eight, 3.8 and 3.9 % with the engines sharing each core (measured with the
  filler) and 5.5 and 4.5 % on whole cores (bench12 and ho40). At Stockfish `69c51ed5` after the
  sixteenth round, with the code of `master` after that sync (`e4893940`): 2.5 % slower on the bench
  positions, 1.4 % on ho40, 4.9 % on endgames, 4.0 % on positions of real games and 3.4 % in real
  games with one thread, and 1.1 to 1.8 % on the four held-out sets; 2.7 % on bench12 and 2.0 % on
  ho40 with four threads; with eight, 3.8 and 3.3 % with the engines sharing each core (measured
  without the filler, so with the end effect described in the seventeenth round) and 4.6 and 3.9 %
  on whole cores (bench12 and ho40). At Stockfish `2d917461` after the fifteenth round, with the
  code of 11.2.0: 2.6 % slower on the bench positions, 1.7 % on ho40, 4.3 % on endgames and 4.0 % on
  positions of real games with one thread, and 1.3 to 2.1 % on the three sets held out in that
  round; 3.6 % on bench12 and 2.5 % on ho40 (one session) with four threads; with eight, 4.8 and 3.5
  % with the engines sharing each core and 4.9 and 3.9 % on whole cores (bench12 and ho40). The fall
  with more threads appears when two threads share a core (agent B of the fifteenth round; the cause
  is inferred). The fourteenth round, with the same code: 2.7 % slower on the bench positions, 1.5 %
  on the held-out positions, 4.4 % on endgames and 3.9 % on positions of real games with one thread;
  2.8 % on bench12 (one session) and 2.1 % on ho40 with four threads; 3.2 % (siblings) and 3.7 %
  (whole cores) on ho40 with eight. In the thirteenth round, before #97 and in other sessions: 3.2
  %, 1.5 %, 4.8 % and 4.2 % with one thread, 3.7 % and 2.1 % with four, 3.7 to 3.8 % with eight.
  Stockfish's `3c56285f` gained Stockfish 5.2 % on ho40 with one thread and its port gained the Rust
  engine 4.3 % (fourteenth round, two sessions; 4.5 against 2.4 % with eight threads); the
  thirteenth round had given 6.0 % (one session) against 3.5 %. Before that, at Stockfish `081a29c1`
  after the tenth round, with more pairs than the ninth: at parity on the held-out positions (0.995
  and 0.997) and 1.7 % slower on the bench positions with one thread, 1.3 % on middle games, 4.0 %
  on endgames, 1.7 to 2.6 % on the bench positions and 0 to 1.2 % on the held-out positions with
  four and eight threads (the ninth round: 1.9 %, 1.1 %, 3.9 %, 2.8 to 2.9 % and 0.4 to 0.9 %). The
  eleventh round measured four and eight threads again while the owner's virtual machine was not
  idle: 2.7 and 2.4 % slower on bench12 and 1.5 and 1.2 % on ho40 with four and eight threads, and
  3.5 % on bench12 with each engine on four whole cores. Before that, **1 to 3 % slower** at
  Stockfish `eddeb1ef` after the seventh round (1.3 to 3.2 % with one thread, 1.1 to 2.8 % with
  four, 1.5 to 3.2 % with eight; the eighth round measured 0.9 to 2.0 % with one thread, 0.6 to 3.4
  % with four and 2.7 to 6.0 % with eight, with wider intervals, and changed nothing), after 2 to 5
  % at `3d0c5c22` after the sixth round, after 2.9 to 4.8 % at `a41917b9` (fifth round) and 0.6 to
  3.4 % at `358d1948` (third round, and again with the final code of 11.0.1: 0.6 to 1.7 % on the
  held-out positions and 2.6 to 3.4 % on the bench positions). Stockfish's own change `2f24354c`
  made its GCC code about 2 % faster. The goal of #19, 1 % faster than Stockfish, needs (fourteenth
  round) 3.8 % more on the bench positions, 2.5 % on the held-out positions, 5.7 % on endgames and
  5.1 % on positions of real games with one thread, 3.9 % on bench12 with four threads (one session)
  and 3.1 to 4.9 % on ho40 with four and eight; after the fifteenth round, 3.7 %, 2.8 %, 5.6 % and
  5.2 % with one thread, 2.3 to 3.2 % on the held-out sets, 4.7 and 3.6 % with four threads
  (bench12, and ho40 in one session) and 4.7 to 6.2 % with eight; after the sixteenth round, at
  Stockfish `69c51ed5`, 3.6 %, 2.4 %, 6.2 % and 5.2 % with one thread (bench, ho40, end40 and
  glate43), 4.6 % in real games, 2.2 to 2.9 % on the held-out sets, 3.8 and 3.1 % with four threads
  and 4.4 to 5.9 % with eight; after the seventeenth round, at Stockfish `f520c97e`, 3.9 %, 2.5 %,
  5.9 % and 5.0 % with one thread (bench, ho40, end40 and glate43), 4.9 % in real games, 2.8 to 3.5
  % on the held-out sets, 4.8 % (4.6 % with the second load floor) and 3.0 % with four threads, 5.0
  % on both sets with the engines sharing each core and 6.8 and 5.7 % on whole cores. The tenth to
  twelfth rounds, at `081a29c1`, gave about 0.8 to 1.8 % on the held-out positions with one thread
  and 1 to 3 % with several, 2.7 to 4.8 % on the bench positions, 2.3 % on middle games, 5.2 % on
  endgames, 4.3 % on positions of real games and 4.7 % inside games. Against the same C++ built with
  Clang, the gap was about 6 % with one thread and 9 % with eight before the second round; it was
  not measured again. It is spread over search, making moves, the history tables and small helpers.
  To narrow it further, the hot functions would have to be compared instruction by instruction, or
  measured with hardware counters (branch misses, cache misses). These counters need administrator
  rights on Windows or a Linux system with `perf`; neither was available in the fifth to seventh
  rounds, nor in the fifteenth, where user-mode `rdpmc` faults and Windows has no counters
  configured. The seventh round found the network at parity and the rest of the gap, about 2.6 % of
  the samples before its changes, outside it.
- **Inside games** the Rust engine reached 94 % of Stockfish's speed in the seventh round,
  against 96.4 % on positions from the same games outside the match. The eighth round replayed
  the games with the code of the seventh round: 95.6 to 96.6 % with the engines taking turns on a
  processor as in a match, 96.5 to 97.2 % with each engine on its own. It found the Rust engine
  slowest in endgames (97.1 % on endgames, 98.9 % on middle games, 92 % after ply 100 of the
  replays). The cause of the lower speed in the middle games of real games is still not known;
  the cost of the `position` command, a fixed cost per search, the time management and the
  history of the game were ruled out, and the sharing of the network between processes as a cause
  of more than about 1 %. In the ninth round's reference match against Stockfish `081a29c1` it
  searched 96.5 % (95.6 to 97.3 %) of Stockfish's nodes per second.
- **PGO** gives the C++ baseline 3 to 6 % with GCC, but nothing measurable with Clang, and
  nothing measurable for Rust in the earlier rounds, see [above](#profile-guided-optimization).
  In the tenth round a PGO build with the gnullvm target was 1.4 and 1.9 % slower on the bench
  and held-out positions than the same build without PGO. What GCC's PGO
  achieves would have to be found and reproduced in the code itself.
- **Done since the second round:**
  - the sorting of the moves and the wait of the history prefetches (third round);
  - the stack probes in the network code (second round).
- **Areas checked and found at parity with Stockfish:**
  - `see_ge`;
  - the layout of `DirtyPiece`;
  - the growth of the history code from one to eight threads, which comes from the shared
    tables and is the same in Stockfish;
  - the start of a search with several threads, the layout of the data shared by the threads
    (apart from the writes to the transposition table), the tiles of the network and its affine
    layers (ninth round).
- **Left by the tenth to twelfth rounds.** The tenth tested the carried state, the branchless
  rows, the transposition-table writes, `undo_move` inlined and the stored threats, and kept none
  of them (see its tables). The eleventh rejected the prefetch of the correction entry that is read
  and the state of 256 bytes in screenings, and the branchless rows again. The twelfth rejected
  three changes in screenings (the layout of branches and the state index). Left:
  - the hybrid update, which would have to be rebuilt without the rejected one-pass refresh;
  - the packing of the board after `set_extra_bitboards` (`exp/r9a-pack`, and `exp/r10a-pack` on
    top of the carried state), not screened;
  - the move generation (+16 to +25 ms per run in the endgame profiles; it needs a new idea after
    the eighth round);
  - the correction values (+9 to +11 ms per run in the endgame profiles, +17 ms on the bench
    positions in the ninth round); the eleventh round's prefetch of the line of the entry that is
    read gained nothing measurable (0.998 on average over three sets);
  - the branchless rows gain 0.3 to 0.5 % on the bench positions with one thread in every
    layout (0 to 0.6 % on ho40, nothing on endgames). With eight threads on sibling processors
    they lost 0.4 to 0.5 % on ho40 in all three layouts in the eleventh round as well (not on a
    quiet computer); only a changed version is worth measuring again;
  - with each engine on four whole cores, the Rust engine was 0.5 to 1 % further behind than on
    sibling processors (eleventh and twelfth rounds). Both engines gain alike from a sibling that
    runs the same file (twelfth round), so shared code is not shown to explain it; within ±2.5 %
    the cause is not resolved;
  - the layout of branches: the Rust engine spends 6.5 % of its time on the endgames in blocks
    entered only by a taken jump, Stockfish's PGO build 2.5 % (twelfth round). The cold
    `capture_stage` had point estimates of +0.24 to +0.27 % in its screening (only bench
    significant), short of the threshold; a hint in the search's capture branches was slower;
  - the state index: addressing the state by its byte offset gained 0.4 % on the endgames and
    nothing on the bench and held-out positions (twelfth round);
  - the fixed cost per search, about 36 microseconds against 4 in Stockfish (copies of the
    position), estimated at 0.03 to 0.06 %. Since #97 (thirteenth round) the root position is no
    longer allocated anew for each search; the copy remains.
- **Left by the thirteenth round.** The refresh of the accumulator after king moves, the rest of the
  network and the walk to the last usable accumulator are at parity (H13 rejected), and most page
  faults of the timed searches are removed (#97). Left (the fourteenth round took up the port of
  `3c56285f`, the excess outside the network, bench12 with eight threads and the confirmation of
  #97; see the next item):
  - why the port of Stockfish's `3c56285f` gains the Rust engine less than the change gains
    Stockfish: 3.5 against 6.0 % on ho40 with one thread, measured by wall-clock nodes per second
    (1.027 against 1.035 by processor time); the eight-thread effect upstream was not measured;
  - the excess per node outside the network, about +32 to +45 ns per node on bench12, end40 and
    glate43. No function holds it. On endgames, where Stockfish's node is cheaper, it is a larger
    share: 0.8 to 1.2 of the 2 extra endgame points (inferred);
  - about 1 point of the extra endgame gap, which no component found explains. Stockfish's PGO may
    account for up to 0.8 of it (inferred from one disturbed measurement);
  - `compute_threats`, the only part that grows on endgames (+0.2 to 0.4 points); the candidate of
    the ninth round was rejected;
  - bench12 with eight threads, where no pair met the load rule in either session of the baseline;
  - the confirmation of #97's candidates in several code layouts: in one build their gains are
    within what the layout alone can give.
- **Left by the seventeenth round.** No candidate was timed: none reached the screening line in
  the agents' estimates. Left:
  - the hardware counters themselves: Intel VTune's installer and its sampling driver need
    administrator rights, and memory integrity blocks part of the events (see the seventeenth
    round); with them, the reloads of copied state in `do_move` and `compute_threats` and the front
    end (more code per node than Stockfish) could be measured as cycles;
  - a bundle of the small instruction excesses (pointers to the history tables in the stack nodes,
    as in Stockfish, stack nodes by pointer, precomputed masks), estimated by agent A at 0.2 to
    0.4 % together, a wide change of the kind that gained nothing before (`r12b-stoffsq`, 1.0002);
  - a Rust build that orders hot code by use without PGO, toward the denser hot code that agent B
    counted; LLVM's hot/cold splitting, the closest step tested, is still undecided from the
    fifteenth round;
  - the start of the helper threads with eight threads (`exp/r17c-start2` and `exp/r17c-start3`),
    about 0.05 to 0.2 % on the timed sets, below the screening line;
  - the start offset of the runs, which a harness could remove by timing from the first searched
    position of both engines.
- **Left by the sixteenth round.** No change was accepted; the state in four cache lines was
  rejected. Left:
  - the stalls behind the excess per node, which only hardware counters could measure (VTune or
    Linux `perf`, both needing rights or an installation that the owner would have to approve);
  - the spills of the search body and the out-of-line move picker, both rejected as source changes
    in earlier rounds;
  - the start of the helper threads with eight threads, about 0.2 ms per search and below the
    screening line;
  - a build of the Rust engine without position independence on Linux, the counterpart of
    Stockfish's `2d204f96`, not measured (the timed builds are Windows builds);
  - LLVM's hot/cold splitting, still undecided from the fifteenth round.
- **Left by the fifteenth round.** No change was accepted. Left: the excess per node in the move
  picker, the history updates, move generation, `do_move` and `compute_threats`, which counts of
  instructions and micro-operations per function could locate without administrator rights (for
  example Intel's Software Development Emulator); LLVM's hot/cold splitting, undecided after one
  screening in which two sets did not count; and the nine Stockfish commits of 29 December, to be
  ported together with the matching Stockfish (done in the sixteenth round, with 11 later ones).
- **Left by the fourteenth round.** #97 is confirmed in three code layouts, and the port of
  `3c56285f` does the same work with equivalent machine code as upstream; it probably gains less in
  part because Stockfish's code before the commit did more work per row (inferred). Left:
  - the lower ratio with eight threads: on ho40 0.968 with eight against 0.985 with one, and the
    port of `3c56285f` gains the Rust engine 2 % less than upstream gains Stockfish with eight
    threads. From one to eight threads Rust's time per node outside the system grows about 2 % more
    than Stockfish's (inferred), spread over move generation, the picker, `do_move` and the history;
    no part is located (the fifteenth round places the fall in the hyperthreads of a core,
    inferred);
  - the part of the port's gain with one thread that the accumulator time does not explain (about
    2.5 points for Rust, 0.4 for Stockfish);
  - the excess per node outside the network, +29.8 ns on endgames and +14.7 ns on ho40 (inferred),
    spread over the picker, the history, move generation, `compute_threats`, `gives_check` and
    `do_move`; `gives_check` in Stockfish's order was rejected (0.998);
  - two small items in the refresh (the changed squares found with about 30 vector instructions
    against two in Stockfish, and one count and assertion per attacker), estimated at 0.2 % or less
    on endgames, below the threshold of a screening;
  - bench12 with eight threads, where no session of the thirteenth and fourteenth rounds counted:
    the runs use fewer than the 6.7 processors the rule requires, so the rule may not suit twelve
    short searches (the fifteenth round corrected the rule, and these sets count now).
- **No candidate of the third or fifth round is left.** The fifth round found no single cause
  in new profiles against Stockfish `a41917b9`, and its two candidates were not kept. The sixth
  round kept the inlining of three helpers of the search and rejected three other candidates.
  Other functions that LLVM keeps apart and GCC inlines could still be found by comparing the
  symbol tables of the two engines.
- **Third round:** The three other changes whose intervals were
  entirely above 1 alone gave nothing on top of the kept changes, or made them slower.
- **Placement of code.** The same program built with other alignment flags was up to 1.2 %
  slower (tenth round). A gain below about 1 % in one build can come from the placement alone,
  so candidates need builds in several layouts.
- **Busy computer.** With both engines running at the same time, gains of 0.5 % can be shown even
  while other programs run: the intervals of 20 pairs of rounds with one thread are ±0.2 to 0.4 %
  wide. This method does not show effects that depend on an otherwise idle processor, such as the
  higher clock with one active core. Run one after the other, `tests/speed.py` gave intervals of
  ±0.55 to 2 % in 40 rounds, ±0.65 to 1.25 % in 100. This holds for a moderate load: in the ninth
  round a virtual machine that used 4 to 8 logical processors made the sessions unusable even with
  this method (intervals of ±1 to 3 % in 10 pairs). In the tenth round an analysis of the owner with
  29 threads made a chunk worthless; a check of the load before each chunk and the load rule per
  pair kept such runs out. In the eleventh round a gate that waited for an idle virtual machine let
  11 % of its checks pass after 17:50, and during every set with four or eight threads the virtual
  machine used 0.9 to 2.6 logical processors, so no such set was quiet. In the thirteenth round the
  virtual machine used up to 6 logical processors (0.6 to 3 on average during the sets), and free
  memory fell as low as 1.1 GB. A pre-check of free memory and total load refused every chunk for
  hours, among them from 08:24 to 11:30 on 29 December. In the fourteenth round it refused every
  chunk from 19:45 to 21:01 on 29 December and from 23:31 to 23:52; otherwise the chunks ran while
  the virtual machine used 0.4 to 1.15 logical processors in the chunks with one thread and 1.1 to
  4.6 in those with several (medians of the monitor record of each chunk). In the fifteenth round it
  refused every chunk from 10:30 to 12:41 on 30 December, while the gate's checks measured the
  virtual machine alone at 0.8 to 3.5 logical processors over 16 s (median 1.3); afterwards it used
  0.7 to 3.5 on average during the baseline sets that counted, and ten attempts of the baseline and
  controls (four of the candidate) did not count. In the sixteenth round the virtual machine used
  0.6 to 3.5 logical processors on average during the counted sets; one attempt of the baseline did
  not count (four threads, ho40), and its repeat did.

Limits of this review:
- one computer, a laptop whose clock depends on temperature;
- other programs were running: in the second round also a build of another project, which made
  some runs useless, so they were repeated;
- the profiler samples the instruction pointer and books each wait on the instruction after it;
- single profiles vary by about 2 %;
- measurements with eight threads have fewer rounds. In the third round, two engines shared the
  cores.

## Reproducing

The commands, from the folders `src/` and `rust/`:

```bash
# C++
make -j profile-build ARCH=x86-64-avxvnni COMP=mingw      # or build, or COMP=clang
# Rust
RUSTFLAGS="-C target-cpu=x86-64-v3 -C target-feature=+avxvnni" cargo build --release --locked
# Acceptance of a change: one thread on logical processor 4, eight on the performance cores
python3 ../tests/speed.py <original> <changed> --rounds 40 --cpus 4
python3 ../tests/speed.py <original> <changed> --rounds 20 --threads 8 --hash 128 --cpus 0,2,4,6,8,10,12,14
# The same while other programs run (third round): both engines at the same time
python3 ../tests/speed.py <original> <changed> --rounds 40 --cpus 0/2
# The code for processors without AVX2 (fourth round), in the build without target flags
python3 ../tests/speed.py nayeem.exe nayeem.exe --simd scalar/ssse3 --rounds 40 --cpus 0/2
```

The raw results, the profiles, the patches of the rejected changes and the scripts of the
harness and the profiler are kept outside Git, in `dist/perf-review-20261222/` (first round),
`dist/perf-19-20261222/` (second round), `dist/perf-1101-20261223/` (third round),
`dist/perf-1101-sse-20261223/` (fourth round), `dist/perf-round5-20261224/` (fifth round),
`dist/perf-round6-20261224/` (sixth round), `dist/perf-round7-20261225/` (seventh round),
`dist/perf-round8-20261225/` (eighth round), `dist/perf-round9-20261225/` (ninth round),
`dist/perf-round10-20261226/` (tenth round), `dist/perf-round11-20261226/` (eleventh round),
`dist/perf-round12-20261227/` (twelfth round), `dist/perf-round13-20261228/` (thirteenth round),
`dist/perf-round14-20261229/` (fourteenth round), `dist/perf-round15-20261230/` (fifteenth round)
and `dist/perf-round16-20261231/` (sixteenth round)
on the computer that measured. Official Stockfish
with Clang on Windows needs `RTLIB=compiler-rt`, because MSYS2's CLANG64 has no `libatomic`, and `libc++.dll` on the `PATH`
to run.
