# Following Stockfish

How new commits of [Stockfish](https://github.com/official-stockfish/Stockfish) are found,
judged and brought into the C++ and the Rust engine.

- Integrated commit: `358d194869379c360bc59992efd73783fbd203ee`
- Date and bench: 2026-12-21, 2363272
- Ledger complete up to: `358d1948` (2026-12-21)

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
