Nayeem @VERSION@ Chess Engine
==========================

A free UCI chess engine by Mohamed Nayeem, derived from Stockfish and written in Rust.
Version 11.0.0 was 3 to 10 % slower than the C++ version of this project; later versions
were not measured against it. A first match of 1,000 games of 11.0.0 against the C++
version showed no clear difference, but it was too short to show that both are equally
strong. It is not stronger than Stockfish.

Which package
  portable  Every computer with 64-bit Windows 10 or 11 (tested on Windows 11). Uses AVX2
            if the processor has it, otherwise SSSE3 (Intel since the Core 2, AMD since
            Bulldozer and Bobcat), otherwise the slower scalar code (older AMD processors
            such as Athlon 64, Athlon II, Phenom and the first A-series).
  avx2      Processors with AVX2 and BMI2, most since about 2013. A little faster. If the
            engine does not start, use the portable package.

Nothing has to be installed, and the neural network is inside nayeem.exe. The program is not
signed, so Windows may warn about an unknown publisher. Compare the checksum with
SHA256SUMS.txt on the download page.

Fritz and ChessBase
  1. Unpack the archive into a folder where it can stay, for example C:\Chess\Nayeem.
  2. Choose "Create UCI Engine" in the engine section of the menu or the Home tab.
  3. Select nayeem.exe, wait until the name appears, and confirm.
  4. Set Hash and Threads in the engine parameters.
  5. If Fritz shows "kN" for the engine instead of "kN/s", it probably shows the number of
     nodes instead of the speed: according to the help of Fritz, a click (Fritz 18) or
     right-click (Fritz 19) on this display switches between the two. This was not yet
     checked in Fritz. If it does not switch, please report it (issue 29).

Speed
  The speed that a chess program shows depends on the processor, on Threads and on other
  programs running at the same time. Nayeem starts with 1 thread, as Stockfish does; set
  Threads in the engine parameters. According to the ChessBase help, Fritz, ChessBase and
  Playchess use the number of threads set for a UCI engine as it is. To see what the engine
  uses, look for these lines at the start of a search, or type "go depth 10" after starting
  nayeem.exe:
    info string Using 1 thread
    info string NNUE evaluation using ... AVX2)
  The last word is AVX-VNNI, AVX2, SSSE3 or scalar. Up to 11.0.0 the portable package used
  the slow scalar code on processors without AVX2. With one thread the SSSE3 code was
  about 3.4 times as fast in a test on one computer, on which it was selected for the test.

Arena, Cute Chess, En Croissant and other UCI programs
  Add nayeem.exe as a new engine with the protocol UCI.

Test without a chess program
  Start nayeem.exe and type
    uci
    go depth 20
    quit
  "nayeem.exe bench" in a console searches @BENCH@ nodes if everything is correct.

Opening book
  No book is included. Set OwnBook to true and Book File to a PolyGlot book (.bin). Switch
  the book of the chess program off then.

Known limits
  - Threads are not bound to processors. This matters only on computers with several
    processors.
  - On a processor with performance and efficiency cores, both versions of Nayeem, Rust
    and C++, lost some games on time in a test with 8 threads and 10 s + 0.1 s per game,
    when the games were not bound to the performance cores.
  - Deferred by the owner, not done for this version: a long match that could exclude a
    loss of more than 3 Elo against the C++ version, tests on AMD processors and on
    processors without AVX2, a stability test of 8 hours, and a test in a second chess
    program. The owner used the preview 11.0.0-rc.1 in Fritz; this version was not run in
    Fritz.
  - Stockfish commits after the version that this one follows are not included (issue 89).
    One of them keeps "go movetime" from running over when the position to search is in
    the tablebases: with 50 ms per move and tables not yet in memory, 88 of 2809 moves of
    Stockfish took more than 100 ms before that correction and 26 after.
  - Not tested: tablebases with 6 or more pieces. Of those with 5 pieces, 24 were tested.
  - All: https://github.com/mnayeemdev/Nayeem-Chess-Engine/blob/@TAG@/docs/rust/README.md

Problems
  https://github.com/mnayeemdev/Nayeem-Chess-Engine/issues
  Please give the package, Windows version, processor, chess program, Threads, Hash, time
  control, the position (FEN) or game (PGN), and the steps to repeat the problem.

Licence and source
  GNU General Public License version 3, see Copying.txt. The authors of Stockfish are listed
  in AUTHORS. The network @NETWORK@ was trained by the Stockfish project on
  data of the Leela Chess Zero project, available under the Open Database License.
  The program also contains the standard library of Rust, which is under the MIT and Apache
  2.0 licences, see Rust-library-licences.html.
  Complete source of this package:
  https://github.com/mnayeemdev/Nayeem-Chess-Engine/tree/@TAG@
  Exact versions are in BUILD.txt.
