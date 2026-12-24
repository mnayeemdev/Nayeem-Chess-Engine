# Working on this repository

Nayeem Chess Engine is derived from Stockfish (GPL version 3). `src/` is the C++ engine and the
reference, `rust/` is the Rust engine, which must search exactly the same.

## Tasks

The issues are the task list, the GitHub Project "Nayeem Chess Engine — Development Roadmap"
shows their state. For each task:

1. Take an issue with the status Ready whose dependencies are Done.
2. Read the code it concerns, and measure the baseline if it is about speed or strength.
3. Set the issue to In Progress.
4. Work on a branch for this issue only.
5. Run its acceptance checks and write the results into the issue or pull request.
6. Open a pull request that links the issue, and set it to In Review.
7. Set it to Done only after the merge, when every acceptance criterion is verified. An open
   or closed pull request is not enough.

Experiments stay in their own branches. Write down hypothesis, baseline, change, measurements
and conclusion, also if the experiment failed. Reject regressions, do not hide them.

## Checks

```bash
# C++, in src/
make -j build ARCH=native && ../tests/signature.sh <bench> && python3 ../tests/nayeem.py ./nayeem
# Rust, in rust/. The network must be in src/, "sh ../scripts/net.sh" in src/ gets it.
cargo fmt --check && cargo clippy --release --all-targets -- -D warnings && cargo test --release
python3 ../tests/nayeem.py target/release/nayeem
python3 ../tests/differential.py <C++ engine> target/release/nayeem
```

## Rules

- `Bench: <nodes>` in a commit message is the reference for the CI, which takes the latest one.
  It is 2812857 (Stockfish eddeb1ef) until a new Stockfish commit is integrated.
- Investigate a difference between the engines. Do not change the expected result.
- Never merge a C++ commit of Stockfish into the Rust code, port it by hand.
  See docs/UPSTREAM_SYNC.md.
- No claims about speed or strength without measurements. See docs/BENCHMARKING.md.
- Keep the copyright notices, AUTHORS and the credit for Stockfish.
- Never commit networks, executables, tablebases, books or credentials.
- `gh` needs `--repo mnayeemdev/Nayeem-Chess-Engine`, because `upstream` is Stockfish.
- Merge with merge commits. No force-push, no replaced tags.
