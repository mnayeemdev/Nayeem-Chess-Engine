# Rattle prototype: board, attacks, move generation, do/undo and perft

**Status: Not compiled by Rattle. Logic checked with rustc 1.100.1 only.**

This is an experiment, not part of Nayeem Chess Engine's releases. It is the first, small step towards a possible engine for
[Rattle](https://github.com/anthropics/rattle), Anthropic's research-preview compiler and proof system, read at commit
`3237c1496bb7566637d2bacf51c67d8c984d4e56`. Rattle builds programs only for x86-64 Linux, is "not maintained", and asks not to be
used for production. Its compiler has to be bootstrapped from source (32 GiB of memory, four to six hours on 12 cores, by its
README), which was not possible on the computer where this was written. So the code is written in the subset of Rust that Rattle's **Rust dialect** documents, and only
rustc has compiled and run it. Nothing here was compiled, run or proved by Rattle, and nothing here is formally verified.

Whether a whole engine could be built with Rattle, and what blocks it, is in [FEASIBILITY.md](FEASIBILITY.md).

## What exists

Four crates, ported by hand from our Rust engine (`rust/src`), which is derived from Stockfish:

| Crate | Modules | Contents | Lines (of which tests) |
|---|---|---|---|
| `board` | `types`, `bitboard`, `attacks`, `zobrist` | 1. Squares, pieces, moves and bitboards. 2. Attacks of leapers from tables, of sliders by hyperbola quintessence. The Zobrist keys of the C++ engine. | 777 (204) |
| `position` | `position` | 4. Board state, FEN in and out (X-FEN and Shredder castling letters too), `do_move`/`undo_move` with an incremental key, checkers, pinned pieces, the 50 move counter, `verify` (everything against values from scratch) and `snapshot` (every field). | 913 (0) |
| `movegen` | `movegen`, `notation`, `perft`, tests | 3. Legal move generation in the order of the C++ engine, with castling, en passant and promotions. UCI move names. `perft`, `divide` and `checked_perft`. The tests of this crate and of `position`. | 678 (279) |
| `perft` | `main` | The program: UCI-like commands on standard input, output in the C++ engine's format. | 290 |

The program reads these commands:

- `position startpos|fen <FEN> [moves <move>...]`
- `go perft <depth>`: a line `<move>: <count>` for each legal move, an empty line, `Nodes searched: <total>` and an empty line,
  exactly as the C++ engine prints them (with `\n` line ends; the C++ engine built for Windows prints `\r\n`)
- `setoption name UCI_Chess960 value true|false`: castling as "king takes rook", as in the C++ engine
- `d`: the board, `Fen:`, `Key:` and `Checkers:`, in the C++ engine's format. The key is the C++ engine's, which also changes
  with the 50 move counter once it reaches 14
- `verify <depth>`: perft with every check of `checked_perft` at every node
- `uci`, `isready`, `ucinewgame`, `quit`

Standard chess and Chess960 both pass all comparisons below.

## The Rust dialect rules applied

From `rattle/docs/GUIDE.md` ("What is missing"), `rattle/docs/REFERENCE.md`, `rattle/tests/dialect/README.md`,
`rattle/library/std/README.md` and `skills/rattle/SKILL.md` at the commit above.

- **Overflow aborts.** In a `.rs` file, integer overflow, division by zero, a shift by too many bits and a bad index abort. Every
  wrap that the code needs says so: `wrapping_sub` in hyperbola quintessence and `pop_lsb`, `wrapping_mul` and `wrapping_add` in
  the keys, `wrapping_add`/`wrapping_sub` for square steps and the ring of states. Shifts that drop bits are fine in both Rust
  and Rattle, which check only the shift amount. The Cargo profiles turn on `overflow-checks` and `panic = "abort"`, so that
  rustc runs the code under the same rules, also in release builds. Our engine instead masks indices (`s & 63`) to avoid
  bounds checks; here a wrong index aborts instead of reading a wrong entry.
- **Not used:** `unsafe`, `static mut`, `union`, `repr(...)`, `asm!`, `core::arch`, `include_bytes!`, procedural macros, build
  scripts, external crates, `MaybeUninit`, `Cell`, and `cfg` other than `cfg(test)`. So the AVX2 path of `attacks.rs` is left out
  (its scalar path is the one here), and the move list is an initialized array.
- **Tables** are statics, each computed by one call to a `const fn` with `while` loops. The largest, the two 64 x 64 tables, have
  4,096 scalars, below the 65,536 scalars of a table that Rattle's generated proofs refuse
  (`rattle/compiler/proving/proof-terms/README.md`).
  No static reads another one. The rules say `const_eval = True`, since these `const fn`s call the library.
- **Plain loops.** Outside tests there are no closures, iterator chains, `dyn`, match guards or `for` loops, only `while`, `loop`,
  `if` and plain `match` arms, as the Rattle skill advises for later proofs. The move type is a run-time argument, where our
  engine uses a const generic parameter. The opponent's attacks are computed when needed, where our engine caches them in a `Cell`.
- **Small crates.** Each crate has at most 913 lines with its tests, under the guidance of about a thousand lines per crate
  (`skills/rattle/references/large.md`). For that, the keys are in `board` and the tests of `position` in `movegen`.
- **Standard library:** only `String`, `Vec`, `format!`, `println!`, `to_string`, `str::trim`, `stdin().read_line` and
  `process::exit`, and `assert_eq!` in tests, all of which are in the Rattle library's sources.
- **`main`** is `fn main()`, which is valid Rust and the form of Rattle's own dialect tests (`main` may also return a `u8` or a
  `Result`). A `.rs` root makes the crate unconfined, so it may print.

Not done, because rustc would refuse it: `#![targets("x86_64-linux")]` in each crate root. Without it, Rattle's goals must also
hold for a 32-bit `usize`; in the dialect that only matters for proofs, since the checks run at run time.

## The rustc check

From `experimental/rattle` (Git Bash on Windows, or any shell with Cargo):

```sh
cargo fmt --check
cargo clippy --release --all-targets -- -D warnings
cargo test --release        # 20 tests
cargo test                  # the same, unoptimized
cargo build --release       # target/release/perft
```

The tests compare the slider attacks with a naive generator that walks files and ranks, for every square and every subset of the
squares on its lines (1,119,744 cases) and 200,000 random boards; the leaper, line and between tables for all squares; the keys
with five keys printed by the C++ engine's `d`, three of them with a 50 move counter of 14 or more; and run `checked_perft` to depth 3 for 15 of the 18 positions of `tests/perft.sh`
(and to depth 4 for four of them), with the counts that the C++ engine prints. At every node `checked_perft` checks, after each
move, that the incremental key equals the key from scratch and that the checkers, pinned pieces, bitboards and counts equal
values from the board, and after each move is taken back that every field of the position is as before.

## The perft comparison

```sh
python3 tests/perft_check.py --reference <C++ or Rust engine> --prototype <path>/perft
```

It runs the two programs one after the other, never at the same time, on the 20 runs of `tests/perft.sh` (18 positions; it reads them from the script) at the depths of
that script (`--depth-offset N` runs lower, `--standard-only` leaves out Chess960). For each position it compares the whole output
block (630 root move lines in all), line by line in order, and the total with the one that `tests/perft.sh` expects. Then it compares the `Fen:`, `Key:` and
`Checkers:` lines of `d` in each position, after each legal first move and after each legal pair of moves (21,761 outputs).

Results on 2026-12-24, with `perft` built by rustc 1.100.1 (`x86_64-pc-windows-gnu`, release profile above):

| Reference | Positions | Nodes counted by the prototype | Root move lines | `d` outputs | Result |
|---|---|---|---|---|---|
| C++ engine `dev-20261224-66a5dcfb` | 20 runs (7 standard, 13 Chess960) at the depths of `tests/perft.sh` | 13,237,177,237 | 630, all equal | 21,761, all equal | all equal |
| Rust engine `Nayeem 11.0.1` (`rust-4c7b19b7`) | the same | 13,237,177,237 | 630, all equal | 21,761, all equal | all equal |

Each total also equals the one in `tests/perft.sh`. A full run took about three minutes per reference engine; that is the
duration of the test, not a measurement of speed. Two bugs planted in a copy (no capturing underpromotion to a knight; no key for
a new en passant square) each failed unit tests and the comparison: the first by its counts, the second by its keys only.

## What is not verified

- **That Rattle accepts this code.** No Rattle compiler ran. Each rule above comes from Rattle's documentation, not from a build.
- **Proofs.** There are no contracts and no proofs. A proved Rattle build of this code, without contracts, would show only that
  it has no undefined behaviour; it would not show that the counts are right. Nothing here is formally verified.
- **Speed.** Nothing was measured, and nothing may be claimed about the speed of a Rattle build, or of Rattle against Rust or C++.
- **Platforms.** Rattle targets only x86-64 Linux. The rustc check ran on Windows.
- **Scope.** No search, evaluation, NNUE, transposition table, repetition detection, time management or threads.

## Draft commands for a Rattle compiler

The `BUILD.bazel` files and `MODULE.bazel` are drafts, written from Rattle's documentation (`rattle/tests/outside`,
`rattle/tests/runner/stack`, `rattle/bazel/rules.bzl`) and never run. Once a Rattle toolchain has been built from source on x86-64
Linux, the first steps would be, from `experimental/rattle`, after setting the path in `MODULE.bazel`:

```sh
bazel build --nobuild //perft            # the module and the rules load
bazel build //perft:perft.unproved       # unproved O3 build: no guarantees, for testing first
python3 tests/perft_check.py --reference <engine> --prototype bazel-bin/perft/perft.unproved
bazel test //board:board_test //movegen:movegen_test    # tests are proved as well as run
bazel build //perft                      # proved build: fails unless every proof checks
python3 tests/perft_check.py --reference <engine> --prototype bazel-bin/perft/perft
```

Any construct that Rattle refuses would have to be rewritten, and every result above would have to be measured again on that build.

## Open questions about Rattle

These are allowed by the documentation as far as it was read, but no build confirmed them:

- Statics of 4,096 `u64` computed at compile time by a `const fn` with nested `while` loops and calls into the library
  (`attacks.rs`, `zobrist.rs`): time and memory of that evaluation, and whether `const_eval = True` is enough.
- `match` on `i32` constants of another module as patterns (`bitboard::shift`), and on byte literals in `Option<u8>` (FEN parser).
- `u8 as char` casts, `s.wrapping_add(d as isize as usize)` for a negative step (`types::step`), and `&line[start..i]` slicing
  of a `str` at ASCII whitespace (`perft/src/main.rs`).
- Whether the derived `PartialEq` and `Debug` of a struct with `[u8; 64]` fields (`Snapshot`) and `assert_eq!` on it are accepted.
- A `fn critical_error(..) -> !` that calls `std::process::exit`, and `stdin().read_line` in a loop under an unconfined `main`.
- Whether `Option::unwrap_or` exists in Rattle's `core` (not found in its sources; this code doesn't use it).
- Whether the proof of `position` (913 lines, with a `set` function of 208 lines) fits AnTT's step limit.

## Licence

GPL version 3 or later, like the rest of Nayeem Chess Engine; see `Copying.txt` at the top of the repository. The code is derived
from Stockfish by the Stockfish developers (see `AUTHORS`) through our Rust engine, and each source file keeps that notice.
