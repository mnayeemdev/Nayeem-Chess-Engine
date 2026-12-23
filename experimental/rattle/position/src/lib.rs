// Nayeem Chess Engine, Rattle dialect prototype. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Module 4 of the prototype: the position with its FEN parser, its
//! incremental Zobrist key, and making and taking back moves. Written in the
//! subset of Rust that Rattle's Rust dialect accepts. Not compiled by Rattle;
//! checked with rustc only. Its tests are in the crate `movegen`.

#[allow(clippy::module_inception)]
pub mod position;

pub use crate::position::{Position, START_FEN, Snapshot, StateInfo, square_name};
