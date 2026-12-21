# Contributing to Nayeem Chess Engine

Nayeem Chess Engine is derived from [Stockfish][stockfish] and follows it
closely. Where a change belongs depends on what it touches:

- **Search, evaluation, networks, speed**: these are Stockfish code. Please
  contribute improvements to the [Stockfish project][stockfish], which has the
  hardware to test them. They arrive here with the next upstream update.
- **Identity, opening book, documentation, CI of this repository**: open an
  issue or a pull request here.

## Rules for changes in this repository

- Any change that alters the search must state the new `Bench: <nodes>` in the
  commit message. The CI takes the reference value from the latest such line.
- A change to search or evaluation needs a match against the pinned upstream
  under equal conditions, with the number of games and the error margin given.
  More nodes per second or a few won games are not evidence of strength.
- Keep the diff to upstream small, so that updates stay easy. See
  [docs/UPSTREAM_MIGRATION.md](docs/UPSTREAM_MIGRATION.md).
- Keep the Stockfish copyright notices and the [AUTHORS](AUTHORS) list intact.
- C++ code follows the upstream style, `make format` in `src` applies it.

- The Rust engine in `rust/` must search the same as the C++ engine. Its
  [description](docs/rust/README.md) lists the checks.
- [docs/BENCHMARKING.md](docs/BENCHMARKING.md) says how speed and strength are measured.

Before opening a pull request for the C++ engine, run in `src`:

```bash
make -j build ARCH=native
../tests/signature.sh <expected bench>
../tests/perft.sh
../tests/reprosearch.sh
python3 ../tests/nayeem.py ./nayeem
```

By contributing you agree that your contribution is licensed under the
[GNU General Public License version 3](Copying.txt).

[stockfish]: https://github.com/official-stockfish/Stockfish
