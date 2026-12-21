// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Attack tables and sliding attacks by hyperbola quintessence.

use crate::bitboard::*;
use crate::types::*;

#[repr(C, align(32))]
#[derive(Clone, Copy)]
struct DualMagic {
    diag: Bitboard,
    antidiag: Bitboard,
    file: Bitboard,
    square: Bitboard,
}

/// The square reached by `step` from `s`, or nothing if it leaves the board.
const fn safe_destination(s: Square, step: i32) -> Bitboard {
    let to = s as i32 + step;
    if to < 0 || to > 63 {
        return 0;
    }
    let d = file_of(s) as i32 - file_of(to as Square) as i32;
    if d >= -2 && d <= 2 { bb(to as Square) } else { 0 }
}

const fn ray(sq: Square, d: Direction, occupied: Bitboard) -> Bitboard {
    let mut attacks = 0;
    let mut s = sq;
    loop {
        let dest = safe_destination(s, d);
        if dest == 0 {
            return attacks;
        }
        attacks |= dest;
        if occupied & dest != 0 {
            return attacks;
        }
        s = step(s, d);
    }
}

const fn sliding_attack(pt: PieceType, s: Square, occ: Bitboard) -> Bitboard {
    if pt == ROOK {
        ray(s, NORTH, occ) | ray(s, SOUTH, occ) | ray(s, EAST, occ) | ray(s, WEST, occ)
    } else {
        ray(s, NORTH_EAST, occ)
            | ray(s, SOUTH_EAST, occ)
            | ray(s, SOUTH_WEST, occ)
            | ray(s, NORTH_WEST, occ)
    }
}

const fn leaper(s: Square, steps: [i32; 8]) -> Bitboard {
    let mut b = 0;
    let mut i = 0;
    while i < 8 {
        b |= safe_destination(s, steps[i]);
        i += 1;
    }
    b
}

static DUAL_MAGICS: [DualMagic; 64] = {
    let mut t = [DualMagic { diag: 0, antidiag: 0, file: 0, square: 0 }; 64];
    let mut s = 0;
    while s < 64 {
        t[s] = DualMagic {
            diag: ray(s, NORTH_EAST, 0) | ray(s, SOUTH_WEST, 0),
            antidiag: ray(s, NORTH_WEST, 0) | ray(s, SOUTH_EAST, 0),
            file: file_bb(s) ^ bb(s),
            square: bb(s),
        };
        s += 1;
    }
    t
};

static RANK_ATTACKS: [[u8; 8]; 64] = {
    let mut t = [[0; 8]; 64];
    let mut occ = 0;
    while occ < 64 {
        let mut f = 0;
        while f < 8 {
            t[occ][f] = sliding_attack(ROOK, f, (occ << 1) as Bitboard) as u8;
            f += 1;
        }
        occ += 1;
    }
    t
};

/// Attacks on an empty board. The entries 0 and 1 are the attacks of white and
/// black pawns, the others are indexed by piece type.
static PSEUDO_ATTACKS: [[Bitboard; 64]; 8] = {
    let mut t = [[0; 64]; 8];
    let mut s = 0;
    while s < 64 {
        t[WHITE][s] = pawn_attacks_bb(WHITE, bb(s));
        t[BLACK][s] = pawn_attacks_bb(BLACK, bb(s));
        t[KNIGHT][s] = pseudo_attacks_const(KNIGHT, s);
        t[KING][s] = pseudo_attacks_const(KING, s);
        t[BISHOP][s] = sliding_attack(BISHOP, s, 0);
        t[ROOK][s] = sliding_attack(ROOK, s, 0);
        t[QUEEN][s] = t[BISHOP][s] | t[ROOK][s];
        s += 1;
    }
    t
};

static LINE_BB: [[Bitboard; 64]; 64] = {
    let mut t = [[0; 64]; 64];
    let mut a = 0;
    while a < 64 {
        let bishop = sliding_attack(BISHOP, a, 0);
        let rook = sliding_attack(ROOK, a, 0);
        let mut b = 0;
        while b < 64 {
            if bishop & bb(b) != 0 {
                t[a][b] = (bishop & sliding_attack(BISHOP, b, 0)) | bb(a) | bb(b);
            } else if rook & bb(b) != 0 {
                t[a][b] = (rook & sliding_attack(ROOK, b, 0)) | bb(a) | bb(b);
            }
            b += 1;
        }
        a += 1;
    }
    t
};

static BETWEEN_BB: [[Bitboard; 64]; 64] = {
    let mut t = [[0; 64]; 64];
    let mut a = 0;
    while a < 64 {
        let mut b = 0;
        while b < 64 {
            t[a][b] = (LINE_BB[a][b] & ((!0 << a) ^ (!0 << b)) & !bb(a)) | bb(b);
            b += 1;
        }
        a += 1;
    }
    t
};

/// Indexed by the second square first.
static RAY_PASS_BB: [[Bitboard; 64]; 64] = {
    let mut t = [[0; 64]; 64];
    let mut a = 0;
    while a < 64 {
        let mut b = 0;
        while b < 64 {
            // Squares beyond a, seen in the direction of b
            let side = if b > a { (!0 << a) & !bb(a) } else { bb(a) - 1 };
            t[b][a] = LINE_BB[a][b] & side;
            b += 1;
        }
        a += 1;
    }
    t
};

/// The line through both squares from edge to edge, empty if there is none.
#[inline(always)]
pub fn line_bb(a: Square, b: Square) -> Bitboard {
    LINE_BB[a & 63][b & 63]
}
/// The squares between `a` and `b`, without `a` but with `b`.
#[inline(always)]
pub fn between_bb(a: Square, b: Square) -> Bitboard {
    BETWEEN_BB[a & 63][b & 63]
}
/// The ray from `a` through `b` to the edge, without `a`.
#[inline(always)]
pub fn ray_pass_bb(a: Square, b: Square) -> Bitboard {
    RAY_PASS_BB[b & 63][a & 63]
}
#[inline(always)]
pub fn diag_mask_bb(s: Square) -> Bitboard {
    DUAL_MAGICS[s & 63].diag
}
#[inline(always)]
pub fn antidiag_mask_bb(s: Square) -> Bitboard {
    DUAL_MAGICS[s & 63].antidiag
}
#[inline(always)]
pub fn pawn_attacks(c: Color, s: Square) -> Bitboard {
    PSEUDO_ATTACKS[c & 1][s & 63]
}
/// Attacks of a piece other than a pawn on an empty board.
#[inline(always)]
pub fn pseudo_attacks(pt: PieceType, s: Square) -> Bitboard {
    debug_assert!(pt >= KNIGHT);
    PSEUDO_ATTACKS[pt & 7][s & 63]
}

/// The same for constants, which cannot use the table.
pub(crate) const fn pseudo_attacks_const(pt: PieceType, s: Square) -> Bitboard {
    match pt {
        KNIGHT => leaper(s, [-17, -15, -10, -6, 6, 10, 15, 17]),
        KING => leaper(s, [-9, -8, -7, -1, 1, 7, 8, 9]),
        QUEEN => sliding_attack(BISHOP, s, 0) | sliding_attack(ROOK, s, 0),
        _ => sliding_attack(pt, s, 0),
    }
}

/// Attacks of a bishop and of a rook on `s`.
#[inline(always)]
pub fn both_attacks_bb(s: Square, occupied: Bitboard) -> (Bitboard, Bitboard) {
    let m = &DUAL_MAGICS[s & 63];
    let shift = s & 56;
    let occ6 = ((occupied >> shift) & 0x7e) >> 1;
    let rank = (RANK_ATTACKS[occ6 as usize][file_of(s)] as Bitboard) << shift;

    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    // SAFETY: AVX2 is enabled for the whole build, and the load reads one
    // aligned `DualMagic` of 32 bytes.
    unsafe {
        use core::arch::x86_64::*;
        let swap = _mm256_set_epi8(
            8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 0,
            1, 2, 3, 4, 5, 6, 7,
        );
        let mask = _mm256_load_si256(m as *const DualMagic as *const __m256i);
        let rs = _mm256_set1_epi64x(m.square as i64);
        let rrs = _mm256_shuffle_epi8(rs, swap);
        let o = _mm256_and_si256(mask, _mm256_set1_epi64x(occupied as i64));
        let fwd = _mm256_sub_epi64(o, rs);
        let rev = _mm256_shuffle_epi8(_mm256_sub_epi64(_mm256_shuffle_epi8(o, swap), rrs), swap);
        let r = _mm256_and_si256(_mm256_xor_si256(fwd, rev), mask);
        let diagonals = _mm256_castsi256_si128(r);
        let bishop = _mm_or_si128(diagonals, _mm_srli_si128(diagonals, 8));
        let file = _mm256_extracti128_si256(r, 1);
        (_mm_cvtsi128_si64(bishop) as u64, _mm_cvtsi128_si64(file) as u64 | rank)
    }
    #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
    {
        let rr = m.square.swap_bytes();
        let hyperbola = |mask: Bitboard| {
            let o = occupied & mask;
            (o.wrapping_sub(m.square) ^ o.swap_bytes().wrapping_sub(rr).swap_bytes()) & mask
        };
        (hyperbola(m.diag) | hyperbola(m.antidiag), hyperbola(m.file) | rank)
    }
}

/// Attacks of a piece other than a pawn. Sliding attacks stop at the first
/// occupied square.
#[inline(always)]
pub fn attacks_bb(pt: PieceType, s: Square, occupied: Bitboard) -> Bitboard {
    debug_assert!(pt >= KNIGHT);
    match pt {
        BISHOP => both_attacks_bb(s, occupied).0,
        ROOK => both_attacks_bb(s, occupied).1,
        QUEEN => {
            let (b, r) = both_attacks_bb(s, occupied);
            b | r
        }
        _ => pseudo_attacks(pt, s),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sliders_match_the_slow_generator() {
        let mut seed = 88172645463325252u64;
        for i in 0..200_000 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let occ = seed & seed.rotate_left(21);
            let s = i % 64;
            let expected = (sliding_attack(BISHOP, s, occ), sliding_attack(ROOK, s, occ));
            assert_eq!(both_attacks_bb(s, occ), expected);
        }
    }

    #[test]
    fn lines() {
        assert_eq!(between_bb(0, 3), 0b1110);
        assert_eq!(between_bb(0, 17), bb(17));
        assert_eq!(line_bb(1, 3), RANK_1_BB);
        assert_eq!(ray_pass_bb(2, 4), 0b1111_1000);
        assert_eq!(ray_pass_bb(4, 2), 0b1111);
    }
}
