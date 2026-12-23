// Nayeem Chess Engine, Rattle dialect prototype. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Module 3 of the prototype: legal move generation with castling, en passant
//! and promotions, the move names of UCI, and perft. Written in the subset of
//! Rust that Rattle's Rust dialect accepts. Not compiled by Rattle; checked
//! with rustc only.

#[allow(clippy::module_inception)]
pub mod movegen;
pub mod notation;
pub mod perft;

#[cfg(test)]
mod position_tests;
#[cfg(test)]
mod tests;

pub use crate::movegen::{MoveList, generate_legal};
pub use crate::notation::{move_name, parse_move};
pub use crate::perft::{Divided, checked_perft, divide, perft};
