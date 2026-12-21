# Validation report

Results for the migration to Stockfish `10aa82cd333ff871131e6f5f679ae766868ec93f`, from
21 December 2026. There were two rounds of tests:

- **Round 2** was run for the [review of the pull request](PR1_REVIEW.md) with the final
  engine code, commit `cab4c1eb`. Later commits of the pull request change only
  documentation. These are the results to rely on.
- **Round 1** was run during the migration with the engine code of commit `28f4db16`. It is
  kept for the comparisons that were not repeated.

Since round 1 the engine code changed in two places, both only for the opening book: it is
not used with `searchmoves`, and it credits the increment in `nodestime` mode.

## Result

- Nayeem searches **exactly like the pinned Stockfish** with default options. The bench
  signature is the same in every build, and the complete search output was the same in
  400 of 400 test searches of each round.
- All functional tests passed on Windows and Linux.
- There is **no evidence of any strength difference** to Stockfish, and none is expected.
  No search or evaluation change was made.

## Environment

| | |
| --- | --- |
| Processor | Intel Core i9-14900HX, 24 cores, 32 threads. AVX2, BMI2 and AVX-VNNI, no AVX-512. |
| Windows | Windows 11 Home, build 26300. MSYS2 with GCC 16.2.0 (MinGW-w64). |
| Linux | Ubuntu 26.04 in WSL 2, GCC 15.2.0 |

The build system detected `x86-64-avxvnni` as the native architecture on both.

## Round 2: results with the final code

| Test | Windows | Linux |
| --- | --- | --- |
| Bench, reference 2253975 from upstream commit `7021e3fc` | 2253975, `profile-build`, `native` | 2253975, `build`, `native`, `-Werror` |
| `tests/nayeem.py`, 25 UCI, book and harness tests | 25 of 25 | 25 of 25 |
| `tests/perft.sh`, 7 standard and 13 Chess960 positions | 20 of 20 | 20 of 20 |
| `tests/reprosearch.sh`, 20 node limits | Pass | Pass |
| `tests/instrumented.py --none`, 104 upstream tests including Syzygy | Not run | 104 of 104 |
| Thread sanitizer: upstream tests | Not run | 104 of 104, no reports |
| Thread sanitizer: `nayeem.py TestBook` | Not run | 13 of 13, no reports |
| Undefined behaviour sanitizer: upstream tests | Not run | 104 of 104, no reports |
| Undefined behaviour sanitizer: `nayeem.py TestBook` | Not run | 13 of 13, no reports |
| Search output compared with the pinned Stockfish | Not run | 0 of 400 searches differ |
| Random damaged books | Not run | 1067 books, 3435 book moves and 12570 searches, only legal moves, no crashes |

The sanitizer runs used `TSAN_OPTIONS=halt_on_error=1` and
`UBSAN_OPTIONS=halt_on_error=1:print_stacktrace=1`.

That the tests can fail was checked with engines that were broken on purpose:

| Planted defect | Tests before the review | Tests now |
| --- | --- | --- |
| Signed overflow after a book move, undefined behaviour sanitizer | Passed | Fail |
| Data race after a book move, thread sanitizer | One of six failed | Fail |
| No check of the size of the book file | Passed | Fail |

On Linux `perft.sh` was started through a copy that calls `expect` by name, because
`/usr/bin/expect` was not installed there.

## Round 1: earlier results

These were reported with the first version of the pull request and not repeated, unless
they are listed above.

| Engine | System | ARCH | Type | Bench |
| --- | --- | --- | --- | --- |
| Stockfish, pinned and unmodified | Linux | `native` | `build` | 2253975 |
| Stockfish, pinned and unmodified | Windows | `native` | `profile-build` | 2253975 |
| Nayeem | Linux | `native`, `-Werror` | `build` | 2253975 |
| Nayeem | Windows | `native` | `profile-build` | 2253975 |
| Nayeem | Windows | `x86-64-universal` | `build` | 2253975 |

The network `nn-f12a5c2e781c.nnue` was downloaded by the upstream script, which checks its
SHA-256.

The universal build chose the `x86-64-avxvnni` code on this processor. Its other variants,
including all AVX-512 code, were compiled but **not run**. The Windows executables need no
DLLs other than those of Windows.

A build with Clang 23 on Windows (`x86-64-avx2`, `-Werror`) **did not complete**. All
source files compiled without warnings, but linking failed with `unable to find library
-latomic`, which the MSYS2 CLANG64 environment does not provide.

**Correction:** the first version of this report said that the book tests ran under both
sanitizers with no reports. The test program did not look for reports, so this was not
established. Round 2 does establish it.

## What the tests cover

`tests/instrumented.py` is the upstream test program. Only the expected engine name was
changed in it.

What `tests/nayeem.py` covers:

| Area | Checks |
| --- | --- |
| Handshake | `uci`, `isready`, engine name and author, options and their defaults, exit code of `quit` |
| Moves | Castling, en passant, promotion and underpromotion, Chess960 castling |
| Searches | Fixed depth three times with equal results, fixed time, clock, fixed nodes |
| Control | `stop` during `go infinite` with 1 and 4 threads, `ponderhit` and `stop` while pondering, repeated `ucinewgame` |
| Options | `Hash`, `Threads` 8, `MultiPV` 3, `UCI_ShowWDL`, `Skill Level`, `UCI_LimitStrength`, `Clear Hash` |
| Ends | Stalemate, mate in one |
| Network | The default network is reported. With a missing network the engine prints an error, returns no move and exits with a failure code, as Stockfish does. |
| Book | See below |
| Harness | A fake engine that crashes, hangs, or prints a sanitizer report makes the tests fail |

### Opening book

The hash keys were checked against the nine published test positions of the PolyGlot
format. They use 51 of the 781 random numbers. The complete table is checked against that
of Stockfish 5. Further tests cover castling in both notations, promotions, en passant,
selection by weight (400 draws at 3 to 1), best move selection, moves with weight zero,
illegal moves and impossible promotions, unknown and repeated positions, missing, empty,
truncated and unsorted files, relative paths, `searchmoves`, `go infinite`, `go mate`,
pondering, changes of options while pondering, and games that alternate between book moves
and searches with four threads.

## Round 1: comparison with the pinned Stockfish

### Search output

200 random positions of the opening set `UHO_Lichess_4852_v1`, each with `go depth 13` and
`go nodes 150000`, one thread. All `info` lines and the best move were compared, without
the time-dependent fields. 6250 lines compared, **0 of 400 searches differed**. Round 2
repeated this with 200 other positions and the same result.

### Speed

Windows, profile-guided builds with the same compiler, alternating order.

| Setting | Stockfish | Nayeem |
| --- | --- | --- |
| `bench`, 1 thread, one performance core, 10 runs each | 1 314 418 ± 92 711 nodes/s | 1 333 033 ± 54 576 nodes/s |
| `bench 256 8 16`, 8 threads, 3 runs each | 5.78 to 6.01 million nodes/s | 5.62 to 6.10 million nodes/s |

The ± values are standard deviations. The paired difference with one thread is
+1.7 % ± 3.5 % (95 %), so no difference was measured.

### Match

| | |
| --- | --- |
| Runner | fastchess `89461602`, the version used by the upstream CI |
| Conditions | 2 s + 0.02 s, 1 thread, 16 MB hash, same network, same machine and compiler, 12 games at a time |
| Openings | 100 random positions of `UHO_Lichess_4852_v1`, each played with both colours |
| Games | 200 |
| Nayeem won, lost, drew | 55, 49, 96 |
| Pairs (0, ½, 1, 1½, 2 points) | 0, 24, 48, 26, 2 |
| Difference | +10.4 ± 25.9 Elo (95 %) |
| Problems | None. All games ended normally, without crashes, illegal moves or losses on time. |

The interval includes zero. The two engines search identically, so the deviation is
chance. The match shows that Nayeem plays complete games reliably. It is **not** evidence
of a gain in strength.

## Use in a GUI

The owner reported that Nayeem loaded in Fritz and drew two games against a Stockfish build
of 13 December 2026. This shows that basic operation in a GUI works. It says nothing about
strength: two games are far too few, and the opponent was not the pinned version.

## GitHub workflow

`.github/workflows/nayeem.yml` builds and tests Nayeem on Linux with GCC and Clang and on
Windows with GCC. Two more jobs run the upstream tests and the book tests under the thread
and the undefined behaviour sanitizer. The results are the checks of the pull request. This
report covers local runs only. The plain `x86-64` build and the Linux Clang build are tested
only by the workflow, and `profile-build` and `x86-64-universal` only locally.

## Not validated

- Use in a GUI beyond the two games in Fritz mentioned above.
- Large real opening books. All books were small and generated.
- Processors other than the one above, 32-bit, ARM, macOS and all other platforms.
- AVX-512 code.
- Long time controls, large hash sizes, more than 8 threads, several NUMA nodes.
- Syzygy tables beyond the small set used by the upstream tests.
- The excluded search changes of 2016. They were not ported, so there was nothing to
  measure. See the [audit](LEGACY_CUSTOMIZATION_AUDIT.md).

## Reproducing the results

```bash
cd src
make -j build ARCH=native
../tests/signature.sh 2253975
../tests/perft.sh
../tests/reprosearch.sh
python3 ../tests/nayeem.py ./nayeem
python3 ../tests/instrumented.py --none ./nayeem
```

With a sanitizer, here for threads, or `undefined` instead of `thread`:

```bash
CXXFLAGS="-O2 -fno-inline" make -j build ARCH=x86-64-avx2 sanitize=thread debug=yes optimize=no
export TSAN_OPTIONS=halt_on_error=1 UBSAN_OPTIONS=halt_on_error=1:print_stacktrace=1
python3 ../tests/instrumented.py --sanitizer-thread ./nayeem
python3 ../tests/nayeem.py ./nayeem TestBook
```

If the thread sanitizer stops with "unexpected memory mapping", put `setarch -R` in front of
the test commands.

The shell scripts need `expect`. On Windows run them in the MSYS2 MINGW64 shell.

The match, with the engine and the unmodified Stockfish built the same way:

```bash
fastchess -rounds 100 -games 2 -repeat -concurrency 12 \
  -openings file=UHO_Lichess_4852_v1.epd format=epd order=random -srand 20261221 \
  -engine name=nayeem cmd=./nayeem -engine name=upstream cmd=./stockfish \
  -each proto=uci tc=2+0.02 option.Hash=16 option.Threads=1 -report penta=true
```
