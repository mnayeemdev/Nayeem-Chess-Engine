// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Bitboard helpers.

use crate::types::*;

pub const FILE_A_BB: Bitboard = 0x0101010101010101;
pub const FILE_H_BB: Bitboard = FILE_A_BB << 7;
pub const RANK_1_BB: Bitboard = 0xFF;
pub const RANK_2_BB: Bitboard = RANK_1_BB << 8;
pub const RANK_3_BB: Bitboard = RANK_1_BB << 16;
pub const RANK_6_BB: Bitboard = RANK_1_BB << 40;
pub const RANK_7_BB: Bitboard = RANK_1_BB << 48;
pub const RANK_8_BB: Bitboard = RANK_1_BB << 56;

/// The bitboard with only `s` set.
#[inline(always)]
pub const fn bb(s: Square) -> Bitboard {
    debug_assert!(is_ok(s));
    1u64 << (s & 63)
}
#[inline(always)]
pub const fn more_than_one(b: Bitboard) -> bool {
    b & b.wrapping_sub(1) != 0
}
#[inline(always)]
pub const fn file_bb(s: Square) -> Bitboard {
    FILE_A_BB << file_of(s)
}
#[inline(always)]
pub const fn rank_bb(s: Square) -> Bitboard {
    RANK_1_BB << (8 * rank_of(s))
}
#[inline(always)]
pub const fn popcount(b: Bitboard) -> i32 {
    b.count_ones() as i32
}
#[inline(always)]
pub const fn lsb(b: Bitboard) -> Square {
    debug_assert!(b != 0);
    (b.trailing_zeros() & 63) as Square
}
#[inline(always)]
pub const fn msb(b: Bitboard) -> Square {
    debug_assert!(b != 0);
    (63 ^ (b.leading_zeros() & 63)) as Square
}
/// Removes the lowest square from `b` and returns it.
#[inline(always)]
pub fn pop_lsb(b: &mut Bitboard) -> Square {
    let s = lsb(*b);
    *b &= b.wrapping_sub(1);
    s
}

/// Moves all squares by one step, or two steps up or down. Squares that would
/// leave the board disappear.
#[inline(always)]
pub const fn shift(b: Bitboard, d: Direction) -> Bitboard {
    match d {
        NORTH => b << 8,
        SOUTH => b >> 8,
        16 => b << 16,
        -16 => b >> 16,
        EAST => (b & !FILE_H_BB) << 1,
        WEST => (b & !FILE_A_BB) >> 1,
        NORTH_EAST => (b & !FILE_H_BB) << 9,
        NORTH_WEST => (b & !FILE_A_BB) << 7,
        SOUTH_EAST => (b & !FILE_H_BB) >> 7,
        SOUTH_WEST => (b & !FILE_A_BB) >> 9,
        _ => 0,
    }
}

/// All squares attacked by the pawns `b` of colour `c`.
#[inline(always)]
pub const fn pawn_attacks_bb(c: Color, b: Bitboard) -> Bitboard {
    if c == WHITE {
        shift(b, NORTH_WEST) | shift(b, NORTH_EAST)
    } else {
        shift(b, SOUTH_WEST) | shift(b, SOUTH_EAST)
    }
}

const PAWN_PAIR_BB: [Bitboard; 64] = {
    let mut t = [0; 64];
    let mut s = 0;
    while s < 64 {
        let file = file_bb(s);
        let files = file | shift(file, EAST) | shift(file, WEST);
        t[s] = files & !(RANK_1_BB | RANK_8_BB) & !bb(s);
        s += 1;
    }
    t
};

/// Squares on the same or a neighbouring file where another pawn can stand.
#[inline(always)]
pub const fn pawn_pair_bb(s: Square) -> Bitboard {
    PAWN_PAIR_BB[s & 63]
}
