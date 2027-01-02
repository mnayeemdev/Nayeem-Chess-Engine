# Roadmap

The goal is a reliable engine derived from Stockfish which follows the official development,
with a Rust version that is proven to be equal, and improvements that are measured.

The live state is in the [issues][issues] and in the Project [Nayeem Chess Engine — Development
Roadmap][project], not in this document. The Project is private at the moment, the issues are
public.

## Milestones

There are no dates, because no schedule has been agreed.

| Milestone | Content |
| --- | --- |
| C++ baseline | Stockfish `10aa82cd` with the opening book and the identity of Nayeem, tag `nayeem-cpp-baseline-20261221`. Updated to Stockfish `358d1948`, tag `nayeem-cpp-baseline-20261222`. Updated to Stockfish `a41917b9` with the network `nn-c4ea7c94357a.nnue` (#54), tag `nayeem-cpp-baseline-20261224`. Since 25 December 2026 at Stockfish `081a29c1` with the network `nn-36f9fbc7c134.nnue` (#83, #84), no baseline tag; it is the C++ source of 11.1.0, `src/` of the tag `v11.1.0`. Since 29 December 2026 at Stockfish `bdd7e18e` (#93) and then `2d917461` (#95) with the same network and bench (#89); it is the C++ source of 11.2.0, `src/` of the tag `v11.2.0`. Since 31 December 2026 at Stockfish `69c51ed5` with the network `nn-68c2eb0df1cd.nnue` and bench 2753049 (#107). Since 2 January 2027 at Stockfish `f520c97e` with the same network and bench 2828018 (#111), and then at `2f36050f` with the same network and bench 2565935 (#115) |
| 11.0 Rust Preview | Complete engine in Rust, equal to the baseline, for public testing. Published as v11.0.0-rc.1 |
| 11.0 | Released as v11.0.0 on 22 December 2026 by decision of the owner, with the long match, #17, #28 and the second program of #29 deferred. [State of the conditions](rust/README.md#before-a-stable-release) |
| 11.0.1 | Released as v11.0.1 on 23 December 2026 by decision of the owner: speed update with the same search and SSSE3 code for processors without AVX2 (#46, #47, #50). The same tests are deferred as for 11.0 |
| 11.0.2 | Released as v11.0.2 on 24 December 2026 by decision of the owner: Stockfish `a41917b9` with the network `nn-c4ea7c94357a.nnue` in both engines (#52, #54, #55, #63). The same tests are deferred as for 11.0 |
| 11.0.3-dev | Development version of `master` between 11.0.2 and 11.1.0 (#68): newer Stockfish commits (#64), a reliable Windows CI (#66) and measured speed work (#19). Never released under this number; it became 11.1.0 |
| 11.1.0 | Released as v11.1.0 on 27 December 2026 by decision of the owner (#91): Stockfish `081a29c1` with the network `nn-36f9fbc7c134.nnue` in both engines (#67, #70, #76, #77, #84, #85), with the fixes of the three bugs of 11.0.2 (#64), the vertical tab in UCI input (#71) and the speed changes of the sixth and seventh rounds of #19. The goal of #19, 1 % faster than Stockfish, is not reached. The same tests are deferred as for 11.0 |
| 11.2.0 | Released as v11.2.0 on 30 December 2026 at the request of the owner (#102): Stockfish `bdd7e18e` and `2d917461` in both engines with the same network and bench (#89, #93 to #96), and fewer page faults in the Rust engine's searches (#97). Builds of `master` before it reported 11.2.0-dev (#99). The goal of #19, 1 % faster than Stockfish, is not reached. The same tests are deferred as for 11.0 |
| 11.3.0-dev | Development version of `master` after 11.2.0 (#104). Not released, no packages |
| Later | Newer Stockfish commits in both engines, measured improvements of speed (#19). Strength experiments against Stockfish (#78) stay on experiment branches until a match has shown a gain |

## Workstreams

| | |
| --- | --- |
| A. C++ baseline and branding | The reference stays available and can be built |
| B. Stockfish updates | [Every upstream commit](UPSTREAM_SYNC.md) gets a decision |
| C. Rust implementation | [Equal results](rust/README.md) are more important than speed |
| D. Performance | [Measured](BENCHMARKING.md) before and after, without changing the search |
| E. Playing strength | Only with [controlled matches](BENCHMARKING.md#strength); a target of +19.5 Elo against Stockfish is open (#78): in three rounds on 25 December 2026 two candidates were rejected by sequential tests and a third did not reach the gate for one |
| F. Quality and releases | CI, sanitizers, packages, tests in chess programs |
| G. Community | Forum, reports, announcements |

## How an issue moves

| Status | Meaning |
| --- | --- |
| Backlog | Known, not prepared, or its dependencies are open |
| Ready | Everything that is needed exists |
| In Progress | Somebody works on it in a branch |
| In Review | A pull request is open |
| Blocked | Waits for a decision, access or hardware. The issue says for what. |
| Done | Merged, and all acceptance criteria are verified with the evidence in the issue |

A pull request that is open, or closed without merging, does not make an issue Done. Neither
does a document or a branch. [CLAUDE.md](../CLAUDE.md) has the steps for a session with Claude
Code.

## Rollback

Published tags and packages are never replaced. If a release has a serious problem, mark it on
its page, point to the version before it, and publish a corrected version with a new number.
The C++ engine at `nayeem-cpp-baseline-20261221` is the fallback for the published preview
v11.0.0-rc.1, the one at `nayeem-cpp-baseline-20261222` for 11.0.0 and 11.0.1, the one at
`nayeem-cpp-baseline-20261224` (Stockfish `a41917b9`) for 11.0.2, the one in `src/` of the tag
`v11.1.0` (Stockfish `081a29c1`) for 11.1.0, and the one in `src/` of the tag `v11.2.0` (Stockfish
`2d917461`) for 11.2.0.

[issues]: https://github.com/mnayeemdev/Nayeem-Chess-Engine/issues?q=label%3Aroadmap
[project]: https://github.com/users/mnayeemdev/projects/7
