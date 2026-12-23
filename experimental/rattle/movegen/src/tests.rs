// Nayeem Chess Engine, Rattle dialect prototype. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Tests of the move generator, do/undo and the keys, on the positions of
//! tests/perft.sh. The counts at depth 3 were printed by the C++ engine with
//! "go perft 3" (and "setoption name UCI_Chess960 value true" where marked).

use board::types::*;
use position::{Position, START_FEN};

use crate::*;

/// FEN, Chess960, count at depth 3
const POSITIONS: [(&str, bool, u64); 15] = [
    (START_FEN, false, 8902),
    ("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq -", false, 97862),
    ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - -", false, 2812),
    ("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1", false, 9467),
    ("rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8", false, 62379),
    ("r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10", false, 89890),
    ("r7/4p3/5p1q/3P4/4pQ2/4pP2/6pp/R3K1kr w Q - 1 3", false, 18511),
    ("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w AHah - 0 1", true, 8902),
    ("1rqbkrbn/1ppppp1p/1n6/p1N3p1/8/2P4P/PP1PPPP1/1RQBKRBN w FBfb - 0 9", true, 14569),
    ("rbbqn1kr/pp2p1pp/6n1/2pp1p2/2P4P/P7/BP1PPPP1/R1BQNNKR w HAha - 0 9", true, 25798),
    ("rqbbknr1/1ppp2pp/p5n1/4pp2/P7/1PP5/1Q1PPPPP/R1BBKNRN w GAga - 0 9", true, 15347),
    ("4rrb1/1kp3b1/1p1p4/pP1Pn2p/5p2/1PR2P2/2P1NB1P/2KR1B2 w D - 0 21", true, 27215),
    ("1rkr3b/1ppn3p/3pB1n1/6q1/R2P4/4N1P1/1P5P/2KRQ1B1 b Dbd - 0 14", true, 46468),
    ("qbbnrkr1/p1pppppp/1p4n1/8/2P5/6N1/PPNPPPPP/1BRKBRQ1 b FCge - 1 3", true, 22529),
    ("rr6/2kpp3/1ppn2p1/p2b1q1p/P4P1P/1PNN2P1/2PP4/1K2R2R b E - 1 20", true, 58825),
];

fn position(fen: &str, chess960: bool) -> Position {
    let mut pos = Position::new();
    pos.set(fen, chess960).unwrap();
    pos
}

#[test]
fn checked_perft_at_depth_3_for_all_positions() {
    for (fen, chess960, expected) in POSITIONS {
        let mut pos = position(fen, chess960);
        let before = pos.snapshot();
        assert_eq!(checked_perft(&mut pos, 3), Ok(expected), "{fen}");
        assert_eq!(perft(&mut pos, 3), expected, "{fen}");
        assert_eq!(pos.snapshot(), before);
    }
}

#[test]
fn checked_perft_at_depth_4() {
    // Counts from https://www.chessprogramming.org/Perft_Results
    for (i, expected) in [(0, 197_281), (2, 43_238), (3, 422_333), (7, 197_281)] {
        let (fen, chess960, _) = POSITIONS[i];
        let mut pos = position(fen, chess960);
        assert_eq!(checked_perft(&mut pos, 4), Ok(expected), "{fen}");
    }
}

#[test]
fn perft_at_the_depths_of_tests_perft_sh() {
    // Only the shorter ones; perft_check.py runs the rest against the C++ engine
    let mut pos = position(POSITIONS[2].0, false);
    assert_eq!(perft(&mut pos, 5), 674_624);
    let mut pos = position(POSITIONS[14].0, true);
    assert_eq!(perft(&mut pos, 2), 1438);
    let mut pos = position(POSITIONS[1].0, false);
    assert_eq!(perft(&mut pos, 4), 4_085_603);
}

#[test]
fn divide_sums_to_perft() {
    for (fen, chess960, expected) in POSITIONS {
        let mut pos = position(fen, chess960);
        let d = divide(&mut pos, 3);
        let mut total = 0;
        for i in 0..d.moves.len() {
            total += d.nodes[i];
        }
        assert_eq!(total, expected, "{fen}");
    }
}

#[test]
fn move_names_round_trip() {
    for (fen, chess960, _) in POSITIONS {
        let pos = position(fen, chess960);
        let list = MoveList::legal(&pos);
        for i in 0..list.len() {
            let m = list.get(i);
            let name = move_name(m, chess960);
            assert_eq!(parse_move(&pos, &name), m, "{name} in {fen}");
            assert_eq!(parse_move(&pos, &name.to_ascii_uppercase()), m);
        }
        assert!(parse_move(&pos, "a1a1").is_none());
        assert!(parse_move(&pos, "").is_none());
    }
}

#[test]
fn castling_and_promotion_names() {
    let fen = "r3k2r/1P6/8/8/8/8/8/R3K2R w KQkq - 0 1";
    let standard = position(fen, false);
    let chess960 = position(fen, true);
    for name in ["e1g1", "e1c1", "b7b8q", "b7a8n"] {
        assert!(!parse_move(&standard, name).is_none(), "{name}");
    }
    for name in ["e1h1", "e1a1"] {
        assert!(parse_move(&standard, name).is_none(), "{name}");
        let m = parse_move(&chess960, name);
        assert_eq!(m.kind(), CASTLING, "{name}");
        assert_eq!(move_name(m, false), if name == "e1h1" { "e1g1" } else { "e1c1" });
    }
}

#[test]
fn mate_stalemate_and_evasions() {
    // Checkmate and stalemate have no moves
    assert_eq!(perft(&mut position("7k/6Q1/6K1/8/8/8/8/8 b - - 0 1", false), 1), 0);
    assert_eq!(perft(&mut position("7k/8/6QK/8/8/8/8/8 b - - 0 1", false), 1), 0);
    // Double check: only the king moves
    let pos = position("4k3/8/8/8/1b6/8/4r3/2N1K2R w K - 0 1", false);
    let list = MoveList::legal(&pos);
    for i in 0..list.len() {
        assert_eq!(list.get(i).from_sq(), SQ_E1);
    }
    // The pawn that just moved two squares gives check and can be taken en passant
    let mut pos = position("8/8/8/2k5/8/8/3P4/4K3 w - - 0 1", false);
    pos.do_move(parse_move(&pos, "d2d4"));
    assert_eq!(pos.checkers(), 1 << 27);
    assert!(!parse_move(&pos, "c5d4").is_none());
    assert_eq!(checked_perft(&mut pos, 3), Ok(perft(&mut pos, 3)));
}

#[test]
fn keys_after_moves_equal_keys_from_scratch() {
    // A line with castling, en passant and promotion, and the same position by
    // another move order, which must have the same key
    let mut pos = position(START_FEN, false);
    for name in ["e2e4", "g8f6", "e4e5", "d7d5", "e5d6", "c7d6", "g1f3", "b8c6", "f1c4", "e7e5"] {
        let m = parse_move(&pos, name);
        assert!(!m.is_none(), "{name}");
        pos.do_move(m);
        pos.verify().unwrap();
    }
    pos.do_move(parse_move(&pos, "e1g1"));
    pos.verify().unwrap();
    let mut other = position(START_FEN, false);
    let line = ["g1f3", "b8c6", "e2e4", "g8f6", "f1c4", "d7d5", "e4d5", "e7e5", "d5d6", "c7d6"];
    for name in line {
        let m = parse_move(&other, name);
        assert!(!m.is_none(), "{name}");
        other.do_move(m);
    }
    other.do_move(parse_move(&other, "e1g1"));
    assert_eq!(pos.fen().split(' ').next(), other.fen().split(' ').next());
    assert_eq!(pos.zobrist_key(), other.zobrist_key());
}
