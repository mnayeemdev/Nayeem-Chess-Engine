<p align="center">
  <img src="assets/branding/nayeem-chess-engine-logo.png" width="320" alt="Nayeem Chess Engine logo: a shield with a crown, a hooded masked figure and a chess knight above the name of the engine">
</p>

# Nayeem Chess Engine

Nayeem Chess Engine is a free UCI chess engine by Mohamed Nayeem. It is **derived from
[Stockfish][stockfish]** and distributed under the same licence, the
[GNU General Public License version 3](Copying.txt).

The search, the evaluation and the neural network are the work of the
[Stockfish developers](AUTHORS). Nayeem adds its own identity and an optional opening
book, and is **not stronger than Stockfish**: with the default options both search
exactly the same moves.

There are two versions, which search the same. The Rust version is the one with packages: Nayeem
11.2.0 (30 December 2026), which follows Stockfish `2d917461`. 11.1.0 (27 December 2026) followed
Stockfish `081a29c1` with the same network; 11.0.2 (24 December 2026) followed Stockfish `a41917b9`;
11.0.1 (23 December 2026) was a speed update of 11.0.0 (22 December 2026) with the same search, both
at Stockfish `358d1948`. The earlier preview v11.0.0-rc.1 was made at Stockfish `10aa82cd` and
searches like the tag `nayeem-cpp-baseline-20261221`.

| Version | Status | |
| --- | --- | --- |
| **Nayeem 11.2.0 Chess Engine** | Latest release | Written in Rust, in [`rust/`](rust). Stockfish `2d917461` with the network `nn-36f9fbc7c134.nnue`, bench 2753196. [Download][releases] · [Results and limits](docs/rust/README.md) · [Changes](docs/rust/RELEASE_NOTES.md) |
| Nayeem 11.3.0-dev Chess Engine | Development, not released | What builds of `master` report: Stockfish `2f36050f` with the network `nn-68c2eb0df1cd.nnue`, bench 2565935 (#107, #111, #115). No packages; [changes since 11.2.0](docs/rust/RELEASE_NOTES.md). |
| Nayeem 11.1.0 Chess Engine | Previous release | Stockfish `081a29c1` with the same network and bench. [Download](https://github.com/mnayeemdev/Nayeem-Chess-Engine/releases/tag/v11.1.0) |
| C++ engine | Reference and fallback | In [`src/`](src), at Stockfish `2f36050f` (#107, #111, #115). The C++ source of 11.2.0 is `src/` of the tag `v11.2.0` (Stockfish `2d917461`). The C++ source of 11.1.0 is `src/` of the tag `v11.1.0` (Stockfish `081a29c1`). The C++ source of 11.0.2 is tag `nayeem-cpp-baseline-20261224` (Stockfish `a41917b9`). The C++ source of 11.0.0 and 11.0.1 is tag `nayeem-cpp-baseline-20261222` (before: `nayeem-cpp-baseline-20261221`). Build it as described below. |

The Rust version is not faster than Stockfish: built for the same processor (AVX-VNNI), with one
thread the code of 11.2.0 reaches 97.3 % of the speed of official Stockfish `2d917461` on the bench
positions, 98.5 % on 40 positions outside the bench, 95.6 % on endgames and 96.1 % on positions of
real games; Stockfish is built with profile-guided optimization. The packages of 11.2.0 were not
timed. The goal of 1 % more speed than Stockfish (#19) is not reached. 11.1.0 reached 98 %, 100 %,
96 % and 97 % of Stockfish `081a29c1` when it was released, and 98.3 % on the bench positions in the
sessions that measured 11.2.0. On the bench positions, then, Stockfish's commits since `081a29c1`
made it faster than their ports and #97 together made the Rust engine (inferred from these ratios);
the port of `3c56285f`, for example, gained the Rust engine about 0.8 % less than the commit gained
Stockfish. `master` `bcfbd132` (11.3.0-dev), after the sync with Stockfish `f520c97e`, reached
97.3 %, 98.5 %, 95.4 % and 96.2 % of that Stockfish on the same four sets and 97.6 to 98.3 % on four
held-out sets (seventeenth round of #19); `master` at Stockfish `2f36050f` was not measured yet.
11.0.2 reached 95 to 97 % of Stockfish `a41917b9`, whose code had become faster with GCC, which
does not apply to Rust, and 11.0.1 97 to 99 % of Stockfish `358d1948`.
Since 11.0.1 the portable package uses SSSE3 code on processors without AVX2, if the processor
has it, instead of the scalar code of 11.0.0: with one thread 3.4 times as fast in a test on one
computer, where it was selected for the test. 11.0.0 was 3 to 10 % slower than the C++ version
of this project; later versions were not measured against it. In a first match of 1,000 games
with one thread, 11.0.0 scored −4.5 ± 10.5 Elo against the C++ version: not enough games to
exclude a small loss, and no evidence that it is stronger. Nothing is claimed about the strength
of 11.1.0 and 11.2.0: no games were played for it.

11.0.0 was released by decision of the owner without some planned tests: the long match that
could exclude a loss of more than 3 Elo, the tests on AMD processors and on processors without
AVX2, the stability test of 8 hours, and a test in a second chess program (the owner used the
preview in Fritz). 11.0.1 (speed and name), 11.0.2 (Stockfish `a41917b9`), 11.1.0 (Stockfish
`081a29c1`) and 11.2.0 (Stockfish `2d917461`) were released the same way; these tests are still
missing. See [Before a stable release](docs/rust/README.md#before-a-stable-release).

| | |
| --- | --- |
| Based on Stockfish commit | [`2f36050f95eae1cc32ddbf0fc9be7adbbf536a2f`][pin] (`master`; 11.2.0: `2d917461`; 11.1.0: `081a29c1`) |
| Commit date | 2027-01-01 (development version after Stockfish 19) |
| Network | `nn-68c2eb0df1cd.nnue` |
| Bench | 2565935, identical to upstream |

The packages of 11.2.0 were built from Stockfish `2d917461` with the network `nn-36f9fbc7c134.nnue`
and bench 2753196 (C++ source: tag `v11.2.0`). Those of 11.1.0 were built from Stockfish `081a29c1` with the same network and bench
(C++ source: tag `v11.1.0`), those of 11.0.2 from Stockfish `a41917b9`, network
`nn-c4ea7c94357a.nnue`, bench 2812857 (C++ source: tag `nayeem-cpp-baseline-20261224`).

The engine has no graphical board. Use it with a UCI program such as Fritz, ChessBase,
Arena, Cute Chess or En Croissant.

## Features

Everything the pinned Stockfish offers, including NNUE evaluation, multithreading, large
pages, MultiPV, pondering, Chess960, strength limits and Syzygy tablebases.

Added by Nayeem:

| Option | Default | Meaning |
| --- | --- | --- |
| `OwnBook` | `false` | Play moves from an opening book |
| `Book File` | `Nayeem.bin` | Book in PolyGlot `.bin` format, relative to the working directory or the engine |
| `Best Book Move` | `false` | Always play the move with the highest weight, instead of a random one in proportion to the weights |

No book is included. The book is not used in infinite analysis, mate searches and searches
limited to certain moves, or when a position has been repeated. Most GUIs have their own book, which should then be
switched off.

## Building the Rust version

Install [Rust](https://rustup.rs) and Git. On Windows, run this in Git Bash:

```bash
git clone https://github.com/mnayeemdev/Nayeem-Chess-Engine.git
cd Nayeem-Chess-Engine/src
sh ../scripts/net.sh
cd ../rust
cargo build --release --locked
```

The result is `rust/target/release/nayeem.exe`, or `nayeem` on Linux. The
[description](docs/rust/README.md#building) has the options for newer processors.

## Building the C++ version

You need `make`, a C++17 compiler (GCC 9.3 or Clang 11 or later) and an internet
connection for the network.

### Windows

1. Install [MSYS2](https://www.msys2.org) and open the "MSYS2 MINGW64" shell.
2. Install the tools:

   ```bash
   pacman -S --needed git make mingw-w64-x86_64-gcc
   ```

3. Build:

   ```bash
   git clone https://github.com/mnayeemdev/Nayeem-Chess-Engine.git
   cd Nayeem-Chess-Engine/src
   make -j profile-build ARCH=native COMP=mingw
   ```

The result is `src/nayeem.exe`.

### Linux

```bash
sudo apt install git make g++
git clone https://github.com/mnayeemdev/Nayeem-Chess-Engine.git
cd Nayeem-Chess-Engine/src
make -j profile-build ARCH=native
```

### Which ARCH

| Value | For |
| --- | --- |
| `native` | This computer. The build detects what the processor supports. |
| `x86-64-universal` | Any 64-bit Intel or AMD computer, chooses the best code at startup. Use `build` instead of `profile-build`. |
| `x86-64-avx2` | Most computers since about 2013 |
| `x86-64` | Any 64-bit Intel or AMD computer, slowest |

`make help` lists the others.

## Network

The engine needs the network `nn-68c2eb0df1cd.nnue`. `make` downloads it from the
Stockfish servers, checks it against the SHA-256 in its name and embeds it in the
executable. A finished executable needs no other file. The network is not stored in this
repository.

`EvalFile` loads another compatible network. If it cannot be loaded, the engine reports
an error and exits when a search starts, as Stockfish does.

## Using it in Fritz or ChessBase

1. Put `nayeem.exe` in a folder where it can stay, for example `C:\Chess\Nayeem`.
2. In the program choose **Create UCI Engine**, which is in the engine section of the
   menu or the Home tab depending on the version.
3. Select `nayeem.exe`, wait until the name "Nayeem 11.2.0 Chess Engine" appears, or "Nayeem
   Chess Engine" for the C++ version, and confirm.
4. Choose the engine like any other, as opponent or as kibitzer. Set `Hash` and
   `Threads` in its engine parameters.

Windows may warn about an unknown publisher, because the executable is not signed.

If Fritz shows "kN" instead of "kN/s" for the engine, it probably shows the number of nodes
instead of the speed: according to the ChessBase help, a click (Fritz 18) or right-click
(Fritz 19) on that display switches between the two. This was not yet checked in Fritz; if it
does not switch, please report it in #29. The speed that Nayeem reports (`nps`) was checked
and is correct.

To check it without a GUI, start `nayeem.exe` and type `uci`, `go depth 20` and `quit`.

## Tested platforms

For the C++ version. The Rust version is tested on Windows 11 and Linux, x86-64.

| Platform | Status |
| --- | --- |
| Windows 11, x86-64, GCC (MinGW-w64) | Tested |
| Linux, x86-64, GCC | Tested |
| Linux, x86-64, Clang | Tested only by the GitHub workflow |
| Windows, x86-64, Clang | Not working in MSYS2 CLANG64, where linking fails because `libatomic` is missing |
| macOS, Android, ARM, RISC-V, WebAssembly, MSVC, 32-bit and others | Upstream supports them. Not tested here. |

[docs/VALIDATION_REPORT.md](docs/VALIDATION_REPORT.md) has the details.

## Known limitations

- The limits of the Rust version are in its [description](docs/rust/README.md#not-tested).
- Of the chess programs with a board, only Fritz was used, by the owner. Its PGN has 10
  blitz games of the C++ version and 20 of the Rust preview against Stockfish, all ended by
  Fritz with agreed draws. 11.0.0, 11.0.1, 11.0.2, 11.1.0 and 11.2.0 were not run in Fritz, and a
  second program was not tested (#29). All other tests used the UCI protocol directly.
- 11.2.0 does not include the 30 Stockfish commits from 29 December 2026 to 1 January 2027 after
  `2d917461`, up to `2f36050f`, which `master` follows (#107, #111, #115). Seven of them change the
  search: a new network, `nn-68c2eb0df1cd.nnue`, and six changes of the search and the move picker.
  The others are marked "No functional change" upstream. Of these, `d356aa2b` changes the scores
  shown in centipawns and the WDL statistics, upstream measured some as making Stockfish faster,
  and six correct bugs of the C++ engine of 11.2.0: four in sharing, copying and
  loading the network and in a handle left open on Windows, which the Rust engine does not have, the
  hang below, and the acceptance of a `NumaPolicy` with a malformed entry, which the Rust engine of
  11.2.0 shares. 11.1.0 does not include the Stockfish commits after `081a29c1`; one of them,
  `7974e961`, makes a search with `go movetime` run over less often when the root position is in the
  tablebases, and is in 11.2.0.
- Both engines of 11.2.0 hang when `ucinewgame` or `go` follows a search that only `stop` can end:
  the C++ engine after `go infinite`, `go ponder`, `go`, `go mate N` or a clock of the opponent only,
  the Rust engine after the last three. Send `stop` first. `master` corrects it with Stockfish
  `af27ffb2` (#107).
- AVX-512 code is compiled into the universal build but has not been run.
- Books of Nayeem 9.0 to 10.1 (`BookPath`) cannot be read, only PolyGlot books.
- The book misses positions where a pawn could capture en passant but the capture is illegal,
  for example because the pawn is pinned. PolyGlot gives them another key. The engine
  searches in this case.
- The tuning changes of the 2016 versions are not included. See the
  [audit](docs/LEGACY_CUSTOMIZATION_AUDIT.md) for each of them.

## Documentation

- [Rust version: status, results, differences](docs/rust/README.md)
- [Upstream migration and updates](docs/UPSTREAM_MIGRATION.md)
- [Legacy customization audit](docs/LEGACY_CUSTOMIZATION_AUDIT.md)
- [Validation report](docs/VALIDATION_REPORT.md)
- [Review of the migration](docs/PR1_REVIEW.md)
- [Roadmap](docs/ROADMAP.md), [following Stockfish](docs/UPSTREAM_SYNC.md) and
  [measuring](docs/BENCHMARKING.md). The state of the work is in the
  [issues](https://github.com/mnayeemdev/Nayeem-Chess-Engine/issues?q=label%3Aroadmap) and the
  [Project](https://github.com/users/mnayeemdev/projects/7), which is private at the moment.
- [Contributing](CONTRIBUTING.md)
- [UCI commands and options][wiki-uci] in the Stockfish wiki

## Licence and credits

Nayeem Chess Engine is free software under the [GPL version 3](Copying.txt). If you
distribute it, you must include the licence and the complete source code, or a pointer
to it.

Stockfish is by Tord Romstad, Marco Costalba, Joona Kiiski, Gary Linscott and many
contributors, listed in [AUTHORS](AUTHORS). Its networks are trained on
[data of the Leela Chess Zero project][lc0], available under the
[Open Database License][odbl]. The book format comes from PolyGlot by Fabien Letouzey.

[stockfish]: https://github.com/official-stockfish/Stockfish
[releases]: https://github.com/mnayeemdev/Nayeem-Chess-Engine/releases
[pin]: https://github.com/official-stockfish/Stockfish/commit/2f36050f95eae1cc32ddbf0fc9be7adbbf536a2f
[wiki-uci]: https://github.com/official-stockfish/Stockfish/wiki/UCI-&-Commands
[lc0]: https://storage.lczero.org/files/training_data
[odbl]: https://opendatacommons.org/licenses/odbl/odbl-10.txt
