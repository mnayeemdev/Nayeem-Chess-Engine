// Nayeem Chess Engine, Rattle dialect prototype. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Tests of the position crate: FEN, keys, en passant and do/undo. They are
//! here to keep that crate under about a thousand lines with its tests.

use board::types::*;
use position::{Position, START_FEN};

const FENS: [&str; 6] = [
    START_FEN,
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
    "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
    "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3",
];

fn position(fen: &str) -> Position {
    let mut pos = Position::new();
    pos.set(fen, false).unwrap();
    pos
}

#[test]
fn fen_round_trip() {
    for fen in FENS {
        let pos = position(fen);
        assert_eq!(pos.fen(), fen);
        pos.verify().unwrap();
    }
}

#[test]
fn keys_of_the_cpp_engine() {
    // Printed by the C++ engine's "d" command
    let mut pos = position(FENS[5]);
    assert_eq!(pos.key(), 0x5BCFFC903BA1B1F4);
    pos.set(FENS[1], false).unwrap();
    pos.do_move(Move::special(CASTLING, 4, 0));
    assert_eq!(pos.fen(), "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/2KR3R b kq - 1 1");
    assert_eq!(pos.key(), 0x726F9290FF0FF1AB);
    // From 14 plies without a capture or pawn move on, the key changes with
    // the counter, as in the C++ engine
    pos.set("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 14 40", false)
        .unwrap();
    assert_eq!(pos.key(), 0x5C01FAD4F33B3288);
    pos.set("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 37 40", false)
        .unwrap();
    pos.do_move(Move::new(4, 3));
    assert_eq!(pos.key(), 0xB1D4A1ECACADDBA3);
    pos.set("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 99 80", false).unwrap();
    assert_eq!(pos.key(), 0x859386417E1E8A7A);
}

#[test]
fn en_passant_square_only_with_a_legal_capture() {
    // No black pawn can capture
    assert_eq!(position("4k3/8/8/8/4P3/8/8/4K3 b - e3 0 1").ep_square(), SQ_NONE);
    // The capture would expose the king along the rank
    assert_eq!(position("8/8/8/K2pP2r/8/8/8/6k1 w - d6 0 1").ep_square(), SQ_NONE);
    assert_eq!(position("8/8/8/3pP3/8/8/8/K5k1 w - d6 0 1").ep_square(), 43);
    let mut pos = position("4k3/8/8/8/3p4/8/4P3/4K3 w - - 0 1");
    pos.do_move(Move::new(12, 28));
    assert_eq!(pos.ep_square(), 20);
    pos.verify().unwrap();
}

#[test]
fn do_and_undo_restore_everything() {
    let mut pos = position("r3k3/1P6/8/8/8/8/8/4K3 w q - 0 1");
    let before = pos.snapshot();
    // b7xa8=Q, a capture with promotion that takes a castling right
    let m = Move::promotion(49, 56, QUEEN);
    pos.do_move(m);
    pos.verify().unwrap();
    assert_eq!(pos.captured_piece(), B_ROOK);
    assert!(!pos.can_castle(BLACK_OOO));
    pos.undo_move(m);
    assert_eq!(pos.snapshot(), before);
}

#[test]
fn bad_fens_are_refused_without_a_panic() {
    let bad = [
        "",
        "8/8/8/8/8/8/8/8 w - - 0 1",
        "rnbqkbnr/pppppppp/9/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNRR w KQkq - 0 1",
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP w KQkq - 0 1",
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR x KQkq - 0 1",
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkqK - 0 1",
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq e4 0 1",
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - -1 1",
        "rnbqkbnr/pppppppx/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "k7/8/8/8/8/8/8/K6R w - - 0 1 extra",
        "k6R/8/8/8/8/8/8/K7 w - - 0 1",
    ];
    let mut pos = Position::new();
    for fen in bad {
        let refused = pos.set(fen, false).is_err();
        // The one with extra text is accepted, as by the C++ engine
        assert_eq!(refused, !fen.ends_with("extra"), "{fen}");
    }
    // Every prefix of a valid FEN is accepted or refused, never a panic
    let fen = FENS[1];
    for end in 0..=fen.len() {
        let _ = pos.set(&fen[..end], true);
    }
}
