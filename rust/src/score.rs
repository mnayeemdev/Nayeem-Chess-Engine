// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Scores as they are shown to the user.

use std::fmt;

use crate::position::Position;
use crate::types::*;

/// Parameters of the win rate model, which depend on the material. See
/// github.com/official-stockfish/WDL_model.
fn win_rate_params(pos: &Position) -> (f64, f64) {
    let material = pos.count_both(PAWN)
        + 3 * pos.count_both(KNIGHT)
        + 3 * pos.count_both(BISHOP)
        + 5 * pos.count_both(ROOK)
        + 9 * pos.count_both(QUEEN);
    let m = material.clamp(17, 78) as f64 / 58.0;
    let polynomial = |c: [f64; 4]| ((c[0] * m + c[1]) * m + c[2]) * m + c[3];
    (
        polynomial([-142.72052667, 372.35176398, -340.71073572, 415.23490212]),
        polynomial([5.93832785, 15.61267078, -30.57816876, 69.63866711]),
    )
}

/// Converts an evaluation into centipawns: 100 means a win in half of the games.
pub fn to_cp(v: Value, pos: &Position) -> i32 {
    (100.0 * v as f64 / win_rate_params(pos).0).round() as i32
}

/// The expected wins, draws and losses in per mille.
pub fn wdl(v: Value, pos: &Position) -> String {
    let (a, b) = win_rate_params(pos);
    let win_rate = |v: Value| (0.5 + 1000.0 / (1.0 + ((a - v as f64) / b).exp())) as i32;
    let (win, loss) = (win_rate(v), win_rate(-v));
    format!("{win} {} {loss}", 1000 - win - loss)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Score {
    Centipawns(i32),
    /// Plies to mate, negative or zero if the side to move is mated
    Mate(i32),
}

impl Score {
    pub fn new(v: Value, pos: &Position) -> Score {
        const TB_CP: i32 = 20000;
        if !is_decisive(v) {
            Score::Centipawns(to_cp(v, pos))
        } else if v.abs() <= VALUE_TB {
            let distance = VALUE_TB - v.abs();
            Score::Centipawns(if v > 0 { TB_CP - distance } else { -TB_CP + distance })
        } else {
            let distance = VALUE_MATE - v.abs();
            Score::Mate(if v > 0 { distance } else { -distance })
        }
    }
}

impl fmt::Display for Score {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match *self {
            Score::Centipawns(cp) => write!(f, "cp {cp}"),
            Score::Mate(plies) => write!(f, "mate {}", (plies + (plies > 0) as i32) / 2),
        }
    }
}
