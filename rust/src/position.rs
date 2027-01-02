// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2027 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! The board with everything that is updated move by move.

use core::cell::Cell;
use core::fmt;

use crate::attacks::*;
use crate::bitboard::*;
use crate::movegen::MoveList;
use crate::types::*;
use crate::zobrist;

const PIECE_TO_CHAR: &[u8; 16] = b" PNBRQK  pnbrqk ";
/// Without the last entry, which the FEN parser must not accept.
const FEN_PIECES: &[u8] = b" PNBRQK  pnbrqk";

/// The keys of a new position by which the shared histories are found, as
/// `pawn_key`, `minor_piece_key` and `non_pawn_key` return them.
#[derive(Clone, Copy)]
pub struct HistoryKeys {
    pub pawn: Key,
    pub minor_piece: Key,
    pub non_pawn: [Key; 2],
}

/// The part of the state that is copied to the next position first.
#[derive(Clone, Copy, Default)]
struct Carried {
    material_key: Key,
    pawn_key: Key,
    minor_piece_key: Key,
    non_pawn_key: [Key; 2],
    non_pawn_material: [Value; 2],
    castling_rights: CastlingRights,
    rule50: i32,
    /// Number of moves in which the position can have occurred before.
    rep_window: i32,
    ep_square: Square,
}

/// What cannot be restored from the board when a move is taken back.
#[derive(Clone, Default)]
struct StateInfo {
    c: Carried,
    key: Key,
    checkers: Bitboard,
    /// Blockers, pinners and check squares are computed by `ensure_check_info`, at the first
    /// call of `generate` or `legal`, or of the plain `do_move`. Entry `KNIGHT` of the check
    /// squares is never empty then.
    blockers: [Cell<Bitboard>; 2],
    pinners: [Cell<Bitboard>; 2],
    check_squares: [Cell<Bitboard>; 8],
    /// Computed at the first use. Entry 0, the union, is never empty then.
    threats: Cell<[Bitboard; 8]>,
    captured: Piece,
    /// Distance to the previous occurrence, negative if that was a repetition.
    repetition: i32,
    /// The move that led here, not set by a null move.
    mv: Move,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionError(pub String);

impl fmt::Display for PositionError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn err<T>(msg: impl Into<String>) -> Result<T, PositionError> {
    Err(PositionError(msg.into()))
}

/// Aligned to two cache lines, so that no other data of the heap shares a line
/// with it. `game_ply` changes with every move, and the compiler had put it at
/// the end, next to whatever the heap put after the `Position`.
#[derive(Clone)]
#[repr(align(128))]
pub struct Position {
    board: [u8; 64],
    by_type: [Bitboard; 8],
    by_color: [Bitboard; 2],
    piece_count: [i32; 16],
    castling_rights_mask: [u8; 64],
    castling_rook_square: [u8; 16],
    castling_path: [Bitboard; 16],
    game_ply: i32,
    side_to_move: Color,
    chess960: bool,
    idx: usize,
    states: [StateInfo; MAX_HIST],
}

// Repetition detection with a hash table of all reversible moves

const REPETITION_TABLE_SIZE: usize = 8192;
const REPETITION_TABLE_MASK: usize = REPETITION_TABLE_SIZE - 1;

struct RepetitionTable {
    keys: [Key; REPETITION_TABLE_SIZE],
    moves: [Move; REPETITION_TABLE_SIZE],
    distances: [u8; REPETITION_TABLE_SIZE],
    count: usize,
}

const fn generate_repetition_table() -> RepetitionTable {
    let zobrist = zobrist::generate_keys();
    let mut t = RepetitionTable {
        keys: [0; REPETITION_TABLE_SIZE],
        moves: [Move::NONE; REPETITION_TABLE_SIZE],
        distances: [0; REPETITION_TABLE_SIZE],
        count: 0,
    };
    let mut p = 0;
    while p < 12 {
        let pc = PIECES[p];
        p += 1;
        if type_of(pc) == PAWN {
            continue;
        }
        let mut s1 = 0;
        while s1 < 64 {
            let attacks = pseudo_attacks_const(type_of(pc), s1);
            let mut s2 = s1 + 1;
            while s2 < 64 {
                if attacks & bb(s2) != 0 {
                    let mut m = Move::new(s1, s2);
                    let mut key = zobrist.psq[pc][s1] ^ zobrist.psq[pc][s2] ^ zobrist::SIDE;
                    let mut i = key as usize & REPETITION_TABLE_MASK;
                    let mut distance = 1;
                    loop {
                        assert!(distance <= 255);
                        if t.distances[i] == 0 {
                            t.keys[i] = key;
                            t.moves[i] = m;
                            t.distances[i] = distance as u8;
                            break;
                        }
                        if (t.distances[i] as usize) < distance {
                            (t.keys[i], key) = (key, t.keys[i]);
                            (t.moves[i], m) = (m, t.moves[i]);
                            let displaced = t.distances[i] as usize;
                            t.distances[i] = distance as u8;
                            distance = displaced;
                        }
                        distance += 1;
                        i = (i + 1) & REPETITION_TABLE_MASK;
                    }
                    t.count += 1;
                }
                s2 += 1;
            }
            s1 += 1;
        }
    }
    t
}

static REPETITION_TABLE: RepetitionTable = generate_repetition_table();
const _: () = assert!(REPETITION_TABLE.count == 3668);

#[inline(always)]
fn can_slider_threat(pc: Piece, slider: Piece) -> bool {
    type_of(pc) != QUEEN || type_of(slider) == QUEEN
}

/// Reads a FEN the way the C++ engine does with a stream, so that both accept
/// and reject the same input.
struct Reader<'a> {
    s: &'a [u8],
    fail: bool,
}

fn is_space(c: u8) -> bool {
    matches!(c, b' ' | 9..=13)
}

impl Reader<'_> {
    fn next(&mut self) -> Option<u8> {
        match self.s.split_first() {
            Some((&c, rest)) if !self.fail => {
                self.s = rest;
                Some(c)
            }
            _ => {
                self.fail = true;
                None
            }
        }
    }
    fn skip_space(&mut self) {
        while let Some((&c, rest)) = self.s.split_first() {
            if !is_space(c) {
                break;
            }
            self.s = rest;
        }
    }
    /// A number, or 0 if there is none.
    fn int(&mut self) -> i64 {
        if self.fail {
            return 0;
        }
        self.skip_space();
        let sign = matches!(self.s.first(), Some(b'+' | b'-')) as usize;
        let digits = self.s[sign..].iter().take_while(|c| c.is_ascii_digit()).count();
        let (number, rest) = self.s.split_at(sign + digits);
        let negative = number.first() == Some(&b'-');
        self.s = rest;
        self.fail = digits == 0;
        let v = number[sign..]
            .iter()
            .fold(0i64, |v, c| (v * 10 + (c - b'0') as i64).min(i32::MAX as i64 + 1));
        if negative { -v } else { v }
    }
}

impl Position {
    pub fn new() -> Position {
        Position {
            board: [0; 64],
            by_type: [0; 8],
            by_color: [0; 2],
            piece_count: [0; 16],
            castling_rights_mask: [0; 64],
            castling_rook_square: [0; 16],
            castling_path: [0; 16],
            game_ply: 0,
            side_to_move: WHITE,
            chess960: false,
            idx: 0,
            states: [const {
                StateInfo {
                    c: Carried {
                        material_key: 0,
                        pawn_key: 0,
                        minor_piece_key: 0,
                        non_pawn_key: [0; 2],
                        non_pawn_material: [0; 2],
                        castling_rights: 0,
                        rule50: 0,
                        rep_window: 0,
                        ep_square: 0,
                    },
                    key: 0,
                    checkers: 0,
                    blockers: [const { Cell::new(0) }; 2],
                    pinners: [const { Cell::new(0) }; 2],
                    check_squares: [const { Cell::new(0) }; 8],
                    threats: Cell::new([0; 8]),
                    captured: 0,
                    repetition: 0,
                    mv: Move::NONE,
                }
            }; MAX_HIST],
        }
    }

    /// A position on the heap, set to a FEN.
    pub fn from_fen(fen: &str, chess960: bool) -> Result<Box<Position>, PositionError> {
        let mut pos = Box::new(Position::new());
        pos.set(fen, chess960)?;
        Ok(pos)
    }

    #[inline(always)]
    fn st(&self) -> &StateInfo {
        &self.states[self.idx & (MAX_HIST - 1)]
    }
    #[inline(always)]
    fn st_mut(&mut self) -> &mut StateInfo {
        &mut self.states[self.idx & (MAX_HIST - 1)]
    }
    /// The state `i` moves ago.
    #[inline(always)]
    fn st_before(&self, i: i32) -> &StateInfo {
        &self.states[self.idx.wrapping_sub(i as usize) & (MAX_HIST - 1)]
    }

    // Accessors

    #[inline(always)]
    pub fn pieces(&self) -> Bitboard {
        self.by_type[ALL_PIECES]
    }
    /// All pieces of a type.
    #[inline(always)]
    pub fn typ(&self, pt: PieceType) -> Bitboard {
        self.by_type[pt & 7]
    }
    /// All pieces of two types.
    #[inline(always)]
    pub fn typ2(&self, a: PieceType, b: PieceType) -> Bitboard {
        self.by_type[a & 7] | self.by_type[b & 7]
    }
    #[inline(always)]
    pub fn color(&self, c: Color) -> Bitboard {
        self.by_color[c & 1]
    }
    /// The pieces of a type and colour.
    #[inline(always)]
    pub fn of(&self, c: Color, pt: PieceType) -> Bitboard {
        self.color(c) & self.typ(pt)
    }
    #[inline(always)]
    pub fn piece_on(&self, s: Square) -> Piece {
        debug_assert!(is_ok(s));
        self.board[s & 63] as Piece
    }
    #[inline(always)]
    pub fn board(&self) -> &[u8; 64] {
        &self.board
    }
    #[inline(always)]
    pub fn empty(&self, s: Square) -> bool {
        self.piece_on(s) == NO_PIECE
    }
    #[inline(always)]
    pub fn moved_piece(&self, m: Move) -> Piece {
        self.piece_on(m.from_sq())
    }
    #[inline(always)]
    pub fn ep_square(&self) -> Square {
        self.st().c.ep_square
    }
    /// Number of pieces of a type and colour, or of all with `ALL_PIECES`.
    #[inline(always)]
    pub fn count(&self, c: Color, pt: PieceType) -> i32 {
        self.piece_count[make_piece(c, pt) & 15]
    }
    #[inline(always)]
    pub fn count_both(&self, pt: PieceType) -> i32 {
        self.count(WHITE, pt) + self.count(BLACK, pt)
    }
    #[inline(always)]
    pub fn king(&self, c: Color) -> Square {
        lsb(self.of(c, KING))
    }
    #[inline(always)]
    pub fn can_castle(&self, cr: CastlingRights) -> bool {
        self.st().c.castling_rights & cr != 0
    }
    #[inline(always)]
    pub fn castling_impeded(&self, cr: CastlingRights) -> bool {
        self.pieces() & self.castling_path[cr & 15] != 0
    }
    #[inline(always)]
    pub fn castling_rook_square(&self, cr: CastlingRights) -> Square {
        self.castling_rook_square[cr & 15] as Square
    }
    #[inline(always)]
    pub fn checkers(&self) -> Bitboard {
        self.st().checkers
    }
    /// Blockers, pinners and check squares are computed on demand like the threats, since most
    /// nodes return before they look at a move. `generate` and `legal` see to it, so they are
    /// there for every move that has been generated or tested. A knight on the king's square
    /// always attacks something: an empty set of squares means that they have not been computed
    /// yet.
    #[inline(always)]
    pub fn ensure_check_info(&self) {
        if !self.has_check_info() {
            self.compute_check_info();
        }
    }
    #[inline(always)]
    fn has_check_info(&self) -> bool {
        self.st().check_squares[KNIGHT].get() != 0
    }
    #[inline(always)]
    pub fn blockers_for_king(&self, c: Color) -> Bitboard {
        debug_assert!(self.has_check_info());
        self.st().blockers[c & 1].get()
    }
    #[inline(always)]
    pub fn pinners(&self, c: Color) -> Bitboard {
        debug_assert!(self.has_check_info());
        self.st().pinners[c & 1].get()
    }
    #[inline(always)]
    pub fn check_squares(&self, pt: PieceType) -> Bitboard {
        debug_assert!(self.has_check_info());
        self.st().check_squares[pt & 7].get()
    }
    #[inline(always)]
    pub fn captured_piece(&self) -> Piece {
        self.st().captured
    }
    #[inline(always)]
    pub fn side_to_move(&self) -> Color {
        self.side_to_move
    }
    #[inline(always)]
    pub fn game_ply(&self) -> i32 {
        self.game_ply
    }
    #[inline(always)]
    pub fn is_chess960(&self) -> bool {
        self.chess960
    }
    #[inline(always)]
    pub fn rule50_count(&self) -> i32 {
        self.st().c.rule50
    }
    #[inline(always)]
    pub fn rep_window(&self) -> i32 {
        self.st().c.rep_window
    }
    #[inline(always)]
    pub fn non_pawn_material(&self, c: Color) -> Value {
        self.st().c.non_pawn_material[c & 1]
    }
    #[inline(always)]
    pub fn non_pawn_material_both(&self) -> Value {
        self.non_pawn_material(WHITE) + self.non_pawn_material(BLACK)
    }

    // Keys

    #[inline(always)]
    fn adjust_key50<const AFTER_MOVE: bool>(&self, k: Key) -> Key {
        let limit = 14 - AFTER_MOVE as i32;
        let r = self.st().c.rule50;
        if r < limit { k } else { k ^ (make_key(((r - limit) / 8) as u64) << 1) }
    }
    #[inline(always)]
    pub fn key(&self) -> Key {
        self.adjust_key50::<false>(self.st().key)
    }
    #[inline(always)]
    pub fn material_key(&self) -> Key {
        self.st().c.material_key
    }
    #[inline(always)]
    pub fn pawn_key(&self) -> Key {
        self.st().c.pawn_key ^ self.side_to_move as Key
    }
    #[inline(always)]
    pub fn minor_piece_key(&self) -> Key {
        self.st().c.minor_piece_key ^ self.side_to_move as Key
    }
    #[inline(always)]
    pub fn non_pawn_key(&self, c: Color) -> Key {
        self.st().c.non_pawn_key[c & 1] ^ self.side_to_move as Key
    }
    /// The key after a move, correct for all but special moves.
    pub fn prefetch_key(&self, m: Move) -> Key {
        let (from, to) = (m.from_sq(), m.to_sq());
        let (pc, captured) = (self.piece_on(from), self.piece_on(to));
        let k = self.st().key
            ^ zobrist::SIDE
            ^ zobrist::psq(captured, to)
            ^ zobrist::psq(pc, to)
            ^ zobrist::psq(pc, from);
        if captured != NO_PIECE || type_of(pc) == PAWN { k } else { self.adjust_key50::<true>(k) }
    }

    /// The exact key of the position after a legal move, as `key` returns it there. Moves that
    /// also change castling rights, set an en passant square or are not normal ones are rare, so
    /// they are simply made and taken back. For the others `do_move` changes the key only by the
    /// side, the moved and the captured piece and the removed en passant square, as
    /// `prefetch_key` does without the last.
    pub fn key_after(&mut self, m: Move) -> Key {
        let (from, to) = (m.from_sq(), m.to_sq());
        let double_push = type_of(self.piece_on(from)) == PAWN && to ^ from == 16;
        let rights = self.castling_rights_mask[from & 63] | self.castling_rights_mask[to & 63];

        if m.kind() != NORMAL
            || double_push
            || self.st().c.castling_rights & rights as CastlingRights != 0
        {
            self.do_move(m);
            let k = self.key();
            self.undo_move(m);
            return k;
        }

        let ep = self.ep_square();
        let ep = if ep != SQ_NONE { zobrist::enpassant(file_of(ep)) } else { 0 };
        self.prefetch_key(m) ^ ep
    }

    fn compute_material_key(&self) -> Key {
        let mut k = 0;
        for pc in PIECES {
            for cnt in 0..self.piece_count[pc] {
                k ^= zobrist::material(pc, cnt);
            }
        }
        k
    }

    // Setting up a position

    /// Sets the position from a FEN. In castling rights both the usual letters
    /// and the files of the rooks are accepted.
    pub fn set(&mut self, fen: &str, chess960: bool) -> Result<(), PositionError> {
        self.board = [0; 64];
        self.by_type = [0; 8];
        self.by_color = [0; 2];
        self.piece_count = [0; 16];
        self.castling_rights_mask = [0; 64];
        self.castling_rook_square = [0; 16];
        self.castling_path = [0; 16];
        self.game_ply = 0;
        self.side_to_move = WHITE;
        self.idx = 0;
        self.states.fill(StateInfo::default());

        let mut r = Reader { s: fen.as_bytes(), fail: false };
        let end = "Invalid FEN. Unexpected end of stream.";

        // 1. Pieces
        let (mut num_pieces, mut file, mut rank) = (0, 0usize, 7i32);
        loop {
            let Some(c) = r.next() else { return err(end) };
            if is_space(c) {
                break;
            }
            if c.is_ascii_digit() {
                let diff = (c - b'0') as usize;
                if !(1..=8).contains(&diff) {
                    return err("Invalid FEN. Invalid number of squares to skip.");
                }
                file += diff;
                if file > 8 {
                    return err("Invalid FEN. Invalid file reached.");
                }
            } else if c == b'/' {
                if file != 8 {
                    return err("Invalid FEN. Trying to end rank when not at the end of it.");
                }
                rank -= 1;
                file = 0;
                if rank < 0 {
                    return err("Invalid FEN. Invalid rank reached.");
                }
            } else {
                if file >= 8 {
                    return err("Invalid FEN. Invalid file reached.");
                }
                let Some(pc) = FEN_PIECES.iter().position(|&p| p == c) else {
                    return err(format!("Invalid FEN. Invalid piece: {}", c as char));
                };
                num_pieces += 1;
                if num_pieces > 32 {
                    return err("Invalid FEN. More than 32 pieces on the board.");
                }
                self.put_piece(pc, make_square(file, rank as usize));
                file += 1;
            }
        }
        if rank != 0 || file != 8 {
            return err("Invalid FEN. Board state encoding ended but cursor not at end.");
        }
        if self.typ(PAWN) & (RANK_1_BB | RANK_8_BB) != 0 {
            return err("Unsupported position. Pawns on the first or eighth rank.");
        }
        if self.count(WHITE, KING) != 1 || self.count(BLACK, KING) != 1 {
            return err("Unsupported position. Incorrect number of kings.");
        }
        for (c, name) in [(WHITE, "WHITE"), (BLACK, "BLACK")] {
            if self.count(c, PAWN) > 8 {
                return err(format!("Unsupported position. {name} has more than 8 pawns."));
            }
            let additional = (self.count(c, KNIGHT) - 2).max(0)
                + (self.count(c, BISHOP) - 2).max(0)
                + (self.count(c, ROOK) - 2).max(0)
                + (self.count(c, QUEEN) - 1).max(0);
            if additional > 8 - self.count(c, PAWN) {
                return err(format!("Unsupported position. Too many pieces for {name}."));
            }
        }

        // 2. Side to move
        self.side_to_move = match r.next() {
            None => return err(end),
            Some(b'w') => WHITE,
            Some(b'b') => BLACK,
            Some(c) => {
                return err(format!("Invalid FEN. Invalid side to move: {}", c as char));
            }
        };
        let us = self.side_to_move;
        let them = us ^ 1;
        if !r.next().is_some_and(is_space) {
            return err("Invalid FEN. Expected whitespace after side to move.");
        }

        // 3. Castling rights. Impossible rights are ignored.
        let mut rights = 0;
        while let Some(c) = r.next() {
            if is_space(c) {
                break;
            }
            if rights == 0 && c == b'-' {
                r.skip_space();
                break;
            }
            rights += 1;
            if rights > 4 {
                return err("Invalid FEN. Maximum of 4 castling rights can be specified.");
            }
            let upper = c.to_ascii_uppercase();
            if !matches!(upper, b'K' | b'Q' | b'A'..=b'H') {
                return err(format!("Invalid FEN. Expected castling rights. Got: {}", c as char));
            }
            let side = if c.is_ascii_lowercase() { BLACK } else { WHITE };
            let ksq = self.king(side);
            if relative_rank(side, ksq) != RANK_1 || matches!(file_of(ksq), FILE_A | FILE_H) {
                continue;
            }
            let rooks = self.of(side, ROOK)
                & match upper {
                    b'K' => between_bb(ksq, relative_square(side, SQ_H1)),
                    b'Q' => between_bb(ksq, relative_square(side, SQ_A1)),
                    _ => bb(relative_square(side, (upper - b'A') as Square)),
                };
            if rooks != 0 {
                self.set_castling_right(side, if upper == b'K' { msb(rooks) } else { lsb(rooks) });
            }
        }

        // 4. En passant square, kept only if a legal capture exists
        self.st_mut().c.ep_square = SQ_NONE;
        let col = r.next().unwrap_or(b'-');
        if col != b'-' {
            let Some(row) = r.next() else { return err(end) };
            if !(b'a'..=b'h').contains(&col) || row != if us == WHITE { b'6' } else { b'3' } {
                return err("Invalid FEN. Invalid en-passant square.");
            }
            let ep = make_square((col - b'a') as usize, (row - b'1') as usize);
            let mut pawns = pawn_attacks(them, ep) & self.of(us, PAWN);
            let target = self.of(them, PAWN) & bb(step(ep, pawn_push(them)));
            let occ = self.pieces() ^ target ^ bb(ep);
            let possible = pawns != 0
                && target != 0
                && self.pieces() & (bb(ep) | bb(step(ep, pawn_push(us)))) == 0;
            while possible && pawns != 0 {
                let from = bb(pop_lsb(&mut pawns));
                let attackers = self.attackers_to(self.king(us), occ ^ from);
                if attackers & self.color(them) & !target == 0 {
                    self.st_mut().c.ep_square = ep;
                    break;
                }
            }
        }

        // 5. and 6. Halfmove clock and number of the move
        let rule50 = r.int();
        let ply = r.int();
        if !(0..=32767).contains(&rule50) {
            return err("Unsupported position. Rule50 counter out of range.");
        }
        if !(0..=100000).contains(&ply) {
            return err("Unsupported position. Game ply out of range.");
        }
        self.st_mut().c.rule50 = rule50 as i32;
        self.game_ply = (2 * (ply as i32 - 1)).max(0) + (us == BLACK) as i32;
        self.chess960 = chess960;
        self.set_state();

        if self.attackers_to(self.king(them), self.pieces()) & self.color(us) != 0 {
            return err("Unsupported position. King can be captured.");
        }
        self.debug_check();
        Ok(())
    }

    /// Sets an endgame such as "KBPKN", with `c` as the weaker side in the code.
    pub fn set_endgame(&mut self, code: &str, c: Color) -> Result<(), PositionError> {
        let second = 1 + code[1..].find('K').expect("two kings");
        let strong_end = code.find('v').unwrap_or(code.len()).min(second);
        let mut sides = [code[second..].to_string(), code[..strong_end].to_string()];
        sides[c].make_ascii_lowercase();
        self.set(
            &format!(
                "8/{}{}/8/8/8/8/{}{}/8 w - - 0 10",
                sides[0],
                8 - sides[0].len(),
                sides[1],
                8 - sides[1].len()
            ),
            false,
        )
    }

    fn set_castling_right(&mut self, c: Color, rfrom: Square) {
        let kfrom = self.king(c);
        let king_side = kfrom < rfrom;
        let cr = castling_of(c, if king_side { KING_SIDE } else { QUEEN_SIDE });
        self.st_mut().c.castling_rights |= cr;
        self.castling_rights_mask[kfrom] |= cr as u8;
        self.castling_rights_mask[rfrom] |= cr as u8;
        self.castling_rook_square[cr] = rfrom as u8;
        let kto = relative_square(c, if king_side { SQ_G1 } else { SQ_C1 });
        let rto = relative_square(c, if king_side { SQ_F1 } else { SQ_D1 });
        self.castling_path[cr] =
            (between_bb(rfrom, rto) | between_bb(kfrom, kto)) & !(bb(kfrom) | bb(rfrom));
    }

    fn set_state(&mut self) {
        let us = self.side_to_move;
        let mut c = Carried {
            castling_rights: self.st().c.castling_rights,
            rule50: self.st().c.rule50,
            ep_square: self.st().c.ep_square,
            ..Default::default()
        };
        let mut key = us as Key;
        let mut b = self.pieces();
        while b != 0 {
            let s = pop_lsb(&mut b);
            let pc = self.piece_on(s);
            let k = zobrist::psq(pc, s);
            key ^= k;
            if type_of(pc) == PAWN {
                c.pawn_key ^= k;
            } else {
                c.non_pawn_key[color_of(pc)] ^= k;
                if type_of(pc) != KING {
                    c.non_pawn_material[color_of(pc)] += piece_value(pc);
                    if type_of(pc) <= BISHOP {
                        c.minor_piece_key ^= k;
                    }
                }
            }
        }
        if c.ep_square != SQ_NONE {
            key ^= zobrist::enpassant(file_of(c.ep_square));
        }
        key ^= zobrist::castling(c.castling_rights);
        c.material_key = self.compute_material_key();

        let checkers = self.attackers_to(self.king(us), self.pieces()) & self.color(us ^ 1);
        let st = self.st_mut();
        st.c = c;
        st.key = key;
        st.checkers = checkers;
        st.mv = Move::NONE;
        self.clear_extra_bitboards();
    }

    /// Marks the check info and the threats of a new state as not computed yet.
    #[inline(always)]
    fn clear_extra_bitboards(&mut self) {
        let st = self.st_mut();
        *st.check_squares[KNIGHT].get_mut() = 0;
        st.threats.get_mut()[ALL_PIECES] = 0;
    }

    /// Computes blockers, pinners and where the side to move can give check. Called on demand
    /// by `ensure_check_info`.
    #[inline(never)]
    fn compute_check_info(&self) {
        self.update_slider_blockers(WHITE);
        self.update_slider_blockers(BLACK);
        let them = self.side_to_move ^ 1;
        let ksq = self.king(them);
        let (bishop, rook) = both_attacks_bb(ksq, self.pieces());
        let squares = [
            0,
            pawn_attacks(them, ksq),
            pseudo_attacks(KNIGHT, ksq),
            bishop,
            rook,
            bishop | rook,
            0,
            0,
        ];
        for (cell, b) in self.st().check_squares.iter().zip(squares) {
            cell.set(b);
        }
    }

    fn update_slider_blockers(&self, c: Color) {
        let ksq = self.king(c);
        let mut snipers = ((pseudo_attacks(ROOK, ksq) & self.typ2(QUEEN, ROOK))
            | (pseudo_attacks(BISHOP, ksq) & self.typ2(QUEEN, BISHOP)))
            & self.color(c ^ 1);
        let occupancy = self.pieces() ^ snipers;
        let (mut blockers, mut pinners) = (0, 0);
        while snipers != 0 {
            let sniper = pop_lsb(&mut snipers);
            let b = between_bb(ksq, sniper) & occupancy;
            if b != 0 && !more_than_one(b) {
                blockers |= b;
                if b & self.color(c) != 0 {
                    pinners |= bb(sniper);
                }
            }
        }
        let st = self.st();
        st.blockers[c & 1].set(blockers);
        st.pinners[(c ^ 1) & 1].set(pinners);
    }

    // Attacks

    pub fn attackers_to(&self, s: Square, occupied: Bitboard) -> Bitboard {
        let (bishop, rook) = both_attacks_bb(s, occupied);
        (rook & self.typ2(ROOK, QUEEN))
            | (bishop & self.typ2(BISHOP, QUEEN))
            | (pawn_attacks(BLACK, s) & self.of(WHITE, PAWN))
            | (pawn_attacks(WHITE, s) & self.of(BLACK, PAWN))
            | (pseudo_attacks(KNIGHT, s) & self.typ(KNIGHT))
            | (pseudo_attacks(KING, s) & self.typ(KING))
    }

    fn attacks_by(&self, pt: PieceType, c: Color, occupied: Bitboard) -> Bitboard {
        let mut attackers = self.of(c, pt);
        let mut attacks = 0;
        while attackers != 0 {
            attacks |= attacks_bb(pt, pop_lsb(&mut attackers), occupied);
        }
        attacks
    }

    /// Squares attacked by the opponent's pieces of a type, or by all with
    /// `ALL_PIECES`. Our king does not stop sliding attacks.
    #[inline(always)]
    pub fn threats_by(&self, pt: PieceType) -> Bitboard {
        let t = self.st().threats.get();
        if t[ALL_PIECES] != 0 { t[pt & 7] } else { self.compute_threats()[pt & 7] }
    }

    #[inline(never)]
    fn compute_threats(&self) -> [Bitboard; 8] {
        let occ = self.pieces() ^ self.of(self.side_to_move, KING);
        let them = self.side_to_move ^ 1;
        let mut t = [
            0,
            pawn_attacks_bb(them, self.of(them, PAWN)),
            self.attacks_by(KNIGHT, them, occ),
            self.attacks_by(BISHOP, them, occ),
            self.attacks_by(ROOK, them, occ),
            self.attacks_by(QUEEN, them, occ),
            pseudo_attacks(KING, self.king(them)),
            0,
        ];
        t[ALL_PIECES] = t[1] | t[2] | t[3] | t[4] | t[5] | t[6];
        self.st().threats.set(t);
        t
    }

    // Properties of moves

    /// Whether any move, for example one from the hash table, is legal here.
    pub fn legal(&self, m: Move) -> bool {
        self.ensure_check_info();

        if m.kind() != NORMAL {
            return MoveList::legal(self).contains(m);
        }
        let us = self.side_to_move;
        let (from, to) = (m.from_sq(), m.to_sq());
        let pc = self.moved_piece(m);
        debug_assert!(m.promotion_type() == KNIGHT);

        if pc == NO_PIECE || color_of(pc) != us || self.color(us) & bb(to) != 0 {
            return false;
        }
        if type_of(pc) == PAWN {
            // Promotions are not normal moves
            if (RANK_8_BB | RANK_1_BB) & bb(to) != 0 {
                return false;
            }
            let up = pawn_push(us);
            let capture = pawn_attacks(us, from) & self.color(us ^ 1) & bb(to) != 0;
            let single = step(from, up) == to && self.empty(to);
            let double = step(from, 2 * up) == to
                && relative_rank(us, from) == RANK_2
                && self.empty(to)
                && self.empty(step(to, -up));
            if !(capture || single || double) {
                return false;
            }
        } else if attacks_bb(type_of(pc), from, self.pieces()) & bb(to) == 0 {
            return false;
        }

        if type_of(pc) == KING {
            return bb(to) & self.threats_by(ALL_PIECES) == 0;
        }
        let checkers = self.checkers();
        if checkers != 0
            && (more_than_one(checkers) || between_bb(self.king(us), lsb(checkers)) & bb(to) == 0)
        {
            return false;
        }
        self.blockers_for_king(us) & bb(from) == 0 || line_bb(from, to) & self.of(us, KING) != 0
    }

    #[inline(always)]
    pub fn capture(&self, m: Move) -> bool {
        match m.kind() {
            NORMAL | PROMOTION => !self.empty(m.to_sq()),
            kind => kind == EN_PASSANT,
        }
    }

    /// Whether the move is generated in the capture stage, which includes
    /// queen promotions.
    #[inline(always)]
    pub fn capture_stage(&self, m: Move) -> bool {
        match m.kind() {
            NORMAL => !self.empty(m.to_sq()),
            PROMOTION => !self.empty(m.to_sq()) || m.promotion_type() == QUEEN,
            kind => kind == EN_PASSANT,
        }
    }

    /// Inlined into the searches, as GCC does for Stockfish. LLVM kept the whole
    /// function apart, which saved five registers and cleared the upper halves of
    /// the vector registers on every call; the special moves are still apart.
    #[inline(always)]
    pub fn gives_check(&self, m: Move) -> bool {
        let them = self.side_to_move ^ 1;
        let (from, to) = (m.from_sq(), m.to_sq());

        if self.check_squares(type_of(self.piece_on(from))) & bb(to) != 0 {
            return true;
        }
        if self.blockers_for_king(them) & bb(from) != 0 {
            return line_bb(from, to) & self.of(them, KING) == 0 || m.kind() == CASTLING;
        }
        m.kind() != NORMAL && self.special_gives_check(m)
    }

    /// `gives_check` for promotions, en passant and castling without a direct or
    /// discovered check.
    #[inline(never)]
    fn special_gives_check(&self, m: Move) -> bool {
        debug_assert!(m.kind() != NORMAL);
        let us = self.side_to_move;
        let them = us ^ 1;
        let (from, to) = (m.from_sq(), m.to_sq());
        match m.kind() {
            PROMOTION => {
                attacks_bb(m.promotion_type(), to, self.pieces() ^ bb(from)) & self.of(them, KING)
                    != 0
            }
            EN_PASSANT => {
                let capsq = make_square(file_of(to), rank_of(from));
                let b = (self.pieces() ^ bb(from) ^ bb(capsq)) | bb(to);
                let (bishop, rook) = both_attacks_bb(self.king(them), b);
                (rook & self.color(us) & self.typ2(QUEEN, ROOK))
                    | (bishop & self.color(us) & self.typ2(QUEEN, BISHOP))
                    != 0
            }
            _ => {
                let rto = relative_square(us, if to > from { SQ_F1 } else { SQ_D1 });
                self.check_squares(ROOK) & bb(rto) != 0
            }
        }
    }

    // Moving pieces on the board

    #[inline(always)]
    fn put_piece(&mut self, pc: Piece, s: Square) {
        self.board[s & 63] = pc as u8;
        self.by_type[ALL_PIECES] |= bb(s);
        self.by_type[type_of(pc)] |= bb(s);
        self.by_color[color_of(pc) & 1] |= bb(s);
        self.piece_count[pc & 15] += 1;
        self.piece_count[pc & 8] += 1;
    }

    #[inline(always)]
    fn remove_piece(&mut self, s: Square) {
        let pc = self.piece_on(s);
        self.by_type[ALL_PIECES] ^= bb(s);
        self.by_type[type_of(pc)] ^= bb(s);
        self.by_color[color_of(pc) & 1] ^= bb(s);
        self.board[s & 63] = NO_PIECE as u8;
        self.piece_count[pc & 15] -= 1;
        self.piece_count[pc & 8] -= 1;
    }

    #[inline(always)]
    fn move_piece(&mut self, from: Square, to: Square) {
        let pc = self.piece_on(from);
        let from_to = bb(from) | bb(to);
        self.by_type[ALL_PIECES] ^= from_to;
        self.by_type[type_of(pc)] ^= from_to;
        self.by_color[color_of(pc) & 1] ^= from_to;
        self.board[from & 63] = NO_PIECE as u8;
        self.board[to & 63] = pc as u8;
    }

    /// Records the threats that a piece adds or removes by appearing on or
    /// leaving `s`. With `RAY` this includes threats of sliding pieces that
    /// pass through `s`, except along rays with all of `no_rays`.
    fn update_piece_threats<const PUT: bool, const RAY: bool>(
        &self,
        pc: Piece,
        s: Square,
        dts: &mut ArrayVec<DirtyThreat, MAX_DIRTY_THREATS>,
        no_rays: Bitboard,
    ) {
        let occupied = self.pieces();
        let (bishop, rook) = both_attacks_bb(s, occupied);
        let slider_attacks = bishop | rook;
        let occupied_no_k = occupied ^ self.typ(KING);
        let pt = type_of(pc);
        let sliders = (self.typ2(BISHOP, QUEEN) & bishop) | (self.typ2(ROOK, QUEEN) & rook);

        let process_sliders = |dts: &mut ArrayVec<DirtyThreat, MAX_DIRTY_THREATS>, direct: bool| {
            let mut b = sliders;
            while b != 0 {
                let slider_sq = pop_lsb(&mut b);
                let slider = self.piece_on(slider_sq);
                let ray = ray_pass_bb(slider_sq, s);
                let discovered = ray & slider_attacks & occupied_no_k;
                debug_assert!(!more_than_one(discovered));
                if discovered != 0 && (ray & no_rays) != no_rays {
                    let threatened_sq = lsb(discovered);
                    let threatened = self.piece_on(threatened_sq);
                    if can_slider_threat(threatened, slider) {
                        dts.push(DirtyThreat::new(
                            slider,
                            threatened,
                            slider_sq,
                            threatened_sq,
                            !PUT,
                        ));
                    }
                }
                if direct && can_slider_threat(pc, slider) {
                    dts.push(DirtyThreat::new(slider, pc, slider_sq, s, PUT));
                }
            }
        };

        if pt == KING {
            if RAY {
                process_sliders(dts, false);
            }
            return;
        }

        let targets = match pt {
            PAWN => self.typ2(KNIGHT, ROOK),
            BISHOP | ROOK => self.typ2(PAWN, KNIGHT) | self.typ2(BISHOP, ROOK),
            _ => occupied_no_k,
        };
        let mut threatened = targets
            & match pt {
                PAWN => pawn_attacks(color_of(pc), s),
                BISHOP => bishop,
                ROOK => rook,
                QUEEN => slider_attacks,
                _ => pseudo_attacks(pt, s),
            };
        let mut incoming = pseudo_attacks(KNIGHT, s) & self.typ(KNIGHT);
        if pt == KNIGHT || pt == ROOK {
            incoming |= (pawn_attacks(WHITE, s) & self.of(BLACK, PAWN))
                | (pawn_attacks(BLACK, s) & self.of(WHITE, PAWN));
        }

        while threatened != 0 {
            let to = pop_lsb(&mut threatened);
            dts.push(DirtyThreat::new(pc, self.piece_on(to), s, to, PUT));
        }
        if RAY {
            process_sliders(dts, true);
        } else {
            incoming |= if pt == QUEEN { sliders & self.typ(QUEEN) } else { sliders };
        }
        while incoming != 0 {
            let from = pop_lsb(&mut incoming);
            dts.push(DirtyThreat::new(self.piece_on(from), pc, from, s, PUT));
        }
    }

    #[inline(always)]
    fn put_tracked<const TRACK: bool>(&mut self, pc: Piece, s: Square, d: &mut Dirties) {
        self.put_piece(pc, s);
        if TRACK {
            self.update_piece_threats::<true, true>(pc, s, &mut d.threats, !0);
        }
    }

    #[inline(always)]
    fn remove_tracked<const TRACK: bool>(&mut self, s: Square, d: &mut Dirties) {
        if TRACK {
            self.update_piece_threats::<false, true>(self.piece_on(s), s, &mut d.threats, !0);
        }
        self.remove_piece(s);
    }

    #[inline(always)]
    fn move_tracked<const TRACK: bool>(&mut self, from: Square, to: Square, d: &mut Dirties) {
        let pc = self.piece_on(from);
        let both = bb(from) | bb(to);
        if TRACK {
            self.update_piece_threats::<false, true>(pc, from, &mut d.threats, both);
        }
        self.move_piece(from, to);
        if TRACK {
            self.update_piece_threats::<true, true>(pc, to, &mut d.threats, both);
        }
    }

    #[inline(always)]
    fn swap_tracked<const TRACK: bool>(&mut self, s: Square, pc: Piece, d: &mut Dirties) {
        let old = self.piece_on(s);
        self.remove_piece(s);
        if TRACK {
            self.update_piece_threats::<false, false>(old, s, &mut d.threats, !0);
        }
        self.put_piece(pc, s);
        if TRACK {
            self.update_piece_threats::<true, false>(pc, s, &mut d.threats, !0);
        }
    }

    // Making and undoing moves

    /// Makes a legal move. The search makes its moves with `do_move_tracked`; this one also
    /// sees to the check info that `gives_check` and an en passant square need, so that the
    /// move can come from anywhere.
    pub fn do_move(&mut self, m: Move) {
        self.ensure_check_info();
        let mut d = Dirties::default();
        self.do_move_impl::<false>(m, self.gives_check(m), &mut d, |_, _, _| ());
    }

    /// Makes a legal move and records in `d` what the evaluation needs.
    /// `on_keys` is called with the keys of the shared histories, the moved
    /// piece and its destination as soon as the keys are known, to load memory
    /// early.
    #[inline(always)]
    pub fn do_move_tracked(
        &mut self,
        m: Move,
        gives_check: bool,
        d: &mut Dirties,
        on_keys: impl FnOnce(HistoryKeys, Piece, Square),
    ) {
        self.do_move_impl::<true>(m, gives_check, d, on_keys);
    }

    fn do_move_impl<const TRACK: bool>(
        &mut self,
        m: Move,
        gives_check: bool,
        d: &mut Dirties,
        on_keys: impl FnOnce(HistoryKeys, Piece, Square),
    ) {
        debug_assert!(m.is_ok());
        let us = self.side_to_move;
        let them = us ^ 1;
        let (from, mut to) = (m.from_sq(), m.to_sq());
        let kind = m.kind();
        let pc = self.piece_on(from);
        let mut captured =
            if kind == EN_PASSANT { make_piece(them, PAWN) } else { self.piece_on(to) };
        debug_assert!(color_of(pc) == us);
        debug_assert!(
            captured == NO_PIECE || color_of(captured) == if kind == CASTLING { us } else { them }
        );
        debug_assert!(type_of(captured) != KING);

        let mut c = self.st().c;
        let mut k = self.st().key ^ zobrist::SIDE;
        c.rule50 += 1;
        c.rep_window = (c.rep_window + 1).min(MAX_HIST as i32 - 1);
        self.game_ply += 1;

        d.pawns_before = [self.of(WHITE, PAWN), self.of(BLACK, PAWN)];
        d.piece = DirtyPiece {
            pc,
            from,
            to,
            remove_sq: SQ_NONE,
            add_sq: SQ_NONE,
            remove_pc: NO_PIECE,
            add_pc: NO_PIECE,
        };

        if kind == CASTLING {
            let (kto, rfrom, rto) = castling_squares(us, from, to);
            to = kto;
            d.piece = DirtyPiece {
                pc,
                from,
                to,
                remove_sq: rfrom,
                add_sq: rto,
                remove_pc: captured,
                add_pc: captured,
            };
            // The squares can overlap in Chess960
            self.remove_tracked::<TRACK>(from, d);
            self.remove_tracked::<TRACK>(rfrom, d);
            self.put_tracked::<TRACK>(pc, to, d);
            self.put_tracked::<TRACK>(captured, rto, d);

            let rook = zobrist::psq(captured, rfrom) ^ zobrist::psq(captured, rto);
            k ^= rook;
            c.non_pawn_key[us & 1] ^= rook;
            captured = NO_PIECE;
        } else if captured != NO_PIECE {
            let mut capsq = to;
            if type_of(captured) == PAWN {
                if kind == EN_PASSANT {
                    capsq = step(to, -pawn_push(us));
                    debug_assert!(to == c.ep_square);
                    self.remove_tracked::<TRACK>(capsq, d);
                }
                c.pawn_key ^= zobrist::psq(captured, capsq);
            } else {
                c.non_pawn_material[them & 1] -= piece_value(captured);
                c.non_pawn_key[them & 1] ^= zobrist::psq(captured, capsq);
                if type_of(captured) <= BISHOP {
                    c.minor_piece_key ^= zobrist::psq(captured, capsq);
                }
            }
            d.piece.remove_pc = captured;
            d.piece.remove_sq = capsq;
            k ^= zobrist::psq(captured, capsq);
            c.material_key ^= zobrist::material(
                captured,
                self.piece_count[captured & 15] - (kind != EN_PASSANT) as i32,
            );
            c.rule50 = 0;
            c.rep_window = 0;
        }

        k ^= zobrist::psq(pc, from) ^ zobrist::psq(pc, to);

        if c.ep_square != SQ_NONE {
            k ^= zobrist::enpassant(file_of(c.ep_square));
            c.ep_square = SQ_NONE;
        }

        k ^= zobrist::castling(c.castling_rights);
        // For castling this is the final king square, whose mask is empty or ours
        c.castling_rights &= !((self.castling_rights_mask[from & 63]
            | self.castling_rights_mask[to & 63]) as CastlingRights);
        k ^= zobrist::castling(c.castling_rights);

        if type_of(pc) == PAWN {
            if to ^ from == 16 {
                // Set the en passant square only if a legal capture exists
                let ep = step(to, -pawn_push(us));
                let pawns = pawn_attacks(us, ep) & self.of(them, PAWN);
                if pawns != 0 {
                    let ksq = self.king(them);
                    // Of the state before the move, see `ensure_check_info`
                    let not_blockers = !self.blockers_for_king(them);
                    let no_discovery =
                        bb(from) & not_blockers != 0 || file_of(from) == file_of(ksq);
                    if no_discovery && pawns & (not_blockers | line_bb(ep, ksq)) != 0 {
                        c.ep_square = ep;
                        k ^= zobrist::enpassant(file_of(ep));
                    }
                }
            } else if kind == PROMOTION {
                let pt = m.promotion_type();
                let promotion = make_piece(us, pt);
                d.piece.add_pc = promotion;
                d.piece.add_sq = to;
                d.piece.to = SQ_NONE;
                k ^= zobrist::psq(promotion, to);
                c.material_key ^= zobrist::material(promotion, self.piece_count[promotion & 15])
                    ^ zobrist::material(pc, self.piece_count[pc & 15] - 1);
                c.non_pawn_key[us & 1] ^= zobrist::psq(promotion, to);
                if pt <= BISHOP {
                    c.minor_piece_key ^= zobrist::psq(promotion, to);
                }
                c.non_pawn_material[us & 1] += piece_value(promotion);
            }
            c.pawn_key ^= zobrist::psq(pc, from) ^ zobrist::psq(pc, to);
            c.rule50 = 0;
            c.rep_window = 0;
        } else {
            let moved = zobrist::psq(pc, from) ^ zobrist::psq(pc, to);
            c.non_pawn_key[us & 1] ^= moved;
            if type_of(pc) <= BISHOP {
                c.minor_piece_key ^= moved;
            }
        }

        // From the local keys, so that the loads need not wait for the new state
        let side = them as Key;
        let keys = HistoryKeys {
            pawn: c.pawn_key ^ side,
            minor_piece: c.minor_piece_key ^ side,
            non_pawn: [c.non_pawn_key[0] ^ side, c.non_pawn_key[1] ^ side],
        };
        on_keys(keys, pc, to);

        self.idx = (self.idx + 1) & (MAX_HIST - 1);
        let st = self.st_mut();
        st.c = c;
        st.key = k;
        d.key = k;
        self.side_to_move = them;

        if kind != CASTLING {
            let to_pc = if kind == PROMOTION { make_piece(us, m.promotion_type()) } else { pc };
            if captured != NO_PIECE && kind != EN_PASSANT {
                self.remove_tracked::<TRACK>(from, d);
                self.swap_tracked::<TRACK>(to, to_pc, d);
            } else if pc == to_pc {
                self.move_tracked::<TRACK>(from, to, d);
            } else {
                self.remove_tracked::<TRACK>(from, d);
                self.put_tracked::<TRACK>(to_pc, to, d);
            }
        }

        let checkers = if gives_check {
            self.attackers_to(self.king(them), self.pieces()) & self.color(us)
        } else {
            0
        };
        let st = self.st_mut();
        st.captured = captured;
        st.checkers = checkers;
        st.mv = m;
        self.clear_extra_bitboards();

        let mut repetition = 0;
        let mut i = 4;
        while i <= c.rep_window {
            let old = self.st_before(i);
            if old.key == k && self.same_placement(i, SQ_A1, SQ_A1) {
                repetition = if old.repetition != 0 { -i } else { i };
                break;
            }
            i += 2;
        }
        self.st_mut().repetition = repetition;
        d.pawns_after = [self.of(WHITE, PAWN), self.of(BLACK, PAWN)];
        self.debug_check();
    }

    /// Takes back the last move, which must be `m`.
    pub fn undo_move(&mut self, m: Move) {
        self.side_to_move ^= 1;
        let us = self.side_to_move;
        let (from, to) = (m.from_sq(), m.to_sq());

        if m.kind() == CASTLING {
            let (kto, rfrom, rto) = castling_squares(us, from, to);
            self.remove_piece(kto);
            self.remove_piece(rto);
            self.put_piece(make_piece(us, KING), from);
            self.put_piece(make_piece(us, ROOK), rfrom);
        } else {
            if m.kind() == PROMOTION {
                self.remove_piece(to);
                self.put_piece(make_piece(us, PAWN), to);
            }
            self.move_piece(to, from);
            let captured = self.st().captured;
            if captured != NO_PIECE {
                let capsq = if m.kind() == EN_PASSANT { step(to, -pawn_push(us)) } else { to };
                self.put_piece(captured, capsq);
            }
        }
        self.idx = self.idx.wrapping_sub(1) & (MAX_HIST - 1);
        self.game_ply -= 1;
        self.debug_check();
    }

    /// Passes the move to the other side.
    pub fn do_null_move(&mut self) {
        debug_assert!(self.checkers() == 0);
        let old = self.st();
        let (mut c, mut key) = (old.c, old.key);
        if c.ep_square != SQ_NONE {
            key ^= zobrist::enpassant(file_of(c.ep_square));
            c.ep_square = SQ_NONE;
        }
        c.rep_window = 0;
        self.idx = (self.idx + 1) & (MAX_HIST - 1);
        let st = self.st_mut();
        st.c = c;
        st.key = key ^ zobrist::SIDE;
        st.checkers = 0;
        st.captured = NO_PIECE;
        st.repetition = 0;
        self.side_to_move ^= 1;
        self.clear_extra_bitboards();
        self.debug_check();
    }

    pub fn undo_null_move(&mut self) {
        self.idx = self.idx.wrapping_sub(1) & (MAX_HIST - 1);
        self.side_to_move ^= 1;
    }

    /// Whether the exchange on the target square wins at least `threshold`.
    pub fn see_ge(&self, m: Move, threshold: Value) -> bool {
        if m.kind() != NORMAL {
            return VALUE_ZERO >= threshold;
        }
        let (from, to) = (m.from_sq(), m.to_sq());
        let mut swap = piece_value(self.piece_on(to)) - threshold;
        if swap < 0 {
            return false;
        }
        swap = piece_value(self.piece_on(from)) - swap;
        if swap <= 0 {
            return true;
        }

        let mut occupied = self.pieces() ^ bb(from) ^ bb(to);
        let mut stm = self.side_to_move;
        let mut attackers = self.attackers_to(to, occupied);
        let mut res = 1;
        loop {
            stm ^= 1;
            attackers &= occupied;
            let mut stm_attackers = attackers & self.color(stm);
            if stm_attackers == 0 {
                break;
            }
            // Pinned pieces do not take part as long as the pinner is there
            if self.pinners(stm ^ 1) & occupied != 0 {
                stm_attackers &= !self.blockers_for_king(stm);
                if stm_attackers == 0 {
                    break;
                }
            }
            res ^= 1;

            let mut b = 0;
            let mut pt = PAWN;
            while pt < KING {
                b = stm_attackers & self.typ(pt);
                if b != 0 {
                    break;
                }
                pt += 1;
            }
            if pt == KING {
                // The king cannot capture if the square is still defended
                let defended = attackers & !self.color(stm) != 0;
                return (res ^ defended as i32) != 0;
            }
            swap = piece_value(pt) - swap;
            if pt != QUEEN && swap < res {
                break;
            }
            occupied ^= b & b.wrapping_neg();
            match pt {
                PAWN | BISHOP => {
                    attackers |= attacks_bb(BISHOP, to, occupied) & self.typ2(BISHOP, QUEEN);
                }
                ROOK => attackers |= attacks_bb(ROOK, to, occupied) & self.typ2(ROOK, QUEEN),
                QUEEN => {
                    let (bishop, rook) = both_attacks_bb(to, occupied);
                    attackers |=
                        (bishop & self.typ2(BISHOP, QUEEN)) | (rook & self.typ2(ROOK, QUEEN));
                }
                _ => {}
            }
        }
        res != 0
    }

    // Draws

    pub fn is_draw(&self, ply: i32) -> bool {
        (self.rule50_count() > 99 && (self.checkers() == 0 || !MoveList::legal(self).is_empty()))
            || self.is_repetition(ply)
    }

    /// Whether the position occurred before within the search, or twice.
    #[inline(always)]
    pub fn is_repetition(&self, ply: i32) -> bool {
        let r = self.st().repetition;
        r != 0 && r < ply
    }

    pub fn has_repeated(&self) -> bool {
        (0..=self.rep_window() - 4).any(|i| self.st_before(i).repetition != 0)
    }

    /// Whether the side to move can repeat a position with one move. Inlined into the two
    /// searches, its only callers, which test it when alpha is below a draw.
    #[inline(always)]
    pub fn upcoming_repetition(&self, ply: i32) -> bool {
        let end = self.rep_window();
        if end < 3 {
            return false;
        }
        let original = self.st().key;
        let mut other = original ^ self.st_before(1).key ^ zobrist::SIDE;
        let mut i = 3;
        while i <= end {
            let old = self.st_before(i);
            other ^= self.st_before(i - 1).key ^ old.key ^ zobrist::SIDE;
            if other == 0 {
                let move_key = original ^ old.key;
                let mut j = move_key as usize & REPETITION_TABLE_MASK;
                let mut distance = 1;
                while REPETITION_TABLE.distances[j] >= distance {
                    if REPETITION_TABLE.keys[j] == move_key {
                        let m = REPETITION_TABLE.moves[j];
                        let (s1, s2) = (m.from_sq(), m.to_sq());
                        if (between_bb(s1, s2) ^ bb(s2)) & self.pieces() == 0 {
                            // Before the root one repetition is not enough
                            if self.same_placement(i, s1, s2) && (ply > i || old.repetition != 0) {
                                return true;
                            }
                        }
                        break;
                    }
                    distance += 1;
                    j = (j + 1) & REPETITION_TABLE_MASK;
                }
            }
            i += 2;
        }
        false
    }

    /// Whether the pieces, once those on two squares have changed places, stand as they did
    /// `plies` moves ago. Asked to be sure when the keys say so, which is rare. All moves since
    /// then are reversible, so they are taken back on a copy of the board. After castling the
    /// keys differ, as the castling rights do.
    #[inline(never)]
    fn same_placement(&self, plies: i32, s1: Square, s2: Square) -> bool {
        debug_assert!(plies <= self.rep_window());
        let (mut now, mut past) = (self.board, self.board);
        now.swap(s1, s2);
        for i in 0..plies {
            let m = self.st_before(i).mv;
            if m.kind() == CASTLING {
                return false;
            }
            debug_assert!(m.kind() == NORMAL && past[m.from_sq()] == NO_PIECE as u8);
            past[m.from_sq()] = past[m.to_sq()];
            past[m.to_sq()] = NO_PIECE as u8;
        }
        now == past
    }

    /// Whether the distance to zeroing equals the distance to mate.
    pub fn dtz_is_dtm(&self) -> bool {
        let n = self.count_both(ALL_PIECES);
        self.count_both(PAWN) == 0 && (n == 3 || (n == 4 && self.typ2(QUEEN, ROOK) == 0))
    }

    /// The position with colours exchanged, as FEN.
    pub fn flipped_fen(&self) -> String {
        let fen = self.fen();
        let mut parts = fen.split(' ');
        let mut next = || parts.next().unwrap_or("-");
        let board: Vec<&str> = next().split('/').rev().collect();
        let side = if next() == "w" { "B" } else { "W" };
        let swapped: String = format!("{} {} {}", board.join("/"), side, next())
            .chars()
            .map(|c| if c.is_lowercase() { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() })
            .collect();
        let ep = match next().as_bytes() {
            [file, row] => format!("{}{}", *file as char, if *row == b'3' { '6' } else { '3' }),
            _ => "-".to_string(),
        };
        format!("{swapped} {ep} {} {}", next(), next())
    }

    /// Takes over the moves played before this position.
    pub fn copy_history(&mut self, other: &Position) {
        self.states.clone_from_slice(&other.states);
        self.idx = other.idx;
    }

    pub fn fen(&self) -> String {
        let mut s = String::with_capacity(90);
        for rank in (0..8).rev() {
            let mut empty = 0;
            for file in 0..8 {
                let pc = self.piece_on(make_square(file, rank));
                if pc == NO_PIECE {
                    empty += 1;
                    continue;
                }
                if empty > 0 {
                    s.push((b'0' + empty) as char);
                    empty = 0;
                }
                s.push(PIECE_TO_CHAR[pc] as char);
            }
            if empty > 0 {
                s.push((b'0' + empty) as char);
            }
            if rank > 0 {
                s.push('/');
            }
        }
        s.push_str(if self.side_to_move == WHITE { " w " } else { " b " });
        for (cr, name, file_a) in [
            (WHITE_OO, b'K', b'A'),
            (WHITE_OOO, b'Q', b'A'),
            (BLACK_OO, b'k', b'a'),
            (BLACK_OOO, b'q', b'a'),
        ] {
            if self.can_castle(cr) {
                let file = file_a + file_of(self.castling_rook_square(cr)) as u8;
                s.push(if self.chess960 { file } else { name } as char);
            }
        }
        if !self.can_castle(ANY_CASTLING) {
            s.push('-');
        }
        let ep = match self.ep_square() {
            SQ_NONE => "-".to_string(),
            ep => square_name(ep),
        };
        let number = 1 + (self.game_ply - (self.side_to_move == BLACK) as i32) / 2;
        s.push_str(&format!(" {ep} {} {number}", self.rule50_count()));
        s
    }

    /// Checks all redundant data in builds with debug assertions.
    #[inline(always)]
    fn debug_check(&self) {
        if cfg!(debug_assertions) {
            self.check_consistency();
        }
    }

    /// Panics if the redundant data of the position do not fit together.
    pub fn check_consistency(&self) {
        let (us, them) = (self.side_to_move, self.side_to_move ^ 1);
        assert_eq!(self.piece_on(self.king(WHITE)), W_KING);
        assert_eq!(self.piece_on(self.king(BLACK)), B_KING);
        assert_eq!(self.attackers_to(self.king(them), self.pieces()) & self.color(us), 0);
        assert_eq!(self.typ(PAWN) & (RANK_1_BB | RANK_8_BB), 0);
        assert_eq!(self.color(WHITE) & self.color(BLACK), 0);
        assert_eq!(self.color(WHITE) | self.color(BLACK), self.pieces());
        let mut counted = Box::new(Position::new());
        for s in 0..64 {
            if self.board[s] != 0 {
                counted.put_piece(self.board[s] as Piece, s);
            }
        }
        assert_eq!(counted.by_type, self.by_type);
        assert_eq!(counted.by_color, self.by_color);
        assert_eq!(counted.piece_count, self.piece_count);

        for (c, cr) in
            [(WHITE, WHITE_OO), (WHITE, WHITE_OOO), (BLACK, BLACK_OO), (BLACK, BLACK_OOO)]
        {
            if self.can_castle(cr) {
                let rook = self.castling_rook_square(cr);
                assert_eq!(self.piece_on(rook), make_piece(c, ROOK));
                assert_eq!(self.castling_rights_mask[rook] as CastlingRights, cr);
                assert!(self.castling_rights_mask[self.king(c)] as CastlingRights & cr != 0);
            }
        }

        // All keys and material, computed from scratch
        let st = self.st();
        counted.side_to_move = us;
        counted.st_mut().c.castling_rights = st.c.castling_rights;
        counted.st_mut().c.ep_square = st.c.ep_square;
        counted.set_state();
        let new = counted.st();
        assert_eq!(new.key, st.key);
        assert_eq!(new.checkers, st.checkers);
        assert_eq!(new.c.material_key, st.c.material_key);
        assert_eq!(new.c.pawn_key, st.c.pawn_key);
        assert_eq!(new.c.minor_piece_key, st.c.minor_piece_key);
        assert_eq!(new.c.non_pawn_key, st.c.non_pawn_key);
        assert_eq!(new.c.non_pawn_material, st.c.non_pawn_material);
        // The check info is still that of this position if it has been computed, for example
        // after a move has been taken back
        if self.has_check_info() {
            counted.compute_check_info();
            for c in [WHITE, BLACK] {
                assert_eq!(counted.blockers_for_king(c), self.blockers_for_king(c));
                assert_eq!(counted.pinners(c), self.pinners(c));
            }
            for pt in PAWN..=KING {
                assert_eq!(counted.check_squares(pt), self.check_squares(pt));
            }
        }
        if st.c.ep_square != SQ_NONE {
            assert_eq!(relative_rank(us, st.c.ep_square), RANK_6);
            assert!(pawn_attacks(them, st.c.ep_square) & self.of(us, PAWN) != 0);
        }
    }
}

/// Final king square and both rook squares for castling.
#[inline(always)]
fn castling_squares(us: Color, from: Square, to: Square) -> (Square, Square, Square) {
    let king_side = to > from;
    (
        relative_square(us, if king_side { SQ_G1 } else { SQ_C1 }),
        to,
        relative_square(us, if king_side { SQ_F1 } else { SQ_D1 }),
    )
}

pub fn square_name(s: Square) -> String {
    format!("{}{}", (b'a' + file_of(s) as u8) as char, rank_of(s) + 1)
}

/// The board as text, with FEN, key and checking pieces.
impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let line = " +---+---+---+---+---+---+---+---+\n";
        write!(f, "\n{line}")?;
        for rank in (0..8).rev() {
            for file in 0..8 {
                let pc = self.piece_on(make_square(file, rank));
                write!(f, " | {}", PIECE_TO_CHAR[pc] as char)?;
            }
            write!(f, " | {}\n{line}", rank + 1)?;
        }
        write!(
            f,
            "   a   b   c   d   e   f   g   h\n\nFen: {}\nKey: {:016X}",
            self.fen(),
            self.key()
        )?;
        write!(f, "\nCheckers: ")?;
        let mut b = self.checkers();
        while b != 0 {
            write!(f, "{} ", square_name(pop_lsb(&mut b)))?;
        }
        Ok(())
    }
}
