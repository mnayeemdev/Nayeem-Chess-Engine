// Nayeem Chess Engine, Rattle dialect prototype. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Modules 1 and 2 of the prototype: the basic types, bitboards, the attacks
//! of all pieces, and the Zobrist keys that module 4 uses. Written in the
//! subset of Rust that Rattle's Rust dialect accepts. Not compiled by Rattle;
//! checked with rustc only.

pub mod attacks;
pub mod bitboard;
pub mod types;
pub mod zobrist;
