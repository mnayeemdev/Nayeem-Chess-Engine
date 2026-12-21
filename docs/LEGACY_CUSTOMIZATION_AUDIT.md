# Legacy customization audit

What the Nayeem Chess Engine contained before the December 2026 migration, where
it came from, and what happened to each customization.

The audited state is commit `8eeff5631d2b4d79127ce52f4ed0d78601b7b5f9`, the tip of
`master` before the migration, together with the 62 commits before it. All of it
remains in the Git history.

## Summary

- The engine at the tip of `master` had **no functional customization**. It was
  Stockfish of 31 July 2021 with replaced file headers. It reported itself as
  "Stockfish" and could not be compiled.
- Earlier versions, 5.1 to 10.1 from 2016 and 2017, did contain custom code. The
  upload of August 2021 replaced all of it.
- One of those features, the opening book, is ported. The others are provided or
  superseded by upstream, or are excluded.
- No match results or other strength measurements were found in the repository, so
  this audit makes **no claim that any legacy change gained or lost strength**.

## Method

The repository was built from file uploads and shares no commits with Stockfish, so
ancestry cannot be read from Git. Instead every source file was compared, ignoring
line endings and the leading comment block, with the same file in each upstream commit
of the relevant period. The commit with the fewest differing lines is the baseline.

"Confirmed" below means that the files are identical. "Inferred" means that the commit
is the closest match, and that the remaining differences are the customizations plus
possibly some upstream changes from neighbouring dates.

Whether a constant ever existed upstream was checked by searching the upstream history
for the text (`git log -S`), from 2015 to 2017 for the search and evaluation constants.

## Baselines

| Nayeem version | Commit | Closest upstream commit | Differing lines | Status |
| --- | --- | --- | --- | --- |
| 5.1 (2016-05-04) | `f782b733` | `3487eb9f` (2016-05-01) | 1639 | Inferred |
| 6.0 (2016-05-21) | `5c5ce2e8` | `71bfbb22` (2016-05-20) | 493 | Inferred |
| 7.0 (2016-06-22) | `aad7bcaf` | `7d2a79f0` (2016-06-10) | 1735 | Inferred |
| 8.0 (2016-07-27) | `e04a4c2e` | `7d2a79f0` (2016-06-10) | 1833 | Inferred, with later upstream patches |
| 9.0 (2016-08-12) | `2765be4c` | `8abb9845` (2016-08-10) | 451 | Inferred, 32 of 41 files identical |
| 10.0 (2016-10-10) | `c5ea5eef` | `fdf3a51c` (2016-10-10) | 27 | Inferred, 36 of 39 files identical |
| 10.1 (2017-01-15) | `073a10b4` | `de02768a` (2017-01-13) | 445 | Inferred, 30 of 39 files identical |
| **Tip (2021-08-04)** | `8eeff563` | **`a0fca67d` (2021-07-31)** | **0** | **Confirmed**, 44 of 44 files identical |

The counts cover C++ sources and headers and include files that exist only in Nayeem.
For 10.0 and 10.1 several neighbouring upstream commits are equally or almost equally
close, so the exact commit is less certain than the date.

The confirmed baseline in full is `a0fca67da4c5ae21bcc783acc03f3da2a6fbcd80`, "CMH Pruning
Tweak", between Stockfish 14 (July 2021) and 14.1 (October 2021).

## State of the 2021 tip

| Finding | Evidence |
| --- | --- |
| No code changes | The only differences to `a0fca67d` are the comment headers. The `Makefile` is byte-identical apart from line endings. |
| Could not be built | Compiling stops with `position.h:21:10: fatal error: nnue/nnue_accumulator.h: No such file or directory`. `nnue/evaluate_nnue.*`, `nnue/features/`, `nnue/layers/` and `incbin/` are missing. `evaluate_nnue.*` was uploaded and deleted again in `642071ab` and `f23b693c`, and the other NNUE files are not in the directory that the includes expect. |
| Branding lost | `engine_info()` returns "Stockfish". |
| Copyright notices removed | All 44 files had the notice of the Stockfish developers replaced by "Copyright (C) 2013-2021 Mohamed Nayeem". `AUTHORS` named three people and no Stockfish contributor. |

The last point matters beyond tidiness: the GNU GPL requires that existing copyright
notices are kept. The migration restores them.

## Customizations and disposition

Dispositions: **Ported**, **Upstream** (already provided), **Superseded**,
**Incompatible** (would need a redesign), **Excluded** (pending validation).

### Identity

| Customization | Versions | Location | Disposition |
| --- | --- | --- | --- |
| Name "Nayeem" and author in the UCI handshake | 5.1 to 10.1 | `misc.cpp` | **Ported** as "Nayeem Chess Engine", with Stockfish named in `id author` |
| Executable name `Nayeem` | 5.1 to 10.1 | `Makefile` | **Ported** as `nayeem` |
| Website, address and processor count lines at startup | 5.1 to 10.1 | `misc.cpp` | **Superseded**. The lines after `id author` were not valid UCI. Thread and NUMA information is printed by upstream. |
| Authors Mohamed Nayeem, King Asad, St Peter | all | `AUTHORS` | **Ported**, above the restored Stockfish list |

### Opening books

| Customization | Versions | Location | Disposition |
| --- | --- | --- | --- |
| PolyGlot book, options `OwnBook`, `Book File`, `Best Book Move` | 5.1 | `book.cpp`, `search.cpp` | **Ported**, rewritten and off by default |
| TZBook, options `BookPath`, `Book Move2 Probability` | 9.0, 10.1 | `tzbook.cpp`, `search.cpp` | **Incompatible** |

The PolyGlot format has its own published hash keys, so it is independent of engine
internals. Upstream had supported it until `f4dcec0b` (2014). In 5.1 the search asked
for the option "Best Book Line" although it was registered as "Best Book Move", so the
option had no effect. The port fixes this.

TZBook files are indexed by the Zobrist keys of 2016 Stockfish and store moves as
positions in a list sorted by the internal move encoding. Both have changed, so current
Stockfish code cannot read them. Supporting them would need an emulation of the old key
and move generation, and there is no such file in the repository to test with. Its
behaviour of leaving the book instead of repeating a position is part of the port.

### Memory, threads and options

| Customization | Versions | Location | Disposition |
| --- | --- | --- | --- |
| Large pages for the hash table, option `Large Pages` | 5.1, 9.0, 10.1 | `opt.cpp`, `tt.cpp` | **Upstream** since `d4763424` (2020). Used automatically when the user has the privilege, no option needed. |
| Default threads set to the number of processors | 5.1 | `ucioption.cpp` | **Superseded**. GUIs set `Threads`. A default of 1 also keeps `bench` reproducible. |
| `Ponder` on by default | 5.1 | `ucioption.cpp` | **Superseded**. The option only informs the GUI, which decides. |
| Debug log to a named file | 7.0, 8.0 | `misc.cpp` | **Upstream** since `126036ab` (2016) as `Debug Log File` |
| Tuning framework | 6.0 to 8.0 | `tune.h` | **Upstream** since `c527c3ad` (2020) |

### Tablebases

| Customization | Versions | Location | Disposition |
| --- | --- | --- | --- |
| Lomonosov 7-piece tablebases | 7.0, 8.0 | `lmtb.cpp`, `lomonosov_probe.cpp` | **Superseded** by 7-piece Syzygy tablebases. The code was removed again in 9.0. It loads the Windows library `lomonosov_tb.dll`, which is not in the repository, and does nothing without it. |

### Time management

| Customization | Versions | Location | Disposition |
| --- | --- | --- | --- |
| Own formula for optimum and maximum time, without `Slow Mover` and `Minimum Thinking Time` | 6.0 to 8.0 | `timeman.cpp` | **Superseded**. Dropped in 9.0. The formula never appeared upstream in that form, and time management has since been retuned upstream together with the search. Upstream also removed `Slow Mover` in `536d692a` (2023). |
| `Move Overhead` 25 instead of 30 | 6.0 to 8.0 | `ucioption.cpp` | **Superseded**. The current default is 10. |

### Search

| Customization | Versions | Disposition |
| --- | --- | --- |
| Move count pruning only if the counter move history is below `13991 - 222 * depth` | 5.1 | **Excluded** |
| Futility margin reduced by 70 per depth at cut nodes | 6.0 to 8.0 | **Excluded** |
| Continuation history weights 3 and 2 in quiet move ordering | 6.0 to 8.0 | **Excluded** |
| One ply less reduction for extended moves at PV nodes | 6.0 to 8.0 | **Excluded** |
| Relaxed static evaluation condition for null moves | 8.0 | **Upstream**, is `76971d8a` (2016) |
| SEE pruning at higher depth | 8.0 | **Upstream**, is `714329db` (2016) |

The four excluded changes do not occur in the upstream history of that time. Nayeem
itself dropped the first in version 6.0 and the others in 9.0. They modify formulas that no longer exist:
the histories, reductions and margins of current Stockfish have different definitions
and scales. Copying the constants would have no defined meaning. The ideas could be
tried again as new patches, which would need a proper match against upstream.

Version 5.1 also has another reduction formula, another scheme for the helper threads
and tablebase probing without a check for castling rights. All three are older
upstream code, replaced there in `45a309d9`, `9a10313a` and `8c3a5bbc` (early 2016), so they
are not customizations.

### Evaluation

| Customization | Versions | Disposition |
| --- | --- | --- |
| Weights for pawn structure, passed pawns, space and king safety as options | 5.1 | **Superseded** |
| `Hanging` bonus as an option | 5.1 | **Superseded** |
| Bonus for pins on the queen (`PinOnQueen`) | 6.0 to 8.0 | **Superseded** |
| Changed constants: bishop pair 1812, `QueenContactCheck` 81, `OtherCheck`, rook square table | 6.0 to 8.0 | **Superseded** |
| King tropism, squares attacked twice (`attackedBy2`) | 8.0 | **Superseded**. These were upstream patches of July 2016, such as `1d09ee70`. |
| Lazy evaluation threshold 1000 instead of 1500 | 10.1 | **Superseded** |
| `PieceValue` assignments for the rook | 10.0 | **Superseded**. Had no effect, the values were already set. |

All of these belong to the handcrafted evaluation, which upstream removed in `af110e02`
(2023) in favour of neural networks. There is no code left to which they could apply.

### Move generation, build and platforms

No custom move generation was found in any version. `movegen.cpp` differs from the
baselines only in the file header and, in 5.1, in how a compiler warning is silenced.
Version 8.0 added helpers for the
Lomonosov tablebases to `position.cpp`, which went away with them. The changes to the
`Makefile` were the executable name, the additional source files and different
parameters for the profiling run. They are **superseded** by the current upstream
build system.

## If the old code is needed

```bash
git show 073a10b4:Srcs/tzbook.cpp      # a single file, here from 10.1
git worktree add ../nayeem-10.1 073a10b4   # a complete old version
```
