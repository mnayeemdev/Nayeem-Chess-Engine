// Nayeem Chess Engine, Rattle dialect prototype. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Hash keys. The constants are the same as in the C++ engine, so keys of
//! both engines can be compared. Every multiplication that wraps says so.

use crate::types::*;

/// Bit 0 of a key is the side to move. All other keys leave it free.
pub const SIDE: Key = 1;

struct Keys {
    psq: [[Key; 64]; 16],
    enpassant: [Key; 8],
    castling: [Key; 16],
}

/// One step of the C++ engine's xorshift generator.
const fn xorshift(seed: u64) -> u64 {
    let mut s = seed;
    s ^= s >> 12;
    s ^= s << 25;
    s ^= s >> 27;
    s
}

const fn key_of(seed: u64) -> Key {
    seed.wrapping_mul(2685821657736338717) << 1
}

const fn generate_keys() -> Keys {
    let mut k = Keys { psq: [[0; 64]; 16], enpassant: [0; 8], castling: [0; 16] };
    let mut seed = 1070372;
    let mut p = 0;
    while p < 12 {
        let mut s = 0;
        while s < 64 {
            seed = xorshift(seed);
            k.psq[PIECES[p]][s] = key_of(seed);
            s += 1;
        }
        p += 1;
    }
    let mut i = 0;
    while i < 8 {
        // Pawns on these squares promote, so their keys stay zero
        k.psq[W_PAWN][SQ_A8 + i] = 0;
        k.psq[B_PAWN][i] = 0;
        seed = xorshift(seed);
        k.enpassant[i] = key_of(seed);
        i += 1;
    }
    i = 0;
    while i < 16 {
        seed = xorshift(seed);
        k.castling[i] = key_of(seed);
        i += 1;
    }
    k
}

static KEYS: Keys = generate_keys();

pub fn psq(pc: Piece, s: Square) -> Key {
    KEYS.psq[pc][s]
}
pub fn enpassant(file: usize) -> Key {
    KEYS.enpassant[file]
}
pub fn castling(cr: CastlingRights) -> Key {
    KEYS.castling[cr]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_distinct_and_leave_the_side_bit_free() {
        let mut all = Vec::new();
        for &pc in &PIECES {
            for s in 0..64 {
                let k = psq(pc, s);
                assert_eq!(k & SIDE, 0);
                let promotes = (pc == W_PAWN && s >= SQ_A8) || (pc == B_PAWN && s < 8);
                assert_eq!(k == 0, promotes);
                if k != 0 {
                    all.push(k);
                }
            }
        }
        for i in 0..8 {
            all.push(enpassant(i));
        }
        for cr in 0..16 {
            all.push(castling(cr));
        }
        let n = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), n);
        assert_eq!(n, 12 * 64 - 16 + 8 + 16);
    }
}
