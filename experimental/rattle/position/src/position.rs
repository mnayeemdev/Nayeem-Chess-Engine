// Nayeem Chess Engine, Rattle dialect prototype. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! The board with everything that is updated move by move. A reduced port of
//! `rust/src/position.rs`: the same board, castling, en passant and key
//! rules, without the evaluation's data, the repetition detection and the
//! cached threats (a `Cell` there, computed on demand here).

use board::attacks::*;
use board::bitboard::*;
use board::types::*;
use board::zobrist;

pub const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

const PIECE_TO_CHAR: &[u8; 16] = b" PNBRQK  pnbrqk ";

/// What cannot be restored from the board when a move is taken back.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct StateInfo {
    pub castling_rights: CastlingRights,
    pub rule50: i32,
    pub ep_square: Square,
    /// The Zobrist key, with bit 0 for the side to move.
    pub key: Key,
    pub checkers: Bitboard,
    /// Pieces of either colour that alone block a slider from a king, by the
    /// colour of the king.
    pub blockers: [Bitboard; 2],
    /// Sliders that pin a piece to the other king, by their own colour.
    pub pinners: [Bitboard; 2],
    pub captured: Piece,
}

const EMPTY_STATE: StateInfo = StateInfo {
    castling_rights: NO_CASTLING,
    rule50: 0,
    ep_square: SQ_NONE,
    key: 0,
    checkers: 0,
    blockers: [0; 2],
    pinners: [0; 2],
    captured: NO_PIECE,
};

#[derive(Clone)]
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
    /// The current state in `states`, which is a ring.
    idx: usize,
    states: [StateInfo; MAX_HIST],
}

/// Every field of a position, with its current state in place of the ring of
/// states. Comparing these before a move and after taking it back, at every
/// node of a search, also covers the earlier states: a move that damaged one
/// would show when the move that made it is taken back.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Snapshot {
    pub board: [u8; 64],
    pub by_type: [Bitboard; 8],
    pub by_color: [Bitboard; 2],
    pub piece_count: [i32; 16],
    pub castling_rights_mask: [u8; 64],
    pub castling_rook_square: [u8; 16],
    pub castling_path: [Bitboard; 16],
    pub game_ply: i32,
    pub side_to_move: Color,
    pub chess960: bool,
    pub idx: usize,
    pub state: StateInfo,
}

pub fn square_name(s: Square) -> String {
    let mut name = String::new();
    name.push((b'a' + file_of(s) as u8) as char);
    name.push((b'1' + rank_of(s) as u8) as char);
    name
}

fn is_space(c: u8) -> bool {
    c == b' ' || (c >= 9 && c <= 13)
}

fn piece_from_char(c: u8) -> Piece {
    let mut pc = 1;
    while pc < 15 {
        if PIECE_TO_CHAR[pc] == c && c != b' ' {
            return pc;
        }
        pc += 1;
    }
    NO_PIECE
}

fn to_upper(c: u8) -> u8 {
    if c >= b'a' && c <= b'z' { c - 32 } else { c }
}

fn excess(count: i32, usual: i32) -> i32 {
    if count > usual { count - usual } else { 0 }
}

/// Reads a FEN the way the C++ engine does with a stream, so that both accept
/// and reject the same input.
struct Reader<'a> {
    s: &'a [u8],
    i: usize,
    fail: bool,
}

impl Reader<'_> {
    fn next(&mut self) -> Option<u8> {
        if self.fail || self.i >= self.s.len() {
            self.fail = true;
            return None;
        }
        let c = self.s[self.i];
        self.i += 1;
        Some(c)
    }
    fn skip_space(&mut self) {
        while self.i < self.s.len() && is_space(self.s[self.i]) {
            self.i += 1;
        }
    }
    /// A number, or 0 if there is none. Large numbers stop at 2^31.
    fn int(&mut self) -> i64 {
        if self.fail {
            return 0;
        }
        self.skip_space();
        let mut negative = false;
        if self.i < self.s.len() && (self.s[self.i] == b'+' || self.s[self.i] == b'-') {
            negative = self.s[self.i] == b'-';
            self.i += 1;
        }
        let mut digits = 0;
        let mut v: i64 = 0;
        while self.i < self.s.len() && self.s[self.i] >= b'0' && self.s[self.i] <= b'9' {
            v = v * 10 + (self.s[self.i] - b'0') as i64;
            if v > i32::MAX as i64 + 1 {
                v = i32::MAX as i64 + 1;
            }
            digits += 1;
            self.i += 1;
        }
        self.fail = digits == 0;
        if negative { -v } else { v }
    }
}

/// Final king square and both rook squares for castling.
fn castling_squares(us: Color, from: Square, to: Square) -> (Square, Square, Square) {
    let king_side = to > from;
    let kto = relative_square(us, if king_side { SQ_G1 } else { SQ_C1 });
    let rto = relative_square(us, if king_side { SQ_F1 } else { SQ_D1 });
    (kto, to, rto)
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
            states: [EMPTY_STATE; MAX_HIST],
        }
    }

    fn st(&self) -> &StateInfo {
        &self.states[self.idx]
    }
    fn st_mut(&mut self) -> &mut StateInfo {
        &mut self.states[self.idx]
    }

    // Accessors

    pub fn pieces(&self) -> Bitboard {
        self.by_type[ALL_PIECES]
    }
    /// All pieces of a type.
    pub fn typ(&self, pt: PieceType) -> Bitboard {
        self.by_type[pt]
    }
    /// All pieces of two types.
    pub fn typ2(&self, a: PieceType, b: PieceType) -> Bitboard {
        self.by_type[a] | self.by_type[b]
    }
    pub fn color(&self, c: Color) -> Bitboard {
        self.by_color[c]
    }
    /// The pieces of a type and colour.
    pub fn of(&self, c: Color, pt: PieceType) -> Bitboard {
        self.by_color[c] & self.by_type[pt]
    }
    pub fn piece_on(&self, s: Square) -> Piece {
        self.board[s] as Piece
    }
    pub fn empty(&self, s: Square) -> bool {
        self.board[s] as Piece == NO_PIECE
    }
    /// Number of pieces of a type and colour, or of all with `ALL_PIECES`.
    pub fn count(&self, c: Color, pt: PieceType) -> i32 {
        self.piece_count[make_piece(c, pt)]
    }
    pub fn king(&self, c: Color) -> Square {
        lsb(self.of(c, KING))
    }
    pub fn ep_square(&self) -> Square {
        self.st().ep_square
    }
    pub fn castling_rights(&self) -> CastlingRights {
        self.st().castling_rights
    }
    pub fn can_castle(&self, cr: CastlingRights) -> bool {
        self.st().castling_rights & cr != 0
    }
    pub fn castling_impeded(&self, cr: CastlingRights) -> bool {
        self.pieces() & self.castling_path[cr] != 0
    }
    pub fn castling_rook_square(&self, cr: CastlingRights) -> Square {
        self.castling_rook_square[cr] as Square
    }
    pub fn checkers(&self) -> Bitboard {
        self.st().checkers
    }
    pub fn blockers_for_king(&self, c: Color) -> Bitboard {
        self.st().blockers[c]
    }
    pub fn pinners(&self, c: Color) -> Bitboard {
        self.st().pinners[c]
    }
    pub fn captured_piece(&self) -> Piece {
        self.st().captured
    }
    pub fn side_to_move(&self) -> Color {
        self.side_to_move
    }
    pub fn game_ply(&self) -> i32 {
        self.game_ply
    }
    pub fn is_chess960(&self) -> bool {
        self.chess960
    }
    pub fn rule50_count(&self) -> i32 {
        self.st().rule50
    }
    /// The Zobrist key that `do_move` updates.
    pub fn zobrist_key(&self) -> Key {
        self.st().key
    }
    /// The key that the C++ engine prints. After 14 moves without a capture or
    /// a pawn move, it also depends on the 50 move counter.
    pub fn key(&self) -> Key {
        let k = self.st().key;
        let r = self.st().rule50;
        if r < 14 { k } else { k ^ (make_key(((r - 14) / 8) as u64) << 1) }
    }

    // Setting up a position

    /// Sets the position from a FEN. In castling rights both the usual letters
    /// and the files of the rooks are accepted.
    pub fn set(&mut self, fen: &str, chess960: bool) -> Result<(), String> {
        self.board = [0; 64];
        self.by_type = [0; 8];
        self.by_color = [0; 2];
        self.piece_count = [0; 16];
        self.castling_rights_mask = [0; 64];
        self.castling_rook_square = [0; 16];
        self.castling_path = [0; 16];
        self.game_ply = 0;
        self.side_to_move = WHITE;
        self.chess960 = chess960;
        self.idx = 0;
        let mut i = 0;
        while i < MAX_HIST {
            self.states[i] = EMPTY_STATE;
            i += 1;
        }

        let mut r = Reader { s: fen.as_bytes(), i: 0, fail: false };
        let end = "Invalid FEN. Unexpected end of stream.";

        // 1. Pieces
        let mut num_pieces = 0;
        let mut file: usize = 0;
        let mut rank: i32 = 7;
        loop {
            let c = match r.next() {
                Some(c) => c,
                None => return Err(end.to_string()),
            };
            if is_space(c) {
                break;
            }
            if c >= b'0' && c <= b'9' {
                let diff = (c - b'0') as usize;
                if diff < 1 || diff > 8 {
                    return Err("Invalid FEN. Invalid number of squares to skip.".to_string());
                }
                file += diff;
                if file > 8 {
                    return Err("Invalid FEN. Invalid file reached.".to_string());
                }
            } else if c == b'/' {
                if file != 8 {
                    return Err(
                        "Invalid FEN. Trying to end rank when not at the end of it.".to_string()
                    );
                }
                rank -= 1;
                file = 0;
                if rank < 0 {
                    return Err("Invalid FEN. Invalid rank reached.".to_string());
                }
            } else {
                if file >= 8 {
                    return Err("Invalid FEN. Invalid file reached.".to_string());
                }
                let pc = piece_from_char(c);
                if pc == NO_PIECE {
                    return Err(format!("Invalid FEN. Invalid piece: {}", c as char));
                }
                num_pieces += 1;
                if num_pieces > 32 {
                    return Err("Invalid FEN. More than 32 pieces on the board.".to_string());
                }
                self.put_piece(pc, make_square(file, rank as usize));
                file += 1;
            }
        }
        if rank != 0 || file != 8 {
            return Err(
                "Invalid FEN. Board state encoding ended but cursor not at end.".to_string()
            );
        }
        if self.typ(PAWN) & (RANK_1_BB | RANK_8_BB) != 0 {
            return Err("Unsupported position. Pawns on the first or eighth rank.".to_string());
        }
        if self.count(WHITE, KING) != 1 || self.count(BLACK, KING) != 1 {
            return Err("Unsupported position. Incorrect number of kings.".to_string());
        }
        let mut c = WHITE;
        while c <= BLACK {
            let name = if c == WHITE { "WHITE" } else { "BLACK" };
            if self.count(c, PAWN) > 8 {
                return Err(format!("Unsupported position. {name} has more than 8 pawns."));
            }
            let additional = excess(self.count(c, KNIGHT), 2)
                + excess(self.count(c, BISHOP), 2)
                + excess(self.count(c, ROOK), 2)
                + excess(self.count(c, QUEEN), 1);
            if additional > 8 - self.count(c, PAWN) {
                return Err(format!("Unsupported position. Too many pieces for {name}."));
            }
            c += 1;
        }

        // 2. Side to move
        let us = match r.next() {
            None => return Err(end.to_string()),
            Some(b'w') => WHITE,
            Some(b'b') => BLACK,
            Some(c) => return Err(format!("Invalid FEN. Invalid side to move: {}", c as char)),
        };
        self.side_to_move = us;
        let them = us ^ 1;
        let separated = match r.next() {
            Some(c) => is_space(c),
            None => false,
        };
        if !separated {
            return Err("Invalid FEN. Expected whitespace after side to move.".to_string());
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
                return Err(
                    "Invalid FEN. Maximum of 4 castling rights can be specified.".to_string()
                );
            }
            let upper = to_upper(c);
            if upper != b'K' && upper != b'Q' && (upper < b'A' || upper > b'H') {
                return Err(format!("Invalid FEN. Expected castling rights. Got: {}", c as char));
            }
            let side = if c >= b'a' && c <= b'z' { BLACK } else { WHITE };
            let ksq = self.king(side);
            if relative_rank(side, ksq) != RANK_1
                || file_of(ksq) == FILE_A
                || file_of(ksq) == FILE_H
            {
                continue;
            }
            let candidates = if upper == b'K' {
                between_bb(ksq, relative_square(side, SQ_H1))
            } else if upper == b'Q' {
                between_bb(ksq, relative_square(side, SQ_A1))
            } else {
                bb(relative_square(side, (upper - b'A') as Square))
            };
            let rooks = self.of(side, ROOK) & candidates;
            if rooks != 0 {
                self.set_castling_right(side, if upper == b'K' { msb(rooks) } else { lsb(rooks) });
            }
        }

        // 4. En passant square, kept only if a legal capture exists
        self.st_mut().ep_square = SQ_NONE;
        let mut col = b'-';
        if let Some(c) = r.next() {
            col = c;
        }
        if col != b'-' {
            let row = match r.next() {
                Some(c) => c,
                None => return Err(end.to_string()),
            };
            let expected = if us == WHITE { b'6' } else { b'3' };
            if col < b'a' || col > b'h' || row != expected {
                return Err("Invalid FEN. Invalid en-passant square.".to_string());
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
                    self.st_mut().ep_square = ep;
                    break;
                }
            }
        }

        // 5. and 6. Halfmove clock and number of the move
        let rule50 = r.int();
        let ply = r.int();
        if rule50 < 0 || rule50 > 32767 {
            return Err("Unsupported position. Rule50 counter out of range.".to_string());
        }
        if ply < 0 || ply > 100000 {
            return Err("Unsupported position. Game ply out of range.".to_string());
        }
        self.st_mut().rule50 = rule50 as i32;
        let moves_before = 2 * (ply as i32 - 1);
        self.game_ply = if moves_before > 0 { moves_before } else { 0 };
        if us == BLACK {
            self.game_ply += 1;
        }
        self.set_state();

        if self.attackers_to(self.king(them), self.pieces()) & self.color(us) != 0 {
            return Err("Unsupported position. King can be captured.".to_string());
        }
        Ok(())
    }

    fn set_castling_right(&mut self, c: Color, rfrom: Square) {
        let kfrom = self.king(c);
        let king_side = kfrom < rfrom;
        let cr = castling_of(c, if king_side { KING_SIDE } else { QUEEN_SIDE });
        self.st_mut().castling_rights |= cr;
        self.castling_rights_mask[kfrom] |= cr as u8;
        self.castling_rights_mask[rfrom] |= cr as u8;
        self.castling_rook_square[cr] = rfrom as u8;
        let kto = relative_square(c, if king_side { SQ_G1 } else { SQ_C1 });
        let rto = relative_square(c, if king_side { SQ_F1 } else { SQ_D1 });
        self.castling_path[cr] =
            (between_bb(rfrom, rto) | between_bb(kfrom, kto)) & !(bb(kfrom) | bb(rfrom));
    }

    /// The key from the board, the side to move, the castling rights and the
    /// en passant square, without any incremental update.
    pub fn compute_key(&self) -> Key {
        let mut key = self.side_to_move as Key;
        let mut b = self.pieces();
        while b != 0 {
            let s = pop_lsb(&mut b);
            key ^= zobrist::psq(self.piece_on(s), s);
        }
        if self.st().ep_square != SQ_NONE {
            key ^= zobrist::enpassant(file_of(self.st().ep_square));
        }
        key ^ zobrist::castling(self.st().castling_rights)
    }

    /// The pieces that alone block a slider from the king of `c`, and the
    /// sliders of the other colour that pin a piece of `c`.
    pub fn slider_blockers(&self, c: Color) -> (Bitboard, Bitboard) {
        let ksq = self.king(c);
        let mut snipers = ((pseudo_attacks(ROOK, ksq) & self.typ2(QUEEN, ROOK))
            | (pseudo_attacks(BISHOP, ksq) & self.typ2(QUEEN, BISHOP)))
            & self.color(c ^ 1);
        let occupancy = self.pieces() ^ snipers;
        let mut blockers = 0;
        let mut pinners = 0;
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
        (blockers, pinners)
    }

    /// The checking pieces, the blockers and the pinners, from the board.
    fn update_derived(&mut self) {
        let us = self.side_to_move;
        let checkers = self.attackers_to(self.king(us), self.pieces()) & self.color(us ^ 1);
        let (white_blockers, black_pinners) = self.slider_blockers(WHITE);
        let (black_blockers, white_pinners) = self.slider_blockers(BLACK);
        let st = self.st_mut();
        st.checkers = checkers;
        st.blockers = [white_blockers, black_blockers];
        st.pinners = [white_pinners, black_pinners];
    }

    fn set_state(&mut self) {
        let key = self.compute_key();
        self.st_mut().key = key;
        self.update_derived();
    }

    // Attacks

    /// All pieces of both colours that attack `s`, with `occupied` for the
    /// sliders.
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

    /// The squares that the opponent attacks. Our king does not stop sliding
    /// attacks, so it can't step back along a checking line.
    pub fn threats(&self) -> Bitboard {
        let occ = self.pieces() ^ self.of(self.side_to_move, KING);
        let them = self.side_to_move ^ 1;
        pawn_attacks_bb(them, self.of(them, PAWN))
            | self.attacks_by(KNIGHT, them, occ)
            | self.attacks_by(BISHOP, them, occ)
            | self.attacks_by(ROOK, them, occ)
            | self.attacks_by(QUEEN, them, occ)
            | pseudo_attacks(KING, self.king(them))
    }

    // Moving pieces on the board

    fn put_piece(&mut self, pc: Piece, s: Square) {
        self.board[s] = pc as u8;
        self.by_type[ALL_PIECES] |= bb(s);
        self.by_type[type_of(pc)] |= bb(s);
        self.by_color[color_of(pc)] |= bb(s);
        self.piece_count[pc] += 1;
        self.piece_count[pc & 8] += 1;
    }

    fn remove_piece(&mut self, s: Square) {
        let pc = self.piece_on(s);
        self.by_type[ALL_PIECES] ^= bb(s);
        self.by_type[type_of(pc)] ^= bb(s);
        self.by_color[color_of(pc)] ^= bb(s);
        self.board[s] = NO_PIECE as u8;
        self.piece_count[pc] -= 1;
        self.piece_count[pc & 8] -= 1;
    }

    fn move_piece(&mut self, from: Square, to: Square) {
        let pc = self.piece_on(from);
        let from_to = bb(from) | bb(to);
        self.by_type[ALL_PIECES] ^= from_to;
        self.by_type[type_of(pc)] ^= from_to;
        self.by_color[color_of(pc)] ^= from_to;
        self.board[from] = NO_PIECE as u8;
        self.board[to] = pc as u8;
    }

    /// Makes a legal move, and updates the key incrementally.
    pub fn do_move(&mut self, m: Move) {
        let us = self.side_to_move;
        let them = us ^ 1;
        let from = m.from_sq();
        let mut to = m.to_sq();
        let kind = m.kind();
        let pc = self.piece_on(from);
        let mut captured =
            if kind == EN_PASSANT { make_piece(them, PAWN) } else { self.piece_on(to) };

        let prev_blockers = self.blockers_for_king(them);
        let prev = *self.st();
        let mut castling_rights = prev.castling_rights;
        let mut ep_square = prev.ep_square;
        let mut rule50 = prev.rule50 + 1;
        let mut k = prev.key ^ zobrist::SIDE;
        self.game_ply += 1;

        if kind == CASTLING {
            // The king "captures" its rook. The squares can overlap in Chess960.
            let (kto, rfrom, rto) = castling_squares(us, from, to);
            to = kto;
            self.remove_piece(from);
            self.remove_piece(rfrom);
            self.put_piece(pc, kto);
            self.put_piece(captured, rto);
            k ^= zobrist::psq(captured, rfrom) ^ zobrist::psq(captured, rto);
            captured = NO_PIECE;
        } else if captured != NO_PIECE {
            let capsq = if kind == EN_PASSANT { step(to, -pawn_push(us)) } else { to };
            self.remove_piece(capsq);
            k ^= zobrist::psq(captured, capsq);
            rule50 = 0;
        }

        k ^= zobrist::psq(pc, from) ^ zobrist::psq(pc, to);

        if ep_square != SQ_NONE {
            k ^= zobrist::enpassant(file_of(ep_square));
            ep_square = SQ_NONE;
        }

        k ^= zobrist::castling(castling_rights);
        // For castling this is the final king square, whose mask is empty or ours
        castling_rights &=
            !((self.castling_rights_mask[from] | self.castling_rights_mask[to]) as CastlingRights);
        k ^= zobrist::castling(castling_rights);

        if type_of(pc) == PAWN {
            if to ^ from == 16 {
                // Set the en passant square only if a legal capture exists
                let ep = step(to, -pawn_push(us));
                let pawns = pawn_attacks(us, ep) & self.of(them, PAWN);
                if pawns != 0 {
                    let ksq = self.king(them);
                    let not_blockers = !prev_blockers;
                    let no_discovery =
                        bb(from) & not_blockers != 0 || file_of(from) == file_of(ksq);
                    if no_discovery && pawns & (not_blockers | line_bb(ep, ksq)) != 0 {
                        ep_square = ep;
                        k ^= zobrist::enpassant(file_of(ep));
                    }
                }
            } else if kind == PROMOTION {
                // The key of a pawn on the last rank is zero
                k ^= zobrist::psq(make_piece(us, m.promotion_type()), to);
            }
            rule50 = 0;
        }

        if kind == PROMOTION {
            self.remove_piece(from);
            self.put_piece(make_piece(us, m.promotion_type()), to);
        } else if kind != CASTLING {
            self.move_piece(from, to);
        }

        self.idx = (self.idx + 1) & (MAX_HIST - 1);
        self.side_to_move = them;
        *self.st_mut() = StateInfo {
            castling_rights,
            rule50,
            ep_square,
            key: k,
            checkers: 0,
            blockers: [0; 2],
            pinners: [0; 2],
            captured,
        };
        self.update_derived();
    }

    /// Takes back the last move, which must be `m`.
    pub fn undo_move(&mut self, m: Move) {
        self.side_to_move ^= 1;
        let us = self.side_to_move;
        let from = m.from_sq();
        let to = m.to_sq();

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
    }

    pub fn fen(&self) -> String {
        let mut s = String::new();
        let mut rank = 8;
        while rank > 0 {
            rank -= 1;
            let mut empty = 0u8;
            let mut file = 0;
            while file < 8 {
                let pc = self.piece_on(make_square(file, rank));
                if pc == NO_PIECE {
                    empty += 1;
                } else {
                    if empty > 0 {
                        s.push((b'0' + empty) as char);
                        empty = 0;
                    }
                    s.push(PIECE_TO_CHAR[pc] as char);
                }
                file += 1;
            }
            if empty > 0 {
                s.push((b'0' + empty) as char);
            }
            if rank > 0 {
                s.push('/');
            }
        }
        s.push_str(if self.side_to_move == WHITE { " w " } else { " b " });
        let rights = [WHITE_OO, WHITE_OOO, BLACK_OO, BLACK_OOO];
        let names = *b"KQkq";
        let mut i = 0;
        while i < 4 {
            if self.can_castle(rights[i]) {
                let file_a = if i < 2 { b'A' } else { b'a' };
                let file = file_a + file_of(self.castling_rook_square(rights[i])) as u8;
                s.push(if self.chess960 { file as char } else { names[i] as char });
            }
            i += 1;
        }
        if !self.can_castle(ANY_CASTLING) {
            s.push('-');
        }
        s.push(' ');
        if self.ep_square() == SQ_NONE {
            s.push('-');
        } else {
            s.push_str(&square_name(self.ep_square()));
        }
        let black = if self.side_to_move == BLACK { 1 } else { 0 };
        let number = 1 + (self.game_ply - black) / 2;
        s.push_str(&format!(" {} {}", self.rule50_count(), number));
        s
    }

    // Checks

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            board: self.board,
            by_type: self.by_type,
            by_color: self.by_color,
            piece_count: self.piece_count,
            castling_rights_mask: self.castling_rights_mask,
            castling_rook_square: self.castling_rook_square,
            castling_path: self.castling_path,
            game_ply: self.game_ply,
            side_to_move: self.side_to_move,
            chess960: self.chess960,
            idx: self.idx,
            state: *self.st(),
        }
    }

    /// Checks that all redundant data fit together: the bitboards and counts
    /// against the board, and the key, checkers, blockers and pinners against
    /// values computed from scratch.
    pub fn verify(&self) -> Result<(), String> {
        let us = self.side_to_move;
        let them = us ^ 1;
        if self.count(WHITE, KING) != 1 || self.count(BLACK, KING) != 1 {
            return Err("not one king of each colour".to_string());
        }
        if self.attackers_to(self.king(them), self.pieces()) & self.color(us) != 0 {
            return Err("the king of the side that moved can be captured".to_string());
        }
        if self.typ(PAWN) & (RANK_1_BB | RANK_8_BB) != 0 {
            return Err("a pawn on the first or eighth rank".to_string());
        }
        let mut by_type = [0u64; 8];
        let mut by_color = [0u64; 2];
        let mut counts = [0i32; 16];
        let mut s = 0;
        while s < 64 {
            let pc = self.board[s] as Piece;
            if pc != NO_PIECE {
                by_type[ALL_PIECES] |= bb(s);
                by_type[type_of(pc)] |= bb(s);
                by_color[color_of(pc)] |= bb(s);
                counts[pc] += 1;
                counts[pc & 8] += 1;
            }
            s += 1;
        }
        if by_type != self.by_type || by_color != self.by_color || counts != self.piece_count {
            return Err("bitboards or counts differ from the board".to_string());
        }
        let rights = [WHITE_OO, WHITE_OOO, BLACK_OO, BLACK_OOO];
        let mut i = 0;
        while i < 4 {
            let cr = rights[i];
            let c = if i < 2 { WHITE } else { BLACK };
            if self.can_castle(cr) {
                let rook = self.castling_rook_square(cr);
                if self.piece_on(rook) != make_piece(c, ROOK)
                    || self.castling_rights_mask[rook] as CastlingRights != cr
                    || self.castling_rights_mask[self.king(c)] as CastlingRights & cr == 0
                {
                    return Err(format!("castling right {cr} without its king and rook"));
                }
            }
            i += 1;
        }
        let st = self.st();
        let key = self.compute_key();
        if key != st.key {
            return Err(format!("key {} differs from the key from scratch {}", st.key, key));
        }
        let checkers = self.attackers_to(self.king(us), self.pieces()) & self.color(them);
        if checkers != st.checkers {
            return Err("checkers differ from the board".to_string());
        }
        let (white_blockers, black_pinners) = self.slider_blockers(WHITE);
        let (black_blockers, white_pinners) = self.slider_blockers(BLACK);
        if st.blockers != [white_blockers, black_blockers]
            || st.pinners != [white_pinners, black_pinners]
        {
            return Err("blockers or pinners differ from the board".to_string());
        }
        if st.ep_square != SQ_NONE
            && (relative_rank(us, st.ep_square) != RANK_6
                || pawn_attacks(them, st.ep_square) & self.of(us, PAWN) == 0)
        {
            return Err("an en passant square without a capture".to_string());
        }
        Ok(())
    }
}
