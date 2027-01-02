// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2027 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Basic types. Squares, pieces and colours are plain integers with the same
//! numbering as in the C++ engine, because they are used as table indices.

pub type Key = u64;
pub type Bitboard = u64;
pub type Value = i32;
pub type Depth = i32;
pub type Color = usize;
pub type Square = usize;
pub type Piece = usize;
pub type PieceType = usize;
pub type CastlingRights = usize;
pub type Bound = u8;

pub const MAX_MOVES: usize = 256;
pub const MAX_PLY: i32 = 246;
/// Length of the state history, a power of two that covers the search depth
/// and the moves that count for the 50 move rule.
pub const MAX_HIST: usize = 512;
const _: () = assert!(MAX_HIST > MAX_PLY as usize + 10 + 50 * 2);

pub const WHITE: Color = 0;
pub const BLACK: Color = 1;

pub const NO_CASTLING: CastlingRights = 0;
pub const WHITE_OO: CastlingRights = 1;
pub const WHITE_OOO: CastlingRights = 2;
pub const BLACK_OO: CastlingRights = 4;
pub const BLACK_OOO: CastlingRights = 8;
pub const KING_SIDE: CastlingRights = WHITE_OO | BLACK_OO;
pub const QUEEN_SIDE: CastlingRights = WHITE_OOO | BLACK_OOO;
pub const WHITE_CASTLING: CastlingRights = WHITE_OO | WHITE_OOO;
pub const BLACK_CASTLING: CastlingRights = BLACK_OO | BLACK_OOO;
pub const ANY_CASTLING: CastlingRights = 15;

/// The castling rights in `cr` that belong to `c`.
#[inline(always)]
pub const fn castling_of(c: Color, cr: CastlingRights) -> CastlingRights {
    cr & if c == WHITE { WHITE_CASTLING } else { BLACK_CASTLING }
}

pub const BOUND_NONE: Bound = 0;
pub const BOUND_UPPER: Bound = 1;
pub const BOUND_LOWER: Bound = 2;
pub const BOUND_EXACT: Bound = 3;

pub const VALUE_ZERO: Value = 0;
pub const VALUE_DRAW: Value = 0;
pub const VALUE_NONE: Value = 32002;
pub const VALUE_INFINITE: Value = 32001;
pub const VALUE_MATE: Value = 32000;
pub const VALUE_MATE_IN_MAX_PLY: Value = VALUE_MATE - MAX_PLY;
pub const VALUE_MATED_IN_MAX_PLY: Value = -VALUE_MATE_IN_MAX_PLY;
pub const VALUE_TB: Value = VALUE_MATE_IN_MAX_PLY - 1;
pub const VALUE_TB_WIN_IN_MAX_PLY: Value = VALUE_TB - MAX_PLY;
pub const VALUE_TB_LOSS_IN_MAX_PLY: Value = -VALUE_TB_WIN_IN_MAX_PLY;

#[inline(always)]
pub const fn is_valid(v: Value) -> bool {
    v != VALUE_NONE
}
#[inline(always)]
pub const fn is_win(v: Value) -> bool {
    debug_assert!(is_valid(v) && v != VALUE_INFINITE);
    v >= VALUE_TB_WIN_IN_MAX_PLY
}
#[inline(always)]
pub const fn is_loss(v: Value) -> bool {
    debug_assert!(is_valid(v) && v != VALUE_INFINITE);
    v != -VALUE_INFINITE && v <= VALUE_TB_LOSS_IN_MAX_PLY
}
#[inline(always)]
pub const fn is_decisive(v: Value) -> bool {
    is_win(v) || is_loss(v)
}
#[inline(always)]
pub const fn is_mate(v: Value) -> bool {
    debug_assert!(is_valid(v) && v != VALUE_INFINITE);
    v >= VALUE_MATE_IN_MAX_PLY
}
#[inline(always)]
pub const fn is_mated(v: Value) -> bool {
    debug_assert!(is_valid(v) && v != VALUE_INFINITE);
    v != -VALUE_INFINITE && v <= VALUE_MATED_IN_MAX_PLY
}
#[inline(always)]
pub const fn is_mate_or_mated(v: Value) -> bool {
    is_mate(v) || is_mated(v)
}
#[inline(always)]
pub const fn mate_in(ply: i32) -> Value {
    VALUE_MATE - ply
}
#[inline(always)]
pub const fn mated_in(ply: i32) -> Value {
    -VALUE_MATE + ply
}

pub const PAWN_VALUE: Value = 208;
pub const KNIGHT_VALUE: Value = 781;
pub const BISHOP_VALUE: Value = 825;
pub const ROOK_VALUE: Value = 1276;
pub const QUEEN_VALUE: Value = 2538;

pub const NO_PIECE_TYPE: PieceType = 0;
pub const PAWN: PieceType = 1;
pub const KNIGHT: PieceType = 2;
pub const BISHOP: PieceType = 3;
pub const ROOK: PieceType = 4;
pub const QUEEN: PieceType = 5;
pub const KING: PieceType = 6;
pub const ALL_PIECES: PieceType = 0;

pub const NO_PIECE: Piece = 0;
pub const W_PAWN: Piece = 1;
pub const W_KNIGHT: Piece = 2;
pub const W_BISHOP: Piece = 3;
pub const W_ROOK: Piece = 4;
pub const W_QUEEN: Piece = 5;
pub const W_KING: Piece = 6;
pub const B_PAWN: Piece = 9;
pub const B_KNIGHT: Piece = 10;
pub const B_BISHOP: Piece = 11;
pub const B_ROOK: Piece = 12;
pub const B_QUEEN: Piece = 13;
pub const B_KING: Piece = 14;

pub const PIECES: [Piece; 12] = [
    W_PAWN, W_KNIGHT, W_BISHOP, W_ROOK, W_QUEEN, W_KING, B_PAWN, B_KNIGHT, B_BISHOP, B_ROOK,
    B_QUEEN, B_KING,
];

const PIECE_VALUES: [Value; 16] = [
    0,
    PAWN_VALUE,
    KNIGHT_VALUE,
    BISHOP_VALUE,
    ROOK_VALUE,
    QUEEN_VALUE,
    0,
    0,
    0,
    PAWN_VALUE,
    KNIGHT_VALUE,
    BISHOP_VALUE,
    ROOK_VALUE,
    QUEEN_VALUE,
    0,
    0,
];

/// Value of a piece or piece type.
#[inline(always)]
pub const fn piece_value(pc: Piece) -> Value {
    PIECE_VALUES[pc & 15]
}

pub const DEPTH_QS: Depth = 0;
pub const DEPTH_UNSEARCHED: Depth = -2;
pub const DEPTH_NONE: Depth = -3;

pub const SQ_A1: Square = 0;
pub const SQ_C1: Square = 2;
pub const SQ_D1: Square = 3;
pub const SQ_F1: Square = 5;
pub const SQ_G1: Square = 6;
pub const SQ_H1: Square = 7;
pub const SQ_A5: Square = 32;
pub const SQ_A8: Square = 56;
pub const SQ_NONE: Square = 64;

pub const FILE_A: usize = 0;
pub const FILE_H: usize = 7;
pub const RANK_1: usize = 0;
pub const RANK_2: usize = 1;
pub const RANK_6: usize = 5;
pub const RANK_8: usize = 7;

pub type Direction = i32;
pub const NORTH: Direction = 8;
pub const EAST: Direction = 1;
pub const SOUTH: Direction = -8;
pub const WEST: Direction = -1;
pub const NORTH_EAST: Direction = 9;
pub const SOUTH_EAST: Direction = -7;
pub const SOUTH_WEST: Direction = -9;
pub const NORTH_WEST: Direction = 7;

/// `s` moved by `d`. The caller guarantees that the result is on the board.
#[inline(always)]
pub const fn step(s: Square, d: Direction) -> Square {
    s.wrapping_add(d as isize as usize)
}
#[inline(always)]
pub const fn make_square(file: usize, rank: usize) -> Square {
    (rank << 3) + file
}
#[inline(always)]
pub const fn file_of(s: Square) -> usize {
    s & 7
}
#[inline(always)]
pub const fn rank_of(s: Square) -> usize {
    s >> 3
}
#[inline(always)]
pub const fn is_ok(s: Square) -> bool {
    s < 64
}
#[inline(always)]
pub const fn relative_square(c: Color, s: Square) -> Square {
    s ^ (c * 56)
}
#[inline(always)]
pub const fn relative_rank(c: Color, s: Square) -> usize {
    rank_of(s) ^ (c * 7)
}
#[inline(always)]
pub const fn pawn_push(c: Color) -> Direction {
    if c == WHITE { NORTH } else { SOUTH }
}
#[inline(always)]
pub const fn make_piece(c: Color, pt: PieceType) -> Piece {
    (c << 3) + pt
}
#[inline(always)]
pub const fn type_of(pc: Piece) -> PieceType {
    pc & 7
}
#[inline(always)]
pub const fn color_of(pc: Piece) -> Color {
    debug_assert!(pc != NO_PIECE);
    pc >> 3
}
#[inline(always)]
pub const fn make_key(seed: u64) -> Key {
    seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407)
}

pub type MoveType = u16;
pub const NORMAL: MoveType = 0;
pub const PROMOTION: MoveType = 1 << 14;
pub const EN_PASSANT: MoveType = 2 << 14;
pub const CASTLING: MoveType = 3 << 14;

/// A move in 16 bits: destination (0-5), origin (6-11), promotion piece minus
/// knight (12-13) and type (14-15). Castling is "king captures own rook".
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Hash)]
#[repr(transparent)]
pub struct Move(pub u16);

impl Move {
    pub const NONE: Move = Move(0);
    pub const NULL: Move = Move(65);

    #[inline(always)]
    pub const fn new(from: Square, to: Square) -> Move {
        Move(((from << 6) + to) as u16)
    }
    #[inline(always)]
    pub const fn special(kind: MoveType, from: Square, to: Square) -> Move {
        Move(kind + ((from << 6) + to) as u16)
    }
    #[inline(always)]
    pub const fn promotion(from: Square, to: Square, pt: PieceType) -> Move {
        Move(PROMOTION + ((pt - KNIGHT) << 12) as u16 + ((from << 6) + to) as u16)
    }
    #[inline(always)]
    pub const fn from_sq(self) -> Square {
        debug_assert!(self.is_ok());
        ((self.0 >> 6) & 63) as Square
    }
    #[inline(always)]
    pub const fn to_sq(self) -> Square {
        debug_assert!(self.is_ok());
        (self.0 & 63) as Square
    }
    #[inline(always)]
    pub const fn kind(self) -> MoveType {
        self.0 & (3 << 14)
    }
    #[inline(always)]
    pub const fn promotion_type(self) -> PieceType {
        ((self.0 >> 12) & 3) as usize + KNIGHT
    }
    /// False for the two special values "none" and "null".
    #[inline(always)]
    pub const fn is_ok(self) -> bool {
        self.0 != Move::NONE.0 && self.0 != Move::NULL.0
    }
    #[inline(always)]
    pub const fn is_some(self) -> bool {
        self.0 != 0
    }
    #[inline(always)]
    pub const fn is_none(self) -> bool {
        self.0 == 0
    }
}

/// The change of up to three pieces by a move, for the piece-square features.
#[derive(Clone, Copy, Default)]
pub struct DirtyPiece {
    pub pc: Piece,
    pub from: Square,
    /// `SQ_NONE` for promotions.
    pub to: Square,
    pub remove_sq: Square,
    pub add_sq: Square,
    pub remove_pc: Piece,
    pub add_pc: Piece,
}

/// One threat that a move adds or removes, packed into 32 bits. From the
/// lowest bit: 6 for the threatened square, 6 for the square of the piece, 4
/// for the piece and 4 for the threatened piece, and in bit 31 whether it is
/// added. Squares and pieces are read together as positions in two tables, see
/// `features::row_number`.
#[derive(Clone, Copy, Default)]
#[repr(transparent)]
pub struct DirtyThreat(pub u32);

impl DirtyThreat {
    #[inline(always)]
    pub fn new(pc: Piece, target: Piece, pc_sq: Square, target_sq: Square, add: bool) -> Self {
        DirtyThreat(
            (add as u32) << 31
                | (target as u32) << 16
                | (pc as u32) << 12
                | (pc_sq as u32) << 6
                | target_sq as u32,
        )
    }
    #[inline(always)]
    pub fn pc(self) -> Piece {
        (self.0 >> 12 & 15) as Piece
    }
    #[inline(always)]
    pub fn threatened_pc(self) -> Piece {
        (self.0 >> 16 & 15) as Piece
    }
    #[inline(always)]
    pub fn threatened_sq(self) -> Square {
        (self.0 & 63) as Square
    }
    #[inline(always)]
    pub fn pc_sq(self) -> Square {
        (self.0 >> 6 & 63) as Square
    }
    #[inline(always)]
    pub fn add(self) -> bool {
        self.0 >> 31 != 0
    }
}

/// A list with a fixed capacity that never allocates.
#[derive(Clone, Copy)]
pub struct ArrayVec<T: Copy + Default, const N: usize> {
    len: usize,
    data: [T; N],
}

impl<T: Copy + Default, const N: usize> ArrayVec<T, N> {
    #[inline(always)]
    pub fn new() -> Self {
        ArrayVec { len: 0, data: [T::default(); N] }
    }
    #[inline(always)]
    pub fn push(&mut self, v: T) {
        self.data[self.len] = v;
        self.len += 1;
    }
    #[inline(always)]
    pub fn clear(&mut self) {
        self.len = 0;
    }
    #[inline(always)]
    pub fn len(&self) -> usize {
        self.len
    }
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    #[inline(always)]
    pub fn as_slice(&self) -> &[T] {
        &self.data[..self.len]
    }
}

impl<T: Copy + Default, const N: usize> Default for ArrayVec<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

/// Upper limit for the threats that one move changes.
pub const MAX_DIRTY_THREATS: usize = 96;

/// Everything a move changes that the evaluation has to know.
#[derive(Clone, Copy, Default)]
pub struct Dirties {
    /// Of the position after the move
    pub key: Key,
    pub piece: DirtyPiece,
    pub threats: ArrayVec<DirtyThreat, MAX_DIRTY_THREATS>,
    pub pawns_before: [Bitboard; 2],
    pub pawns_after: [Bitboard; 2],
}
