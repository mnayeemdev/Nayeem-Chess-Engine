// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Nayeem 11.0 Chess Engine: a Rust port of the Nayeem C++ engine, which is
//! derived from Stockfish. One module corresponds to one or two C++ files.

// The attack and hash tables are computed by the compiler
#![allow(long_running_const_eval)]

pub mod attacks;
pub mod bitboard;
pub mod evaluate;
pub mod movegen;
pub mod nnue;
pub mod perft;
pub mod position;
pub mod score;
pub mod types;
pub mod zobrist;
