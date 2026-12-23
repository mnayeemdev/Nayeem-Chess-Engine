// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Puts the moves of a position in the order in which they are searched.

use core::mem::MaybeUninit;

use crate::bitboard::*;
use crate::history::*;
use crate::movegen::*;
use crate::position::Position;
use crate::types::*;

#[derive(Clone, Copy)]
struct ScoredMove {
    value: i32,
    mv: Move,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    TtMove,
    Init,
    GoodCaptures,
    GoodQuiets,
    BadMoves,
    /// Captures for the quiescence search, or evasions
    All,
    ProbCut,
}

/// What the scores depend on.
#[derive(Clone, Copy)]
pub struct Tables<'a> {
    pub pos: &'a Position,
    pub own: &'a Histories,
    pub shared: &'a SharedHistories,
}

/// Returns the moves one by one, the most promising ones first. Moves are only
/// generated and scored when they are needed.
///
/// The list contains the moves that were put aside as bad, followed by those
/// that are still to come.
pub struct MovePicker {
    /// For the last six moves, nearest first
    continuations: [usize; 6],
    tt_move: Move,
    stage: Stage,
    first_stage: Stage,
    skip_quiets: bool,
    threshold: i32,
    depth: Depth,
    ply: i32,
    current: usize,
    end: usize,
    bad_captures: usize,
    bad_moves: usize,
    moves: [MaybeUninit<ScoredMove>; MAX_MOVES],
}

const UNLIMITED: i32 = i32::MIN;

impl MovePicker {
    #[inline(always)]
    fn with(tt_move: Move, use_tt_move: bool, first_stage: Stage) -> MovePicker {
        MovePicker {
            continuations: [0; 6],
            tt_move,
            stage: if use_tt_move { Stage::TtMove } else { Stage::Init },
            first_stage,
            skip_quiets: false,
            threshold: 0,
            depth: 0,
            ply: 0,
            current: 0,
            end: 0,
            bad_captures: 0,
            bad_moves: 0,
            moves: [const { MaybeUninit::uninit() }; MAX_MOVES],
        }
    }

    /// For the search, or with a depth of zero for the quiescence search.
    #[inline(always)]
    pub fn new(
        pos: &Position,
        tt_move: Move,
        depth: Depth,
        ply: i32,
        continuations: [usize; 6],
    ) -> MovePicker {
        let first = if pos.checkers() == 0 && depth > 0 { Stage::GoodCaptures } else { Stage::All };
        let use_tt_move = tt_move.is_some() && pos.legal(tt_move);
        let mp = MovePicker::with(tt_move, use_tt_move, first);
        MovePicker { depth, ply, continuations, ..mp }
    }

    /// For captures that win at least `threshold`.
    #[inline(always)]
    pub fn for_prob_cut(pos: &Position, tt_move: Move, threshold: i32) -> MovePicker {
        debug_assert!(pos.checkers() == 0);
        let use_tt_move = tt_move.is_some() && pos.capture_stage(tt_move) && pos.legal(tt_move);
        MovePicker { threshold, ..MovePicker::with(tt_move, use_tt_move, Stage::ProbCut) }
    }

    /// No quiet moves from now on.
    pub fn skip_quiet_moves(&mut self) {
        self.skip_quiets = true;
        if matches!(self.stage, Stage::BadMoves | Stage::GoodQuiets) {
            self.bad_moves = self.bad_captures;
            self.end = self.bad_captures;
        }
    }

    #[inline(always)]
    fn at(&self, i: usize) -> ScoredMove {
        debug_assert!(i < self.end);
        // SAFETY: Only elements before `end` are read, and all of these were
        // written by `generate_and_score` or `put_aside` before.
        unsafe { self.moves[i].assume_init() }
    }

    /// The next move other than the one of the transposition table for which
    /// `filter` returns true.
    #[inline(always)]
    fn select(&mut self, mut filter: impl FnMut(&mut Self, ScoredMove) -> bool) -> Move {
        while self.current < self.end {
            let m = self.at(self.current);
            if m.mv != self.tt_move && filter(self, m) {
                self.current += 1;
                return m.mv;
            }
            self.current += 1;
        }
        Move::NONE
    }

    #[inline(always)]
    fn put_aside(&mut self, m: ScoredMove) -> bool {
        self.moves[self.bad_moves].write(m);
        self.bad_moves += 1;
        false
    }

    /// The next move, or `Move::NONE` at the end.
    pub fn next(&mut self, t: Tables) -> Move {
        loop {
            match self.stage {
                Stage::TtMove => {
                    self.stage = Stage::Init;
                    return self.tt_move;
                }
                Stage::Init => {
                    if t.pos.checkers() != 0 {
                        self.generate_and_score::<EVASIONS>(t);
                    } else {
                        self.generate_and_score::<CAPTURES>(t);
                    }
                    self.sort(UNLIMITED);
                    self.stage = self.first_stage;
                }
                Stage::GoodCaptures => {
                    let good = |mp: &mut Self, m: ScoredMove| {
                        t.pos.see_ge(m.mv, -m.value / 18) || mp.put_aside(m)
                    };
                    let m = self.select(good);
                    if m.is_some() {
                        return m;
                    }
                    self.bad_captures = self.bad_moves;
                    if self.skip_quiets {
                        self.start_bad_moves();
                    } else {
                        self.current = self.bad_moves;
                        self.generate_and_score::<QUIETS>(t);
                        self.sort(-3560 * self.depth);
                        self.stage = Stage::GoodQuiets;
                    }
                }
                Stage::GoodQuiets => {
                    let m = self.select(|mp, m| m.value > -14000 || mp.put_aside(m));
                    if m.is_some() {
                        return m;
                    }
                    self.start_bad_moves();
                }
                Stage::BadMoves | Stage::All => return self.select(|_, _| true),
                Stage::ProbCut => {
                    return self.select(|mp, m| t.pos.see_ge(m.mv, mp.threshold));
                }
            }
        }
    }

    fn start_bad_moves(&mut self) {
        self.current = 0;
        self.end = self.bad_moves;
        self.stage = Stage::BadMoves;
    }

    /// Writes the moves from `current` on and sets `end`.
    #[inline(always)]
    fn generate_and_score<const TYPE: u8>(&mut self, t: Tables) {
        let pos = t.pos;
        let mut list = MoveList::empty();
        generate::<TYPE>(pos, &mut list);
        let out = &mut self.moves[self.current..][..list.len()];
        self.end = self.current + list.len();
        let main = &t.own.main[pos.side_to_move() & 1];

        if TYPE == CAPTURES {
            let threats = if list.is_empty() { 0 } else { pos.threats_by(ALL_PIECES) };
            for (out, &mv) in out.iter_mut().zip(list.as_slice()) {
                let value = t.own.capture[capture_index(pos, mv, threats)].get()
                    + 7 * piece_value(pos.piece_on(mv.to_sq()));
                out.write(ScoredMove { value, mv });
            }
        } else if TYPE == EVASIONS {
            let last = t.shared.continuation(self.continuations[0]);
            for (out, &mv) in out.iter_mut().zip(list.as_slice()) {
                let to = mv.to_sq();
                let value = if pos.capture_stage(mv) {
                    piece_value(pos.piece_on(to)) + (1 << 28)
                } else {
                    main[mv.0 as usize].get() + last[piece_to(pos.moved_piece(mv), to)].get()
                };
                out.write(ScoredMove { value, mv });
            }
        } else {
            let by_pawn = pos.threats_by(PAWN);
            let by_minor = pos.threats_by(KNIGHT) | pos.threats_by(BISHOP) | by_pawn;
            let by_rook = pos.threats_by(ROOK) | by_minor;
            // Attacks by pieces of lower value, by type of the own piece
            let by_lesser = [0, 0, by_pawn, by_pawn, by_minor, by_rook, 0, 0];
            let pawn = t.shared.pawn(pos);
            let c = [0, 1, 2, 3, 5].map(|i| t.shared.continuation(self.continuations[i]));
            let low_ply = t.own.low_ply.get(self.ply as usize);
            for (out, &mv) in out.iter_mut().zip(list.as_slice()) {
                let (from, to) = (mv.from_sq(), mv.to_sq());
                let pc = pos.moved_piece(mv);
                let pt = type_of(pc);
                let i = piece_to(pc, to);
                let mut value = 2 * main[mv.0 as usize].get()
                    + 2 * pawn[i].get()
                    + c[0][i].get()
                    + c[1][i].get()
                    + c[2][i].get()
                    + c[3][i].get()
                    + c[4][i].get();
                let threats = by_lesser[pt];
                let escape = (threats >> from & 1) as i32 - (threats >> to & 1) as i32;
                value += 20 * piece_value(pt) * escape;
                if let Some(low_ply) = low_ply {
                    value += 8 * low_ply[mv.0 as usize].get() / (1 + self.ply);
                }
                if pos.check_squares(pt) & bb(to) != 0 && pos.see_ge(mv, -75) {
                    value += 16384;
                }
                out.write(ScoredMove { value, mv });
            }
        }
    }

    /// Sorts the moves from `current` to `end`.
    #[inline(always)]
    fn sort(&mut self, limit: i32) {
        // SAFETY: `generate_and_score` has just written these elements.
        let moves = unsafe { self.moves[self.current..self.end].assume_init_mut() };
        partial_insertion_sort(moves, limit);
    }
}

/// The first moves that reach the limit are sorted by counting, at most this many.
const RANKED: usize = 32;

/// Moves everything with at least `limit` to the front in descending order,
/// equal values in their original order. The others follow in an order that
/// depends on this algorithm.
///
/// The result is that of an insertion sort, which moves each move that reaches
/// the limit to the end of the sorted part and the move that was there to its
/// place. As in the C++ engine, the first `RANKED` of these moves are collected
/// without branches and put at their place by counting the moves before them.
fn partial_insertion_sort(moves: &mut [ScoredMove], limit: i32) {
    match moves {
        [] | [_] => return,
        // Only the second can move before the first
        [a, b] => {
            if b.value >= limit && a.value < b.value {
                core::mem::swap(a, b);
            }
            return;
        }
        _ => {}
    }
    let mut values = [i32::MIN; RANKED];
    let mut kept = [Move::NONE; RANKED];
    let (mut sorted, mut next) = (0, 0);
    if limit == UNLIMITED {
        // Every move qualifies, nothing to partition
        sorted = moves.len().min(RANKED);
        for (i, m) in moves[..sorted].iter().enumerate() {
            (values[i], kept[i]) = (m.value, m.mv);
        }
        next = sorted;
    } else {
        while next < moves.len() && sorted < RANKED {
            let m = moves[next];
            let keep = m.value >= limit;
            (values[sorted], kept[sorted]) = (m.value, m.mv);
            moves[next] = moves[if keep { sorted } else { next }];
            sorted += keep as usize;
            next += 1;
        }
        if sorted < RANKED {
            // As in C++. A value left here is below the limit, so it would not count either
            values[sorted] = i32::MIN;
        }
    }
    match sorted {
        0..=8 => write_ranked::<8>(&values, &kept, sorted, moves),
        9..=16 => write_ranked::<16>(&values, &kept, sorted, moves),
        _ => write_ranked::<RANKED>(&values, &kept, sorted, moves),
    }

    for i in next..moves.len() {
        let m = moves[i];
        if m.value >= limit {
            moves[i] = moves[sorted];
            let mut j = sorted;
            while j > 0 && moves[j - 1].value < m.value {
                moves[j] = moves[j - 1];
                j -= 1;
            }
            moves[j] = m;
            sorted += 1;
        }
    }
}

/// Writes the first `count` moves of `kept` to their places in descending order
/// of `values`, equal values in their original order. The values after the
/// first `count` are `i32::MIN`, below every value of a move.
#[inline(always)]
fn write_ranked<const N: usize>(
    values: &[i32; RANKED],
    kept: &[Move; RANKED],
    count: usize,
    moves: &mut [ScoredMove],
) {
    let values: &[i32; N] = values.first_chunk().expect("N <= RANKED");
    for i in 0..count {
        let v = values[i];
        debug_assert!(v > i32::MIN);
        // Counts higher values, and equal values of earlier moves: those are
        // above v - 1. Without branches, so that the compiler uses vectors.
        // The -1 for the earlier moves comes from a table and not from comparing
        // positions: the compiler compared `usize` positions in 64-bit lanes,
        // with two to three times the instructions for 16 and 32 moves.
        let earlier: &[i32; N] = EARLIER[RANKED - i..].first_chunk().expect("i < N <= RANKED");
        let rank: u32 = values.iter().zip(earlier).map(|(&w, &e)| (w > v + e) as u32).sum();
        moves[rank as usize] = ScoredMove { value: v, mv: kept[i] };
    }
}

/// From `RANKED - i` on: -1 for the `i` moves before move `i`, then 0.
const EARLIER: [i32; 2 * RANKED] = {
    let mut earlier = [0; 2 * RANKED];
    let mut j = 0;
    while j < RANKED {
        earlier[j] = -1;
        j += 1;
    }
    earlier
};

#[cfg(test)]
mod tests {
    use super::*;

    /// The plain insertion sort of the earlier version, as the reference.
    fn reference(moves: &mut [ScoredMove], limit: i32) {
        let mut sorted = 0;
        for i in 0..moves.len() {
            let m = moves[i];
            if m.value >= limit {
                moves[i] = moves[sorted];
                let mut j = sorted;
                while j > 0 && moves[j - 1].value < m.value {
                    moves[j] = moves[j - 1];
                    j -= 1;
                }
                moves[j] = m;
                sorted += 1;
            }
        }
    }

    #[test]
    fn sorting_equals_insertion_sort() {
        let mut state = 0x9E37_79B9_7F4A_7C15_u64;
        let mut random = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for case in 0..40_000 {
            let len = (random() % 101) as usize;
            // Small ranges give many equal values
            let range = [3, 20, 1000, 2_000_000][case % 4];
            let moves: Vec<ScoredMove> = (0..len)
                .map(|i| ScoredMove {
                    value: (random() % range) as i32 - range as i32 / 2,
                    mv: Move(i as u16 + 1),
                })
                .collect();
            let limit = match case % 3 {
                0 => UNLIMITED,
                _ => (random() % range) as i32 - range as i32 / 2,
            };
            let (mut a, mut b) = (moves.clone(), moves);
            partial_insertion_sort(&mut a, limit);
            reference(&mut b, limit);
            let key = |v: &[ScoredMove]| v.iter().map(|m| (m.value, m.mv.0)).collect::<Vec<_>>();
            assert_eq!(key(&a), key(&b), "length {len}, limit {limit}");
        }
    }

    /// Every number of qualifying moves from 0 to 70, which includes the sizes
    /// 8, 16 and 32 of the counting and the moves after the first 32, with equal
    /// values, ascending and descending values, and the extreme values.
    #[test]
    fn sorting_boundaries() {
        let patterns: [fn(usize) -> i32; 5] = [
            |_| 7,
            |i| i as i32,
            |i| -(i as i32),
            |i| [i32::MIN + 1, i32::MAX, 0][i % 3],
            |i| (i % 4) as i32,
        ];
        let limits = [UNLIMITED, i32::MIN + 1, -35, 0, 1, 2, 7, 8, 9, 16, 17, 32, 33, i32::MAX];
        for len in 0..=70 {
            for (p, pattern) in patterns.iter().enumerate() {
                let moves: Vec<ScoredMove> = (0..len)
                    .map(|i| ScoredMove { value: pattern(i), mv: Move(i as u16 + 1) })
                    .collect();
                for limit in limits {
                    let (mut a, mut b) = (moves.clone(), moves.clone());
                    partial_insertion_sort(&mut a, limit);
                    reference(&mut b, limit);
                    let key =
                        |v: &[ScoredMove]| v.iter().map(|m| (m.value, m.mv.0)).collect::<Vec<_>>();
                    assert_eq!(key(&a), key(&b), "length {len}, pattern {p}, limit {limit}");
                }
            }
        }
    }
}
