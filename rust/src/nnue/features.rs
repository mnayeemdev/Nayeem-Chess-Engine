// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2027 The Stockfish developers (see AUTHORS file)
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
//! does since commit 3c56285f. The rows of threats and pawn pairs lie in memory
//! in blocks of four, for both perspectives and the mirror image, and not in
//! the order of the features in the file (Stockfish d0c57b66), see
//! `threat_features_of_rows`.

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

/// The memory of a `RowLists`. The accumulator stack keeps one and uses it
/// again for every update. On the stack, a list of this size would need a
/// stack probe.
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

    /// Where both lists end now, see `back_to`.
    #[inline(always)]
    pub fn mark(&self) -> Mark {
        Mark { removed: self.removed, added: self.added }
    }

    /// Forgets the rows listed after `mark`. Those listed before are still
    /// there: `push` writes only outside `removed..added`, and so does
    /// `simd::update_accumulator` with the entry behind the rows.
    #[inline(always)]
    pub fn back_to(&mut self, mark: Mark) {
        // Every entry in `removed..added` was written by `push` of this list,
        // and a `Mark` has `removed <= MAX_ROWS <= added`. So the invariant
        // holds for any mark within the lists, even one of another list.
        assert!(self.removed <= mark.removed && mark.added <= self.added, "mark of another list");
        (self.removed, self.added) = (mark.removed, mark.added);
    }

    /// Changes the rows of threats and pawn pairs over to those of the other
    /// perspective, as Stockfish's `RowLists::turn`: another row of the same
    /// block of four, see `threat_features_of_rows`. Exclusive or of the
    /// number of the row with 1 if both kings stand on the same half of the
    /// board, with 3 otherwise, done on the address as upstream.
    ///
    /// A turned row of a threat is the row of the same threat for the other
    /// side, and that of a pawn pair the row of the same pair. But the other
    /// side may list other rows with the same features, so the sums are the
    /// same, not the rows:
    /// - Two rooks or queens of one colour on one rank threaten each other,
    ///   and only one of both threats has a row that is listed: the one
    ///   downwards, which the mirror image changes. With the kings on
    ///   different halves, the first side lists one threat, the other side
    ///   the reverse one, whose row lies in another block and has the same
    ///   feature. This needs both threats in the list of changes with the
    ///   same sign, as the update of one side alone does: which of them it
    ///   counts depends on the half of its king.
    /// - A pair of pawns that is its own mirror image (one on the square of
    ///   the other ^ 7) has entries of `PAIR_NUMBERS` that share rows, so the
    ///   turned row and the listed one may differ by 2 or 3 in their block,
    ///   rows with the same feature.
    ///
    /// See the test `turned_rows_have_the_features_of_the_other_side`.
    ///
    /// # Safety
    /// Every row in the lists is one of `Network::threats`.
    #[inline(always)]
    pub unsafe fn turn(&mut self, same_half: bool) {
        let change = if same_half { 1 } else { 3 } * size_of::<Row>();
        // A row of `Network::threats` is at `table + i * size_of::<Row>()`,
        // the table is aligned to the size of a block of four rows (`RowBlock`),
        // and `Network::threats` has whole blocks. So the exclusive or of the
        // address with `change` gives row `i ^ 1` or `i ^ 3` of the same block,
        // also a row of the table, which lives as long. `map_addr` keeps the
        // provenance of the table.
        for row in &mut self.room.0[self.removed..self.added] {
            *row = row.map_addr(|address| address ^ change);
        }
    }
}

/// A place in a `RowLists`, see `RowLists::mark`. Invariant, as that of the
/// lists: `removed <= MAX_ROWS <= added < LIST_SIZE`.
#[derive(Clone, Copy)]
pub struct Mark {
    removed: usize,
    added: usize,
}

/// The address of a row of threats or pawn pairs, not read here. All numbers
/// of rows that `row_number` and `PAIR_NUMBERS` give are below `THREAT_ROWS`,
/// also those that are not listed, so this is always a row of the table.
#[inline(always)]
fn row_at(net: &Network, index: usize) -> *const i8 {
    debug_assert!(index < THREAT_ROWS);
    net.threats.as_ptr().cast::<Row>().wrapping_add(index).cast()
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

/// Mirrors the board so that the king is on the files e to h: 7 if it stands
/// on the files a to d, to change the squares with an exclusive or, else 0.
#[inline(always)]
const fn mirror(ksq: Square) -> usize {
    if file_of(ksq) < 4 { 7 } else { 0 }
}

/// Also flips the board for black.
#[inline(always)]
const fn orientation(perspective: Color, ksq: Square) -> usize {
    mirror(ksq) ^ (56 * perspective)
}

/// Whether both kings stand on the same half of the board, see `RowLists::turn`.
#[inline(always)]
pub fn same_half(white_ksq: Square, black_ksq: Square) -> bool {
    mirror(white_ksq) == mirror(black_ksq)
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
    /// By piece type and origin: the attacks of such a piece from the squares
    /// of the files a to d before this one.
    before: [[u16; 64]; 8],
}

static THREATS: ThreatTables = {
    let mut t = ThreatTables {
        pairs: [[[0; 2]; 16]; 16],
        attacks: [[[0; 64]; 64]; 8],
        before: [[0; 64]; 8],
    };
    let mut sizes = [0usize; 8];
    let mut pt = PAWN;
    while pt <= KING {
        let mut offset = 0;
        let mut before = 0;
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
            t.before[pt][from] = before;
            if pt != PAWN || (from >= 8 && from < 56) {
                offset += above.count_ones() as u16;
                if file_of(from) < 4 {
                    before += above.count_ones() as u16;
                }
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

/// Number of a feature for White with her king on the files e to h, at least
/// `THREAT_DIMENSIONS` if there is no such feature. Two pieces of the same type
/// threaten each other, and of these two threats only the one downwards is a
/// feature.
fn feature_index(attacker: Piece, from: Square, to: Square, attacked: Piece) -> usize {
    let (from, to) = (from & 63, to & 63);
    THREATS.pairs[attacker & 15][attacked & 15][(from < to) as usize] as usize
        + THREATS.attacks[type_of(attacker)][from][to] as usize
}

/// Number of the row for the same threat, see `row_number`.
fn row_index(attacker: Piece, from: Square, to: Square, attacked: Piece) -> usize {
    let us = color_of(attacker);
    let pt = type_of(attacker);
    let mirror = (file_of(from) >= 4) as usize;
    let turn = (56 * us) ^ (7 * mirror);
    let (f, t) = (from ^ turn, to ^ turn);

    // Half of the features of two pieces have the attacker on the files a to d
    let first = THREATS.pairs[attacker ^ (8 * us)][attacked ^ (8 * us)][0] as usize / 2;
    let row = &THREATS.attacks[pt][f];
    let threat = first + THREATS.before[pt][f] as usize + (row[t] - row[0]) as usize;

    4 * threat + 2 * (mirror ^ (threat & 1)) + us
}

/// The features of all rows of threats, `THREAT_DIMENSIONS` numbers, as
/// Stockfish's `FullThreats::features_of_rows`.
///
/// In memory the rows of weights are numbered by what is on the board and not
/// by feature. Every threat has a block of four rows: for the perspective whose
/// piece attacks and for the other one, and the same two for the mirror image.
/// So the number of a row for Black is the one for White ^ 1, or ^ 3 if the
/// kings stand on different halves of the board (`RowLists::turn`), and the
/// accumulator that is updated second mostly finds its rows right behind those
/// of the first one. Numbers are those for White:
/// `4 * threat + 2 * ((attacker on the files e to h) ^ (threat is odd)) + (attacker is black)`.
/// A block fills one way of a first level cache of 32 KB. With the odd threats
/// the other way round, the rows of all the threats of a piece do not compete
/// for the same quarter of it. Two pieces of the same type threaten each other:
/// both threats have rows, and they are the same.
pub fn threat_features_of_rows() -> Vec<u16> {
    let mut features = vec![0; THREAT_DIMENSIONS];
    for attacker in PIECES {
        for attacked in PIECES {
            let pt = type_of(attacker);
            if TARGET_INDEX[pt - 1][type_of(attacked) - 1] < 0 {
                continue;
            }
            for from in if pt == PAWN { 8..56 } else { 0..64 } {
                let mut attacks = if pt == PAWN {
                    pawn_attacks(color_of(attacker), from)
                } else {
                    pseudo_attacks(pt, from)
                };
                while attacks != 0 {
                    let to = pop_lsb(&mut attacks);
                    let feature = match feature_index(attacker, from, to, attacked) {
                        f if f < THREAT_DIMENSIONS => f,
                        _ => feature_index(attacked, to, from, attacker),
                    };
                    features[row_index(attacker, from, to, attacked)] = feature as u16;
                }
            }
        }
    }
    features
}

/// Rows of threats by the pieces and by the squares, see `row_number`.
#[repr(C, align(64))]
struct RowTables {
    /// By attacked and attacking piece
    pieces: [u32; 16 * 16],
    /// By type of the attacker, origin and target, squares as the side of the
    /// attacker sees them
    squares: [u16; 8 * 64 * 64],
}

/// Number of a row = that of the first one for the two pieces + that of the
/// squares among those of the attacking piece. Both parts are stored times 4,
/// and what is left over says whether there is such a row: not if the sum has
/// bit 1 set. Two pieces of the same type threaten each other, and one of
/// these two threats stands for both: that of the white piece or, if they have
/// the same colour, the one downwards.
static ROW_TABLES: RowTables = {
    let mut t = RowTables { pieces: [0; 16 * 16], squares: [0; 8 * 64 * 64] };
    let mut a = 0;
    while a < 12 {
        let attacker = PIECES[a];
        let us = color_of(attacker);
        let mut b = 0;
        while b < 12 {
            let attacked = PIECES[b];
            let first = THREATS.pairs[attacker ^ (8 * us)][attacked ^ (8 * us)];
            let mutual = first[0] != first[1];
            let enemy = color_of(attacked) != us;
            let none = first[0] == THREAT_DIMENSIONS as u32 || (mutual && enemy && us == BLACK);
            // The number of the first threat of two pieces, first[0] / 2, is
            // even: a threat is odd if its part in `squares` is
            assert!(none || first[0].is_multiple_of(4));
            t.pieces[attacked * 16 + attacker] =
                if none { 2 } else { 4 * (2 * first[0] + us as u32) + (mutual && !enemy) as u32 };
            b += 1;
        }
        a += 1;
    }

    let mut pt = PAWN;
    while pt <= QUEEN {
        let mut from = 0;
        while from < 64 {
            let mirror = (file_of(from) >= 4) as usize;
            let row = &THREATS.attacks[pt][from ^ (7 * mirror)];
            let before = THREATS.before[pt][from ^ (7 * mirror)] as usize;
            let mut to = 0;
            while to < 64 {
                let threat = before + (row[to ^ (7 * mirror)] - row[0]) as usize;
                let number = 4 * (4 * threat + 2 * (mirror ^ (threat & 1))) + (from < to) as usize;
                t.squares[(pt * 64 + from) * 64 + to] = number as u16;
                assert!(t.squares[(pt * 64 + from) * 64 + to] as usize == number);
                to += 1;
            }
            from += 1;
        }
        pt += 1;
    }

    // Every number of a row is below THREAT_ROWS, also for what is no threat:
    // the rows can be formed without checks, see `row_at`. The highest number
    // of the squares for each type of attacker:
    let mut highest = [0usize; 8];
    let mut i = 0;
    while i < 8 * 64 * 64 {
        if t.squares[i] as usize > highest[i / 4096] {
            highest[i / 4096] = t.squares[i] as usize;
        }
        i += 1;
    }
    let mut a = 0;
    while a < 16 {
        let mut b = 0;
        while b < 16 {
            // With the whole block of four: `THREAT_ROWS` is a multiple of 4
            assert!((highest[a & 7] + t.pieces[b * 16 + a] as usize) / 4 < THREAT_ROWS);
            b += 1;
        }
        a += 1;
    }
    t
};

/// Four times the number of the row of a threat for White, with bit 1 set if
/// there is no such row. The bits of a threat as in `DirtyThreat`, from the
/// lowest: 6 target, 6 origin, 4 attacker, 4 attacked; higher bits are left
/// out. Below `4 * THREAT_ROWS` (`ROW_TABLES`) for any bits, but meaningful
/// only for pieces: the codes 0, 7, 8 and 15 and attacking kings never occur.
#[inline(always)]
fn row_number(threat: u32) -> u32 {
    // Black attackers: their side sees the board upside down
    let turn = (threat >> 15 & 1) * (56 << 6 | 56);
    ROW_TABLES.squares[((threat ^ turn) & 0x7FFF) as usize] as u32
        + ROW_TABLES.pieces[(threat >> 12 & 0xFF) as usize]
}

/// What to change in a threat if the king of the perspective stands on the
/// files a to d.
#[inline(always)]
fn mirror_of(ksq: Square) -> u32 {
    mirror(ksq) as u32 * (1 << 6 | 1)
}

/// The row of a threat for a perspective and whether there is one.
#[inline(always)]
fn threat_row(net: &Network, perspective: Color, threat: u32) -> (*const i8, bool) {
    let number = row_number(threat);
    (row_at(net, (number / 4) as usize ^ (perspective & 1)), number & 2 == 0)
}

/// Lists the rows of all threats, as rows to add.
pub fn active_threats<'a>(
    net: &'a Network,
    perspective: Color,
    pos: &Position,
    lists: &mut RowLists<'a>,
) {
    let mirror = mirror_of(pos.king(perspective));
    let row = |from: Square, to: Square| {
        let threat = (pos.piece_on(to) as u32) << 16
            | (pos.piece_on(from) as u32) << 12
            | (from as u32) << 6
            | to as u32;
        threat_row(net, perspective, threat ^ mirror)
    };

    let pawn_targets = pos.typ2(KNIGHT, ROOK);
    for (c, direction) in
        [(WHITE, NORTH_EAST), (WHITE, NORTH_WEST), (BLACK, SOUTH_WEST), (BLACK, SOUTH_EAST)]
    {
        let mut attacks = shift(pos.of(c, PAWN), direction) & pawn_targets;
        lists.reserve(attacks.count_ones() as usize);
        while attacks != 0 {
            let to = pop_lsb(&mut attacks);
            let (row, valid) = row(step(to, -direction), to);
            // SAFETY: There is room for a row for each attack, and the row is
            // one of `net`, see `row_at`.
            unsafe { lists.push(row, true, valid) }
        }
    }

    let minor_slider_targets = pos.typ2(PAWN, KNIGHT) | pos.typ2(BISHOP, ROOK);
    for pt in KNIGHT..=QUEEN {
        let targets =
            minor_slider_targets | if pt == KNIGHT || pt == QUEEN { pos.typ(QUEEN) } else { 0 };
        let mut attackers = pos.typ(pt);
        while attackers != 0 {
            let from = pop_lsb(&mut attackers);
            let mut attacks = attacks_bb(pt, from, pos.pieces()) & targets;
            lists.reserve(attacks.count_ones() as usize);
            while attacks != 0 {
                let (row, valid) = row(from, pop_lsb(&mut attacks));
                // SAFETY: As above.
                unsafe { lists.push(row, true, valid) }
            }
        }
    }
}

/// Lists the rows of the threats that a move added and removed, the other way
/// round if the move is taken back. No branches but the loop itself: what is
/// listed where is a surprise.
#[inline(always)]
pub fn changed_threats<'a>(
    net: &'a Network,
    perspective: Color,
    ksq: Square,
    list: &[DirtyThreat],
    lists: &mut RowLists<'a>,
    take_back: bool,
) {
    let mirror = mirror_of(ksq);
    // At most one row for each threat
    lists.reserve(list.len());
    for &t in list {
        let (row, valid) = threat_row(net, perspective, t.0 ^ mirror);
        // SAFETY: There is room for a row for each threat, and the row is one
        // of `net`, see `row_at`.
        unsafe { lists.push(fetched_row(net, row), t.add() != take_back, valid) }
    }
}

// Pawn pairs

const PAWN_IDS: usize = 2 * 48;
pub const PAIR_DIMENSIONS: usize = PAWN_IDS * (PAWN_IDS - 1) / 2;

/// The rows of weights of pawn pairs are numbered in blocks of four like those
/// of threats: one block for every pair of squares, up to mirror images, of
/// pawns of the same colour, and one for pawns of different colour.
pub const PAIR_ROWS: usize = 4 * (189 + 213);

/// The rows in memory: threats, followed by pawn pairs, whole blocks of four.
pub const THREAT_ROWS: usize = THREAT_DIMENSIONS + PAIR_ROWS;

const _: () = assert!(THREAT_DIMENSIONS.is_multiple_of(4) && PAIR_ROWS.is_multiple_of(4));

/// Numbers of the rows of pawn pairs for White if the first pawn is white,
/// ^ 1 if it is black; 0 for what is no pair. By whether the pawns have
/// different colours, the first pawn and its partner, squares as the side of
/// each pawn sees them. A pair may be looked at from both of its pawns, that
/// leads to the same row. All numbers, also with bit 0 changed, are below
/// `THREAT_ROWS`: they are 0 or `end` + 0 to 3 for an `end` below the last one.
static PAIR_NUMBERS: [[[u16; 64]; 64]; 2] = {
    let mut t = [[[0; 64]; 64]; 2];
    let mut end = THREAT_DIMENSIONS;
    let mut mixed = 0;
    while mixed < 2 {
        let mut a = 8;
        while a < 56 {
            let mut b = 8;
            while b < 56 {
                let files = (a & 7) as i32 - (b & 7) as i32;
                if files >= -1 && files <= 1 && (a != b || mixed == 1) && t[mixed][a][b] == 0 {
                    // The next block of four rows: the pair, seen from its other
                    // pawn, and the mirror images of both
                    let set =
                        [(a, b, 0), (b, a, mixed), (a ^ 7, b ^ 7, 2), (b ^ 7, a ^ 7, 2 + mixed)];
                    let mut k = 0;
                    while k < 4 {
                        let (pawn, partner, row) = set[k];
                        if t[mixed][pawn][partner] == 0 {
                            t[mixed][pawn][partner] = (end + (row ^ ((end / 2) & 2))) as u16;
                        }
                        k += 1;
                    }
                    end += 4;
                }
                b += 1;
            }
            a += 1;
        }
        mixed += 1;
    }
    assert!(end == THREAT_ROWS);
    t
};

/// The features of all rows of pawn pairs, `PAIR_ROWS` numbers, as Stockfish's
/// `PP_3Wide::features_of_rows`.
pub fn pair_features_of_rows() -> Vec<u16> {
    let mut features = vec![0; PAIR_ROWS];
    // Number of a pawn for White: those of the other side come behind her own
    let id = |color: Color, square: Square| {
        (if color == WHITE { square } else { PAWN_IDS / 2 + (square ^ 56) }) - 8
    };
    for color in [WHITE, BLACK] {
        for mixed in 0..2 {
            for a in 8..56 {
                for b in 8..56 {
                    let row = PAIR_NUMBERS[mixed][a][b] as usize;
                    if row == 0 {
                        continue;
                    }
                    for mirror in 0..2 {
                        let n0 = id(color, a ^ (7 * mirror));
                        let n1 = id(color ^ mixed, b ^ (7 * mirror));
                        let (hi, lo) = (n0.max(n1), n0.min(n1));
                        features[(row ^ color ^ (2 * mirror)) - THREAT_DIMENSIONS] =
                            (hi * (hi - 1) / 2 + lo) as u16;
                    }
                }
            }
        }
    }
    features
}

/// Lists the rows of the pairs of the pawns in `updated` with each other and
/// with the unchanged pawns, as rows to add or to subtract. `FETCH` starts
/// loading them.
#[inline(always)]
fn pawn_pairs<'a, const FETCH: bool>(
    net: &'a Network,
    perspective: Color,
    ksq: Square,
    updated: Bitboard,
    pawns: [Bitboard; 2],
    lists: &mut RowLists<'a>,
    add: bool,
) {
    let mirror = mirror(ksq);
    let unchanged = (pawns[WHITE] | pawns[BLACK]) & !updated;
    let mut u = updated;
    while u != 0 {
        let a = pop_lsb(&mut u);
        let partners = pawn_pair_bb(a) & (unchanged | u);
        let color = (pawns[BLACK] & bb(a) != 0) as usize;
        // One row for each partner
        lists.reserve(partners.count_ones() as usize);
        for c in [BLACK, WHITE] {
            let numbers = &PAIR_NUMBERS[(c != color) as usize][(a ^ mirror ^ (56 * color)) & 63];
            let mut others = pawns[c] & partners;
            while others != 0 {
                let s = pop_lsb(&mut others);
                let number = numbers[(s ^ mirror ^ (56 * c)) & 63] as usize;
                let row = row_at(net, number ^ color ^ (perspective & 1));
                let row = if FETCH { fetched_row(net, row) } else { row };
                // SAFETY: There is room for a row for each partner, and the row
                // is one of `net`, see `PAIR_NUMBERS`.
                unsafe { lists.push(row, add, true) }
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
    let pawns = [pos.of(WHITE, PAWN), pos.of(BLACK, PAWN)];
    let ksq = pos.king(perspective);
    pawn_pairs::<false>(net, perspective, ksq, pos.typ(PAWN), pawns, lists, true);
}

/// Lists the rows of the pawn pairs that a move changed, the other way round
/// if the move is taken back.
#[inline(always)]
pub fn changed_pairs<'a>(
    net: &'a Network,
    perspective: Color,
    ksq: Square,
    before: [Bitboard; 2],
    after: [Bitboard; 2],
    lists: &mut RowLists<'a>,
    take_back: bool,
) {
    if before == after {
        return;
    }
    let new = (after[0] & !before[0]) | (after[1] & !before[1]);
    let old = (before[0] & !after[0]) | (before[1] & !after[1]);
    pawn_pairs::<true>(net, perspective, ksq, new, after, lists, !take_back);
    pawn_pairs::<true>(net, perspective, ksq, old, before, lists, take_back);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movegen::MoveList;
    use crate::nnue::simd::Isa;

    /// The feature of a threat for a perspective as before Stockfish d0c57b66,
    /// at least `THREAT_DIMENSIONS` if there is none.
    fn old_threat_feature(perspective: Color, mirror: usize, t: [usize; 4]) -> usize {
        let [attacker, from, to, attacked] = t;
        let (o, swap) = (mirror ^ (56 * perspective), 8 * perspective);
        feature_index(attacker ^ swap, from ^ o, to ^ o, attacked ^ swap)
    }

    fn attacks_of(pc: Piece, s: Square) -> Bitboard {
        if type_of(pc) == PAWN {
            pawn_attacks(color_of(pc), s)
        } else {
            pseudo_attacks(type_of(pc), s)
        }
    }

    /// Calls `f` for every threat as `[attacker, from, to, attacked]`, together
    /// with the reverse threat if both pieces have the same type and threaten
    /// each other: both are in the list of changes or none.
    fn for_each_threat_group(mut f: impl FnMut(&[[usize; 4]])) {
        for attacker in PIECES {
            for attacked in PIECES {
                let pawn = type_of(attacker) == PAWN;
                for from in if pawn { 8..56 } else { 0..64 } {
                    let mut attacks = attacks_of(attacker, from);
                    while attacks != 0 {
                        let to = pop_lsb(&mut attacks);
                        let group =
                            [[attacker, from, to, attacked], [attacked, to, from, attacker]];
                        let mutual = type_of(attacker) == type_of(attacked)
                            && attacks_of(attacked, to) & bb(from) != 0;
                        f(&group[..1 + mutual as usize]);
                    }
                }
            }
        }
    }

    /// The number of the row of a threat for a perspective whose king stands
    /// on the half given by `mirror` (0 or 7), and the result of
    /// `row_number`, which has bit 1 set if the row is not listed.
    fn row_of_threat(perspective: Color, mirror: usize, t: [usize; 4]) -> (usize, u32) {
        let [attacker, from, to, attacked] = t;
        let threat = DirtyThreat::new(attacker, attacked, from, to, true);
        let number = row_number(threat.0 ^ (mirror as u32 * (1 << 6 | 1)));
        ((number / 4) as usize ^ perspective, number)
    }

    /// The number of the row of a pawn on `a` of colour `ca` and a partner on
    /// `b` of colour `cb`, as `pawn_pairs` finds it.
    fn row_of_pair(
        perspective: Color,
        mirror: usize,
        a: Square,
        ca: Color,
        b: Square,
        cb: Color,
    ) -> usize {
        let numbers = &PAIR_NUMBERS[(ca != cb) as usize][a ^ mirror ^ (56 * ca)];
        numbers[b ^ mirror ^ (56 * cb)] as usize ^ ca ^ perspective
    }

    /// Calls `f` for every pawn on `a` of colour `ca` with a partner on `b` of
    /// colour `cb`.
    fn for_each_pawn_pair(mut f: impl FnMut(Square, Color, Square, Color)) {
        for a in 8..56 {
            let mut partners = pawn_pair_bb(a);
            while partners != 0 {
                let b = pop_lsb(&mut partners);
                for (ca, cb) in [(WHITE, WHITE), (WHITE, BLACK), (BLACK, WHITE), (BLACK, BLACK)] {
                    f(a, ca, b, cb);
                }
            }
        }
    }

    /// Every threat, and both threats of two pieces of the same type that
    /// threaten each other together, give rows with the same features as
    /// before, for both perspectives and both halves of the king. And the
    /// tables of `row_number` give the rows of `row_index`, which gave the
    /// rows their features.
    #[test]
    fn rows_of_threats_have_the_features() {
        let features = threat_features_of_rows();
        let mut rows = 0;
        for_each_threat_group(|group| {
            for perspective in [WHITE, BLACK] {
                for mirror in [0, 7] {
                    let mut old: Vec<usize> = group
                        .iter()
                        .map(|&t| old_threat_feature(perspective, mirror, t))
                        .filter(|&f| f < THREAT_DIMENSIONS)
                        .collect();
                    let mut new = Vec::new();
                    for &t in group {
                        let (row, number) = row_of_threat(perspective, mirror, t);
                        assert!(row < THREAT_ROWS);
                        if number & 2 == 0 {
                            let [attacker, from, to, attacked] = t;
                            let white = row_index(attacker, from ^ mirror, to ^ mirror, attacked);
                            assert_eq!((number / 4) as usize, white);
                            assert!(row < THREAT_DIMENSIONS);
                            new.push(features[row] as usize);
                            rows += 1;
                        }
                    }
                    old.sort();
                    new.sort();
                    assert_eq!(old, new, "{group:?} {perspective} {mirror}");
                }
            }
        });
        assert!(rows > 4 * 59808 / 2, "{rows}");
    }

    /// Every pair of pawns gives a row with the same feature as before.
    #[test]
    fn rows_of_pawn_pairs_have_the_features() {
        let features = pair_features_of_rows();
        let mut used = vec![false; PAIR_ROWS];
        for_each_pawn_pair(|a, ca, b, cb| {
            for perspective in [WHITE, BLACK] {
                for mirror in [0, 7] {
                    let o = mirror ^ (56 * perspective);
                    let id = |s: Square, c: Color| 48 * (c ^ perspective) + (s ^ o) - 8;
                    let (x, y) = (id(a, ca), id(b, cb));
                    let old = x.max(y) * (x.max(y) - 1) / 2 + x.min(y);
                    let row = row_of_pair(perspective, mirror, a, ca, b, cb);
                    assert!((THREAT_DIMENSIONS..THREAT_ROWS).contains(&row));
                    assert_eq!(features[row - THREAT_DIMENSIONS] as usize, old);
                    used[row - THREAT_DIMENSIONS] = true;
                }
            }
        });
        // Blocks of pairs that are their own mirror images use only two rows
        let unused = used.iter().filter(|&&u| !u).count();
        assert!(unused < PAIR_ROWS / 8, "{unused}");
    }

    /// The rows of the first side, turned as by `RowLists::turn`, have the same
    /// features as the rows that the other side lists itself: for every threat
    /// (both threats of two pieces of the same type together), every pair of
    /// pawns, both sides first and all halves of both kings. Also counts the
    /// cases where the rows differ, see `RowLists::turn`.
    #[test]
    fn turned_rows_have_the_features_of_the_other_side() {
        let (threat_features, pair_features) = (threat_features_of_rows(), pair_features_of_rows());
        let feature = |row: usize| match row {
            r if r < THREAT_DIMENSIONS => threat_features[r] as usize,
            r => THREAT_DIMENSIONS + pair_features[r - THREAT_DIMENSIONS] as usize,
        };
        // Combinations of first side and halves of both kings
        let sides = || {
            [WHITE, BLACK].into_iter().flat_map(|first| {
                [(0, 0), (0, 7), (7, 0), (7, 7)]
                    .map(|(m1, m2)| (first, m1, m2, if m1 == m2 { 1 } else { 3 }))
            })
        };
        let (mut checked, mut other_rows) = ([0; 2], [0; 2]);

        for_each_threat_group(|group| {
            for (first, m1, m2, change) in sides() {
                let (mut turned, mut listed) = (Vec::new(), Vec::new());
                for &t in group {
                    let (row, number) = row_of_threat(first, m1, t);
                    if number & 2 == 0 {
                        turned.push(row ^ change);
                    }
                    let (row, number) = row_of_threat(first ^ 1, m2, t);
                    if number & 2 == 0 {
                        listed.push(row);
                    }
                }
                let features_of = |rows: &[usize]| {
                    let mut f: Vec<usize> = rows.iter().map(|&r| feature(r)).collect();
                    f.sort();
                    f
                };
                assert_eq!(
                    features_of(&turned),
                    features_of(&listed),
                    "{group:?} {first} {m1} {m2}"
                );
                turned.sort();
                listed.sort();
                checked[0] += 1;
                other_rows[0] += (turned != listed) as usize;
            }
        });

        for_each_pawn_pair(|a, ca, b, cb| {
            for (first, m1, m2, change) in sides() {
                let turned = row_of_pair(first, m1, a, ca, b, cb) ^ change;
                let listed = row_of_pair(first ^ 1, m2, a, ca, b, cb);
                assert_eq!(feature(turned), feature(listed), "{a} {ca} {b} {cb} {first} {m1} {m2}");
                checked[1] += 1;
                other_rows[1] += (turned != listed) as usize;
            }
        });

        // Two rooks or queens of one colour on one rank, with the kings on
        // different halves; pairs of pawns that are their own mirror images
        assert_eq!(checked, [8 * 90048, 8 * 2976], "{other_rows:?}");
        assert!(other_rows[0] > 0 && other_rows[1] == 192, "{other_rows:?}");
    }

    /// The rows of the threats and pawn pairs of a move for one side, changed
    /// by `RowLists::turn`, have the same features as those listed for the
    /// other side.
    #[test]
    fn turned_rows_are_those_of_the_other_side() {
        let file = std::fs::read(env!("NAYEEM_NET")).expect("network");
        let net = Network::parse_for(&file, Isa::Scalar).expect("valid network");
        let (threat_features, pair_features) = (threat_features_of_rows(), pair_features_of_rows());
        let base = net.threats.as_ptr().addr();
        // The features to subtract and to add, sorted
        let features_of = |lists: &mut RowLists| {
            let (rows, removed, count) = lists.rows();
            let mut sets = [Vec::new(), Vec::new()];
            for i in 0..count {
                // SAFETY: `rows` gives `count` entries.
                let row = (unsafe { *rows.add(i) }.addr() - base) / size_of::<Row>();
                let feature = match row {
                    r if r < THREAT_DIMENSIONS => threat_features[r] as usize,
                    r => THREAT_DIMENSIONS + pair_features[r - THREAT_DIMENSIONS] as usize,
                };
                sets[(i >= removed) as usize].push(feature);
            }
            sets.iter_mut().for_each(|s| s.sort());
            sets
        };
        let mut rng = 0x9E37_79B9_7F4A_7C15u64;
        let (mut room, mut compared, mut other_half) = (RowRoom::new(), 0, 0);
        for fen in [
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "r1bq1rk1/pp2bppp/2n1pn2/3p4/2PP4/2N1PN2/PP1B1PPP/R2QKB1R w KQ - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        ] {
            let mut pos = Position::from_fen(fen, false).unwrap();
            for _ in 0..150 {
                let list = MoveList::legal(&pos);
                if list.is_empty() {
                    break;
                }
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                let m = list.as_slice()[(rng >> 20) as usize % list.len()];
                let mut d = Dirties::default();
                pos.do_move_tracked(m, pos.gives_check(m), &mut d, |_, _, _| ());
                let ksq = [pos.king(WHITE), pos.king(BLACK)];
                let first = color_of(d.piece.pc);
                let second = first ^ 1;
                let threats = d.threats.as_slice();
                let (before, after) = (d.pawns_before, d.pawns_after);

                let mut lists = RowLists::new(&mut room);
                changed_threats(&net, second, ksq[second], threats, &mut lists, false);
                changed_pairs(&net, second, ksq[second], before, after, &mut lists, false);
                let direct = features_of(&mut lists);

                let mut lists = RowLists::new(&mut room);
                changed_threats(&net, first, ksq[first], threats, &mut lists, false);
                changed_pairs(&net, first, ksq[first], before, after, &mut lists, false);
                let mark = lists.mark();
                changed_pieces(&net, 0, first, ksq[first], &d.piece, &mut lists, false);
                lists.back_to(mark);
                // SAFETY: Only rows of threats and pawn pairs were listed before the mark.
                unsafe { lists.turn(same_half(ksq[WHITE], ksq[BLACK])) }
                assert_eq!(features_of(&mut lists), direct, "{} {}", pos.fen(), move_name(m));
                compared += 1;
                other_half += !same_half(ksq[WHITE], ksq[BLACK]) as usize;
            }
        }
        assert!(compared > 300 && other_half > 50, "{compared} {other_half}");
    }

    fn move_name(m: Move) -> String {
        crate::uci::move_name(m, false)
    }
}
