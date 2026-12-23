// Nayeem Chess Engine, Rattle dialect prototype. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Attack tables, and sliding attacks by hyperbola quintessence.
//!
//! This is the portable path of `rust/src/attacks.rs`. The AVX2 path there uses
//! `core::arch`, which Rattle doesn't have. All tables are statics that a
//! `const fn` computes, each with fewer than 65,536 scalars, the limit of
//! Rattle's generated proofs. Magic bitboards would need larger tables.

use crate::bitboard::*;
use crate::types::*;

/// The lines through a square, without the square, and the square itself.
#[derive(Clone, Copy)]
struct Masks {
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

/// The squares from `sq` in direction `d`, up to the first occupied one.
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

/// Slow sliding attacks of a bishop or a rook, by walking the rays.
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

const KNIGHT_STEPS: [i32; 8] = [-17, -15, -10, -6, 6, 10, 15, 17];
const KING_STEPS: [i32; 8] = [-9, -8, -7, -1, 1, 7, 8, 9];

const fn build_masks() -> [Masks; 64] {
    let mut t = [Masks { diag: 0, antidiag: 0, file: 0, square: 0 }; 64];
    let mut s = 0;
    while s < 64 {
        t[s] = Masks {
            diag: ray(s, NORTH_EAST, 0) | ray(s, SOUTH_WEST, 0),
            antidiag: ray(s, NORTH_WEST, 0) | ray(s, SOUTH_EAST, 0),
            file: file_bb(s) ^ bb(s),
            square: bb(s),
        };
        s += 1;
    }
    t
}

/// Attacks along the first rank, indexed by the six inner squares that are
/// occupied and by the file of the rook. The cast keeps the first rank.
const fn build_rank_attacks() -> [[u8; 8]; 64] {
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
}

/// Attacks on an empty board. The entries 0 and 1 are the attacks of white and
/// black pawns, the others are indexed by piece type.
const fn build_pseudo_attacks() -> [[Bitboard; 64]; 8] {
    let mut t = [[0; 64]; 8];
    let mut s = 0;
    while s < 64 {
        t[WHITE][s] = pawn_attacks_bb(WHITE, bb(s));
        t[BLACK][s] = pawn_attacks_bb(BLACK, bb(s));
        t[KNIGHT][s] = leaper(s, KNIGHT_STEPS);
        t[KING][s] = leaper(s, KING_STEPS);
        t[BISHOP][s] = sliding_attack(BISHOP, s, 0);
        t[ROOK][s] = sliding_attack(ROOK, s, 0);
        t[QUEEN][s] = t[BISHOP][s] | t[ROOK][s];
        s += 1;
    }
    t
}

/// The line through both squares from edge to edge, empty if there is none.
const fn line_through(a: Square, b: Square) -> Bitboard {
    let bishop = sliding_attack(BISHOP, a, 0);
    let rook = sliding_attack(ROOK, a, 0);
    if bishop & bb(b) != 0 {
        (bishop & sliding_attack(BISHOP, b, 0)) | bb(a) | bb(b)
    } else if rook & bb(b) != 0 {
        (rook & sliding_attack(ROOK, b, 0)) | bb(a) | bb(b)
    } else {
        0
    }
}

const fn build_lines() -> [[Bitboard; 64]; 64] {
    let mut t = [[0; 64]; 64];
    let mut a = 0;
    while a < 64 {
        let mut b = 0;
        while b < 64 {
            t[a][b] = line_through(a, b);
            b += 1;
        }
        a += 1;
    }
    t
}

/// Computes the line again, so that no static reads another one.
const fn build_between() -> [[Bitboard; 64]; 64] {
    let mut t = [[0; 64]; 64];
    let mut a = 0;
    while a < 64 {
        let mut b = 0;
        while b < 64 {
            let side = (!0u64 << a) ^ (!0u64 << b);
            t[a][b] = (line_through(a, b) & side & !bb(a)) | bb(b);
            b += 1;
        }
        a += 1;
    }
    t
}

static MASKS: [Masks; 64] = build_masks();
static RANK_ATTACKS: [[u8; 8]; 64] = build_rank_attacks();
static PSEUDO_ATTACKS: [[Bitboard; 64]; 8] = build_pseudo_attacks();
static LINE_BB: [[Bitboard; 64]; 64] = build_lines();
static BETWEEN_BB: [[Bitboard; 64]; 64] = build_between();

/// The line through both squares from edge to edge, empty if there is none.
pub fn line_bb(a: Square, b: Square) -> Bitboard {
    LINE_BB[a][b]
}
/// The squares between `a` and `b`, without `a` but with `b`.
pub fn between_bb(a: Square, b: Square) -> Bitboard {
    BETWEEN_BB[a][b]
}
pub fn diag_mask_bb(s: Square) -> Bitboard {
    MASKS[s].diag
}
pub fn antidiag_mask_bb(s: Square) -> Bitboard {
    MASKS[s].antidiag
}
pub fn pawn_attacks(c: Color, s: Square) -> Bitboard {
    PSEUDO_ATTACKS[c][s]
}
/// Attacks of a piece other than a pawn on an empty board.
pub fn pseudo_attacks(pt: PieceType, s: Square) -> Bitboard {
    PSEUDO_ATTACKS[pt][s]
}

/// The attacks along one line through the slider's square `square`, which
/// `mask` doesn't contain. `o - r` sets the squares up to the first blocker
/// above the slider, and the same in byte-reversed order sets those below it.
/// Both subtractions wrap on purpose when no blocker is left on that side.
fn hyperbola(occupied: Bitboard, mask: Bitboard, square: Bitboard) -> Bitboard {
    let o = occupied & mask;
    let forward = o.wrapping_sub(square);
    let reverse = o.swap_bytes().wrapping_sub(square.swap_bytes()).swap_bytes();
    (forward ^ reverse) & mask
}

/// Attacks of a bishop and of a rook on `s`. Byte reversal doesn't work along
/// a rank, so the rank comes from a table.
pub fn both_attacks_bb(s: Square, occupied: Bitboard) -> (Bitboard, Bitboard) {
    let m = MASKS[s];
    let shift = s & 56;
    let occ6 = ((occupied >> shift) & 0x7e) >> 1;
    let rank = (RANK_ATTACKS[occ6 as usize][file_of(s)] as Bitboard) << shift;
    let bishop = hyperbola(occupied, m.diag, m.square) | hyperbola(occupied, m.antidiag, m.square);
    let rook = hyperbola(occupied, m.file, m.square) | rank;
    (bishop, rook)
}

/// Attacks of a piece other than a pawn. Sliding attacks stop at the first
/// occupied square.
pub fn attacks_bb(pt: PieceType, s: Square, occupied: Bitboard) -> Bitboard {
    if pt == BISHOP {
        both_attacks_bb(s, occupied).0
    } else if pt == ROOK {
        both_attacks_bb(s, occupied).1
    } else if pt == QUEEN {
        let (bishop, rook) = both_attacks_bb(s, occupied);
        bishop | rook
    } else {
        pseudo_attacks(pt, s)
    }
}

#[cfg(test)]
mod tests {
    //! The tables against a naive generator that walks files and ranks, which
    //! shares no code with the tables.
    use super::*;

    fn square_at(file: i32, rank: i32) -> Option<Square> {
        if file >= 0 && file < 8 && rank >= 0 && rank < 8 {
            Some((rank * 8 + file) as Square)
        } else {
            None
        }
    }

    fn walk(s: Square, df: i32, dr: i32, occupied: Bitboard) -> Bitboard {
        let (mut file, mut rank) = (file_of(s) as i32 + df, rank_of(s) as i32 + dr);
        let mut b = 0;
        while let Some(to) = square_at(file, rank) {
            b |= 1u64 << to;
            if occupied & (1u64 << to) != 0 {
                break;
            }
            file += df;
            rank += dr;
        }
        b
    }

    fn naive_rook(s: Square, occ: Bitboard) -> Bitboard {
        walk(s, 1, 0, occ) | walk(s, -1, 0, occ) | walk(s, 0, 1, occ) | walk(s, 0, -1, occ)
    }

    fn naive_bishop(s: Square, occ: Bitboard) -> Bitboard {
        walk(s, 1, 1, occ) | walk(s, 1, -1, occ) | walk(s, -1, 1, occ) | walk(s, -1, -1, occ)
    }

    fn naive_leaper(s: Square, deltas: &[(i32, i32)]) -> Bitboard {
        let mut b = 0;
        for &(df, dr) in deltas {
            if let Some(to) = square_at(file_of(s) as i32 + df, rank_of(s) as i32 + dr) {
                b |= 1u64 << to;
            }
        }
        b
    }

    const KNIGHT_DELTAS: [(i32, i32); 8] =
        [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)];
    const KING_DELTAS: [(i32, i32); 8] =
        [(1, 1), (1, 0), (1, -1), (0, -1), (-1, -1), (-1, 0), (-1, 1), (0, 1)];

    /// Every subset of the squares that a slider on `s` can reach, with the
    /// carry-rippler trick, and the other squares filled from `noise`.
    fn check_all_blockers(s: Square, mask: Bitboard, noise: Bitboard) -> u64 {
        let mut sub: Bitboard = 0;
        let mut count = 0;
        loop {
            let occ = sub | (noise & !mask & !bb(s));
            let (bishop, rook) = both_attacks_bb(s, occ);
            assert_eq!(bishop, naive_bishop(s, occ), "bishop on {s}, occupied {occ:#x}");
            assert_eq!(rook, naive_rook(s, occ), "rook on {s}, occupied {occ:#x}");
            assert_eq!(attacks_bb(QUEEN, s, occ), bishop | rook);
            count += 1;
            sub = sub.wrapping_sub(mask) & mask;
            if sub == 0 {
                return count;
            }
        }
    }

    #[test]
    fn sliders_match_the_naive_generator_for_all_blockers() {
        let mut seed = 88172645463325252u64;
        let mut checked = 0;
        for s in 0..64 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            checked += check_all_blockers(s, naive_rook(s, 0), seed);
            checked += check_all_blockers(s, naive_bishop(s, 0), seed);
        }
        // 64 * 2^14 rook subsets, and 28 * 2^7 + 20 * 2^9 + 12 * 2^11 + 4 * 2^13 for bishops
        assert_eq!(checked, 1_048_576 + 71_168);
    }

    #[test]
    fn sliders_match_the_naive_generator_for_random_boards() {
        let mut seed = 0x9E3779B97F4A7C15u64;
        for i in 0..200_000u32 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            // Dense and sparse boards
            let occ = if i % 2 == 0 { seed } else { seed & seed.rotate_left(21) };
            let s = (i % 64) as Square;
            assert_eq!(both_attacks_bb(s, occ), (naive_bishop(s, occ), naive_rook(s, occ)));
        }
    }

    #[test]
    fn leapers_and_empty_board_attacks() {
        for s in 0..64 {
            assert_eq!(pseudo_attacks(KNIGHT, s), naive_leaper(s, &KNIGHT_DELTAS));
            assert_eq!(pseudo_attacks(KING, s), naive_leaper(s, &KING_DELTAS));
            assert_eq!(attacks_bb(KNIGHT, s, !0), naive_leaper(s, &KNIGHT_DELTAS));
            assert_eq!(pawn_attacks(WHITE, s), naive_leaper(s, &[(-1, 1), (1, 1)]));
            assert_eq!(pawn_attacks(BLACK, s), naive_leaper(s, &[(-1, -1), (1, -1)]));
            assert_eq!(pseudo_attacks(BISHOP, s), naive_bishop(s, 0));
            assert_eq!(pseudo_attacks(ROOK, s), naive_rook(s, 0));
            assert_eq!(pseudo_attacks(QUEEN, s), naive_bishop(s, 0) | naive_rook(s, 0));
            assert_eq!(diag_mask_bb(s), walk(s, 1, 1, 0) | walk(s, -1, -1, 0));
            assert_eq!(antidiag_mask_bb(s), walk(s, -1, 1, 0) | walk(s, 1, -1, 0));
        }
    }

    #[test]
    fn lines_and_squares_between() {
        let directions = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];
        for a in 0..64 {
            for b in 0..64 {
                let mut line = 0;
                let mut between = bb(b);
                if a != b {
                    for &(df, dr) in &directions {
                        let ray = walk(a, df, dr, 0);
                        if ray & bb(b) != 0 {
                            line = ray | walk(a, -df, -dr, 0) | bb(a);
                            between = walk(a, df, dr, bb(b));
                        }
                    }
                }
                assert_eq!(line_bb(a, b), line, "line {a} {b}");
                assert_eq!(between_bb(a, b), between, "between {a} {b}");
            }
        }
        assert_eq!(between_bb(0, 3), 0b1110);
        assert_eq!(between_bb(0, 17), bb(17));
        assert_eq!(line_bb(1, 3), RANK_1_BB);
    }
}
