// Nayeem Chess Engine, Rattle dialect prototype. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Counting of move sequences, to verify the move generator.

use board::types::*;
use position::Position;

use crate::movegen::MoveList;
use crate::notation::move_name;

/// Number of legal move sequences of the given length. The last moves are
/// counted in bulk, as by the C++ engine.
pub fn perft(pos: &mut Position, depth: i32) -> u64 {
    let moves = MoveList::legal(pos);
    if depth <= 1 {
        return if depth == 1 { moves.len() as u64 } else { 1 };
    }
    let mut nodes = 0;
    let mut i = 0;
    while i < moves.len() {
        let m = moves.get(i);
        pos.do_move(m);
        nodes += perft(pos, depth - 1);
        pos.undo_move(m);
        i += 1;
    }
    nodes
}

/// The legal moves and the count for each.
pub struct Divided {
    pub moves: MoveList,
    pub nodes: [u64; MAX_MOVES],
}

/// The count for each legal move, as the command "go perft" prints them.
pub fn divide(pos: &mut Position, depth: i32) -> Divided {
    let moves = MoveList::legal(pos);
    let mut nodes = [0u64; MAX_MOVES];
    let mut i = 0;
    while i < moves.len() {
        let m = moves.get(i);
        pos.do_move(m);
        nodes[i] = perft(pos, if depth > 1 { depth - 1 } else { 0 });
        pos.undo_move(m);
        i += 1;
    }
    Divided { moves, nodes }
}

/// The same count as `perft`, without counting in bulk, and with checks at every
/// node: after each move the position must fit together, which includes its
/// key against the key computed from scratch and that the side that moved is
/// not in check, and after the move is taken back every field of the position
/// must be as before.
pub fn checked_perft(pos: &mut Position, depth: i32) -> Result<u64, String> {
    if depth <= 0 {
        return Ok(1);
    }
    let moves = MoveList::legal(pos);
    let before = pos.snapshot();
    let mut nodes = 0;
    let mut i = 0;
    while i < moves.len() {
        let m = moves.get(i);
        pos.do_move(m);
        if let Err(e) = pos.verify() {
            pos.undo_move(m);
            let name = move_name(m, pos.is_chess960());
            return Err(format!("after {name} in {}: {e}", pos.fen()));
        }
        let count = checked_perft(pos, depth - 1)?;
        pos.undo_move(m);
        if pos.snapshot() != before {
            let name = move_name(m, pos.is_chess960());
            return Err(format!("taking back {name} did not restore {}", pos.fen()));
        }
        nodes += count;
        i += 1;
    }
    Ok(nodes)
}
