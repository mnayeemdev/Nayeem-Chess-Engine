// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Hash keys. The constants are the same as in the C++ engine, so keys of
//! both engines can be compared.

use crate::types::*;

pub const SIDE: Key = 1;

pub(crate) struct Keys {
    pub psq: [[Key; 64]; 16],
    enpassant: [Key; 8],
    castling: [Key; 16],
}

const fn next(s: &mut u64) -> Key {
    *s ^= *s >> 12;
    *s ^= *s << 25;
    *s ^= *s >> 27;
    s.wrapping_mul(2685821657736338717) << 1
}

pub(crate) const fn generate_keys() -> Keys {
    let mut k = Keys { psq: [[0; 64]; 16], enpassant: [0; 8], castling: [0; 16] };
    let mut seed = 1070372;
    let mut p = 0;
    while p < 12 {
        let mut s = 0;
        while s < 64 {
            k.psq[PIECES[p]][s] = next(&mut seed);
            s += 1;
        }
        p += 1;
    }
    let mut i = 0;
    while i < 8 {
        // Pawns on these squares promote, so their keys stay zero
        k.psq[W_PAWN][SQ_A8 + i] = 0;
        k.psq[B_PAWN][i] = 0;
        k.enpassant[i] = next(&mut seed);
        i += 1;
    }
    i = 0;
    while i < 16 {
        k.castling[i] = next(&mut seed);
        i += 1;
    }
    k
}

static KEYS: Keys = generate_keys();

#[inline(always)]
pub fn psq(pc: Piece, s: Square) -> Key {
    KEYS.psq[pc & 15][s & 63]
}
#[inline(always)]
pub fn enpassant(file: usize) -> Key {
    KEYS.enpassant[file & 7]
}
#[inline(always)]
pub fn castling(cr: CastlingRights) -> Key {
    KEYS.castling[cr & 15]
}
#[inline(always)]
pub fn material(pc: Piece, count: i32) -> Key {
    psq(pc, 8 + count as usize)
}
