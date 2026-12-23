// Nayeem Chess Engine, Rattle dialect prototype. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Moves in the notation of UCI, as `rust/src/uci.rs` writes and reads them.

use board::types::*;
use position::{Position, square_name};

use crate::movegen::MoveList;

const PROMOTION_CHARS: &[u8; 7] = b" pnbrqk";

/// A move as UCI writes it. Castling is the king's move in standard chess, and
/// "king takes own rook" in Chess960.
pub fn move_name(m: Move, chess960: bool) -> String {
    if m.is_none() {
        return "(none)".to_string();
    }
    let from = m.from_sq();
    let mut to = m.to_sq();
    if m.kind() == CASTLING && !chess960 {
        to = make_square(if to > from { 6 } else { 2 }, rank_of(from));
    }
    let mut s = square_name(from);
    s.push_str(&square_name(to));
    if m.kind() == PROMOTION {
        s.push(PROMOTION_CHARS[m.promotion_type()] as char);
    }
    s
}

/// The legal move with this name, in any case, or `Move::NONE`.
pub fn parse_move(pos: &Position, name: &str) -> Move {
    let mut lower = String::new();
    let bytes = name.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        lower.push(if c >= b'A' && c <= b'Z' { (c + 32) as char } else { c as char });
        i += 1;
    }
    let list = MoveList::legal(pos);
    let mut i = 0;
    while i < list.len() {
        let m = list.get(i);
        if move_name(m, pos.is_chess960()) == lower {
            return m;
        }
        i += 1;
    }
    Move::NONE
}
