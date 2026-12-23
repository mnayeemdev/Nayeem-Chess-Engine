// Nayeem Chess Engine, Rattle dialect prototype. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! The perft program of the prototype. It reads commands from standard input
//! and answers as the C++ engine does:
//!
//! - `position startpos|fen <FEN> [moves <move>...]`
//! - `go perft <depth>`: one line `<move>: <count>` for each legal move, an
//!   empty line, `Nodes searched: <total>` and another empty line
//! - `setoption name UCI_Chess960 value true|false`
//! - `d`: the board, its FEN, key and checking pieces
//! - `verify <depth>`: perft with all checks of `checked_perft` at every node
//! - `uci`, `isready`, `ucinewgame` and `quit`
//!
//! Written in the subset of Rust that Rattle's Rust dialect accepts. Not
//! compiled by Rattle; checked with rustc only.

use std::io;

use board::bitboard::*;
use board::types::*;
use movegen::{checked_perft, divide, move_name, parse_move};
use position::{Position, START_FEN, square_name};

fn is_space(c: u8) -> bool {
    c == b' ' || (c >= 9 && c <= 13)
}

/// The words of a line. They end at ASCII whitespace, so each slice starts
/// and ends on a character boundary.
fn words_of(line: &str) -> Vec<&str> {
    let bytes = line.as_bytes();
    let mut words = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && is_space(bytes[i]) {
            i += 1;
        }
        let start = i;
        while i < bytes.len() && !is_space(bytes[i]) {
            i += 1;
        }
        if i > start {
            words.push(&line[start..i]);
        }
    }
    words
}

fn lowercase(text: &str) -> String {
    let mut lower = String::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        lower.push(if c >= b'A' && c <= b'Z' { (c + 32) as char } else { c as char });
        i += 1;
    }
    lower
}

/// A depth of 1 to 1000, or 0 if the word is not one.
fn parse_depth(word: &str) -> i32 {
    let bytes = word.as_bytes();
    if bytes.is_empty() || bytes.len() > 4 {
        return 0;
    }
    let mut depth = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] < b'0' || bytes[i] > b'9' {
            return 0;
        }
        depth = depth * 10 + (bytes[i] - b'0') as i32;
        i += 1;
    }
    if depth > 1000 { 0 } else { depth }
}

fn hex16(k: Key) -> String {
    let digits = b"0123456789ABCDEF";
    let mut s = String::new();
    let mut shift = 64;
    while shift > 0 {
        shift -= 4;
        s.push(digits[((k >> shift) & 15) as usize] as char);
    }
    s
}

/// Without a valid position, the only safe reaction is to stop, as the C++
/// engine does.
fn critical_error(line: &str, reason: &str) -> ! {
    println!("info string CRITICAL ERROR: Command `{}` failed. Reason: {}", line.trim(), reason);
    println!();
    std::process::exit(1)
}

fn position_command(pos: &mut Position, words: &[&str], chess960: bool, line: &str) {
    let mut fen = String::new();
    let mut i = 1;
    if i < words.len() && words[i] == "startpos" {
        fen.push_str(START_FEN);
        // Skips "moves"
        i += 2;
    } else if i < words.len() && words[i] == "fen" {
        i += 1;
        while i < words.len() && words[i] != "moves" {
            fen.push_str(words[i]);
            fen.push(' ');
            i += 1;
        }
        i += 1;
    } else {
        return;
    }
    let mut next = Position::new();
    if let Err(e) = next.set(&fen, chess960) {
        critical_error(line, &e);
    }
    while i < words.len() {
        let m = parse_move(&next, words[i]);
        if m.is_none() {
            critical_error(line, &format!("Illegal move: {}", words[i]));
        }
        next.do_move(m);
        i += 1;
    }
    *pos = next;
}

fn setoption(words: &[&str], chess960: &mut bool) {
    let mut name = String::new();
    let mut value = String::new();
    // Skips "name"
    let mut i = 2;
    while i < words.len() && words[i] != "value" {
        if !name.is_empty() {
            name.push(' ');
        }
        name.push_str(words[i]);
        i += 1;
    }
    i += 1;
    while i < words.len() {
        if !value.is_empty() {
            value.push(' ');
        }
        value.push_str(words[i]);
        i += 1;
    }
    if lowercase(&name) == "uci_chess960" {
        *chess960 = lowercase(&value) == "true";
    } else {
        println!("No such option: {}", name);
    }
}

/// A copy of the position without the previous moves, as the C++ engine
/// takes for perft.
fn fresh(pos: &Position, chess960: bool, line: &str) -> Position {
    let mut copy = Position::new();
    if let Err(e) = copy.set(&pos.fen(), chess960) {
        critical_error(line, &e);
    }
    copy
}

fn go(pos: &Position, words: &[&str], chess960: bool, line: &str) {
    let mut depth = 0;
    let mut i = 1;
    while i + 1 < words.len() {
        if words[i] == "perft" {
            depth = parse_depth(words[i + 1]);
        }
        i += 1;
    }
    if depth <= 0 {
        println!(
            "info string This prototype only runs \"go perft <depth>\", with a depth of 1 to 1000"
        );
        return;
    }
    let mut copy = fresh(pos, chess960, line);
    let counts = divide(&mut copy, depth);
    let mut total = 0;
    let mut i = 0;
    while i < counts.moves.len() {
        println!("{}: {}", move_name(counts.moves.get(i), chess960), counts.nodes[i]);
        total += counts.nodes[i];
        i += 1;
    }
    println!();
    println!("Nodes searched: {}", total);
    println!();
}

fn verify(pos: &Position, words: &[&str], chess960: bool, line: &str) {
    let depth = if words.len() > 1 { parse_depth(words[1]) } else { 0 };
    if depth <= 0 {
        println!("info string Usage: verify <depth>, with a depth of 1 to 1000");
        return;
    }
    let mut copy = fresh(pos, chess960, line);
    match checked_perft(&mut copy, depth) {
        Ok(nodes) => println!("Verified nodes: {}", nodes),
        Err(e) => println!("Verification failed: {}", e),
    }
}

/// The text of the command "d", in the C++ engine's format.
fn show(pos: &Position) {
    let pieces = b" PNBRQK  pnbrqk ";
    let line = " +---+---+---+---+---+---+---+---+";
    println!();
    println!("{}", line);
    let mut rank = 8;
    while rank > 0 {
        rank -= 1;
        let mut row = String::new();
        let mut file = 0;
        while file < 8 {
            row.push_str(" | ");
            row.push(pieces[pos.piece_on(make_square(file, rank))] as char);
            file += 1;
        }
        println!("{} | {}", row, rank + 1);
        println!("{}", line);
    }
    println!("   a   b   c   d   e   f   g   h");
    println!();
    println!("Fen: {}", pos.fen());
    println!("Key: {}", hex16(pos.key()));
    let mut checkers = String::new();
    let mut b = pos.checkers();
    while b != 0 {
        checkers.push_str(&square_name(pop_lsb(&mut b)));
        checkers.push(' ');
    }
    println!("Checkers: {}", checkers);
}

fn main() {
    println!(
        "Nayeem Rattle prototype (perft only), based on Stockfish by the Stockfish developers (see AUTHORS file)"
    );
    let mut pos = Position::new();
    if let Err(e) = pos.set(START_FEN, false) {
        critical_error("", &e);
    }
    let mut chess960 = false;
    let stdin = io::stdin();
    let mut line = String::new();
    loop {
        line.clear();
        match stdin.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let words = words_of(&line);
        if words.is_empty() {
            continue;
        }
        let command = words[0];
        if command == "quit" {
            break;
        } else if command == "uci" {
            println!("id name Nayeem Rattle prototype (perft only)");
            println!("option name UCI_Chess960 type check default false");
            println!("uciok");
        } else if command == "isready" {
            println!("readyok");
        } else if command == "ucinewgame" {
        } else if command == "position" {
            position_command(&mut pos, &words, chess960, &line);
        } else if command == "setoption" {
            setoption(&words, &mut chess960);
        } else if command == "go" {
            go(&pos, &words, chess960, &line);
        } else if command == "d" {
            show(&pos);
        } else if command == "verify" {
            verify(&pos, &words, chess960, &line);
        } else {
            println!("Unknown command: '{}'. Type help for more information.", line.trim());
        }
    }
}
