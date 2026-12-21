// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! The evaluation: the output of the network, adjusted by a few rules.

use crate::nnue::Network;
use crate::nnue::accumulator::{AccumulatorCaches, AccumulatorStack};
use crate::position::Position;
use crate::score;
use crate::types::*;

/// Raises the evaluation with the material and lowers it as the 50 move rule
/// comes closer.
fn scale(nnue: Value, pos: &Position) -> Value {
    let material = 521 * pos.count_both(PAWN) + pos.non_pawn_material_both();
    let mut v = nnue + (material as i64 * nnue as i64 / 90649) as Value;
    v -= v * pos.rule50_count() / 189;
    v.clamp(VALUE_TB_LOSS_IN_MAX_PLY + 1, VALUE_TB_WIN_IN_MAX_PLY - 1)
}

/// The evaluation for the side to move, which must not be in check.
#[inline]
pub fn evaluate(
    net: &Network,
    pos: &Position,
    accumulators: &mut AccumulatorStack,
    caches: &mut AccumulatorCaches,
) -> Value {
    debug_assert!(pos.checkers() == 0);
    scale(net.evaluate(pos, accumulators, caches), pos)
}

/// The text for the command "eval".
pub fn trace(net: &Network, pos: &Position) -> String {
    if pos.checkers() != 0 {
        return "Final evaluation: none (in check)".into();
    }
    let white = pos.side_to_move() == WHITE;
    let pawns = |v: Value| 0.01 * score::to_cp(v, pos) as f64;
    let (values, bucket) = net.evaluate_all(pos);
    let side = if white { "White" } else { "Black" };
    let line = "+------------+------------+\n";
    let mut s = format!(
        "\nNNUE network contributions (Normalized, {side} to move)\n{line}\
         |   Bucket   | Evaluation |\n{line}"
    );
    for (i, &v) in values.iter().enumerate() {
        let sign = [' ', '+', '-'][if v < 0 { 2 } else { (v > 0) as usize }];
        let used = if i == bucket { " <-- this bucket is used" } else { "" };
        s += &format!("|  {i:<10}|  {sign}{:6.2}   |{used}\n", pawns(v).abs());
    }
    let nnue = values[bucket];
    let sign = if white { 1 } else { -1 };
    let (v, total) = (sign * nnue, sign * scale(nnue, pos));
    s + &format!(
        "{line}\n\
         NNUE evaluation          {nnue:+} (side to move, internal units)\n\
         NNUE evaluation        {:+.2} (white side)\n\
         Final evaluation      {:+.2} (white side) [with scaled NNUE, ...]\n",
        pawns(v),
        pawns(total)
    )
}
