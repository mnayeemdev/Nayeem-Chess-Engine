# Upstream ledger

Every Stockfish commit after the pinned baseline gets one line here, with a decision for
the C++ engine and one for the Rust port.

- Baseline: `10aa82cd333ff871131e6f5f679ae766868ec93f` (2026-12-20), bench 2253975
- Reviewed up to: `358d1948` (2026-12-21)

| Status | Meaning |
| --- | --- |
| **Ported** | Contained in this repository and tested. Give the commit. |
| **Pending** | Relevant and not yet contained |
| **Not applicable** | Does not concern this engine. Give the reason. |

For the Rust port, everything in the baseline itself is still **pending**, because no Rust
code exists. It is tracked by the gates in the [plan](PORT_PLAN.md), not here.

## Commits

| Upstream | Date | Subject | Bench | Files | C++ | Rust | Note |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `7323f328` | 2026-12-21 | Simplify Stockfish installation on Android | unchanged | release workflows | Not applicable | Not applicable | Changes only the release workflows of Stockfish, which were removed here |
| `468ae11e` | 2026-12-21 | Hindsight depth increase for a record eval gain | 2363272 | `search.cpp`, `search.h` | Pending | Pending | Changes the search and the reference bench |
| `358d1948` | 2026-12-21 | Remove a redundant condition | unchanged | `search.cpp` | Pending | Pending | |

## Keeping it up to date

```bash
git fetch upstream master
# commits that are not in the ledger yet, oldest first
git log --reverse --format='%h %cs %s' 358d1948..upstream/master
# files and bench of one of them
git show --stat --format='%B' <commit>
```

1. Add a line for each commit, in upstream order, also for those that are not applicable.
2. Update "Reviewed up to".
3. The C++ engine takes upstream commits by merging, see
   [UPSTREAM_MIGRATION.md](../UPSTREAM_MIGRATION.md). After a merge, set all merged commits
   to **Ported**.
4. For Rust, port functional commits one at a time and in order. After each one the bench
   must be equal to the bench in the upstream commit message. This shows that the commit
   was ported correctly.
5. A commit without a functional change must leave the bench as it is. It may still matter
   for speed. If it only concerns C++ or a platform that is not supported, it is not
   applicable.
