// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! The first layer of the network is a sum of rows of weights. It is kept for
//! every position on the way from the root and updated with the difference.

use super::features::{self, Changes, Rows, Side};
use super::{Accumulation, Network, Transformed, simd};
use crate::bitboard::*;
use crate::position::Position;
use crate::types::*;

const MAX_SIZE: usize = MAX_PLY as usize + 1;

/// The accumulation of one side without threats and pawn pairs, for a king
/// square and block of weights, with the pieces it was computed for.
#[repr(C, align(64))]
#[derive(Clone)]
struct CacheEntry {
    acc: Accumulation,
    pieces: [u8; 64],
    occupied: Bitboard,
}

/// Makes it cheaper to start again when the king moves to another bucket.
pub struct AccumulatorCaches {
    entries: Vec<CacheEntry>,
}

impl AccumulatorCaches {
    pub fn new(net: &Network) -> AccumulatorCaches {
        let empty = CacheEntry { acc: net.biases.clone(), pieces: [0; 64], occupied: 0 };
        AccumulatorCaches { entries: vec![empty; features::PSQ_BLOCKS * 64 * 2] }
    }

    /// Must be called when the network changes.
    pub fn clear(&mut self, net: &Network) {
        for e in &mut self.entries {
            e.acc.0 = net.biases.0;
            e.pieces = [0; 64];
            e.occupied = 0;
        }
    }

    #[inline(always)]
    fn index(block: usize, ksq: Square, perspective: Color) -> usize {
        (block * 64 + ksq) * 2 + perspective
    }
}

#[repr(C, align(64))]
struct AccumulatorState {
    acc: [Accumulation; 2],
    computed: [bool; 2],
    /// Blocks of weights before the move
    block_before: [u8; 2],
    dirties: Dirties,
}

pub struct AccumulatorStack {
    states: Vec<AccumulatorState>,
    size: usize,
    /// The input of the layers after the first one, written completely by
    /// `transform`. Kept here, so that it is not cleared for every evaluation.
    transformed: Transformed,
}

impl AccumulatorStack {
    pub fn new() -> AccumulatorStack {
        let states = (0..MAX_SIZE)
            .map(|_| AccumulatorState {
                acc: [Accumulation::zero(), Accumulation::zero()],
                computed: [false; 2],
                block_before: [0; 2],
                dirties: Dirties::default(),
            })
            .collect();
        AccumulatorStack { states, size: 1, transformed: Transformed::zero() }
    }

    /// Starts with a new root position.
    pub fn reset(&mut self) {
        self.states[0].computed = [false; 2];
        self.size = 1;
    }

    /// Prepares the next state. The move that is made in `pos` afterwards has
    /// to be recorded in the result.
    #[inline(always)]
    pub fn push(&mut self, pos: &Position) -> &mut Dirties {
        let st = &mut self.states[self.size];
        st.computed = [false; 2];
        st.block_before =
            [features::psq_block(pos, WHITE) as u8, features::psq_block(pos, BLACK) as u8];
        st.dirties.threats.clear();
        self.size += 1;
        &mut st.dirties
    }

    #[inline(always)]
    pub fn pop(&mut self) {
        debug_assert!(self.size > 1);
        self.size -= 1;
    }

    /// Computes the accumulations of both sides for `pos`, which must be the
    /// position that the stack has reached, and the input of the next layer.
    pub fn transform(
        &mut self,
        net: &Network,
        pos: &Position,
        caches: &mut AccumulatorCaches,
    ) -> &Transformed {
        self.evaluate(net, pos, caches);
        let us = pos.side_to_move();
        let st = &self.states[self.size - 1];
        debug_assert!(st.computed[WHITE] && st.computed[BLACK]);
        simd::transform(net.isa, &st.acc[us & 1], &st.acc[(us ^ 1) & 1], &mut self.transformed);
        &self.transformed
    }

    /// Computes the accumulations of both sides for `pos`.
    pub fn evaluate(&mut self, net: &Network, pos: &Position, caches: &mut AccumulatorCaches) {
        let last =
            [WHITE, BLACK].map(|c| self.last_usable(c, features::psq_block(pos, c), self.size - 1));
        if self.states[last[WHITE]].computed[WHITE] && self.states[last[BLACK]].computed[BLACK] {
            self.forward_both(net, pos, last);
        } else {
            for c in [WHITE, BLACK] {
                self.evaluate_side(net, pos, caches, c, last[c]);
            }
        }
    }

    #[inline(never)]
    fn evaluate_side(
        &mut self,
        net: &Network,
        pos: &Position,
        caches: &mut AccumulatorCaches,
        c: Color,
        last: usize,
    ) {
        let ksq = pos.king(c);
        let block = features::psq_block(pos, c);
        if self.states[last].computed[c] || self.hybrid_update(net, pos, caches, c, last) {
            self.forward(net, c, ksq, block, last, self.size);
        } else {
            self.refresh(net, pos, caches, c);
            // The positions before are likely to be needed as well
            for next in (last..self.size - 1).rev() {
                self.update::<false>(net, c, ksq, block, next);
            }
        }
    }

    /// The last state that is computed, or the state after which the features
    /// of the pieces changed completely.
    fn last_usable(&self, c: Color, block: usize, from: usize) -> usize {
        for i in (1..=from).rev() {
            let st = &self.states[i];
            if st.computed[c]
                || st.dirties.piece.pc == make_piece(c, KING)
                || st.block_before[c] as usize != block
            {
                return i;
            }
        }
        0
    }

    fn forward(
        &mut self,
        net: &Network,
        c: Color,
        ksq: Square,
        block: usize,
        begin: usize,
        end: usize,
    ) {
        for next in begin + 1..end {
            self.update::<true>(net, c, ksq, block, next);
        }
    }

    fn forward_both(&mut self, net: &Network, pos: &Position, begin: [usize; 2]) {
        let ksq = [pos.king(WHITE), pos.king(BLACK)];
        let block = [features::psq_block(pos, WHITE), features::psq_block(pos, BLACK)];
        let shared = begin[WHITE].max(begin[BLACK]);
        for c in [WHITE, BLACK] {
            if begin[c] < shared {
                self.forward(net, c, ksq[c], block[c], begin[c], shared + 1);
            }
        }
        for next in shared + 1..self.size {
            self.update_both(net, ksq, block, next);
        }
    }

    /// Computes one state from its neighbour: forward from the state before,
    /// otherwise from the state after.
    fn update<const FORWARD: bool>(
        &mut self,
        net: &Network,
        c: Color,
        ksq: Square,
        block: usize,
        target: usize,
    ) {
        let (before, after) = self.states.split_at_mut(target + 1 - FORWARD as usize);
        let (before, after) = (&mut before[target - FORWARD as usize], &mut after[0]);
        let d = &after.dirties;
        let mut rows = Changes::new();
        features::changed_pieces(net, block, c, ksq, &d.piece, &mut rows);
        let mut side = [Side { perspective: c, ksq, rows: &mut rows }];
        features::changed_threats(net, d.threats.as_slice(), &mut side);
        features::changed_pairs(net, d.pawns_before, d.pawns_after, &mut side);
        let (removed, added) = (rows.removed(), rows.added());
        if FORWARD {
            debug_assert!(before.computed[c] && !after.computed[c]);
            simd::update(net.isa, &before.acc[c], &mut after.acc[c], removed, added);
            after.computed[c] = true;
        } else {
            debug_assert!(after.computed[c] && !before.computed[c]);
            simd::update(net.isa, &after.acc[c], &mut before.acc[c], added, removed);
            before.computed[c] = true;
        }
    }

    fn update_both(&mut self, net: &Network, ksq: [Square; 2], block: [usize; 2], target: usize) {
        let (before, after) = self.states.split_at_mut(target);
        let (before, after) = (&before[target - 1], &mut after[0]);
        let d = &after.dirties;
        let (mut rows_w, mut rows_b) = (Changes::new(), Changes::new());
        let mut sides = [
            Side { perspective: WHITE, ksq: ksq[WHITE], rows: &mut rows_w },
            Side { perspective: BLACK, ksq: ksq[BLACK], rows: &mut rows_b },
        ];
        for (c, s) in sides.iter_mut().enumerate() {
            features::changed_pieces(net, block[c], c, ksq[c], &d.piece, s.rows);
        }
        features::changed_threats(net, d.threats.as_slice(), &mut sides);
        features::changed_pairs(net, d.pawns_before, d.pawns_after, &mut sides);
        for (c, rows) in [(WHITE, &rows_w), (BLACK, &rows_b)] {
            debug_assert!(before.computed[c] && !after.computed[c]);
            let (from, to) = (&before.acc[c], &mut after.acc[c]);
            simd::update(net.isa, from, to, rows.removed(), rows.added());
            after.computed[c] = true;
        }
    }

    /// Computes the last state from the cache and all threats and pawn pairs.
    fn refresh(&mut self, net: &Network, pos: &Position, caches: &mut AccumulatorCaches, c: Color) {
        let ksq = pos.king(c);
        let block = features::psq_block(pos, c);
        let entry = &mut caches.entries[AccumulatorCaches::index(block, ksq, c)];
        entry.bring_to(net, c, ksq, block, pos.board(), pos.pieces());

        let mut active = Rows::new();
        features::active_threats(net, c, pos, &mut active);
        features::active_pairs(net, c, pos, &mut active);
        let st = &mut self.states[self.size - 1];
        simd::update(net.isa, &entry.acc, &mut st.acc[c], &[], active.as_slice());
        st.computed[c] = true;
    }

    /// After a move that changes the features of the pieces, but not of the
    /// threats and pawn pairs, these can be updated from the state before.
    /// Returns false if that is not possible or not worth it.
    fn hybrid_update(
        &mut self,
        net: &Network,
        pos: &Position,
        caches: &mut AccumulatorCaches,
        c: Color,
        target: usize,
    ) -> bool {
        const MIN_PIECES: i32 = 15;
        if target == 0 || pos.count_both(ALL_PIECES) < MIN_PIECES {
            return false;
        }
        let ksq = pos.king(c);
        let block = features::psq_block(pos, c);
        let dirty = self.states[target].dirties.piece;
        let old_ksq = if dirty.pc == make_piece(c, KING) { dirty.from } else { ksq };
        let old_block = self.states[target].block_before[c] as usize;

        // The threats change completely if the board is mirrored differently
        if (old_ksq ^ ksq) & 4 != 0 || (old_ksq == ksq && old_block == block) {
            return false;
        }
        if !self.states[target - 1].computed[c] {
            let begin = self.last_usable(c, old_block, target - 1);
            if !self.states[begin].computed[c] {
                return false;
            }
            self.forward(net, c, old_ksq, old_block, begin, target);
        }

        // The boards after and before the move
        let mut pieces = *pos.board();
        let mut occupied = pos.pieces();
        for i in (target + 1..self.size).rev() {
            undo_dirty_piece(&self.states[i].dirties.piece, &mut pieces, &mut occupied);
        }
        let (mut old_pieces, mut old_occupied) = (pieces, occupied);
        undo_dirty_piece(&dirty, &mut old_pieces, &mut old_occupied);

        let old_index = AccumulatorCaches::index(old_block, old_ksq, c);
        let new_index = AccumulatorCaches::index(block, ksq, c);
        let old = &mut caches.entries[old_index];
        old.bring_to(net, c, old_ksq, old_block, &old_pieces, old_occupied);
        let new = &mut caches.entries[new_index];
        new.bring_to(net, c, ksq, block, &pieces, occupied);

        let (before, after) = self.states.split_at_mut(target);
        let (before, after) = (&before[target - 1], &mut after[0]);
        let d = &after.dirties;
        let mut rows = Changes::new();
        let mut side = [Side { perspective: c, ksq, rows: &mut rows }];
        features::changed_threats(net, d.threats.as_slice(), &mut side);
        features::changed_pairs(net, d.pawns_before, d.pawns_after, &mut side);

        let (old, new) = (&caches.entries[old_index], &caches.entries[new_index]);
        let acc = &mut after.acc[c];
        simd::combine(&new.acc, &before.acc[c], &old.acc, acc);
        simd::update_in_place(net.isa, acc, rows.removed(), rows.added());
        after.computed[c] = true;
        true
    }
}

impl CacheEntry {
    /// Updates the entry to another board.
    fn bring_to(
        &mut self,
        net: &Network,
        c: Color,
        ksq: Square,
        block: usize,
        pieces: &[u8; 64],
        occupied: Bitboard,
    ) {
        let changed = changed_squares(&self.pieces, pieces);
        if changed == 0 {
            return;
        }
        // Each list holds at most one row per square
        let (mut removed, mut added): (Rows<'_, 64>, Rows<'_, 64>) = (Rows::new(), Rows::new());
        let row = |pc: u8, s| {
            let row = features::psq_row(net, block, c, ksq, pc as Piece, s);
            features::prefetch(row);
            row
        };
        let mut b = changed & self.occupied;
        while b != 0 {
            let s = pop_lsb(&mut b);
            removed.push(row(self.pieces[s], s));
        }
        b = changed & occupied;
        while b != 0 {
            let s = pop_lsb(&mut b);
            added.push(row(pieces[s], s));
        }
        simd::update_in_place(net.isa, &mut self.acc, removed.as_slice(), added.as_slice());
        self.pieces = *pieces;
        self.occupied = occupied;
    }
}

/// The squares on which two boards differ.
#[inline(always)]
fn changed_squares(a: &[u8; 64], b: &[u8; 64]) -> Bitboard {
    let mut changed = 0;
    for i in 0..8 {
        let word =
            |x: &[u8; 64]| u64::from_le_bytes(x[8 * i..8 * i + 8].try_into().expect("8 bytes"));
        // Pieces are below 16, so this sets the highest bit of bytes that differ
        let high = ((word(a) ^ word(b)) + 0x7F7F_7F7F_7F7F_7F7F) & 0x8080_8080_8080_8080;
        changed |= ((high >> 7).wrapping_mul(0x0102_0408_1020_4080) >> 56) << (8 * i);
    }
    changed
}

fn undo_dirty_piece(d: &DirtyPiece, pieces: &mut [u8; 64], occupied: &mut Bitboard) {
    for s in [d.to, d.add_sq] {
        if s != SQ_NONE {
            pieces[s] = NO_PIECE as u8;
            *occupied &= !bb(s);
        }
    }
    if d.remove_sq != SQ_NONE {
        pieces[d.remove_sq] = d.remove_pc as u8;
        *occupied |= bb(d.remove_sq);
    }
    pieces[d.from] = d.pc as u8;
    *occupied |= bb(d.from);
}
