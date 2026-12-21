// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Nayeem 11.0 Chess Engine: a Rust port of the Nayeem C++ engine, which is
//! derived from Stockfish. One module corresponds to one or two C++ files.

// The attack and hash tables are computed by the compiler
#![allow(long_running_const_eval)]

pub mod attacks;
pub mod bench;
mod bench_positions;
pub mod bitboard;
pub mod book;
pub mod engine;
pub mod evaluate;
pub mod history;
pub mod memory;
pub mod movegen;
pub mod movepick;
pub mod nnue;
pub mod options;
pub mod perft;
pub mod position;
pub mod score;
pub mod search;
pub mod syzygy;
pub mod thread;
pub mod timeman;
pub mod tt;
pub mod types;
pub mod uci;
pub mod zobrist;

#[cfg(test)]
mod tests;
