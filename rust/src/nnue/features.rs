// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! The input features of the network. For each side it sees
//! - every piece on its square, in one of 32 king buckets and three blocks that
//!   depend on the heavy pieces (K32H3),
//! - every attack of a piece on another piece (FullThreats),
//! - every pair of pawns on the same or neighbouring files (PP_3Wide).
//!
//! A feature is a row of 1024 weights. Instead of feature numbers, the
//! functions list the addresses of these rows in a `RowLists`, as Stockfish
//! does since commit 3c56285f.

use core::marker::PhantomData;

use super::{L1, Network, Row};
use crate::attacks::*;
use crate::bitboard::*;
use crate::position::Position;
use crate::types::*;

/// Upper limit for the rows of each kind, to subtract or to add, in a list: 32
/// pieces, and 256 threats and pawn pairs. With the material that
/// `Position::set` allows, a refresh has at most 232 of the latter:
/// 80 + 8 * (16 - P) + 2 * P + P * (P - 1) / 2, for P <= 16 pawns. An update
/// has at most 4 pieces, `MAX_DIRTY_THREATS` threats and the pairs of the at
/// most three squares where a pawn leaves or arrives, `MAX_PAIRS_PER_PAWN` each.
/// `RowLists::reserve` checks the limit.
pub const MAX_ROWS: usize = 32 + 256;

/// At most 17 squares with a possible partner pawn for a pawn, see `pawn_pair_bb`.
const MAX_PAIRS_PER_PAWN: usize = 17;

const _: () = assert!(4 + MAX_DIRTY_THREATS + 3 * MAX_PAIRS_PER_PAWN <= MAX_ROWS);

/// The rows of both lists, and one more for the update, see `simd::update_accumulator`.
const LIST_SIZE: usize = 2 * MAX_ROWS + 1;

/// The memory of a `RowLists`. The accumulator stack keeps two and uses them
/// again for every update. On the stack, lists of this size would need stack
/// probes, two of them in the update of both sides.
pub struct RowRoom([*const i8; LIST_SIZE]);

// SAFETY: Only the `RowLists` that wrote the pointers of a room reads them, and
// it borrows the rows. What is left behind is never read.
unsafe impl Send for RowRoom {}

impl RowRoom {
    pub fn new() -> RowRoom {
        RowRoom([core::ptr::null(); LIST_SIZE])
    }
}

/// The rows of weights that an update of an accumulation subtracts and adds,
/// as Stockfish's `RowLists`. Both lists begin in the middle and grow outwards,
/// so that in the end they lie side by side, whatever their sizes are: the rows
/// `removed..MAX_ROWS` are subtracted, the rows `MAX_ROWS..added` added. The
/// order of the rows does not change the result: the accumulation wraps modulo
/// 2^16, and a pair of rows, added with `maddubs`, never saturates.
///
/// Invariant: `removed <= MAX_ROWS <= added < LIST_SIZE`, and every entry of
/// `removed..added` points to a row of the network that lives for `'a`.
pub struct RowLists<'a> {
    room: &'a mut RowRoom,
    removed: usize,
    added: usize,
    lifetime: PhantomData<&'a Row>,
}

impl<'a> RowLists<'a> {
    #[inline(always)]
    pub fn new(room: &'a mut RowRoom) -> Self {
        RowLists { room, removed: MAX_ROWS, added: MAX_ROWS, lifetime: PhantomData }
    }

    /// Makes room for `n` more rows of either kind, see `push`.
    #[inline(always)]
    pub fn reserve(&self, n: usize) {
        assert!(n <= self.removed && self.added + n < LIST_SIZE, "more than MAX_ROWS rows");
    }

    /// Lists a row to add or to subtract, if it is a valid one. There are no
    /// branches, as they would be hard to predict: the row is written to both
    /// ends, and one of them moves on or none.
    ///
    /// # Safety
    /// Fewer than `n` rows were pushed since the last `reserve(n)`. If `valid`,
    /// `row` points to a row of the network that lives for `'a`. Otherwise it
    /// can be any address, which is never read.
    #[inline(always)]
    pub unsafe fn push(&mut self, row: *const i8, add: bool, valid: bool) {
        debug_assert!(self.removed > 0 && self.added < LIST_SIZE - 1);
        // SAFETY: `reserve(n)` checked `n <= removed` and `added + n < LIST_SIZE`,
        // and each push since then took at most one from `removed` and added at
        // most one to `added`. So `removed >= 1` and `added < LIST_SIZE - 1`.
        unsafe {
            *self.room.0.get_unchecked_mut(self.removed - 1) = row;
            *self.room.0.get_unchecked_mut(self.added) = row;
        }
        self.removed -= (valid & !add) as usize;
        self.added += (valid & add) as usize;
    }

    /// The rows to subtract followed by those to add, the number of the former,
    /// and of all. The entry behind them can be written: `added < LIST_SIZE`.
    #[inline(always)]
    pub fn rows(&mut self) -> (*mut *const i8, usize, usize) {
        let first = self.room.0.as_mut_ptr().wrapping_add(self.removed);
        (first, MAX_ROWS - self.removed, self.added - self.removed)
    }
}

/// The address of a row, not read here: for threats that are no features, it
/// can be outside the table.
#[inline(always)]
fn row_at(table: *const Row, index: usize) -> *const i8 {
    table.wrapping_add(index).cast()
}

/// Starts loading a row and returns it. The rows are spread over tables
/// that do not fit into the caches, so the hardware prefetcher cannot know where
/// a row starts, but it follows once the first lines are requested. An update
/// walks all of its rows side by side, so these lines are what it waits for.
/// With AVX2 two of them are faster than four (Stockfish 3c56285f).
#[inline(always)]
fn fetched_row(net: &Network, row: *const i8) -> *const i8 {
    #[cfg(target_arch = "x86_64")]
    for line in 0..net.isa.fetched_lines() {
        // SAFETY: Prefetching works with any address.
        unsafe {
            use core::arch::x86_64::*;
            _mm_prefetch::<_MM_HINT_T0>(row.wrapping_add(64 * line));
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    let _ = net;
    row
}

/// Mirrors the board so that the king is on the files e to h, and flips it
/// for black.
#[inline(always)]
const fn orientation(perspective: Color, ksq: Square) -> usize {
    (if file_of(ksq) < 4 { 7 } else { 0 }) ^ (56 * perspective)
}

// Pieces

const PS_NB: usize = 11 * 64;
pub const PSQ_BLOCKS: usize = 3;
pub const PSQ_BLOCK_SIZE: usize = 32 * PS_NB;
pub const PSQ_DIMENSIONS: usize = PSQ_BLOCKS * PSQ_BLOCK_SIZE;

/// By perspective, king square and piece. The square of the piece is added
/// with an exclusive or.
static PSQ_OFFSETS: [[[u16; 16]; 64]; 2] = {
    let mut t = [[[0; 16]; 64]; 2];
    let mut c = 0;
    while c < 2 {
        let mut ksq = 0;
        while ksq < 64 {
            let k = ksq ^ (56 * c);
            let f = file_of(k);
            let bucket = 4 * (7 - rank_of(k)) + if f < 4 { f } else { 7 - f };
            let mut i = 0;
            while i < 12 {
                let pc = PIECES[i];
                let kind = if type_of(pc) == KING {
                    10
                } else {
                    2 * (type_of(pc) - 1) + (color_of(pc) ^ c)
                };
                t[c][ksq][pc] = (kind * 64 + bucket * PS_NB + orientation(c, ksq)) as u16;
                i += 1;
            }
            ksq += 1;
        }
        c += 1;
    }
    t
};

/// The block of weights for a side: 2 if the opponent has a queen, else 1 if
/// there is any rook or queen, else 0.
#[inline(always)]
pub fn psq_block(pos: &Position, perspective: Color) -> usize {
    if pos.count(perspective ^ 1, QUEEN) > 0 { 2 } else { (pos.typ2(ROOK, QUEEN) != 0) as usize }
}

#[inline(always)]
pub fn psq_row(
    net: &Network,
    block: usize,
    perspective: Color,
    ksq: Square,
    pc: Piece,
    s: Square,
) -> &Row {
    let index = s ^ PSQ_OFFSETS[perspective & 1][ksq & 63][pc & 15] as usize;
    &net.psq[block * PSQ_BLOCK_SIZE + index]
}

/// The row of a piece, loading.
#[inline(always)]
pub fn fetched_psq_row(
    net: &Network,
    block: usize,
    perspective: Color,
    ksq: Square,
    pc: Piece,
    s: Square,
) -> *const i8 {
    fetched_row(net, psq_row(net, block, perspective, ksq, pc, s).0.as_ptr())
}

/// Lists the rows of the pieces that a move changed, the other way round if
/// the move is taken back.
pub fn changed_pieces<'a>(
    net: &'a Network,
    block: usize,
    perspective: Color,
    ksq: Square,
    d: &DirtyPiece,
    lists: &mut RowLists<'a>,
    take_back: bool,
) {
    lists.reserve(4);
    let mut push = |pc, s, add: bool| {
        let row = fetched_psq_row(net, block, perspective, ksq, pc, s);
        // SAFETY: There is room for the four rows, which are rows of `net`.
        unsafe { lists.push(row, add != take_back, true) }
    };
    push(d.pc, d.from, false);
    if d.to != SQ_NONE {
        push(d.pc, d.to, true);
    }
    if d.remove_sq != SQ_NONE {
        push(d.remove_pc, d.remove_sq, false);
    }
    if d.add_sq != SQ_NONE {
        push(d.add_pc, d.add_sq, true);
    }
}

// Threats

pub const THREAT_DIMENSIONS: usize = 59808;

/// How many kinds of pieces a piece can threaten, both colours together.
const VALID_TARGETS: [usize; 7] = [0, 4, 10, 8, 8, 10, 0];

/// Number of the attacked piece type for an attacker, -1 if it is not used.
const TARGET_INDEX: [[i32; 6]; 6] = [
    [-1, 0, -1, 1, -1, -1],
    [0, 1, 2, 3, 4, -1],
    [0, 1, 2, 3, -1, -1],
    [0, 1, 2, 3, -1, -1],
    [0, 1, 2, 3, 4, -1],
    [-1, -1, -1, -1, -1, -1],
];

struct ThreatTables {
    /// By attacker, target, and whether the attacker's square is the lower one.
    /// Threats between equal pieces are counted only once.
    pairs: [[[u32; 2]; 16]; 16],
    /// Number of the attack, by piece type, origin and destination.
    attacks: [[[u16; 64]; 64]; 8],
}

static THREATS: ThreatTables = {
    let mut t = ThreatTables { pairs: [[[0; 2]; 16]; 16], attacks: [[[0; 64]; 64]; 8] };
    let mut sizes = [0usize; 8];
    let mut pt = PAWN;
    while pt <= KING {
        let mut offset = 0;
        let mut from = 0;
        while from < 64 {
            let (below, above) = if pt == PAWN {
                (pawn_attacks_bb(BLACK, bb(from)), pawn_attacks_bb(WHITE, bb(from)))
            } else {
                let a = pseudo_attacks_const(pt, from);
                (a, a)
            };
            let mut to = 0;
            while to < 64 {
                let attacks = if to < from { below } else { above };
                t.attacks[pt][from][to] = offset + ((bb(to) - 1) & attacks).count_ones() as u16;
                to += 1;
            }
            if pt != PAWN || (from >= 8 && from < 56) {
                offset += above.count_ones() as u16;
            }
            from += 1;
        }
        sizes[pt] = offset as usize;
        pt += 1;
    }

    let mut start = 0;
    let mut a = 0;
    while a < 12 {
        let attacker = PIECES[a];
        let attacker_type = type_of(attacker);
        let mut b = 0;
        while b < 12 {
            let target = PIECES[b];
            let target_type = type_of(target);
            let index = TARGET_INDEX[attacker_type - 1][target_type - 1];
            let enemy = attacker ^ target == 8;
            let once = attacker_type == target_type && (enemy || attacker_type != PAWN);
            t.pairs[attacker][target] = if index < 0 {
                [THREAT_DIMENSIONS as u32; 2]
            } else {
                let side = color_of(target) * (VALID_TARGETS[attacker_type] / 2);
                let feature = (start + (side + index as usize) * sizes[attacker_type]) as u32;
                [feature, if once { THREAT_DIMENSIONS as u32 } else { feature }]
            };
            b += 1;
        }
        start += VALID_TARGETS[attacker_type] * sizes[attacker_type];
        a += 1;
    }
    assert!(start == THREAT_DIMENSIONS);
    t
};

/// Number of the threat, at least `THREAT_DIMENSIONS` if it is not a feature.
#[inline(always)]
fn threat_index(attacker: Piece, target: Piece, from: Square, to: Square) -> usize {
    let (from, to) = (from & 63, to & 63);
    THREATS.pairs[attacker & 15][target & 15][(from < to) as usize] as usize
        + THREATS.attacks[type_of(attacker)][from][to] as usize
}

/// Lists the rows of all threats, as rows to add.
pub fn active_threats<'a>(
    net: &'a Network,
    perspective: Color,
    pos: &Position,
    lists: &mut RowLists<'a>,
) {
    let orient = orientation(perspective, pos.king(perspective));
    let swap = 8 * perspective;
    let minor_slider_targets = pos.typ2(PAWN, KNIGHT) | pos.typ2(BISHOP, ROOK);
    let table = net.threats.as_ptr();
    let mut add = |attacker: Piece, from: Square, mut attacks: Bitboard| {
        lists.reserve(attacks.count_ones() as usize);
        while attacks != 0 {
            let to = pop_lsb(&mut attacks);
            let target = pos.piece_on(to);
            let i = threat_index(attacker ^ swap, target ^ swap, from ^ orient, to ^ orient);
            // SAFETY: There is room for a row for each attack. Only indices
            // below `THREAT_DIMENSIONS`, rows of `net.threats`, are listed.
            unsafe { lists.push(row_at(table, i), true, i < THREAT_DIMENSIONS) }
        }
    };
    for c in [WHITE, BLACK] {
        for pt in PAWN..KING {
            let targets = match pt {
                PAWN => pos.typ2(KNIGHT, ROOK),
                KNIGHT | QUEEN => minor_slider_targets | pos.typ(QUEEN),
                _ => minor_slider_targets,
            };
            let mut b = pos.of(c, pt);
            while b != 0 {
                let from = pop_lsb(&mut b);
                let attacks = if pt == PAWN {
                    pawn_attacks(c, from)
                } else {
                    attacks_bb(pt, from, pos.pieces())
                };
                add(make_piece(c, pt), from, attacks & targets);
            }
        }
    }
}

/// A side whose rows are listed.
pub struct Side<'r, 'a> {
    pub perspective: Color,
    pub ksq: Square,
    pub lists: &'r mut RowLists<'a>,
}

/// Lists the rows of the threats that a move added and removed, the other way
/// round if the move is taken back. The same numbers as `threat_index`, from the
/// packed fields as Stockfish's `list_changed_rows`: both pieces swap their
/// colour with one exclusive or of the byte that holds them.
#[inline(always)]
pub fn changed_threats<'a, const N: usize>(
    net: &'a Network,
    list: &[DirtyThreat],
    sides: &mut [Side<'_, 'a>; N],
    take_back: bool,
) {
    // Below 64 and 256, which removes the bounds checks of the tables
    let orient: [usize; N] =
        core::array::from_fn(|i| orientation(sides[i].perspective, sides[i].ksq) & 63);
    let swap: [usize; N] = core::array::from_fn(|i| 0x88 * (sides[i].perspective & 1));
    // At most one row for each side and threat
    for side in sides.iter() {
        side.lists.reserve(list.len());
    }
    let pairs = THREATS.pairs.as_flattened();
    let table = net.threats.as_ptr();
    for &t in list {
        let raw = t.0 as usize;
        // `DirtyThreat` has the squares in bits 0 and 8 and the pieces in bits
        // 16 (target) and 20 (attacker); squares are below 64.
        let (from, to, pieces) = (raw & 63, raw >> 8 & 63, raw >> 16 & 0xFF);
        debug_assert!(from == t.pc_sq() && to == t.threatened_sq());
        debug_assert!(pieces == t.pc() << 4 | t.threatened_pc());
        let attacks = &THREATS.attacks[pieces >> 4 & 7];
        for i in 0..N {
            let (from, to) = (from ^ orient[i], to ^ orient[i]);
            let index =
                pairs[pieces ^ swap[i]][(from < to) as usize] as usize + attacks[from][to] as usize;
            let row = fetched_row(net, row_at(table, index));
            // SAFETY: There is room for a row for each threat. Only indices below
            // `THREAT_DIMENSIONS`, rows of `net.threats`, are listed.
            unsafe { sides[i].lists.push(row, t.add() != take_back, index < THREAT_DIMENSIONS) }
        }
    }
}

// Pawn pairs

const PAWN_IDS: usize = 2 * 48;
pub const PAIR_DIMENSIONS: usize = PAWN_IDS * (PAWN_IDS - 1) / 2;

#[inline(always)]
fn pair_index(a: usize, b: usize) -> usize {
    let (hi, lo) = (a.max(b), a.min(b));
    THREAT_DIMENSIONS + hi * (hi - 1) / 2 + lo
}

/// Lists the rows of the pairs of at least one pawn in `updated`, for each view
/// in its list, as rows to add or to subtract. `FETCH` starts loading them.
#[inline(always)]
fn pawn_pairs<'a, const FETCH: bool, const N: usize>(
    net: &'a Network,
    mut updated: Bitboard,
    pawns: [Bitboard; 2],
    views: [(Color, usize); N],
    lists: [&mut RowLists<'a>; N],
    add: bool,
) {
    let unchanged = (pawns[WHITE] | pawns[BLACK]) & !updated;
    let color = |s: Square| (pawns[BLACK] & bb(s) != 0) as usize;
    let id = |s: Square, c: Color, (perspective, orient): (Color, usize)| {
        48 * (c ^ perspective) + (s ^ orient) - 8
    };
    while updated != 0 {
        let a = pop_lsb(&mut updated);
        let a_color = color(a);
        let mut partners = pawn_pair_bb(a) & (unchanged | updated);
        for list in &lists {
            list.reserve(partners.count_ones() as usize);
        }
        while partners != 0 {
            let b = pop_lsb(&mut partners);
            let b_color = color(b);
            for (i, &view) in views.iter().enumerate() {
                let index = pair_index(id(a, a_color, view), id(b, b_color, view));
                let row = net.threats[index].0.as_ptr();
                let row = if FETCH { fetched_row(net, row) } else { row };
                // SAFETY: There is room for a row for each partner, and the row
                // is one of `net`.
                unsafe { lists[i].push(row, add, true) }
            }
        }
    }
}

/// Lists the rows of all pawn pairs, as rows to add.
pub fn active_pairs<'a>(
    net: &'a Network,
    perspective: Color,
    pos: &Position,
    lists: &mut RowLists<'a>,
) {
    let view = (perspective, orientation(perspective, pos.king(perspective)));
    let pawns = [pos.of(WHITE, PAWN), pos.of(BLACK, PAWN)];
    pawn_pairs::<false, 1>(net, pos.typ(PAWN), pawns, [view], [lists], true);
}

/// Lists the rows of the pawn pairs that a move changed, the other way round
/// if the move is taken back.
#[inline(always)]
pub fn changed_pairs<'a, const N: usize>(
    net: &'a Network,
    before: [Bitboard; 2],
    after: [Bitboard; 2],
    sides: &mut [Side<'_, 'a>; N],
    take_back: bool,
) {
    if before == after {
        return;
    }
    let views: [(Color, usize); N] = core::array::from_fn(|i| {
        (sides[i].perspective, orientation(sides[i].perspective, sides[i].ksq))
    });
    let new = (after[0] & !before[0]) | (after[1] & !before[1]);
    let old = (before[0] & !after[0]) | (before[1] & !after[1]);
    let lists = sides.each_mut().map(|s| &mut *s.lists);
    pawn_pairs::<true, N>(net, new, after, views, lists, !take_back);
    let lists = sides.each_mut().map(|s| &mut *s.lists);
    pawn_pairs::<true, N>(net, old, before, views, lists, take_back);
}

// Pawns stand only on the ranks 2 to 7
const _: () = {
    let mut s = 8;
    while s < 56 {
        assert!(pawn_pair_bb(s).count_ones() as usize <= MAX_PAIRS_PER_PAWN);
        s += 1;
    }
};
const _: () = assert!(PSQ_DIMENSIONS == 67584 && PAIR_DIMENSIONS == 4560 && L1 == 1024);
