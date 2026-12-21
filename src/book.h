/*
  Nayeem Chess Engine, a UCI chess playing engine derived from Stockfish
  Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
  Copyright (C) 2016-2026 Mohamed Nayeem

  Nayeem Chess Engine is free software: you can redistribute it and/or modify
  it under the terms of the GNU General Public License as published by
  the Free Software Foundation, either version 3 of the License, or
  (at your option) any later version.

  Nayeem Chess Engine is distributed in the hope that it will be useful,
  but WITHOUT ANY WARRANTY; without even the implied warranty of
  MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
  GNU General Public License for more details.

  You should have received a copy of the GNU General Public License
  along with this program.  If not, see <http://www.gnu.org/licenses/>.
*/

#ifndef BOOK_H_INCLUDED
#define BOOK_H_INCLUDED

#include <filesystem>
#include <fstream>
#include <optional>

#include "misc.h"
#include "types.h"

namespace Stockfish {

class Position;

// Read-only access to an opening book in PolyGlot .bin format
class PolyglotBook {
   public:
    PolyglotBook();

    // Opens the book, replacing any previous one, and returns the number of
    // entries, or nothing if the file is missing or not a PolyGlot book.
    std::optional<usize> open(const std::filesystem::path& path);
    void                 close();

    // Returns a legal book move for the position, or Move::none(). The highest
    // weighted move is chosen if pickBest is set, otherwise a random one with
    // a probability proportional to its weight.
    Move probe(const Position& pos, bool pickBest);

    static Key key(const Position& pos);

   private:
    struct Entry {
        u64 key;
        u16 move;
        u16 weight;
    };

    std::optional<Entry> read(usize index);

    std::ifstream file;
    usize         entryCount = 0;
    PRNG          rng;
};

}  // namespace Stockfish

#endif  // #ifndef BOOK_H_INCLUDED
