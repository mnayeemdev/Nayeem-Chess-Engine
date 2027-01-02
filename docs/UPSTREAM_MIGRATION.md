# Upstream migration and updates

How Nayeem Chess Engine was moved to current Stockfish in December 2026, and how to
repeat the update later.

## Pinned upstream

| | |
| --- | --- |
| Repository | https://github.com/official-stockfish/Stockfish, branch `master` |
| Commit | `2f36050f95eae1cc32ddbf0fc9be7adbbf536a2f` |
| Commit date | 2027-01-01 23:48:10 +0100 |
| Subject | Judge eval gains of quiets relative to their siblings |
| Bench | 2565935, from the pin itself |
| Network | `nn-68c2eb0df1cd.nnue` |

This is a development version newer than Stockfish 19, not a release. The migration of
21 December 2026 pinned `10aa82cd333ff871131e6f5f679ae766868ec93f` (2026-12-20, bench
2253975), the tip of `master` at that time. The update of 22 December 2026 moved the pin to
`358d1948`, the tip of `master` that day. The update of 24 December 2026 moved it to `a41917b9`,
the tip of `master` that day, with the network `nn-c4ea7c94357a.nnue`. After the release of
11.0.2 the pin moved to `3d0c5c22`, the tip of `master` on 24 December 2026, with the same
network and bench, and then to `eddeb1ef`, the tip of `master` later that day, again with the
same network and bench. On 25 December 2026 it moved to `081a29c1`, the tip of `master` that
day, with the network `nn-36f9fbc7c134.nnue` and bench 2753196, the Stockfish of 11.1.0. On
29 December 2026 it moved to `bdd7e18e`, the tip of `master` on 27 December, and then to
`2d917461`, the tip of `master` on 28 December, with the same network and bench, the Stockfish of
11.2.0. On 31 December 2026 it moved to `69c51ed5`, the tip of `master` that day, with the network
`nn-68c2eb0df1cd.nnue` and bench 2753049, and on 2 January 2027 to `f520c97e`, the tip of `master`
on 1 January in the morning, with the same network and bench 2828018, and then to `2f36050f`, the
tip of `master` at the end of 1 January, with the same network and bench 2565935. See
[UPSTREAM_SYNC.md](UPSTREAM_SYNC.md).

The previous baseline was Stockfish `a0fca67d` of 31 July 2021. See
[LEGACY_CUSTOMIZATION_AUDIT.md](LEGACY_CUSTOMIZATION_AUDIT.md).

## What was done

1. **Backup.** The old state is `8eeff5631d2b4d79127ce52f4ed0d78601b7b5f9`. It is an
   ancestor of the migration branch, so it stays reachable after a merge.
2. **Merge.** The repository had no common history with Stockfish, and its code was
   an incomplete copy without functional changes. There was nothing to rebase, so the
   pinned commit was merged with `--allow-unrelated-histories` and its tree taken as
   is. The merge commit has exactly the tree of the pinned commit:

   ```bash
   git diff 10aa82cd333ff871131e6f5f679ae766868ec93f a3be4a5d   # prints nothing
   ```

   This keeps the history and authorship of Stockfish, and gives later updates a
   common ancestor.
3. **Nayeem changes**, one commit each: identity, opening book, CI and tests,
   documentation.

The directory `Srcs/` is replaced by the upstream layout with `src/`, `tests/` and
`scripts/`. No old engine source remains in the tree.

## Differences to upstream

To list them at any time:

```bash
git diff --stat 2f36050f95eae1cc32ddbf0fc9be7adbbf536a2f HEAD
```

| Files | Change |
| --- | --- |
| `src/misc.cpp`, `src/uci.cpp` | Engine name, author and help text |
| `src/Makefile`, `.gitignore` | Executable name `nayeem`, `book.cpp` added |
| `src/book.cpp`, `src/book.h` | New, PolyGlot opening book |
| `src/engine.cpp`, `src/engine.h` | Book options and probing before a search |
| `src/search.cpp`, `src/search.h` | One block in `start_searching()` and one field in `LimitsType` for the book move |
| `tests/*.sh`, `tests/instrumented.py` | Executable and engine name |
| `tests/nayeem.py` | New, UCI and book tests |
| `.github/`, `README.md`, `CONTRIBUTING.md`, `AUTHORS`, `docs/` | Nayeem project files |

Search, evaluation, move generation, time management, threading and networks are not
changed. The C++ namespace is still `Stockfish` and the file headers are the original
ones.

### Workflows

All upstream workflows were removed. `stockfish.yml` and `official_release.yml` need
write permission to create releases, and `upload_binaries.yml` adds files to them.
`codeql.yml` runs on its own and needs permission to write security results. The others
only run when `stockfish.yml` calls them. `.github/workflows/nayeem.yml` replaces them.
It has a read-only token, uses no secrets and publishes nothing.

## Updating to a newer Stockfish

Start from a clean, up to date `master`.

```bash
# once per clone
git remote add upstream https://github.com/official-stockfish/Stockfish
gh repo set-default mnayeemdev/Nayeem-Chess-Engine

# 1. pin
git fetch upstream master
PIN=$(git rev-parse upstream/master)
git show -s --format='%H %cI %s' $PIN

# 2. merge on a branch
git switch -c update/stockfish-$(git show -s --format=%cs $PIN) master
git merge --no-ff $PIN
```

The `gh repo set-default` line matters. Without it the GitHub CLI picks the remote named
`upstream`, and `gh pr create` would address the pull request to the Stockfish project.

3. **Resolve conflicts.**
   - `README.md`, `CONTRIBUTING.md`: keep the Nayeem version.
   - `.github/workflows`, `.github/ci`: delete the upstream files again. Check for new
     ones, which merge without a conflict: `git ls-files .github`.
   - `AUTHORS`: take the new upstream list below the Nayeem section.
   - `src/`: keep the upstream code and reapply the changes from the table above.
4. **Find the reference bench.** It is in the last upstream commit that has one:

   ```bash
   git log $PIN --format=%B | grep -m 1 -E '^Bench: [0-9]+'
   ```

   Put the same line into the message of the merge commit, the CI looks for it.
5. **Build and test.**

   ```bash
   cd src
   make clean && make -j build ARCH=native
   ../tests/signature.sh <bench>     # must match, there are no functional changes
   ../tests/perft.sh
   ../tests/reprosearch.sh
   python3 ../tests/nayeem.py ./nayeem
   python3 ../tests/instrumented.py --none ./nayeem
   ```

   `make` downloads the network that the new version needs.
6. **Check the difference** with `git diff --stat $PIN HEAD`. Only the files in the
   table above should be listed.
7. **Update** the pin in this file and in `README.md`, open a pull request, and wait
   for the CI.

A bench that differs from upstream means that a merge conflict was resolved wrongly, or
that a functional change was added. Find out which before going on.

### Changing the search or evaluation

If Nayeem ever gets its own search or evaluation change, the bench will differ from
upstream by design. State the new value in the commit, and test the change against the
pinned upstream in a match with paired openings, equal hardware, network and time
control. Improvements are usually worth a few Elo, and tens of thousands of games are
needed to see them.
