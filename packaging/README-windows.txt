Nayeem 11.0 Chess Engine - Rust Preview (@VERSION@)
===================================================

A free UCI chess engine by Mohamed Nayeem, derived from Stockfish and written in Rust.
This is a preview for testing, not a stable release. Its playing strength has not been
measured in a match, and it is a little slower than the C++ version of this project.

Which package
  portable  Every 64-bit Windows computer. Uses AVX2 if the processor has it.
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
  - Not tested: tablebases with 5 or more pieces, AMD processors, processors without AVX2,
    and chess programs with a board.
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
