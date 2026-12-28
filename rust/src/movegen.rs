// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Generation of legal moves.

use core::mem::MaybeUninit;

use crate::attacks::*;
use crate::bitboard::*;
use crate::position::Position;
use crate::types::*;

/// Captures and queen promotions
pub const CAPTURES: u8 = 0;
/// All other moves, if not in check
pub const QUIETS: u8 = 1;
/// All moves, if in check
pub const EVASIONS: u8 = 2;

/// A list of moves on the stack. The storage is not initialized, because the
/// search creates these lists very often.
pub struct MoveList {
    moves: [MaybeUninit<Move>; MAX_MOVES],
    len: usize,
}

impl MoveList {
    #[inline(always)]
    pub fn empty() -> MoveList {
        MoveList { moves: [const { MaybeUninit::uninit() }; MAX_MOVES], len: 0 }
    }
    /// All legal moves.
    pub fn legal(pos: &Position) -> MoveList {
        let mut list = MoveList::empty();
        generate_legal(pos, &mut list);
        list
    }
    #[inline(always)]
    pub fn push(&mut self, m: Move) {
        self.moves[self.len].write(m);
        self.len += 1;
    }
    #[inline(always)]
    pub fn as_slice(&self) -> &[Move] {
        // SAFETY: `push` initializes the elements in order and checks the
        // bounds, so the first `len` elements are initialized.
        unsafe { core::slice::from_raw_parts(self.moves.as_ptr().cast(), self.len) }
    }
    #[inline(always)]
    pub fn len(&self) -> usize {
        self.len
    }
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn contains(&self, m: Move) -> bool {
        self.as_slice().contains(&m)
    }
}

#[inline(always)]
fn pawn_moves(list: &mut MoveList, mut to_bb: Bitboard, offset: Direction) {
    while to_bb != 0 {
        let to = pop_lsb(&mut to_bb);
        list.push(Move::new(step(to, -offset), to));
    }
}

#[inline(always)]
fn moves_from(list: &mut MoveList, from: Square, mut to_bb: Bitboard) {
    while to_bb != 0 {
        list.push(Move::new(from, pop_lsb(&mut to_bb)));
    }
}

#[inline(always)]
fn promotions<const TYPE: u8, const ENEMY: bool>(
    list: &mut MoveList,
    mut to_bb: Bitboard,
    d: Direction,
) {
    while to_bb != 0 {
        let to = pop_lsb(&mut to_bb);
        let from = step(to, -d);
        if TYPE == CAPTURES || TYPE == EVASIONS {
            list.push(Move::promotion(from, to, QUEEN));
        }
        if (TYPE == CAPTURES && ENEMY) || (TYPE == QUIETS && !ENEMY) || TYPE == EVASIONS {
            list.push(Move::promotion(from, to, ROOK));
            list.push(Move::promotion(from, to, BISHOP));
            list.push(Move::promotion(from, to, KNIGHT));
        }
    }
}

fn generate_pawn_moves<const US: usize, const TYPE: u8>(
    pos: &Position,
    list: &mut MoveList,
    target: Bitboard,
) {
    let them = US ^ 1;
    let (rank7, rank3) = if US == WHITE { (RANK_7_BB, RANK_3_BB) } else { (RANK_2_BB, RANK_6_BB) };
    let up = pawn_push(US);
    let up_right = if US == WHITE { NORTH_EAST } else { SOUTH_WEST };
    let up_left = if US == WHITE { NORTH_WEST } else { SOUTH_EAST };

    let empty = !pos.pieces();
    let enemies = if TYPE == EVASIONS { pos.checkers() } else { pos.color(them) };
    let pinned = pos.blockers_for_king(US);
    let ksq = pos.king(US);

    let pawns = pos.of(US, PAWN);
    let on7 = pawns & rank7;
    let not_on7 = pawns & !rank7;
    let pushable = !pinned | file_bb(ksq);
    let can_capture_left = !pinned | antidiag_mask_bb(ksq);
    let can_capture_right = !pinned | diag_mask_bb(ksq);

    if TYPE != CAPTURES {
        let mut b1 = shift(not_on7 & pushable, up) & empty;
        let mut b2 = shift(b1 & rank3, up) & empty;
        if TYPE == EVASIONS {
            b1 &= target;
            b2 &= target;
        }
        pawn_moves(list, b1, up);
        pawn_moves(list, b2, up + up);
    }

    if on7 != 0 {
        let b1 = shift(on7 & can_capture_right, up_right) & enemies;
        let b2 = shift(on7 & can_capture_left, up_left) & enemies;
        let mut b3 = shift(on7 & pushable, up) & empty;
        if TYPE == EVASIONS {
            b3 &= target;
        }
        promotions::<TYPE, true>(list, b1, up_right);
        promotions::<TYPE, true>(list, b2, up_left);
        promotions::<TYPE, false>(list, b3, up);
    }

    if TYPE == CAPTURES || TYPE == EVASIONS {
        pawn_moves(list, shift(not_on7 & can_capture_right, up_right) & enemies, up_right);
        pawn_moves(list, shift(not_on7 & can_capture_left, up_left) & enemies, up_left);

        let ep = pos.ep_square();
        if ep != SQ_NONE {
            let mut b = not_on7
                & ((can_capture_right & shift(bb(ep), -up_right))
                    | (can_capture_left & shift(bb(ep), -up_left)));
            debug_assert!(b != 0);
            while b != 0 {
                list.push(Move::special(EN_PASSANT, pop_lsb(&mut b), ep));
            }
        }
    }
}

#[inline(always)]
fn generate_moves(pos: &Position, list: &mut MoveList, pt: PieceType, target: Bitboard, us: Color) {
    let ksq = pos.king(us);
    let pinned = pos.blockers_for_king(us);

    let mut b = pos.of(us, pt) & !pinned;
    while b != 0 {
        let from = pop_lsb(&mut b);
        moves_from(list, from, attacks_bb(pt, from, pos.pieces()) & target);
    }

    // Pinned knights cannot move
    if pt != KNIGHT {
        b = pos.of(us, pt) & pinned;
        while b != 0 {
            let from = pop_lsb(&mut b);
            let to = attacks_bb(pt, from, pos.pieces()) & target & line_bb(ksq, from);
            moves_from(list, from, to);
        }
    }
}

/// Adds the legal moves of one type to the list.
pub fn generate<const TYPE: u8>(pos: &Position, list: &mut MoveList) {
    debug_assert!((TYPE == EVASIONS) == (pos.checkers() != 0));

    pos.ensure_check_info();

    let us = pos.side_to_move();
    let ksq = pos.king(us);
    let mut target = 0;

    if TYPE != EVASIONS || !more_than_one(pos.checkers()) {
        target = match TYPE {
            EVASIONS => between_bb(ksq, lsb(pos.checkers())),
            CAPTURES => pos.color(us ^ 1),
            _ => !pos.pieces(),
        };
        if us == WHITE {
            generate_pawn_moves::<WHITE, TYPE>(pos, list, target);
        } else {
            generate_pawn_moves::<BLACK, TYPE>(pos, list, target);
        }
        generate_moves(pos, list, KNIGHT, target, us);
        generate_moves(pos, list, BISHOP, target, us);
        generate_moves(pos, list, ROOK, target, us);
        generate_moves(pos, list, QUEEN, target, us);
    }

    if TYPE == EVASIONS {
        target = !pos.color(us);
    }

    let b = pseudo_attacks(KING, ksq) & target;
    if b != 0 {
        moves_from(list, ksq, b & !pos.threats_by(ALL_PIECES));
    }

    if TYPE == QUIETS && pos.can_castle(castling_of(us, ANY_CASTLING)) {
        for cr in [castling_of(us, KING_SIDE), castling_of(us, QUEEN_SIDE)] {
            if !pos.can_castle(cr) || pos.castling_impeded(cr) {
                continue;
            }
            let rook = pos.castling_rook_square(cr);
            let to = relative_square(us, if rook > ksq { SQ_G1 } else { SQ_C1 });
            // In Chess960 the rook can uncover an attack on the king
            if between_bb(ksq, to) & pos.threats_by(ALL_PIECES) == 0
                && pos.blockers_for_king(us) & bb(rook) == 0
            {
                list.push(Move::special(CASTLING, ksq, rook));
            }
        }
    }
}

/// Adds all legal moves to the list.
pub fn generate_legal(pos: &Position, list: &mut MoveList) {
    if pos.checkers() != 0 {
        generate::<EVASIONS>(pos, list);
    } else {
        generate::<CAPTURES>(pos, list);
        generate::<QUIETS>(pos, list);
    }
}
