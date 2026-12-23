// Nayeem Chess Engine, Rattle dialect prototype. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Bitboard helpers. A bitboard is a `u64` with bit `s` for square `s`.

use crate::types::*;

pub const FILE_A_BB: Bitboard = 0x0101010101010101;
pub const FILE_H_BB: Bitboard = FILE_A_BB << 7;
pub const RANK_1_BB: Bitboard = 0xFF;
pub const RANK_2_BB: Bitboard = RANK_1_BB << 8;
pub const RANK_3_BB: Bitboard = RANK_1_BB << 16;
pub const RANK_6_BB: Bitboard = RANK_1_BB << 40;
pub const RANK_7_BB: Bitboard = RANK_1_BB << 48;
pub const RANK_8_BB: Bitboard = RANK_1_BB << 56;

/// The bitboard with only `s` set. A square off the board aborts, by the shift.
pub const fn bb(s: Square) -> Bitboard {
    1u64 << s
}
pub const fn more_than_one(b: Bitboard) -> bool {
    b & b.wrapping_sub(1) != 0
}
pub const fn file_bb(s: Square) -> Bitboard {
    FILE_A_BB << file_of(s)
}
pub const fn rank_bb(s: Square) -> Bitboard {
    RANK_1_BB << (8 * rank_of(s))
}
pub const fn popcount(b: Bitboard) -> u32 {
    b.count_ones()
}
/// The lowest square of a bitboard that is not empty.
pub const fn lsb(b: Bitboard) -> Square {
    (b.trailing_zeros() & 63) as Square
}
/// The highest square of a bitboard that is not empty.
pub const fn msb(b: Bitboard) -> Square {
    (63 ^ (b.leading_zeros() & 63)) as Square
}
/// Removes the lowest square from `b` and returns it.
pub fn pop_lsb(b: &mut Bitboard) -> Square {
    let s = lsb(*b);
    *b &= b.wrapping_sub(1);
    s
}

/// Moves all squares by one step, or two steps up or down. Squares that would
/// leave the board disappear: a shift drops the bits that leave the word.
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
pub const fn pawn_attacks_bb(c: Color, b: Bitboard) -> Bitboard {
    if c == WHITE {
        shift(b, NORTH_WEST) | shift(b, NORTH_EAST)
    } else {
        shift(b, SOUTH_WEST) | shift(b, SOUTH_EAST)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_squares() {
        let mut s = 0;
        while s < 64 {
            let b = bb(s);
            assert_eq!(popcount(b), 1);
            assert_eq!(lsb(b), s);
            assert_eq!(msb(b), s);
            assert!(file_bb(s) & b != 0 && rank_bb(s) & b != 0);
            s += 1;
        }
        assert!(!more_than_one(bb(3)) && more_than_one(bb(3) | bb(60)));
        let mut b = bb(5) | bb(40);
        assert_eq!(pop_lsb(&mut b), 5);
        assert_eq!(pop_lsb(&mut b), 40);
        assert_eq!(b, 0);
    }

    #[test]
    fn shifts_drop_squares_that_leave_the_board() {
        assert_eq!(shift(FILE_H_BB, EAST), 0);
        assert_eq!(shift(FILE_A_BB, WEST), 0);
        assert_eq!(shift(RANK_8_BB, NORTH), 0);
        assert_eq!(shift(RANK_1_BB, SOUTH), 0);
        assert_eq!(shift(bb(SQ_E1), NORTH_EAST), bb(13));
        assert_eq!(pawn_attacks_bb(WHITE, bb(8)), bb(17));
        assert_eq!(pawn_attacks_bb(BLACK, bb(55)), bb(46));
    }
}
