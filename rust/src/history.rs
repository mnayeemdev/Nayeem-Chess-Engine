// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Statistics about how good moves were in earlier parts of the search. They
//! decide the order of the moves and how deeply they are searched.

use std::sync::atomic::{AtomicI16, Ordering::Relaxed};

use crate::memory::{self, Buffer, LargeBox, Zeroed};
use crate::position::{HistoryKeys, Position};
use crate::tt::prefetch;
use crate::types::*;

pub const LOW_PLY_SIZE: usize = 5;
pub const CORRECTION_LIMIT: i32 = 1024;

const PAWN_BASE_SIZE: usize = 8192;
const CORRECTION_BASE_SIZE: usize = 1 << 17;

/// Moves a value towards the bonus, faster the further away it is. The result
/// never exceeds `LIMIT`.
#[inline(always)]
fn updated<const LIMIT: i32>(value: i16, bonus: i32) -> i16 {
    let (v, b) = (value as i32, bonus.clamp(-LIMIT, LIMIT));
    let result = v + b - v * b.abs() / LIMIT;
    debug_assert!(result.abs() <= LIMIT);
    result as i16
}

/// A value for one thread.
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct Stat<const LIMIT: i32>(pub i16);

impl<const LIMIT: i32> Stat<LIMIT> {
    #[inline(always)]
    pub fn get(self) -> i32 {
        self.0 as i32
    }
    #[inline(always)]
    pub fn add(&mut self, bonus: i32) {
        self.0 = updated::<LIMIT>(self.0, bonus);
    }
}

/// A value that all threads use. Simultaneous updates may be lost.
#[repr(transparent)]
pub struct SharedStat<const LIMIT: i32>(AtomicI16);

impl<const LIMIT: i32> SharedStat<LIMIT> {
    #[inline(always)]
    pub fn get(&self) -> i32 {
        self.0.load(Relaxed) as i32
    }
    #[inline(always)]
    pub fn add(&self, bonus: i32) {
        self.0.store(updated::<LIMIT>(self.0.load(Relaxed), bonus), Relaxed);
    }
    fn set(&mut self, value: i16) {
        *self.0.get_mut() = value;
    }
}

// SAFETY: Both are transparent wrappers of integers.
unsafe impl<const LIMIT: i32> Zeroed for Stat<LIMIT> {}
unsafe impl<const LIMIT: i32> Zeroed for SharedStat<LIMIT> {}

/// Index of a piece and square in tables with 1024 elements.
#[inline(always)]
pub fn piece_to(pc: Piece, to: Square) -> usize {
    (pc & 15) << 6 | (to & 63)
}

/// By piece and destination, for moves that follow a certain other move
pub type PieceToHistory = [SharedStat<30000>; 1024];
pub type PawnHistory = [SharedStat<8192>; 1024];

pub const CONTINUATIONS: usize = 4 * 1024;

/// Index of the table for the moves after this one.
#[inline(always)]
pub fn continuation(in_check: bool, capture: bool, pc: Piece, to: Square) -> usize {
    (in_check as usize) << 11 | (capture as usize) << 10 | piece_to(pc, to)
}

/// Index by piece, destination, whether that is threatened, and captured type.
#[inline(always)]
pub fn capture_index(pos: &Position, m: Move, threats: u64) -> usize {
    let to = m.to_sq();
    piece_to(pos.moved_piece(m), to) << 4
        | ((threats >> to & 1) as usize) << 3
        | type_of(pos.piece_on(to))
}

/// The tables that every thread has for itself.
#[repr(C)]
pub struct Histories {
    /// By colour and move
    pub main: [[Stat<7183>; 65536]; 2],
    /// By ply and move, near the root
    pub low_ply: [[Stat<7183>; 65536]; LOW_PLY_SIZE],
    pub capture: [Stat<10692>; 1024 * 16],
    /// Errors of the static evaluation after two moves
    pub continuation_correction: [[Stat<CORRECTION_LIMIT>; 1024]; 1024],
    /// Whether the moves in the transposition table are the best ones
    pub tt_move: Stat<8192>,
}

// SAFETY: All fields consist of integers.
unsafe impl Zeroed for Histories {}

impl Histories {
    pub fn clear(&mut self) {
        self.main.iter_mut().for_each(|t| t.fill(Stat(-5)));
        self.capture.fill(Stat(-731));
        self.continuation_correction.iter_mut().for_each(|t| t.fill(Stat(5)));
        self.tt_move = Stat(-40);
    }
}

/// Errors of the static evaluation by keys of parts of the position. The
/// fields belong to different keys.
#[repr(C)]
pub struct CorrectionBundle {
    /// By whether there is a queen
    pub pawn: [SharedStat<CORRECTION_LIMIT>; 2],
    pub minor: SharedStat<CORRECTION_LIMIT>,
    pub non_pawn: [SharedStat<CORRECTION_LIMIT>; 2],
}

// SAFETY: All fields consist of integers.
unsafe impl Zeroed for CorrectionBundle {}

/// The tables that all threads use together.
pub struct SharedHistories {
    continuation: LargeBox<[PieceToHistory; CONTINUATIONS]>,
    pawn: Buffer<PawnHistory>,
    correction: Buffer<CorrectionBundle>,
}

impl SharedHistories {
    pub fn new(threads: usize) -> SharedHistories {
        let n = threads.next_power_of_two();
        let mut tables = SharedHistories {
            continuation: LargeBox::new(),
            pawn: Buffer::new(n * PAWN_BASE_SIZE),
            correction: Buffer::new(n * CORRECTION_BASE_SIZE),
        };
        tables.clear(threads);
        tables
    }

    pub fn clear(&mut self, threads: usize) {
        memory::fill(&mut *self.continuation, threads, |t| {
            t.iter_mut().for_each(|h| h.set(-553));
        });
        memory::fill(&mut self.pawn, threads, |t| t.iter_mut().for_each(|h| h.set(-1292)));
        memory::fill(&mut self.correction, threads, |b| {
            let (pawn, non_pawn) = (b.pawn.iter_mut(), b.non_pawn.iter_mut());
            pawn.chain(non_pawn).chain([&mut b.minor]).for_each(|h| h.set(-5));
        });
    }

    #[inline(always)]
    pub fn continuation(&self, index: usize) -> &PieceToHistory {
        &self.continuation[index & (CONTINUATIONS - 1)]
    }
    #[inline(always)]
    pub fn pawn(&self, pos: &Position) -> &PawnHistory {
        self.pawn_by_key(pos.pawn_key())
    }
    #[inline(always)]
    fn pawn_by_key(&self, key: Key) -> &PawnHistory {
        &self.pawn[(key >> 1) as usize & (self.pawn.len() - 1)]
    }
    #[inline(always)]
    fn correction(&self, key: Key) -> &CorrectionBundle {
        &self.correction[key as usize & (self.correction.len() - 1)]
    }
    #[inline(always)]
    pub fn pawn_correction(&self, pos: &Position) -> &SharedStat<CORRECTION_LIMIT> {
        &self.correction(pos.pawn_key()).pawn[(pos.typ(QUEEN) != 0) as usize]
    }
    #[inline(always)]
    pub fn minor_correction(&self, pos: &Position) -> &SharedStat<CORRECTION_LIMIT> {
        &self.correction(pos.minor_piece_key()).minor
    }
    #[inline(always)]
    pub fn non_pawn_correction(&self, pos: &Position, c: Color) -> &SharedStat<CORRECTION_LIMIT> {
        &self.correction(pos.non_pawn_key(c)).non_pawn[c & 1]
    }

    /// Loads what the search will need for a new position.
    #[inline(always)]
    pub fn prefetch(&self, keys: HistoryKeys, pc: Piece, to: Square) {
        prefetch(&self.pawn_by_key(keys.pawn)[piece_to(pc, to)]);
        prefetch(self.correction(keys.pawn));
        prefetch(self.correction(keys.minor_piece));
        prefetch(self.correction(keys.non_pawn[WHITE]));
        prefetch(self.correction(keys.non_pawn[BLACK]));
    }
}
