# Review of pull request #1

Review of the migration to Stockfish `10aa82cd333ff871131e6f5f679ae766868ec93f` at head
`34dd3f4e8a5516687061c88950b46a016c98c750`, done on 21 December 2026 before the merge.

There were two reviews. One was done by the AI assistant that wrote the migration, so it is
**not independent**. The other was done by a separate AI agent that was given only the
code and the task, without the results or suspicions of the first. It is called "second
review" below. Its findings were reproduced before they were acted on. No human reviewed
the code.

## Findings and fixes

No defect was found that affects normal play. "Found by" says who found it first.

| # | Finding | Severity | Found by | Status |
| --- | --- | --- | --- | --- |
| 1 | The sanitizer jobs of the workflow did not run the book tests, and the upstream tests leave the book off. The book code was never checked there. | Medium | Owner | Fixed, step added to both jobs, with `halt_on_error=1` |
| 2 | `tests/nayeem.py` stopped engines by force and ignored their exit codes and output. An engine with undefined behaviour planted in the book code passed all book tests. | Medium | Both | Fixed. Each engine is ended with `quit`, its exit code and complete output are checked, and the harness is tested with a fake engine. |
| 3 | The test for damaged book files proved nothing. It was satisfied by the message about the default book, which is always missing in the test. | Medium | Second review | Fixed. An engine without the size checks now fails the test. |
| 4 | With `searchmoves` the same command was answered from the book or by a search at random, in a test 52 and 148 times of 200. The move was always allowed. | Low | First review | Fixed. The book is not used with `searchmoves`. |
| 5 | With the testing option `nodestime` the increment of book moves was lost. | Low | Second review | Fixed. Normal time control was not affected. |
| 6 | The published PolyGlot keys use 51 of the 781 random numbers, and other tests read the numbers from the source under test. | Low | Second review | Fixed. The table equals that of Stockfish 5, and a checksum is part of the tests. |
| 7 | The en passant limitation of the book was mentioned only in a code comment. | Low | Second review | Documented in the README |
| 8 | A second push to `master` would cancel the workflow run of the first. | Low | Second review | Fixed |
| 9 | A comment said that Stockfish supported PolyGlot books up to version 6. It was version 5. | Low | First review | Fixed |
| 10 | The workflow does not build with `profile-build` or `x86-64-universal`, which the README recommends. | Low | Second review | Open. Both were built and tested locally. |

Finding 2 also means that the first validation report claimed too much. It said that the
book tests ran under both sanitizers with "no reports", but reports would not have been
noticed. The tests were repeated with the corrected harness, see the
[validation report](VALIDATION_REPORT.md).

## Checked without findings

| Area | Result |
| --- | --- |
| Move legality | The book chooses only from the legal moves of the position. 1067 random books with mostly invalid entries led to 3435 book moves and 12570 searches, all with legal moves. |
| Keys, castling, promotion, en passant, Chess960 | The second review compared about 6350 positions with python-chess. All expected book moves were played, except for the en passant case in finding 7 and repeated positions. |
| Weights | Selection is proportional to the weights, and moves with weight zero are not played |
| Malformed files | Missing, empty, truncated, unsorted and random files and directories are handled |
| Threads | The book is read only by the thread that reads commands, before a search starts. Changes of options wait for the search. The ponder flag is atomic. |
| Book off | Same bench and same search output as the pinned Stockfish |
| Network | Loading code is unchanged. A missing network ends the engine with an error. |
| Attribution | No Stockfish copyright notice was changed. `Copying.txt` and the Stockfish list in `AUTHORS` are unchanged. |
| History | `8eeff563` and `10aa82cd` are both ancestors. `a3be4a5d` has exactly the tree of `10aa82cd`. |
| Workflow | Read-only token, no secrets, actions pinned by commit |

`ucinewgame` or a second `go` sent during `go ponder` or `go infinite` blocks the engine.
Unmodified Stockfish does the same. The UCI protocol requires `stop` first, so this was
not changed.
