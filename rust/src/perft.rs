// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Counting of move sequences, to verify the move generator.

use crate::movegen::MoveList;
use crate::position::Position;
use crate::types::*;

/// Number of legal move sequences of the given length.
pub fn perft(pos: &mut Position, depth: Depth) -> u64 {
    let moves = MoveList::legal(pos);
    if depth <= 1 {
        return if depth == 1 { moves.len() as u64 } else { 1 };
    }
    let mut nodes = 0;
    for &m in moves.as_slice() {
        pos.do_move(m);
        nodes += perft(pos, depth - 1);
        pos.undo_move(m);
    }
    nodes
}

/// The count for each legal move.
pub fn divide(pos: &mut Position, depth: Depth) -> Vec<(Move, u64)> {
    let moves = MoveList::legal(pos);
    let count = |&m: &Move| {
        pos.do_move(m);
        let n = perft(pos, (depth - 1).max(0));
        pos.undo_move(m);
        (m, n)
    };
    moves.as_slice().iter().map(count).collect()
}
