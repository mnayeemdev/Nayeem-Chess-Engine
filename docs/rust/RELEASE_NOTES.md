# Release notes of the Rust engine

The notes of each published version are on its
[release page](https://github.com/mnayeemdev/Nayeem-Chess-Engine/releases). This file collects
the changes of each version, and those for the next one before it is released.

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
