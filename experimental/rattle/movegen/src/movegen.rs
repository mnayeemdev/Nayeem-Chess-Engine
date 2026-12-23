// Nayeem Chess Engine, Rattle dialect prototype. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Generation of legal moves, in the same order as `rust/src/movegen.rs`.
//! There the move type is a const generic parameter and the list is not
//! initialized (`MaybeUninit`, `unsafe`). Here the type is an argument and the
//! list is an initialized array, so the code has no `unsafe`.

use board::attacks::*;
use board::bitboard::*;
use board::types::*;
use position::Position;

/// Captures and queen promotions
pub const CAPTURES: u8 = 0;
/// All other moves, if not in check
pub const QUIETS: u8 = 1;
/// All moves, if in check
pub const EVASIONS: u8 = 2;

/// A list of moves with a fixed capacity. No position has more than 218 legal
/// moves, and a push beyond the capacity aborts by the index.
#[derive(Clone)]
pub struct MoveList {
    moves: [Move; MAX_MOVES],
    len: usize,
}

impl MoveList {
    pub fn new() -> MoveList {
        MoveList { moves: [Move::NONE; MAX_MOVES], len: 0 }
    }
    /// All legal moves.
    pub fn legal(pos: &Position) -> MoveList {
        let mut list = MoveList::new();
        generate_legal(pos, &mut list);
        list
    }
    pub fn push(&mut self, m: Move) {
        self.moves[self.len] = m;
        self.len += 1;
    }
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    /// The move at `i`, which must be below `len`.
    pub fn get(&self, i: usize) -> Move {
        if i >= self.len {
            panic!("move list index out of range");
        }
        self.moves[i]
    }
    pub fn contains(&self, m: Move) -> bool {
        let mut i = 0;
        while i < self.len {
            if self.moves[i] == m {
                return true;
            }
            i += 1;
        }
        false
    }
}

fn pawn_moves(list: &mut MoveList, to_bb: Bitboard, offset: Direction) {
    let mut b = to_bb;
    while b != 0 {
        let to = pop_lsb(&mut b);
        list.push(Move::new(step(to, -offset), to));
    }
}

fn moves_from(list: &mut MoveList, from: Square, to_bb: Bitboard) {
    let mut b = to_bb;
    while b != 0 {
        list.push(Move::new(from, pop_lsb(&mut b)));
    }
}

/// Queen promotions count as captures. Underpromotions are generated with the
/// captures if they capture, and with the quiet moves if they don't.
fn promotions(list: &mut MoveList, kind: u8, enemy: bool, to_bb: Bitboard, d: Direction) {
    let mut b = to_bb;
    while b != 0 {
        let to = pop_lsb(&mut b);
        let from = step(to, -d);
        if kind == CAPTURES || kind == EVASIONS {
            list.push(Move::promotion(from, to, QUEEN));
        }
        if (kind == CAPTURES && enemy) || (kind == QUIETS && !enemy) || kind == EVASIONS {
            list.push(Move::promotion(from, to, ROOK));
            list.push(Move::promotion(from, to, BISHOP));
            list.push(Move::promotion(from, to, KNIGHT));
        }
    }
}

fn generate_pawn_moves(pos: &Position, list: &mut MoveList, us: Color, kind: u8, target: Bitboard) {
    let them = us ^ 1;
    let rank7 = if us == WHITE { RANK_7_BB } else { RANK_2_BB };
    let rank3 = if us == WHITE { RANK_3_BB } else { RANK_6_BB };
    let up = pawn_push(us);
    let up_right = if us == WHITE { NORTH_EAST } else { SOUTH_WEST };
    let up_left = if us == WHITE { NORTH_WEST } else { SOUTH_EAST };

    let empty = !pos.pieces();
    let enemies = if kind == EVASIONS { pos.checkers() } else { pos.color(them) };
    let pinned = pos.blockers_for_king(us);
    let ksq = pos.king(us);

    let pawns = pos.of(us, PAWN);
    let on7 = pawns & rank7;
    let not_on7 = pawns & !rank7;
    // A pinned pawn may move only along the line of its pin
    let pushable = !pinned | file_bb(ksq);
    let can_capture_left = !pinned | antidiag_mask_bb(ksq);
    let can_capture_right = !pinned | diag_mask_bb(ksq);

    if kind != CAPTURES {
        let mut b1 = shift(not_on7 & pushable, up) & empty;
        let mut b2 = shift(b1 & rank3, up) & empty;
        if kind == EVASIONS {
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
        if kind == EVASIONS {
            b3 &= target;
        }
        promotions(list, kind, true, b1, up_right);
        promotions(list, kind, true, b2, up_left);
        promotions(list, kind, false, b3, up);
    }

    if kind == CAPTURES || kind == EVASIONS {
        pawn_moves(list, shift(not_on7 & can_capture_right, up_right) & enemies, up_right);
        pawn_moves(list, shift(not_on7 & can_capture_left, up_left) & enemies, up_left);

        // The position sets the square only if a legal capture exists
        let ep = pos.ep_square();
        if ep != SQ_NONE {
            let mut b = not_on7
                & ((can_capture_right & shift(bb(ep), -up_right))
                    | (can_capture_left & shift(bb(ep), -up_left)));
            while b != 0 {
                list.push(Move::special(EN_PASSANT, pop_lsb(&mut b), ep));
            }
        }
    }
}

fn generate_moves(pos: &Position, list: &mut MoveList, pt: PieceType, target: Bitboard, us: Color) {
    let ksq = pos.king(us);
    let pinned = pos.blockers_for_king(us);

    let mut b = pos.of(us, pt) & !pinned;
    while b != 0 {
        let from = pop_lsb(&mut b);
        moves_from(list, from, attacks_bb(pt, from, pos.pieces()) & target);
    }

    // Pinned knights cannot move, other pinned pieces only along the pin
    if pt != KNIGHT {
        b = pos.of(us, pt) & pinned;
        while b != 0 {
            let from = pop_lsb(&mut b);
            let to = attacks_bb(pt, from, pos.pieces()) & target & line_bb(ksq, from);
            moves_from(list, from, to);
        }
    }
}

/// Adds the legal moves of one type to the list. `threats` are the squares
/// that the opponent attacks, as `Position::threats` gives them.
pub fn generate(pos: &Position, list: &mut MoveList, kind: u8, threats: Bitboard) {
    let us = pos.side_to_move();
    let ksq = pos.king(us);
    let mut target = 0;

    // In double check only the king can move
    if kind != EVASIONS || !more_than_one(pos.checkers()) {
        target = if kind == EVASIONS {
            between_bb(ksq, lsb(pos.checkers()))
        } else if kind == CAPTURES {
            pos.color(us ^ 1)
        } else {
            !pos.pieces()
        };
        generate_pawn_moves(pos, list, us, kind, target);
        generate_moves(pos, list, KNIGHT, target, us);
        generate_moves(pos, list, BISHOP, target, us);
        generate_moves(pos, list, ROOK, target, us);
        generate_moves(pos, list, QUEEN, target, us);
    }

    if kind == EVASIONS {
        target = !pos.color(us);
    }

    let b = pseudo_attacks(KING, ksq) & target;
    if b != 0 {
        moves_from(list, ksq, b & !threats);
    }

    if kind == QUIETS && pos.can_castle(castling_of(us, ANY_CASTLING)) {
        let sides = [castling_of(us, KING_SIDE), castling_of(us, QUEEN_SIDE)];
        let mut i = 0;
        while i < 2 {
            let cr = sides[i];
            i += 1;
            if !pos.can_castle(cr) || pos.castling_impeded(cr) {
                continue;
            }
            let rook = pos.castling_rook_square(cr);
            let to = relative_square(us, if rook > ksq { SQ_G1 } else { SQ_C1 });
            // In Chess960 the rook can uncover an attack on the king
            if between_bb(ksq, to) & threats == 0 && pos.blockers_for_king(us) & bb(rook) == 0 {
                list.push(Move::special(CASTLING, ksq, rook));
            }
        }
    }
}

/// Adds all legal moves to the list.
pub fn generate_legal(pos: &Position, list: &mut MoveList) {
    let threats = pos.threats();
    if pos.checkers() != 0 {
        generate(pos, list, EVASIONS, threats);
    } else {
        generate(pos, list, CAPTURES, threats);
        generate(pos, list, QUIETS, threats);
    }
}
