// Nayeem Chess Engine, Rattle dialect prototype. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Basic types. Squares, pieces and colours are plain integers with the same
//! numbering as in the C++ engine, because they are used as table indices.

pub type Key = u64;
pub type Bitboard = u64;
pub type Color = usize;
pub type Square = usize;
pub type Piece = usize;
pub type PieceType = usize;
pub type CastlingRights = usize;
pub type Direction = i32;

pub const MAX_MOVES: usize = 256;
/// Length of the state history, a power of two. Older states are overwritten,
/// so a game may be longer, but a line that is taken back may not.
pub const MAX_HIST: usize = 512;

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
pub const fn castling_of(c: Color, cr: CastlingRights) -> CastlingRights {
    if c == WHITE { cr & WHITE_CASTLING } else { cr & BLACK_CASTLING }
}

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

pub const SQ_A1: Square = 0;
pub const SQ_C1: Square = 2;
pub const SQ_D1: Square = 3;
pub const SQ_E1: Square = 4;
pub const SQ_F1: Square = 5;
pub const SQ_G1: Square = 6;
pub const SQ_H1: Square = 7;
pub const SQ_A8: Square = 56;
pub const SQ_NONE: Square = 64;

pub const FILE_A: usize = 0;
pub const FILE_H: usize = 7;
pub const RANK_1: usize = 0;
pub const RANK_2: usize = 1;
pub const RANK_6: usize = 5;
pub const RANK_8: usize = 7;

pub const NORTH: Direction = 8;
pub const EAST: Direction = 1;
pub const SOUTH: Direction = -8;
pub const WEST: Direction = -1;
pub const NORTH_EAST: Direction = 9;
pub const SOUTH_EAST: Direction = -7;
pub const SOUTH_WEST: Direction = -9;
pub const NORTH_WEST: Direction = 7;

/// `s` moved by `d`. The caller guarantees that the result is on the board. A
/// negative result would become a huge `usize`, and the next index aborts.
pub const fn step(s: Square, d: Direction) -> Square {
    s.wrapping_add(d as isize as usize)
}
pub const fn make_square(file: usize, rank: usize) -> Square {
    (rank << 3) + file
}
pub const fn file_of(s: Square) -> usize {
    s & 7
}
pub const fn rank_of(s: Square) -> usize {
    s >> 3
}
pub const fn is_ok(s: Square) -> bool {
    s < 64
}
pub const fn relative_square(c: Color, s: Square) -> Square {
    s ^ (c * 56)
}
pub const fn relative_rank(c: Color, s: Square) -> usize {
    rank_of(s) ^ (c * 7)
}
pub const fn pawn_push(c: Color) -> Direction {
    if c == WHITE { NORTH } else { SOUTH }
}
pub const fn make_piece(c: Color, pt: PieceType) -> Piece {
    (c << 3) + pt
}
pub const fn type_of(pc: Piece) -> PieceType {
    pc & 7
}
pub const fn color_of(pc: Piece) -> Color {
    pc >> 3
}
/// A pseudo-random key from a number, as in the C++ engine. Wraps on purpose.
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
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Move(pub u16);

impl Move {
    pub const NONE: Move = Move(0);

    pub const fn new(from: Square, to: Square) -> Move {
        Move(((from << 6) + to) as u16)
    }
    pub const fn special(kind: MoveType, from: Square, to: Square) -> Move {
        Move(kind + ((from << 6) + to) as u16)
    }
    pub const fn promotion(from: Square, to: Square, pt: PieceType) -> Move {
        Move(PROMOTION + ((pt - KNIGHT) << 12) as u16 + ((from << 6) + to) as u16)
    }
    pub const fn from_sq(self) -> Square {
        ((self.0 >> 6) & 63) as Square
    }
    pub const fn to_sq(self) -> Square {
        (self.0 & 63) as Square
    }
    pub const fn kind(self) -> MoveType {
        self.0 & (3 << 14)
    }
    pub const fn promotion_type(self) -> PieceType {
        ((self.0 >> 12) & 3) as usize + KNIGHT
    }
    pub const fn is_none(self) -> bool {
        self.0 == 0
    }
}
