# Release notes of the Rust engine

The notes of each published version are on its
[release page](https://github.com/mnayeemdev/Nayeem-Chess-Engine/releases). This file collects
the changes of each version, and those for the next one before it is released.

## 11.0.1, not released yet

A speed update of the Rust engine. The search is unchanged: `bench` is still 2363272, and with
one thread 11.0.1 searches exactly the same nodes as 11.0.0. Changes since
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
  reading them back from memory before it has been written (#47).

Speed compared with official Stockfish `358d1948`, built with GCC and profile-guided
optimization, with the same network, on an Intel Core i9-14900HX. Both versions of Nayeem were
built for AVX-VNNI, and each ran at the same time as Stockfish, on its own processors; with eight
threads the two engines shared the performance cores:

| Threads | Positions | 11.0.0 | 11.0.1 |
| --- | --- | --- | --- |
| 1 | bench | 94.8 % | 97.4 % (97.1 to 97.7 %) |
| 1 | 40 outside the bench | 95.9 % | 98.8 % (98.4 to 99.1 %) |
| 4 | bench | 93.7 % | 96.6 % (95.9 to 97.2 %) |
| 4 | 40 outside the bench | 96.0 % | 98.3 % (97.9 to 98.7 %) |
| 8 | bench | 93.7 % | 96.8 % (96.5 to 97.1 %) |
| 8 | 40 outside the bench | 96.7 % | 99.4 % (99.3 to 99.5 %) |

11.0.1 is about 2 to 4 % faster than 11.0.0 and still 0.6 to 3.4 % slower than official
Stockfish. The goal of 1 % faster than Stockfish was not reached. No games were played, so
nothing is claimed about playing strength. Details:
[the third round of the performance review](PERFORMANCE_REVIEW.md#third-round-1101).

**Tests.** `tests/speed.py` can run two engines at the same time on their own processors, for
measurements while other programs are running.

**Still deferred.** As for 11.0.0: the sequential match that could exclude a loss of more than
3 Elo against the C++ engine, the tests on an AMD processor and on a processor without AVX2
(#17), the stability test of eight hours (#28), and a test in a second chess program (#29).
11.0.1 was not run in Fritz.

**Not changed.** The search, the network, the UCI options, the opening book, and the name the
engine reports, "Nayeem 11.0 Chess Engine".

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
