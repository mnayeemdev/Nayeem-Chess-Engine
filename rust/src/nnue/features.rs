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
//! functions collect references to these rows.

use core::mem::MaybeUninit;

use super::{L1, Network, Row};
use crate::attacks::*;
use crate::bitboard::*;
use crate::position::Position;
use crate::types::*;

/// Upper limit for the features that are active at once: threats and pawn
/// pairs together at most 256, and at most 32 pieces.
const MAX_ROWS: usize = 288;

/// At most 17 squares with a possible partner pawn for a pawn, see `pawn_pair_bb`.
const MAX_PAIRS_PER_PAWN: usize = 17;

/// Upper limit for the rows of one side that a move removes and adds: two
/// pieces removed and two added, one row for each dirty threat, and the pairs
/// of the at most three squares where a pawn leaves or arrives.
pub const MAX_CHANGES: usize = 4 + MAX_DIRTY_THREATS + 3 * MAX_PAIRS_PER_PAWN;

/// A list of weight rows without initialization of the unused part.
pub struct Rows<'a, const N: usize = MAX_ROWS> {
    rows: [MaybeUninit<&'a Row>; N],
    len: usize,
}

impl<'a, const N: usize> Rows<'a, N> {
    #[inline(always)]
    pub fn new() -> Self {
        Rows { rows: [const { MaybeUninit::uninit() }; N], len: 0 }
    }
    #[inline(always)]
    pub fn push(&mut self, row: &'a Row) {
        self.rows[self.len].write(row);
        self.len += 1;
    }
    #[inline(always)]
    pub fn as_slice(&self) -> &[&'a Row] {
        // SAFETY: `push` checks the bounds and initializes the rows in order.
        unsafe { core::slice::from_raw_parts(self.rows.as_ptr().cast(), self.len) }
    }
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

/// The rows of one side that a move removes and adds, in one list: the removed
/// rows from the front, the added rows from the back. Smaller than two `Rows`,
/// so that the updates need no stack probes. The order of the rows does not
/// change the result: the accumulation wraps modulo 2^16, and the sum or
/// difference of a pair of rows (at most 256) never saturates.
pub struct Changes<'a> {
    rows: [MaybeUninit<&'a Row>; MAX_CHANGES],
    removed: usize,
    /// The first added row
    added: usize,
}

impl<'a> Changes<'a> {
    #[inline(always)]
    pub fn new() -> Self {
        Changes {
            rows: [const { MaybeUninit::uninit() }; MAX_CHANGES],
            removed: 0,
            added: MAX_CHANGES,
        }
    }
    #[inline(always)]
    pub fn remove(&mut self, row: &'a Row) {
        assert!(self.removed < self.added, "more than MAX_CHANGES rows");
        self.rows[self.removed].write(row);
        self.removed += 1;
    }
    #[inline(always)]
    pub fn add(&mut self, row: &'a Row) {
        assert!(self.removed < self.added, "more than MAX_CHANGES rows");
        self.added -= 1;
        self.rows[self.added].write(row);
    }
    #[inline(always)]
    pub fn removed(&self) -> &[&'a Row] {
        // SAFETY: `remove` initializes the rows from the front in order.
        unsafe { core::slice::from_raw_parts(self.rows.as_ptr().cast(), self.removed) }
    }
    #[inline(always)]
    pub fn added(&self) -> &[&'a Row] {
        // SAFETY: `add` initializes the rows from the back, `added` is at most MAX_CHANGES.
        unsafe {
            core::slice::from_raw_parts(
                self.rows.as_ptr().add(self.added).cast(),
                MAX_CHANGES - self.added,
            )
        }
    }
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

pub fn changed_pieces<'a>(
    net: &'a Network,
    block: usize,
    perspective: Color,
    ksq: Square,
    d: &DirtyPiece,
    rows: &mut Changes<'a>,
) {
    let row = |pc, s| {
        let row = psq_row(net, block, perspective, ksq, pc, s);
        prefetch(row);
        row
    };
    rows.remove(row(d.pc, d.from));
    if d.to != SQ_NONE {
        rows.add(row(d.pc, d.to));
    }
    if d.remove_sq != SQ_NONE {
        rows.remove(row(d.remove_pc, d.remove_sq));
    }
    if d.add_sq != SQ_NONE {
        rows.add(row(d.add_pc, d.add_sq));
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

pub fn active_threats<'a>(
    net: &'a Network,
    perspective: Color,
    pos: &Position,
    active: &mut Rows<'a>,
) {
    let orient = orientation(perspective, pos.king(perspective));
    let swap = 8 * perspective;
    let minor_slider_targets = pos.typ2(PAWN, KNIGHT) | pos.typ2(BISHOP, ROOK);
    let mut add = |attacker: Piece, from: Square, mut attacks: Bitboard| {
        while attacks != 0 {
            let to = pop_lsb(&mut attacks);
            let target = pos.piece_on(to);
            let i = threat_index(attacker ^ swap, target ^ swap, from ^ orient, to ^ orient);
            if i < THREAT_DIMENSIONS {
                active.push(&net.threats[i]);
            }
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

/// Starts loading a row as soon as it is known, as Stockfish commit 081a29c1
/// (Joey) does: the rows are spread over tables that do not fit into the caches,
/// so the hardware prefetcher cannot know where a row starts, but it follows
/// once the first lines are requested. The update loop asks for the later tiles.
#[inline(always)]
pub fn prefetch(row: &Row) {
    #[cfg(target_arch = "x86_64")]
    // SAFETY: Prefetching has no effect other than on speed. The four lines are
    // within the row of 1024 bytes.
    unsafe {
        use core::arch::x86_64::*;
        let start = row.0.as_ptr();
        for line in 0..4 {
            _mm_prefetch::<_MM_HINT_T0>(start.wrapping_add(64 * line).cast());
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    let _ = row;
}

/// A side whose features are collected.
pub struct Side<'r, 'a> {
    pub perspective: Color,
    pub ksq: Square,
    pub rows: &'r mut Changes<'a>,
}

/// The rows of a `Changes` with copies of its lengths, which can stay in
/// registers while rows are collected: the rows are written through a
/// reference, which could otherwise change the lengths in memory. `finish`
/// stores the lengths back. It has room for the number of rows given to `new`.
struct Collector<'r, 'a> {
    rows: &'r mut [MaybeUninit<&'a Row>; MAX_CHANGES],
    removed: usize,
    added: usize,
    lengths: (&'r mut usize, &'r mut usize),
}

impl<'r, 'a> Collector<'r, 'a> {
    /// For at most `rows` rows.
    #[inline(always)]
    fn new(changes: &'r mut Changes<'a>, rows: usize) -> Self {
        let Changes { rows: list, removed, added } = changes;
        assert!(*removed + rows <= *added, "more than MAX_CHANGES rows");
        Collector { rows: list, removed: *removed, added: *added, lengths: (removed, added) }
    }
    /// The same as `Changes::add` and `Changes::remove`. Each call uses one of
    /// the free places that `new` checked, so the check of `Changes::add` is
    /// not needed: `removed < added` holds until all of them are used.
    #[inline(always)]
    fn push(&mut self, add: bool, row: &'a Row) {
        debug_assert!(self.removed < self.added, "more than MAX_CHANGES rows");
        if add {
            self.added -= 1;
            self.rows[self.added].write(row);
        } else {
            self.rows[self.removed].write(row);
            self.removed += 1;
        }
    }
    #[inline(always)]
    fn finish(self) {
        (*self.lengths.0, *self.lengths.1) = (self.removed, self.added);
    }
}

/// The rows of the threats that a move added and removed. The same numbers as
/// `threat_index`, from the packed fields as Stockfish's `append_changed_indices`:
/// both pieces swap their colour with one exclusive or of the byte that holds them.
#[inline(always)]
pub fn changed_threats<'a, const N: usize>(
    net: &'a Network,
    list: &[DirtyThreat],
    sides: &mut [Side<'_, 'a>; N],
) {
    // Below 64 and 256, which removes the bounds checks of the tables
    let orient: [usize; N] =
        core::array::from_fn(|i| orientation(sides[i].perspective, sides[i].ksq) & 63);
    let swap: [usize; N] = core::array::from_fn(|i| 0x88 * (sides[i].perspective & 1));
    // At most one row for each side and threat
    let mut rows = sides.each_mut().map(|s| Collector::new(s.rows, list.len()));
    let pairs = THREATS.pairs.as_flattened();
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
            if index < THREAT_DIMENSIONS {
                let row = &net.threats[index];
                prefetch(row);
                rows[i].push(t.add(), row);
            }
        }
    }
    for r in rows {
        r.finish();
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

/// The pairs of at least one pawn in `updated`.
#[inline(always)]
fn pawn_pairs<'a, const N: usize>(
    net: &'a Network,
    mut updated: Bitboard,
    pawns: [Bitboard; 2],
    views: [(Color, usize); N],
    mut push: impl FnMut(usize, &'a Row),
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
        while partners != 0 {
            let b = pop_lsb(&mut partners);
            let b_color = color(b);
            for (i, &view) in views.iter().enumerate() {
                let index = pair_index(id(a, a_color, view), id(b, b_color, view));
                push(i, &net.threats[index]);
            }
        }
    }
}

pub fn active_pairs<'a>(
    net: &'a Network,
    perspective: Color,
    pos: &Position,
    active: &mut Rows<'a>,
) {
    let view = (perspective, orientation(perspective, pos.king(perspective)));
    let pawns = [pos.of(WHITE, PAWN), pos.of(BLACK, PAWN)];
    pawn_pairs(net, pos.typ(PAWN), pawns, [view], |_, row| active.push(row));
}

#[inline(always)]
pub fn changed_pairs<'a, const N: usize>(
    net: &'a Network,
    before: [Bitboard; 2],
    after: [Bitboard; 2],
    sides: &mut [Side<'_, 'a>; N],
) {
    if before == after {
        return;
    }
    let views: [(Color, usize); N] = core::array::from_fn(|i| {
        (sides[i].perspective, orientation(sides[i].perspective, sides[i].ksq))
    });
    let new = (after[0] & !before[0]) | (after[1] & !before[1]);
    let old = (before[0] & !after[0]) | (before[1] & !after[1]);
    pawn_pairs(net, new, after, views, |i, row| {
        prefetch(row);
        sides[i].rows.add(row);
    });
    pawn_pairs(net, old, before, views, |i, row| {
        prefetch(row);
        sides[i].rows.remove(row);
    });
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
