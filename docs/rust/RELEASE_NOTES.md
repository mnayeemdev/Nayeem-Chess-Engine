# Release notes of the Rust engine

The notes of each published version are on its
[release page](https://github.com/mnayeemdev/Nayeem-Chess-Engine/releases). This file collects
the changes of each version, and those for the next one before it is released.

## 11.3.0-dev, not released

What builds of `master` contain after
[11.2.0](https://github.com/mnayeemdev/Nayeem-Chess-Engine/releases/tag/v11.2.0). No packages are
made from it; a release needs the decision of the owner.

**Name.** Builds of `master` report "Nayeem 11.3.0-dev Chess Engine" (#104). The C++ reference
keeps its Stockfish-style name.

**Stockfish `2f36050f`.** Later on 2 January 2027 both engines moved to official Stockfish
`2f36050f` of 1 January 2027, with the same network and bench 2565935 (#115, #116, #117). Of the 5
Stockfish commits after `f520c97e`, these were ported to Rust in their order:

- `fb24882f`: the notice of the Stockfish developers says 2004-2027. No functional change.
- `d356aa2b`: a new WDL model. The same evaluation is shown 3 to 18 % higher in centipawns,
  depending on the material on the board: 3 % in the starting position, about 10 % at the reference
  material of 58 (the pawn value for normalization falls from about 304 to 277), 18 % with little
  material. The WDL statistics change too. The search does not use them.
- `ac27bd57`: a null move search that fails high without verification returns at least the static
  evaluation (bench 3151426).
- `2f36050f`: the gain in static evaluation of a quiet move is judged against the running average
  of its siblings, and also updates the continuation history of the move two plies earlier (bench
  2565935).

The other one changes only the script `pyshbench.py` of the C++ code.

**Stockfish `f520c97e`.** On 2 January 2027 both engines moved to official Stockfish `f520c97e` of
1 January 2027, with the same network and bench 2828018 (#111, #112, #113). Of the 5 Stockfish
commits after `69c51ed5`, these were ported to Rust in their order:

- `6eb009e9`: a `NumaPolicy` with a malformed entry, such as `0,zzz`, `0:zzz` or `0,3-1`, is
  invalid, a critical error; both engines of 11.2.0 accepted it and ignored the entry. The Rust
  engine now reads the numbers as the C++ engine does, with blanks around them: before, it stopped
  with a critical error on `0 - 3` and ignored the second processor of `0, 1`. No functional change.
- `885b970b`: a simpler correction history bonus after a multi-cut (bench 2828018).
- `f520c97e`: the histories of the quiet moves are prefetched before ProbCut. No functional change.

The other two concern only the C++ code of `eval` and ARM processors.

**Stockfish `69c51ed5`.** On 31 December 2026 both engines moved to official Stockfish `69c51ed5` of
31 December 2026, with the network `nn-68c2eb0df1cd.nnue` (same size and architecture as that of
11.2.0) and bench 2753049 (#107, #108, #109). Of the 20 Stockfish commits after `2d917461`, these
were ported to Rust in their order, each with the bench of its upstream message:

- `8af363cd`: the state no longer keeps a packed copy of the board; a match of the keys is
  confirmed by taking the moves back on a copy of the board. History entries that an update with a
  bonus of zero would not change are not written. No functional change.
- `af27ffb2`: `ucinewgame` and `go` stop a search that only `stop` can end before they wait for
  it. The Rust engine hung after `go`, `go mate N` or a clock of the opponent only, followed by
  `ucinewgame` or `go`; it already stopped an infinite or ponder search. It also checks the network
  only after the previous search has ended, as Stockfish does now. `tests/nayeem.py` tests these
  cases. No functional change.
- `99d500ca`: no bonus for quiet checks in the move picker (bench 2343405).
- `19005847`: the network `nn-68c2eb0df1cd.nnue` (bench 2250770).
- `a65010da`: one multiplication less for the singular beta. No functional change.
- `c6aff5fb`: one threshold for the full depth search after a reduction (bench 2197946).
- `69c51ed5`: history updates scaled by a formula instead of a table (bench 2753049).

The other 13 concern only the C++ code, its build, its scripts or systems that the Rust engine does
not support, see [UPSTREAM_SYNC.md](../UPSTREAM_SYNC.md). Upstream tested its search changes and the
network in its own way; the strength of this version against 11.2.0 was not measured here.

## 11.2.0, 30 December 2026

Both engines follow official Stockfish `2d917461` of 28 December 2026, with the network of 11.1.0,
`nn-36f9fbc7c134.nnue`; `bench` is still 2753196. All Stockfish commits since 11.1.0 are marked "No
functional change" upstream. The owner asked on 30 December 2026 to publish it as a stable minor
release (#102), with the same tests deferred as for 11.0.0, listed under "Still deferred". The C++
reference of 11.2.0 is `src/` of the same tag. Changes since
[11.1.0](https://github.com/mnayeemdev/Nayeem-Chess-Engine/releases/tag/v11.1.0):

**Stockfish `bdd7e18e`** (#89, #93, #94). Seven commits of Stockfish of 26 and 27 December 2026,
all marked "No functional change" upstream; network and bench (2753196) are the same as in 11.1.0.

- `7974e961`: `go movetime` is also checked after every iteration, so a search whose root is in
  the tablebases runs over less often (a known limit of 11.1.0; upstream measured 26 instead of 88
  of 2,809 moves over 100 ms with 50 ms per move).
- `288d1d9f`: the values of the last iterations, used by the time management, are set when the
  best thread is chosen.
- `3c56285f`: one function for all accumulator updates; the weights are stored with an offset of
  128 for the code that adds rows in pairs.
- `bdd7e18e`: an invalid `NumaPolicy` ends the program with a critical error, like an invalid FEN.
- `2ff5946d`, `2ae8ef04` and `58f7c3bd` concern only the C++ build, the C++ code structure and a
  script.

**Stockfish `2d917461`** (#89, #95, #96). Three commits of Stockfish of 28 December 2026, all
marked "No functional change" upstream; network and bench are unchanged.

- `d0c57b66`: the weights of a threat or pawn pair for both sides and their mirror images lie next
  to each other in memory, so an update lists the changed rows once.
- `ad93a86e`: blockers, pinners and checking squares are computed when moves are first generated
  or tested; before a cutoff from the transposition table the key after the hash move is derived
  without making it; an accumulator still on the stack is reused when its position comes again.
- `2d917461` concerns only the C++ engine's NUMA configuration, which the Rust engine does not
  have.

**Fewer page faults in the searches** (#19, #97). On Windows the Rust engine writes the
transposition table once when it allocates it, as the C++ engine does, whose `resize` clears the
new table; on the other systems the allocation already writes it. On every system the thread pool
keeps one root position instead of allocating a new one for every `go`. The pages are then touched
before a search starts and not during it. The search and the node counts are unchanged. Measured
in the fourteenth round against the build before, with one thread in three code layouts: 0.3 to
1.0 % faster (pooled point estimates; in one layout the interval reaches no change). With eight
threads no set was slower.

**Speed, thirteenth and fourteenth rounds** (#19). The thirteenth round compared the endgames and
the two updates of Stockfish; of its speed candidates only the two page-fault changes of #97 were
kept. The fourteenth round found that the port of `3c56285f` does the same work as upstream with
equivalent machine code; it gains the Rust engine less (0.8 % less than the commit gains Stockfish
on ho40 with one thread, 2 % with eight), probably in part because Stockfish's code before the
commit did more work per row of the network. Its candidate, `gives_check` in Stockfish's order, was
rejected. See the
[thirteenth round](PERFORMANCE_REVIEW.md#thirteenth-round-the-endgames-and-two-updates-of-stockfish)
and the
[fourteenth round](PERFORMANCE_REVIEW.md#fourteenth-round-the-port-of-3c56285f-97-in-three-layouts-and-a-new-baseline).

**Speed of 11.2.0.** Against official Stockfish `2d917461` built with GCC 16.2 and profile-guided
optimization, with the same network, on an Intel Core i9-14900HX with Windows 11, on 29 December
2026. The Rust engine was built for AVX-VNNI from the code of `master` `87cd77e9`, which is
the code of 11.2.0 except the version; the packages were not timed. Both engines ran at the same
time, and their processors were swapped every round. The owner's WSL virtual machine was running; a
pair of rounds counted only if both engines used the processor time expected for their threads, and
a set only if 70 % of its pairs did. Share of Stockfish's nodes per second, pooled over two
sessions, 20 pairs of rounds for each set with one thread and 16 with four and eight threads unless
given, with 95 % intervals:

| Threads | Bench positions | 40 positions outside the bench | 40 endgames | 43 positions of real games after move 30 |
| --- | --- | --- | --- | --- |
| 1 | 97.3 % (96.9 to 97.7 %) | 98.5 % (98.3 to 98.8 %) | 95.6 % (95.2 to 95.9 %) | 96.1 % (95.8 to 96.4 %) |
| 4 | 97.2 % (96.4 to 98.1 %), session 1 only, 8 pairs | 97.9 % (97.6 to 98.3 %) | not measured | not measured |
| 8, the engines sharing each core | did not count | 96.8 % (96.6 to 97.0 %) | not measured | not measured |
| 8, each engine on four whole cores | did not count | 96.3 % (96.1 to 96.5 %), 15 pairs | not measured | not measured |

With four and eight threads the bench positions are 12 positions of the bench with 1,000,000 nodes
each, and the 40 other positions are searched with 500,000 nodes each. The bench positions with
eight threads did not count in any of four attempts: the runs used fewer processors than the rule
requires. In the same sessions 11.1.0 reached 98.3 % of Stockfish `081a29c1` on the bench positions
and 95.9 % on the endgames.

The goal of #19, 1 % faster than the matching Stockfish, is not reached: it needs 2.5 to 5.7 % more
speed with one thread, depending on the positions, and 3.1 to 4.9 % with four and eight threads on
the positions outside the bench. No games were played for strength, so nothing is claimed about
playing strength; the goal of +19.5 Elo against Stockfish (#78) is not reached.

**Tests.** On the release build of `6010ceb7` (rustc 1.100.1, `x86_64-pc-windows-gnu`, the default
flags, which are those of the portable package): formatting, clippy with `-D warnings` and the 30
unit tests; `bench` 2753196 with the AVX-VNNI, AVX2, SSSE3 and scalar code; all 25 tests of
`tests/nayeem.py` (UCI and opening book); checks of the five Stockfish bug fixes ported since 11.0.2
(`1a257238`, `c55c7477`, `93ac7fd5`, `7974e961`, `bdd7e18e`) with both engines; and the differential
test against the C++ engine of the same `src/` (Stockfish `2d917461`), with the AVX-VNNI and with
the SSSE3 code and with tablebases of 3 and 4 pieces, without any difference in any part: perft on
20 positions with 13,237,177,237 nodes, 21,550 positions, 18 valid and 24 invalid FENs, `eval` of
5,799 positions, 400 searches, 481 with clocks, 100 with reduced strength, 13 option changes with 78
searches, and 2,000 positions with tablebases. In 120 seconds of complete games with a clock, with
every move checked by the C++ engine: 304 games and 47,934 plies, without a crash, an illegal move
or a loss on time. The C++ engine of the same source passed its build, the bench signature,
`tests/nayeem.py` and `tests/perft.sh`.

**Known limits.** The nine Stockfish commits of 29 December 2026 after `2d917461` are not in 11.2.0.
All are marked "No functional change" upstream. Upstream measured `8af363cd` (a smaller `StateInfo`,
and no history update with a zero bonus) as making Stockfish faster, 0.7 ± 0.3 % on 16 GitHub
servers, and `2d204f96` (executables without PIE on Linux) and `cd247f0a` (earlier prefetching on
Apple Silicon) as making its builds there faster. `fac16825` closes the process token that the C++
engine leaves open on Windows when the process lacks the right to lock pages in memory, which leaks
a handle each time Hash or Threads change; the Rust engine closes it on every path. The other five
change a build file, a C++ function and, in three commits, a benchmark script.

**Still deferred.** As for 11.0.0: the sequential match that could exclude a loss of more than
3 Elo against the C++ engine (#23), the tests on an AMD processor and on a processor without
AVX2 (#17), the stability test of eight hours (#28), and a test in a second chess program (#29).
11.2.0 was not run in Fritz.

**Name.** The engine reports "Nayeem 11.2.0 Chess Engine"; builds of `master` between 11.1.0 and
11.2.0 reported "Nayeem 11.2.0-dev Chess Engine" (#99). The C++ reference keeps its Stockfish-style
name.

**Not changed.** The UCI options, the opening book and the files in the packages.

## 11.1.0, 27 December 2026

Both engines follow official Stockfish `081a29c1` of 25 December 2026, with its new network
`nn-36f9fbc7c134.nnue`. `bench` is now 2753196, so 11.1.0 searches differently from 11.0.2. The
owner decided on 27 December 2026 to publish it as a stable minor release (#91), with the same
tests deferred as for 11.0.0, listed under "Still deferred". The C++ reference of 11.1.0 is
`src/` of the same tag. Changes since
[11.0.2](https://github.com/mnayeemdev/Nayeem-Chess-Engine/releases/tag/v11.0.2):

**Stockfish `3d0c5c22`** (#64, #67, #70). Six commits of Stockfish after `a41917b9`, with the
network and the bench (2812857) of `a41917b9`. Three of them correct small bugs that were in
both engines of 11.0.2, where they were listed as known limits, and were ported to the Rust
engine by hand:

- `1a257238`: a search with a node limit checks the limit from its first node. After an earlier
  search, `go nodes 1` searched several hundred nodes: after `go movetime 50`, with one thread,
  680 in the Rust engine and 713 in the C++ engine, now 1 in both (median of 9 runs).
- `c55c7477`: `export_net` takes the whole rest of the line as the file name, so names with
  spaces work.
- `93ac7fd5`: option values keep spaces in a row, for example in the paths of `SyzygyPath`,
  `EvalFile` and `Debug Log File`; spaces, tabs and carriage returns at the ends are removed.

The other three change only workflows of Stockfish, which are not used here. The three upstream
tests for these bugs pass with both engines.

**Stockfish `eddeb1ef`** (#74, #76, #77). Three more commits of Stockfish of 24 December 2026,
with the same network and bench. Two were ported by hand:

- `32bc8461`: after a tablebase cutoff the hash table keeps the static evaluation, so later
  visits of the position need not evaluate it again. This matters only with tablebases, and
  there it can change the search a little: the hash table does not tell apart small
  differences of the 50-move counter, which the evaluation takes into account.
- `eddeb1ef`: the helpers for decisive scores no longer treat the infinite score as a loss; the
  places in the search that can meet it test it themselves. No functional change.

The third changes only a workflow of Stockfish.

**Stockfish `081a29c1`** (#83, #84, #85). Four commits of Stockfish of 25 December 2026, with a
new network:

- `ab8e6a6d`: the default network is now `nn-36f9fbc7c134.nnue`, of the same size and
  architecture; its upstream commit names a filter on the number of pieces in the search-tree
  training data. The engine evaluates differently, so it plays differently; the bench is
  2753196. Stockfish measured the network against the previous one on its test server; this
  project has not measured its strength.
- `081a29c1`: the rows of weights of an accumulator update are prefetched as soon as they are
  known, the rows of the pieces too, and four cache lines of each row instead of one. No
  functional change; it only affects speed.
- `22d76427` changes how the C++ code chooses the size of its tiles, which is fixed in the Rust
  engine, and `0e2171f1` only a workflow of Stockfish.

**UCI input** (#71). In the Rust engine a vertical tab now separates the words of a command, as
it does in the C++ engine; before, it was read as part of a word.

**Speed, sixth round** (#19). Three small functions of the search, which LLVM kept apart, are
now inlined, as GCC does with two of them in Stockfish. The search is unchanged. Against the
build before, with one thread, the build for AVX-VNNI was 0.6 to 0.8 % faster and the package
builds 0.1 to 0.4 %; with eight threads about 0.2 % on the held-out positions, and with four
threads the measurements were too noisy to show it. Against official Stockfish `3d0c5c22` built
with GCC and profile-guided optimization, the Rust engine reached 96.5 % (bench positions) and
97.9 % (held-out positions) of its speed with one thread, 98.0 % with four (with a wide interval
on the bench positions), and 94.9 % and 97.4 % with eight. It was still slower than
Stockfish. See [the sixth round of the performance review](PERFORMANCE_REVIEW.md#sixth-round-after-the-update-to-stockfish-3d0c5c22).

**Speed, seventh round** (#19). Two more changes without a change of the search: `gives_check` is
inlined for the usual moves, and the rows of the changed threats of the network are collected as
Stockfish does. Against the build before they made the build for AVX-VNNI 0.9 to 1.7 % faster with
1, 4 and 8 threads; with one thread the AVX2 code gained 1.3 to 1.8 % and the SSSE3 code 0.5 to
0.8 %. A second session repeated the build for AVX-VNNI with one thread: 0.9 to 1.4 %. Against
official Stockfish `eddeb1ef` built with GCC and profile-guided optimization, the build for AVX-VNNI
reached 96.8 to 97.2 % (bench positions) and 98.5 to 98.7 % (held-out positions) of its speed with
one thread, 97.2 % and 98.9 % with four, and 96.8 % and 98.5 % with eight. It was still slower than
Stockfish. See [the seventh round of the performance
review](PERFORMANCE_REVIEW.md#seventh-round-after-the-update-to-stockfish-eddeb1ef).

**Speed, eighth to twelfth round** (#19). These rounds measured the speed inside games, on endgames,
on positions from real games and with several threads, and tried further changes of the code and of
its layout. Their candidates were rejected, so they changed no engine code. See [the performance
review](PERFORMANCE_REVIEW.md#twelfth-round-what-pgo-does-the-state-index-and-hyperthreads).

**Speed of 11.1.0.** Against official Stockfish `081a29c1` built with GCC 16.2 and profile-guided
optimization, with the same network, on an Intel Core i9-14900HX with Windows 11, on 27 December
2026. The Rust engine was built for AVX-VNNI from the same code as 11.1.0 except the version. Both
engines ran at the same time, and their processors were swapped every round. Other programs were
running: the owner's WSL virtual machine, a browser, and for a while another program's engine match;
a pair of rounds counted only if both engines used the processor time expected for their threads,
and a set only if 70 % of its pairs did. Share of Stockfish's nodes per second, pooled over two
sessions, each with 10 pairs of rounds for each set with one thread and 8 with four and eight
threads, with 95 % intervals:

| Threads | Bench positions | 40 positions outside the bench | 40 endgames | 43 positions of real games after move 30 |
| --- | --- | --- | --- | --- |
| 1 | 98.0 % (97.8 to 98.3 %) | 100.2 % (99.9 to 100.4 %) | 96.0 % (95.8 to 96.3 %) | 96.9 % (96.7 to 97.1 %) |
| 4 | 96.7 % (95.0 to 98.4 %), session 2 only | 99.1 % (97.9 to 100.4 %) | not measured | not measured |
| 8, the engines sharing each core | 96.9 % (96.7 to 97.1 %), session 1 only | 99.1 % (99.0 to 99.2 %) | not measured | not measured |
| 8, each engine on four whole cores | 96.4 % (95.9 to 96.9 %) | did not count | not measured | not measured |

With four and eight threads the bench positions are 12 positions of the bench with 1,000,000 nodes
each, and the 40 other positions are searched with 500,000 nodes each, with a hash of 64 MB. Each
set that did not count got one repeat. The one-thread sets of the first session count only in their
repeat, and two sets with several threads counted in only one session, as marked. The other
positions with eight threads on whole cores did not count in any of four attempts (97.4 to 98.3 %
over all pairs of rounds). The one-thread runs that failed got too little processor time; with
several threads most failed runs got more than the upper limit allows. By the stricter rule of the
previous round, none of the sets with several threads was run on a quiet computer: the virtual
machine used 1.1 to 2.9 logical processors on average during them.

The goal of #19, 1 % faster than the matching Stockfish, is not reached. With one thread the Rust
engine is about 2 % slower than Stockfish on the bench positions, 4 % on the endgames and 3 % on the
positions of real games, and at parity on the positions outside the bench; with eight threads 3 to
4 % slower on the bench positions and 1 % on the others (engines sharing each core). The published
packages are measured after the release, against Stockfish built for the same instructions; their
figures will be added to the [release
page](https://github.com/mnayeemdev/Nayeem-Chess-Engine/releases/tag/v11.1.0). Nodes per second of
11.1.0 and 11.0.2 cannot be compared directly, because they search differently. No games were played
for strength, so nothing is claimed about playing strength; the goal of +19.5 Elo against Stockfish
(#78) is not reached.

**Tests.** On the release build of `1773c4fe` (rustc 1.100.1, `x86_64-pc-windows-gnu`, the
default flags, which are those of the portable package): formatting, clippy with `-D warnings`
and the 23 unit tests; `bench` 2753196 with the AVX-VNNI, AVX2, SSSE3 and scalar code; all 25
tests of `tests/nayeem.py` (UCI and opening book, with the name test of `ee2f066f`); all 20 of
`tests/perft.sh`; and the differential test against the C++ engine of the same `src/` (Stockfish
`081a29c1`), with the AVX-VNNI and with the SSSE3 code and with tablebases of 3 and 4 pieces,
without any difference in any part: perft on 20 positions with 13,237,177,237 nodes, 21,550
positions, 18 valid and 24 invalid FENs, `eval` of 5,799 positions, 400 searches, 481 with
clocks, 100 with reduced strength, 13 option changes with 78 searches, and 2,000 positions with
tablebases. In 120 seconds of complete games with a
clock, with every move checked by the C++ engine: 325 games and 46,659 plies, without a crash,
an illegal move or a loss on time.

**Known limits.** Stockfish commits after `081a29c1` are not in 11.1.0 (#89). One of them,
`7974e961` "Check movetime after every iteration", corrects that a search with `go movetime` can run
over when the root position is in the tablebases: extending the principal variation there takes time
but no nodes. With 50 ms per move and tables not yet in memory, 88 of 2,809 moves of Stockfish took
more than 100 ms before the fix and 26 after. Both engines of 11.1.0 behave like Stockfish
`081a29c1`. All five are marked "No functional change" upstream; of the others, `2ff5946d` changes a
build script, `2ae8ef04` and `288d1d9f` are refactors, and `58f7c3bd` is a benchmark script.

**Still deferred.** As for 11.0.0: the sequential match that could exclude a loss of more than
3 Elo against the C++ engine (#23), the tests on an AMD processor and on a processor without
AVX2 (#17), the stability test of eight hours (#28), and a test in a second chess program (#29).
11.1.0 was not run in Fritz.

**Name.** The engine reports "Nayeem 11.1.0 Chess Engine"; builds of `master` between 11.0.2
and 11.1.0 reported "Nayeem 11.0.3-dev Chess Engine" (#68). The C++ reference keeps its
Stockfish-style name. The name test of `tests/nayeem.py` accepted only version 11.0.x; it now
accepts any 11.x version, with or without a pre-release part.

**Not changed.** The UCI options, the opening book and the files in the packages.

## 11.0.2, 24 December 2026

Both engines follow official Stockfish `a41917b9` of 23 December 2026, with its new network
`nn-c4ea7c94357a.nnue`. `bench` is now 2812857, so 11.0.2 searches differently from 11.0.1. The
owner decided to publish it as a stable version, with the same tests deferred as for 11.0.0,
listed under "Still deferred". Changes since
[11.0.1](https://github.com/mnayeemdev/Nayeem-Chess-Engine/releases/tag/v11.0.1):

**Stockfish `a41917b9`** (#52, #54, #55). Seven commits of Stockfish after `358d1948`. The C++
engine contains all of them; three were ported to the Rust engine by hand:
- the network `nn-c4ea7c94357a.nnue`, a fine-tune of `nn-f12a5c2e781c.nnue` with the same size
  and architecture, SHA-256 `c4ea7c94357a467cbdf5b658634a7318b37dff6ff58c6cc2185e7e21199fb96f`;
- the removal of checks of transposition-table hits that other conditions already imply;
- a fix for node limits above 2^41, for which the time could be checked at every node; the
  moves stay the same.

The other four change how the C++ engine loads its network into shared memory, the code that
GCC generates for the accumulators, and the workflows of Stockfish; they do not apply to the
Rust engine. See the [ledger](../UPSTREAM_SYNC.md). The Rust engine and the C++ engine still
search exactly the same.

**Speed.** Against official Stockfish `a41917b9` built with GCC and profile-guided optimization,
with the same network, on an Intel Core i9-14900HX with Windows 11. The Rust engine was built for
AVX-VNNI from the same code as 11.0.2 except the version, and each engine ran at the same time as
the other, on its own processors (95 % intervals):

| Threads | Bench positions | 40 positions outside the bench |
| --- | --- | --- |
| 1 | 95.7 % (95.2 to 96.3 %) | 96.9 % (95.9 to 97.8 %) |
| 4 | 95.2 % (92.8 to 97.0 %) | 97.1 % (95.1 to 99.4 %) |
| 8 | 95.7 % (95.2 to 96.1 %) | 97.0 % (96.9 to 97.1 %) |

That is 1 to 2 points less than 11.0.1 reached against Stockfish `358d1948`. Stockfish `2f24354c`
made the code of GCC about 2 % faster; the change works around a weakness of GCC and does not
apply to Rust. The packages were not measured against Stockfish separately. Nodes per second of
11.0.2 and 11.0.1 cannot be compared directly, because they search differently. No games were
played for strength, so nothing is claimed about playing strength. Details:
[the Rust README](README.md#speed) and
[the fifth round of the performance review](PERFORMANCE_REVIEW.md#fifth-round-after-the-update-to-stockfish-a41917b9).

**Tests.** On the release build: formatting, clippy and the 20 unit tests; `bench` 2812857 with
the AVX-VNNI, AVX2, SSSE3 and scalar code; all 25 tests of `tests/nayeem.py`; the differential
test against the C++ engine at `a41917b9` with the AVX-VNNI and with the SSSE3 code, without any
difference (perft on 20 positions, 21,721 positions, 42 FENs, `eval` of 5,305 positions, 400
searches, 424 with clocks, 100 with reduced strength, 78 after option changes, 2,000 positions
with tablebases of up to 4 pieces); and 120 seconds of complete games of the engine against
itself with a clock, with the moves checked by the C++ engine: 290 games and 47,308 plies
without crash, illegal move or loss on time.

**Known limits.** Three small bugs that Stockfish corrected after `a41917b9` are in both engines,
as in Stockfish `a41917b9` itself. They will come with the next update (#64):
- a search with a node limit can search a few hundred nodes more than asked if another search
  came before it without `ucinewgame`: 648 nodes instead of 1 after `go movetime 50`;
- repeated spaces in option values are lost, for example in a path for `SyzygyPath`;
- `export_net` uses only the first word of a file name.

**Still deferred.** As for 11.0.0: the sequential match that could exclude a loss of more than
3 Elo against the C++ engine (#23), the tests on an AMD processor and on a processor without
AVX2 (#17), the stability test of eight hours (#28), and a test in a second chess program (#29).
11.0.2 was not run in Fritz.

**Name.** The engine reports "Nayeem 11.0.2 Chess Engine" (#60). The name is now taken from the
version in `Cargo.toml`; versions with a pre-release part, such as builds of `master` reporting
11.0.2-dev, no longer get the suffix " Rust Preview".

**Not changed.** The UCI options, the opening book and the files in the packages.

## 11.0.1, 23 December 2026

A speed update of the Rust engine. The search is unchanged: `bench` is still 2363272, and with
one thread 11.0.1 searches exactly the same nodes as 11.0.0. The owner decided to publish it
with the same tests deferred as for 11.0.0, listed under "Still deferred". Changes since
[11.0.0](https://github.com/mnayeemdev/Nayeem-Chess-Engine/releases/tag/v11.0.0):

**Speed.** Five changes from the second and third round of the performance review (#19), none
of which changes the search:
- the accumulator updates of the network use one list of at most 151 rows per side, so
  `evaluate` needs no stack probes and no zeroed temporary memory (#46);
- one transformed network input per accumulator stack, instead of clearing 1 KB for every
  evaluation (#46);
- `Position` on cache lines of its own, against false sharing between threads (#46);
- the ranked sort of the moves reads the −1 for earlier moves from a table, which the compiler
  turns into 32-bit vector code instead of 64-bit code (#47);
- the prefetch of the history tables uses the keys of the new position directly, instead of
  reading them back from memory right after they were stored in parts, which made the loads
  wait (#47).

**Processors without AVX2.** The portable package used the scalar code of the network on
processors without AVX2, at about a quarter of the speed. It now uses new code with SSSE3 there,
which gives the same results (#49, #50). Processors without SSSE3 (older AMD processors such as
Athlon 64, Athlon II, Phenom and the first A-series) keep the scalar code. No processor without
AVX2 was available, so the new code was measured on the test computer, selected with
`NAYEEM_SIMD`. There it was 3.4 times as fast as the scalar code with one thread, 3.0 times with
four and 2.2 times with eight, and about as fast as a build of official Stockfish for SSE4.1,
made with GCC and profile-guided optimization (1.001 to 1.028 of its speed). On a real
processor without AVX2 the ratios can differ. This followed a report of 220 to 300 kN/s on Playchess
against 900 to 1,500 kN/s for other engines. Whether it explains that report is not known: the
processor and the settings there are not known, and one thread instead of several gives a
similar ratio. The package README now explains how to see the code and the number of threads in
the output of the engine. The AVX2 and AVX-VNNI code is as fast as before the SSSE3 code,
except with eight threads on the 40 positions outside the bench: 0.4 % slower with AVX2 and
0.2 % with AVX-VNNI (95 % intervals 0.995 to 0.998 and 0.997 to 0.999), about as much as two
identical programs differed there (0.998, 0.994 to 1.000). Differences this small are at the
limit of the method with eight threads, and most likely come from where the code lies in
memory. Criterion 3 of #49, no interval entirely below 1, is therefore not met in these two
workloads; the owner accepted that as an exception.

Speed compared with official Stockfish `358d1948`, built with GCC and profile-guided
optimization, with the same network, on an Intel Core i9-14900HX with Windows 11. Both versions
of Nayeem were built for AVX-VNNI, and each ran at the same time as Stockfish, on its own
processors; with eight threads the two engines shared the performance cores:

| Threads | Positions | 11.0.0 | 11.0.1 |
| --- | --- | --- | --- |
| 1 | bench | 94.8 % | 97.4 % (97.1 to 97.7 %) |
| 1 | 40 outside the bench | 95.9 % | 98.8 % (98.4 to 99.1 %) |
| 4 | bench | 93.7 % | 96.6 % (95.9 to 97.2 %) |
| 4 | 40 outside the bench | 96.0 % | 98.3 % (97.9 to 98.7 %) |
| 8 | bench | 93.7 % | 96.8 % (96.5 to 97.1 %) |
| 8 | 40 outside the bench | 96.7 % | 99.4 % (99.3 to 99.5 %) |

Builds of 11.0.1 with the flags of the two packages against the published packages of 11.0.0,
on the same computer, both at the same time on their own processors (nodes per second, 95 %
intervals). Both packages choose AVX-VNNI on this processor; the rows with AVX2 and with the
code for processors without AVX2 select it with `NAYEEM_SIMD`:

| Package and code | Threads | Bench | 40 outside the bench |
| --- | --- | --- | --- |
| avx2, AVX-VNNI | 1 | 1.026 (1.023 to 1.029) | 1.021 (1.015 to 1.027) |
| avx2, AVX-VNNI | 4 | 1.030 (1.025 to 1.036) | 1.039 (1.024 to 1.052) |
| avx2, AVX-VNNI | 8 | 1.026 (1.018 to 1.037) | 1.035 (1.030 to 1.040) |
| avx2, AVX2 | 1 | 1.021 (1.019 to 1.023) | 1.020 (1.017 to 1.024) |
| avx2, AVX2 | 4 | 1.031 (1.019 to 1.043) | 1.025 (1.019 to 1.032) |
| avx2, AVX2 | 8 | 1.021 (1.019 to 1.024) | 1.027 (1.026 to 1.028) |
| portable, AVX-VNNI | 1 | 1.034 (1.032 to 1.037) | 1.029 (1.024 to 1.034) |
| portable, AVX2 | 1 | 1.034 (1.030 to 1.038) | 1.030 (1.027 to 1.033) |
| portable, scalar (11.0.0) against SSSE3 (11.0.1) | 1 | 3.447 (3.414 to 3.483) | 3.439 (3.381 to 3.492) |

The AVX-VNNI rows with one and four threads and the last row were measured with the code of
11.0.1 before the last corrections of the review, which do not change the code that runs during
a search; the other rows with the final code.

The comparison with Stockfish above was repeated with the final code of 11.0.1: 97.3 % and
98.5 % with one thread, 96.9 % and 98.4 % with four, 96.6 % and 99.4 % with eight, the same
within the intervals.

11.0.1 is about 2 to 4 % faster than 11.0.0 with the AVX2 and the AVX-VNNI code, and still 0.6
to 3.4 % slower than official Stockfish. The goal of 1 % faster than Stockfish was not reached.
No games were played, so nothing is claimed about playing strength. Details:
[the third round of the performance review](PERFORMANCE_REVIEW.md#third-round-1101) and
[the fourth](PERFORMANCE_REVIEW.md#fourth-round-processors-without-avx2).

**Tests.** `tests/speed.py` can run two engines at the same time on their own processors, for
measurements while other programs are running, and select the network code of each engine with
`--simd`. CI runs `bench` with the SSSE3 and the scalar code.

**Still deferred.** As for 11.0.0: the sequential match that could exclude a loss of more than
3 Elo against the C++ engine, the tests on an AMD processor and on a processor without AVX2
(#17), the stability test of eight hours (#28), and a test in a second chess program (#29).
11.0.1 was not run in Fritz.

**Name.** The engine reports its full version, "Nayeem 11.0.1 Chess Engine", instead of
"Nayeem 11.0 Chess Engine".

**Not changed.** The search, the network, the UCI options and the opening book.

## 11.0.0, 22 December 2026

The first release of the Rust engine that is not a preview. The owner decided to publish it
before all planned tests were done; what is missing is listed under "Deferred". Changes since
the preview [v11.0.0-rc.1](https://github.com/mnayeemdev/Nayeem-Chess-Engine/releases/tag/v11.0.0-rc.1):

**Search.** Both engines are at Stockfish `358d1948` (21 December 2026) instead of `10aa82cd`:
two changes of the search, ported to Rust one commit at a time (#42, #43). `bench` is
2363272 instead of 2253975. With one thread both engines still give the same output.

**Speed.** The review of 22 December 2026 sorts the moves as the C++ engine does: about 1 %
faster on the benchmark with one thread, no clear gain with eight threads or on other
positions (#40, [details](PERFORMANCE_REVIEW.md)). After the update the Rust engine reaches
92 to 97 % of the speed of the C++ engine at 1, 4 and 8 threads on fixed positions, and 91 to
92 % inside the match games, both engines built for the test processor. Profile-guided optimization was tried and gave
no measurable gain; the packages are built without it, and the procedure is kept as an option
(#41, [details](PGO.md)).

**Matches.** The first matches against the C++ engine, 10 s + 0.1 s with paired openings:
1,000 games with one thread, Elo of the Rust engine −4.5 ± 10.5; 100 games with eight threads
bound to the performance cores, −10.4 ± 32.7. No crash and no illegal move. Losses on time
only with eight threads without binding to processors, for both engines. Not enough games to
exclude a loss of more than 3 Elo ([details](../BENCHMARKING.md#matches-of-22-december-2026)).
The owner keeps the 1,000 games on equal clocks as preliminary evidence, and the 100 games
with eight threads bound to the performance cores as the check for crashes and losses on time
with eight threads.

**Tests.** Tablebases with 5 pieces: 24 tables, 10,000 positions with up to 5 pieces, about
half of them from these tables, no difference to the C++ engine (#15). The list of conditions
for a stable release now also names the long stability test, as issue #32 already did.

**Name and packages.** The engine calls itself "Nayeem 11.0 Chess Engine", without "Rust
Preview". The download also has the source of the tag as a zip file, with its checksum. The
README of the packages says what the "kN" display in Fritz probably means, and that the
packages need 64-bit Windows 10 or later, the minimum of Rust's target for 64-bit Windows.

**Deferred by the owner.** Not done for this version: the sequential match that could exclude
a loss of more than 3 Elo against the C++ engine (about 9,500 to 15,500 games), the tests on
an AMD processor and on a processor without AVX2 (#17), the stability test of eight hours
(#28), and a test in a second chess program (#29). The owner used the preview in Fritz;
11.0.0 itself was not run in Fritz. The state of each condition is in
[Before a stable release](README.md#before-a-stable-release).

**Not changed.** The network, the UCI options and the opening book.
