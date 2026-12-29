# Following Stockfish

How new commits of [Stockfish](https://github.com/official-stockfish/Stockfish) are found,
judged and brought into the C++ and the Rust engine.

- Integrated commit: `2d917461dfcfd24d128fab9c13b36e981d1b1cd7`
- Date and bench: 2026-12-28, 2753196
- Ledger complete up to: `2d917461` (2026-12-28)

The first line is read by the workflow and by the packaging script. Change it only when a
newer commit is merged into `master`, tested, and contained in the C++ engine.

## Monitoring

The workflow [Upstream monitor](../.github/workflows/upstream.yml) runs every day and can be
started by hand on the *Actions* page. It compares the integrated commit with the official
repository and keeps **one** open issue with the label `upstream-sync`, which lists every
outstanding commit with links and the exact range. Running it again without news changes
nothing. New commits update the issue and add a comment.

It uses only the API of GitHub. It does not download or run code of Stockfish, does not
change code here, and does not start Claude Code or any paid service. If the API fails or its
limit is reached, the run fails with the reason. GitHub switches off scheduled workflows in
a repository without any activity for 60 days, they can be switched on again on the *Actions*
page.

The issue stays open until somebody closes it. An outstanding commit is not lost when a run
fails, because each run starts again from the integrated commit.

## Classes and states

Classes: search, NNUE, correctness, performance, build, documentation. The workflow guesses a
class from the names of the files until the commit has a line in the ledger.

| State | Meaning |
| --- | --- |
| Pending | Relevant and not contained yet |
| In progress | Somebody works on it in a branch |
| Ported | Merged and tested. Give the commit or pull request in the note. |
| Not applicable | Does not concern this engine. Give the reason and evidence in the note. |

## Ledger

| Upstream | Date | Subject | Class | C++ | Rust | Note |
| --- | --- | --- | --- | --- | --- | --- |
| `7323f328` | 2026-12-21 | Simplify Stockfish installation on Android | build | Not applicable | Not applicable | Changes only the release workflows of Stockfish, which were removed here. Bench unchanged. |
| `468ae11e` | 2026-12-21 | Hindsight depth increase for a record eval gain | search | Ported | Ported | `search.cpp`, `search.h`. New bench 2363272. C++: #42, merge `77b4fd0a`, on `master` as `73d23b6e`. Rust: #43, `6b39b28e`. |
| `358d1948` | 2026-12-21 | Remove a redundant condition | search | Ported | Ported | `search.cpp`. Bench unchanged, but searches with mate scores change. C++: #42, merge `77b4fd0a`, on `master` as `73d23b6e`. Rust: #43, `663232cc`. |
| `9cc0b3d5` | 2026-12-23 | Update default net to nn-c4ea7c94357a.nnue | NNUE | Ported | Ported | `evaluate.h`, `AUTHORS`. Fine-tune of `nn-f12a5c2e781c.nnue`, same size and architecture. SHA-256 `c4ea7c94357a467cbdf5b658634a7318b37dff6ff58c6cc2185e7e21199fb96f`. New bench 2812857. C++: #54. Rust: #55, `349c1102`. |
| `f8b11a84` | 2026-12-23 | Load the embedded network straight into shared memory | NNUE | Ported | Not applicable | `engine.cpp`, `engine.h`, `nnue/network.*`, `numa.h`, `shm*.h`. Loading of the network shared between processes, no functional change. C++: #54. The Rust engine does not share the network between processes, see its [differences](rust/README.md#differences-from-the-c-engine). |
| `1ab525ea` | 2026-12-23 | Simplify SystemWideSharedConstant backend visitation | NNUE | Ported | Not applicable | `shm.h`, `AUTHORS`. Code structure, no functional change. C++: #54. Only the C++ code for the shared memory, which the Rust engine does not have. |
| `2651b743` | 2026-12-23 | Remove implied ttHit checks | search | Ported | Ported | `search.cpp`. No functional change. C++: #54. Rust: #55, `5f113ebe`. |
| `2f24354c` | 2026-12-23 | Avoid duplicate accumulator registers on GCC | performance | Ported | Not applicable | `nnue/nnue_accumulator.cpp`. Code for GCC, no functional change. C++: #54. Upstream found the code of Clang unchanged; the Rust engine is compiled by LLVM, as Clang, and has vector code of its own. |
| `2c1bfa01` | 2026-12-23 | Fix overflow in check_time() with very large node limits | correctness | Ported | Ported | `search.cpp`, `AUTHORS`. With node limits above 2^41 the count of nodes until the next check could wrap; where it became negative, the time was checked at every node. The moves stay the same. C++: #54. Rust: #55, `4c7b19b7`, which had the same overflow, with a unit test. |
| `a41917b9` | 2026-12-23 | Use GCC 16 in CI / NDK 30 (Clang 21) | build | Not applicable | Not applicable | Changes only the workflows of Stockfish, which were removed here. Bench unchanged. |
| `2e257a71` | 2026-12-23 | Bump APK version | build | Not applicable | Not applicable | Changes only the APK workflow of Stockfish, which was removed here. Bench unchanged. |
| `1a257238` | 2026-12-23 | Check the node limit from the start of each search | correctness | Ported | Ported | `search.cpp`, `thread.cpp`, `AUTHORS`, test in `tests/instrumented.py`. The countdown to the next limit check is reset when a search starts instead of in `ucinewgame`, so `go nodes N` after an earlier search no longer overshoots. Bench unchanged. C++: #67, merge `b35e0703`. Rust: #70, `59308cd7`. |
| `c55c7477` | 2026-12-23 | Support paths with spaces in export_net | correctness | Ported | Ported | `uci.cpp`, test in `tests/instrumented.py`. The rest of the line is the file name, trailing spaces, tabs and CR are removed. Bench unchanged. C++: #67, merge `b35e0703`. Rust: #70, `99149ea6`. |
| `93ac7fd5` | 2026-12-23 | Preserve consecutive spaces in UCI option values | correctness | Ported | Ported | `ucioption.cpp`, test in `tests/instrumented.py`. The value of `setoption` is the rest of the line, trimmed at both ends, so paths with two spaces in a row work. Bench unchanged. C++: #67, merge `b35e0703`. Rust: #70, `2463eb21`. |
| `8943f3b5` | 2026-12-23 | Gate APK signing on release validation | build | Not applicable | Not applicable | Changes only the release workflow of Stockfish, which was removed here. Bench unchanged. |
| `3d0c5c22` | 2026-12-23 | Update action-gh-release to v3.1.0 | build | Not applicable | Not applicable | Changes only the workflows of Stockfish, which were removed here. Bench unchanged. |
| `aa293168` | 2026-12-24 | Bump APK version | build | Not applicable | Not applicable | Changes only the APK workflow of Stockfish, which was removed here. Bench unchanged. |
| `32bc8461` | 2026-12-24 | Keep the static eval in tablebase TT entries | search | Ported | Ported | `search.cpp`. The TT write of a tablebase cutoff stores the unadjusted static eval instead of `VALUE_NONE`, so later hits on the entry need no new evaluation. Changes the search only with tablebases: the stored eval is that of a 50-move counter of 0, and the same key also stands for counters up to 13, for which the evaluation is damped. Bench unchanged. C++: #76, merge `c7ab3380`. Rust: #77, `b85d93bc`. |
| `eddeb1ef` | 2026-12-24 | Separate VALUE_INFINITE from decisive | search | Ported | Ported | `search.cpp`, `search.h`, `thread.cpp`, `types.h`. `is_loss` and `is_mated` are false for `-VALUE_INFINITE`, the asserts reject `+VALUE_INFINITE`, and the call sites that can meet an infinite value test it. No functional change, bench unchanged. C++: #76, merge `c7ab3380`. Rust: #77, `e70525e2`. |
| `0e2171f1` | 2026-12-25 | Update setup-sde action to v7.0, SDE to 10.13.1 | build | Not applicable | Not applicable | Changes only a workflow of Stockfish, which was removed here. Bench unchanged. |
| `22d76427` | 2026-12-25 | Use the accumulator lane type in SIMDTiling | NNUE | Ported | Not applicable | `nnue/simd.h`. The registers per tile are worked out from the accumulator's lane type (`i16`) instead of the weight type, which became `i8` with SFNNv18. No functional change; upstream found the code identical at L1 = 1024, which this network has. C++: #84, merge `b8a38ef8`. The Rust tiles are fixed at 8 vectors of `i16` values in `nnue/simd.rs` and do not depend on the weight type. |
| `ab8e6a6d` | 2026-12-25 | Update default net to nn-36f9fbc7c134.nnue | NNUE | Ported | Ported | `evaluate.h`. Same size (138,360,528 bytes) and architecture as `nn-c4ea7c94357a.nnue`. SHA-256 `36f9fbc7c134e5ab557ab187d80c688d64079380a2994bc875cd9733206df261`. New bench 2753196. C++: #84, merge `b8a38ef8`. Rust: #85, `467c938b`. |
| `081a29c1` | 2026-12-25 | Prefetch more of the weight rows for accumulator updates | performance | Ported | Ported | `nnue/features/full_threats.cpp`, `nnue/features/pp_3wide.cpp`, `nnue/nnue_accumulator.cpp`, `nnue/nnue_common.h`. Each weight row of an accumulator update is prefetched as soon as its index is known: the piece-square rows too, and 256 bytes of every row instead of 64. No functional change, bench unchanged. C++: #84, merge `b8a38ef8`. Rust: #85, `5bb9e9af`. |
| `7974e961` | 2026-12-26 | Check movetime after every iteration | search | Ported | Ported | `search.cpp`, test in `tests/instrumented.py`. The main thread also checks `go movetime` after each iteration: with the root in the tablebases, extending the PV takes time but no nodes, so `check_time()` could notice the limit several iterations late. No functional change, bench unchanged. C++: #93, merge `5040148b`. Rust: #94, `43538335`. |
| `2ff5946d` | 2026-12-26 | Rebuild the universal binary when sources or the net change | build | Ported | Not applicable | `Makefile`. The slices of `ARCH=x86-64-universal` depend on the sources, and the network on `evaluate.h`, so a changed source rebuilds them and a changed default network is fetched again. No functional change, bench unchanged. C++: #93, merge `5040148b`. The Rust engine is built with Cargo. |
| `2ae8ef04` | 2026-12-26 | Base PVMoves on ValueList | search | Ported | Not applicable | `misc.h`, `search.h`, `AUTHORS`. The C++ container of the PV moves reuses `ValueList`. Code structure, no functional change, bench unchanged. C++: #93, merge `5040148b`. The Rust engine keeps its PV in a type of its own (`PvLine`), which this does not concern. |
| `58f7c3bd` | 2026-12-26 | Integrate pyshbench | build | Ported | Not applicable | Adds `scripts/pyshbench.py`, which compares the speed of two engine binaries in pairs until a confidence interval is reached. Not engine code, bench unchanged. C++: #93, merge `5040148b`. No Rust code. |
| `288d1d9f` | 2026-12-26 | Initialize iterValue directly and remove bestPreviousScore | search | Ported | Ported | `search.cpp`, `search.h`, `AUTHORS`. `iterValue` is filled when the best thread is chosen and reset in `SearchManager::clear()`, instead of from `bestPreviousScore` at the start of the next search. No functional change, bench unchanged. C++: #93, merge `5040148b`. Rust: #94, `52515b1b`. |
| `3c56285f` | 2026-12-27 | Use one function for all accumulator updates | performance | Ported | Ported | `nnue/nnue_accumulator.cpp`, `nnue/nnue_common.h`, `nnue/nnue_feature_transformer.h`, `nnue/simd.h`, `nnue/features/*`, `misc.h`. The changed features list the addresses of their weight rows, and one function does every kind of accumulator update. On x86 with SSSE3 the weights are stored with an offset of 128, so that any two rows are added with one unpack and one `maddubs`, whatever their signs; with AVX2 fewer lines of each row are prefetched, and then its next tile. Upstream measured +3.6 % and +4.8 % on 17 AMD Zen 1 to Zen 3 machines, +1.6 % on a Zen 5 and +2.5 % on another machine with AVX-512, and -2.6 % on a Ryzen 7 8745H with AVX-512. No functional change, bench unchanged. C++: #93, merge `5040148b`. Rust: #94, `993ced9f` (comments `113f1eb0`); the row lists are kept in the accumulator stack instead of on the stack, where two lists (9.2 KB) would bring back `___chkstk_ms`, and their capacity is checked once per batch. |
| `bdd7e18e` | 2026-12-27 | Exit on an invalid NumaPolicy value | correctness | Ported | Ported | `engine.cpp`, `AUTHORS`, tests in `tests/instrumented.py`. An invalid `NumaPolicy` was reported, but used at the next change of `Threads`; it is now a critical error that ends the program, like an invalid FEN. Bench unchanged. C++: #93, merge `5040148b`. Rust: #94, `2622425a`. |
| `d0c57b66` | 2026-12-28 | Reorder threat and pawn pair weights to speed up accumulator updates | performance | Ported | Ported | `engine.cpp`, `nnue/features/full_threats.*`, `nnue/features/pp_3wide.*`, `nnue/layers/affine_transform*.h`, `nnue/network.*`, `nnue/nnue_accumulator.cpp`, `nnue/nnue_architecture.h`, `nnue/nnue_common.h`, `nnue/nnue_feature_transformer.h`, `nnue/simd.h`, `types.h`. The weights of a threat or pawn pair as White and Black see it, and of its mirror image, lie next to each other in memory, put in this order while the network is loaded; an update lists the changed rows once, for the side that moved, and finds the other side's rows by flipping bits of the address. The network file is unchanged; the name of the shared network includes the order. Upstream measured +1.9 % (GCC 13.3) and +1.4 % (Clang 23.1) on a Zen 3 with AVX2. No functional change, bench unchanged. C++: #95, merge `ddab9164`. Rust: #96, `02e066ef` (comments and an exhaustive test of the turned rows `0f3cf09c`); the rows of a threat or pawn pair lie in blocks of four aligned to 4,096 bytes, so the address of the other side's row follows by flipping bits within the block. The name of the shared network does not apply: the Rust engine shares no network between processes. |
| `ad93a86e` | 2026-12-28 | Avoid unneeded work when making and searching moves | performance | Ported | Ported | `movegen.cpp`, `nnue/nnue_accumulator.*`, `position.*`, `search.cpp`, `types.h`. Blockers, pinners and checking squares are computed at the first call of `generate()` or `legal()`; the common case of `gives_check()` is tested inline; before a transposition table cutoff the key after most hash moves comes from `prefetch_key()` without making the move; the accumulators store the position key instead of computed flags, so that an accumulator still on the stack is reused when its position is entered again. Upstream measured +0.7 ± 0.3 % on 14 x86-64 servers with GCC 13. No functional change, bench unchanged. C++: #95, merge `ddab9164`. Rust: #96, `77f18a31` (comments and tests `2da476e9`). The plain `do_move`, used outside the search, also computes the check information, so that it is correct for any caller. |
| `2d917461` | 2026-12-28 | Share the single NUMA node fallback between Linux and Windows | correctness | Ported | Not applicable | `numa.h`. If no processor was found (on Windows when `GetNumaProcessorNodeEx` fails, for example under wine 9.0, or on Linux with a readable sysfs that lists no allowed processor), the NUMA configuration stayed empty and the engine crashed at startup; the fallback to a single node now applies in every case. No functional change, bench unchanged. C++: #95, merge `ddab9164`. The Rust engine builds no NUMA configuration: it takes the number of processors from `available_parallelism`, 1 if that fails (`rust/src/engine.rs`), and does not bind threads. |

Everything up to the integrated commit is contained in the C++ engine, and in the Rust engine
with the differences listed in its [description](rust/README.md).

## C++ engine

1. Create a branch from `master`, for example `upstream/2027-01-15`.
2. `git fetch upstream master`, then merge the wanted commit. Do not merge into `master`
   directly. [UPSTREAM_MIGRATION.md](UPSTREAM_MIGRATION.md) says what Nayeem changes and how
   conflicts are solved.
3. The bench must be the one in the newest functional upstream commit. Write it into the
   commit message as `Bench: <nodes>`.
4. Set the states, open a pull request, and merge it after all checks have passed.

## Rust engine

A C++ commit can never be merged into Rust. Port the logic by hand:

1. Port one commit at a time, in the order of Stockfish.
2. After each functional commit, the bench must be the one in its upstream message. This shows
   that the port is right.
3. Compare the result with the C++ engine at the same upstream commit:
   `python3 tests/differential.py <C++ engine> <Rust engine>`.
4. A commit without a functional change must not change the bench. It can still matter for
   speed. If it concerns only C++ or a system that is not supported, it is not applicable.

A commit that changes the network needs new code in both engines and is a task of its own.
The C++ engine is updated first, because it is the reference for the Rust engine.
