// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2027 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Tests that involve several modules. The comparison with the C++ engine is
//! in `tests/differential.py`.

use std::sync::LazyLock;

use crate::evaluate;
use crate::movegen::MoveList;
use crate::nnue::Network;
use crate::nnue::accumulator::{AccumulatorCaches, AccumulatorStack};
use crate::nnue::simd::Isa;
use crate::perft::perft;
use crate::position::Position;
use crate::types::*;
use crate::uci::{START_FEN, move_name, to_move};

const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1 ";
/// Positions with different kinds of moves, for games in both variants
const FENS: [(&str, bool); 6] = [
    (START_FEN, false),
    (KIWIPETE, false),
    ("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1 ", false),
    ("8/PPP4k/8/8/8/8/4Kppp/8 w - - 0 1 ", false),
    ("1rqbkrbn/1ppppp1p/1n6/p1N3p1/8/2P4P/PP1PPPP1/1RQBKRBN w FBfb - 0 9 ", true),
    ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1 ", false),
];

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % n
    }
}

fn network(isa: Isa) -> Box<Network> {
    static FILE: LazyLock<Vec<u8>> =
        LazyLock::new(|| std::fs::read(env!("NAYEEM_NET")).expect("network"));
    Network::parse_for(&FILE, isa).expect("valid network")
}

/// The variants that this processor can run.
fn variants() -> Vec<Isa> {
    let all = [Isa::Scalar, Isa::Ssse3, Isa::Avx2, Isa::AvxVnni];
    all.into_iter().filter(|&isa| isa <= Isa::detect()).collect()
}

fn play(pos: &mut Position, moves: &str) {
    for name in moves.split_whitespace() {
        let m = to_move(pos, name);
        assert!(m.is_some(), "{name} in {}", pos.fen());
        pos.do_move(m);
    }
}

/// Makes and takes back random moves with accumulators that are only brought up
/// to date sometimes, and compares them with a computation from the start.
#[test]
fn incremental_evaluation_equals_full_refresh() {
    for isa in variants() {
        let net = network(isa);
        let mut caches = AccumulatorCaches::new(&net);
        let mut rng = Rng(0x1234567 + isa as u64);
        let mut compared = 0;
        for game in 0..if cfg!(debug_assertions) { 12 } else { 60 } {
            let (fen, chess960) = FENS[game % FENS.len()];
            let mut pos = Position::from_fen(fen, chess960).unwrap();
            let mut stack = AccumulatorStack::new();
            stack.reset();
            let mut moves: Vec<Move> = Vec::new();
            let mut undone = None;
            for _ in 0..200 {
                let list = MoveList::legal(&pos);
                let back = !moves.is_empty() && rng.below(4) == 0;
                if back || list.is_empty() || moves.len() > 100 {
                    let Some(m) = moves.pop() else { break };
                    pos.undo_move(m);
                    stack.pop();
                    undone = Some(m);
                } else {
                    // Often the move just taken back, whose accumulator may still be there
                    let m = match undone.take() {
                        Some(m) if rng.below(2) == 0 => m,
                        _ => list.as_slice()[rng.below(list.len())],
                    };
                    let gives_check = pos.gives_check(m);
                    let dirties = stack.push(&pos);
                    pos.do_move_tracked(m, gives_check, dirties, |_, _, _| ());
                    moves.push(m);
                }
                if pos.checkers() == 0 && rng.below(3) == 0 {
                    let (all, stack_index) = net.evaluate_all(&pos);
                    let value = net.evaluate(&pos, &mut stack, &mut caches);
                    assert_eq!(value, all[stack_index], "{isa:?} {}", pos.fen());
                    compared += 1;
                }
            }
        }
        assert!(compared > 300, "{compared}");
    }
}

/// An accumulator that is still on the stack is used again when the same position is reached
/// at the same height of the stack, and only then.
#[test]
fn accumulators_on_the_stack_are_reused() {
    let net = network(Isa::detect());
    let mut caches = AccumulatorCaches::new(&net);
    for (fen, chess960) in FENS {
        let mut pos = Position::from_fen(fen, chess960).unwrap();
        let mut stack = AccumulatorStack::new();
        assert_eq!(stack.latest_computed(), [false, false]);
        if pos.checkers() == 0 {
            net.evaluate(&pos, &mut stack, &mut caches);
            assert_eq!(stack.latest_computed(), [true, true]);
            stack.reset();
            assert_eq!(stack.latest_computed(), [false, false]);
        }
        let make = |pos: &mut Position, stack: &mut AccumulatorStack, m: Move| {
            let gives_check = pos.gives_check(m);
            let dirties = stack.push(pos);
            pos.do_move_tracked(m, gives_check, dirties, |_, _, _| ());
        };
        let list = MoveList::legal(&pos);
        let mut previous: Option<Move> = None;
        for &m in list.as_slice() {
            make(&mut pos, &mut stack, m);
            let in_check = pos.checkers() != 0;
            let value = (!in_check).then(|| net.evaluate(&pos, &mut stack, &mut caches));
            pos.undo_move(m);
            stack.pop();
            let Some(value) = value else { continue };
            // The previous move was evaluated at this ply, but m since then
            if let Some(p) = previous {
                make(&mut pos, &mut stack, p);
                assert_eq!(stack.latest_computed(), [false, false], "{}", move_name(p, chess960));
                pos.undo_move(p);
                stack.pop();
            }
            // That one was not evaluated, so m is still there
            make(&mut pos, &mut stack, m);
            assert_eq!(stack.latest_computed(), [true, true], "{}", move_name(m, chess960));
            assert_eq!(net.evaluate(&pos, &mut stack, &mut caches), value);
            let (all, stack_index) = net.evaluate_all(&pos);
            assert_eq!(value, all[stack_index], "{}", pos.fen());
            pos.undo_move(m);
            stack.pop();
            previous = Some(m);
        }
    }
}

/// The vector code must give the same results as the portable code.
#[test]
fn all_variants_of_the_network_agree() {
    let networks: Vec<_> = variants().into_iter().map(network).collect();
    let mut rng = Rng(77);
    for (fen, chess960) in FENS {
        let mut pos = Position::from_fen(fen, chess960).unwrap();
        for _ in 0..40 {
            let expected = networks[0].evaluate_all(&pos);
            assert_eq!(expected.0.len(), 92);
            for net in &networks[1..] {
                assert_eq!(net.evaluate_all(&pos), expected, "{:?} {}", net.isa(), pos.fen());
            }
            let list = MoveList::legal(&pos);
            if list.is_empty() {
                break;
            }
            pos.do_move(list.as_slice()[rng.below(list.len())]);
        }
    }
}

#[test]
fn damaged_networks_are_rejected() {
    let file = std::fs::read(env!("NAYEEM_NET")).unwrap();
    assert!(Network::parse(&[]).is_none());
    assert!(Network::parse(&file[..1000]).is_none());
    assert!(Network::parse(&file[..file.len() - 1]).is_none());
    let mut longer = file.clone();
    longer.push(0);
    assert!(Network::parse(&longer).is_none());
    let mut other = file;
    other[5] ^= 1;
    assert!(Network::parse(&other).is_none());
}

#[test]
fn evaluation_is_symmetric() {
    let net = network(Isa::detect());
    for (fen, chess960) in FENS {
        let mut pos = Position::from_fen(fen, chess960).unwrap();
        // The search never evaluates positions in check
        if pos.checkers() != 0 {
            continue;
        }
        let mut value = || {
            let mut caches = AccumulatorCaches::new(&net);
            let v = evaluate::evaluate(&net, &pos, &mut AccumulatorStack::new(), &mut caches);
            let flipped = pos.flipped_fen() + " ";
            pos.set(&flipped, chess960).unwrap();
            v
        };
        assert_eq!(value(), value(), "{fen}");
    }
}

#[test]
fn perft_suite() {
    for (fen, chess960, depth, nodes) in [
        (START_FEN, false, 4, 197281),
        (KIWIPETE, false, 3, 97862),
        ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1 ", false, 4, 43238),
        ("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1 ", false, 3, 9467),
        ("rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8 ", false, 3, 62379),
        ("1rqbkrbn/1ppppp1p/1n6/p1N3p1/8/2P4P/PP1PPPP1/1RQBKRBN w FBfb - 0 9 ", true, 3, 14569),
    ] {
        let mut pos = Position::from_fen(fen, chess960).unwrap();
        let before = pos.fen();
        assert_eq!(perft(&mut pos, depth), nodes, "{fen}");
        assert_eq!(pos.fen(), before);
    }
}

/// Moves restore the position when they are taken back, and a position from a
/// FEN has the same keys as one reached by moves.
#[test]
fn moves_and_keys() {
    let mut rng = Rng(99);
    for (fen, chess960) in FENS {
        let mut pos = Position::from_fen(fen, chess960).unwrap();
        for _ in 0..120 {
            let list = MoveList::legal(&pos);
            for &m in list.as_slice() {
                let before = (pos.fen(), pos.key(), pos.pawn_key(), pos.material_key());
                pos.do_move(m);
                let text = pos.fen();
                let fresh = Position::from_fen(&(text.clone() + " "), chess960).unwrap();
                assert_eq!(fresh.fen(), text);
                let keys = |p: &Position| {
                    let non_pawn = [WHITE, BLACK].map(|c| p.non_pawn_key(c));
                    (p.key(), p.pawn_key(), p.material_key(), p.minor_piece_key(), non_pawn)
                };
                assert_eq!(keys(&fresh), keys(&pos), "{text}");
                assert_eq!(fresh.checkers(), pos.checkers(), "{text}");
                pos.undo_move(m);
                assert_eq!(
                    (pos.fen(), pos.key(), pos.pawn_key(), pos.material_key()),
                    before,
                    "{} in {}",
                    move_name(m, chess960),
                    before.0
                );
            }
            if list.is_empty() {
                break;
            }
            pos.do_move(list.as_slice()[rng.below(list.len())]);
        }
    }
}

/// The key that the search derives without making the move is the key after the move, also
/// near the counts of the 50 move rule at which the key changes.
#[test]
fn key_after_a_move() {
    let mut rng = Rng(5);
    let ep = ("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1 ", false);
    // Rooks in their corners with and without castling rights: captures of a rook that still
    // has its right, and rook and king moves after the rights are gone
    let corners = ("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1 ", false);
    let no_rights = ("r3k2r/8/8/8/8/8/8/R3K2R w - - 0 1 ", false);
    for (fen, chess960) in FENS.into_iter().chain([ep, corners, no_rights]) {
        for rule50 in [0, 12, 13, 14, 20, 21, 22, 29, 30] {
            let mut fields: Vec<&str> = fen.split_whitespace().collect();
            let count = rule50.to_string();
            fields[4] = &count;
            let mut pos = Position::from_fen(&(fields.join(" ") + " "), chess960).unwrap();
            for _ in 0..if cfg!(debug_assertions) { 8 } else { 40 } {
                let list = MoveList::legal(&pos);
                for &m in list.as_slice() {
                    let before = (pos.fen(), pos.key());
                    let key = pos.key_after(m);
                    assert_eq!((pos.fen(), pos.key()), before);
                    pos.do_move(m);
                    assert_eq!(key, pos.key(), "{} in {}", move_name(m, chess960), before.0);
                    pos.undo_move(m);
                }
                if list.is_empty() {
                    break;
                }
                pos.do_move(list.as_slice()[rng.below(list.len())]);
            }
        }
    }
}

/// Blockers, pinners and check squares, computed when they are needed, are those of the
/// position, also after moves were made and taken back in between.
#[test]
fn check_info_on_demand() {
    let mut rng = Rng(11);
    for (fen, chess960) in FENS {
        let mut pos = Position::from_fen(fen, chess960).unwrap();
        let mut moves: Vec<Move> = Vec::new();
        for _ in 0..if cfg!(debug_assertions) { 60 } else { 400 } {
            let list = MoveList::legal(&pos);
            let fresh = Position::from_fen(&(pos.fen() + " "), chess960).unwrap();
            fresh.ensure_check_info();
            for c in [WHITE, BLACK] {
                assert_eq!(pos.blockers_for_king(c), fresh.blockers_for_king(c), "{}", pos.fen());
                assert_eq!(pos.pinners(c), fresh.pinners(c), "{}", pos.fen());
            }
            for pt in PAWN..=KING {
                assert_eq!(pos.check_squares(pt), fresh.check_squares(pt), "{}", pos.fen());
            }
            if pos.checkers() == 0 && rng.below(8) == 0 {
                // A null move and back
                pos.do_null_move();
                let _ = MoveList::legal(&pos);
                pos.undo_null_move();
            } else if list.is_empty()
                || moves.len() > 60
                || (!moves.is_empty() && rng.below(3) == 0)
            {
                let Some(m) = moves.pop() else { break };
                pos.undo_move(m);
            } else {
                let m = list.as_slice()[rng.below(list.len())];
                pos.do_move(m);
                moves.push(m);
            }
        }
    }
}

#[test]
fn draws() {
    let mut pos = Position::from_fen(START_FEN, false).unwrap();
    play(&mut pos, "g1f3 g8f6 f3g1 f6g8");
    // Within the search a second occurrence counts, in the game only a third
    assert!(pos.is_draw(5) && !pos.is_draw(4) && !pos.is_draw(0) && pos.has_repeated());
    play(&mut pos, "g1f3 g8f6 f3g1 f6g8");
    assert!(pos.is_draw(0));

    let mut pos = Position::from_fen("4k3/8/8/8/8/8/8/R3K3 w - - 98 80 ", false).unwrap();
    play(&mut pos, "a1a2");
    assert!(!pos.is_draw(0));
    play(&mut pos, "e8d8");
    assert!(pos.is_draw(0));

    // Mate has priority over the 50 move rule
    let mut pos = Position::from_fen("7k/8/6K1/8/8/8/8/R7 w - - 99 80 ", false).unwrap();
    play(&mut pos, "a1a8");
    assert!(pos.rule50_count() == 100 && !pos.is_draw(0));
    assert!(MoveList::legal(&pos).is_empty());
}
