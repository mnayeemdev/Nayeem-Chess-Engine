# Release notes of the Rust engine

The notes of each published version are on its
[release page](https://github.com/mnayeemdev/Nayeem-Chess-Engine/releases). This file collects
what has changed since then, for the next version.

## Not released yet, after v11.0.0-rc.1

State of `master` on 22 December 2026. There is no new package; the published preview
[v11.0.0-rc.1](https://github.com/mnayeemdev/Nayeem-Chess-Engine/releases/tag/v11.0.0-rc.1)
is still the newest version, and it is still a preview.

**Search.** Both engines are at Stockfish `358d1948` (21 December 2026) instead of `10aa82cd`:
two changes of the search, ported to Rust one commit at a time (#42, #43). `bench` is
2363272 instead of 2253975. With one thread both engines still give the same output.

**Speed.** The review of 22 December 2026 sorts the moves as the C++ engine does: about 1 %
faster on the benchmark with one thread, no clear gain with eight threads or on other
positions (#40, [details](PERFORMANCE_REVIEW.md)). After the update the Rust engine reaches
92 to 97 % of the speed of the C++ engine at 1, 4 and 8 threads. Profile-guided optimization was tried and gave
no measurable gain; the packages are built without it, and the procedure is kept as an option
(#41, [details](PGO.md)).

**Matches.** The first matches against the C++ engine, 10 s + 0.1 s with paired openings:
1,000 games with one thread, Elo of the Rust engine −4.5 ± 10.5; 100 games with eight threads
bound to the performance cores, −10.4 ± 32.7. No crash and no illegal move. Losses on time
only with eight threads without binding to processors, for both engines. Not enough games to
exclude a loss of more than 3 Elo ([details](../BENCHMARKING.md#matches-of-22-december-2026)).

**Tests.** Tablebases with 5 pieces: 24 tables, 10,000 positions with up to 5 pieces, about
half of them from these tables, no difference to the C++ engine (#15). The list of conditions
for a stable release now also names the long stability test, as issue #32 already did.

**Not changed.** The network, the UCI options, the opening book and the packages. The
conditions for a stable release are still open: [Before a stable release](README.md#before-a-stable-release).
