// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! The UCI protocol and some commands for development.

use std::borrow::Cow;
use std::fs::File;
use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::bench;
use crate::engine::{self, Engine};
use crate::memory;
use crate::movegen::MoveList;
use crate::nnue::simd::Isa;
use crate::position::{Position, square_name};
use crate::score::Score;
use crate::search::{Info, Listener};
use crate::timeman::{Limits, now};
use crate::types::*;

pub const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

const HELP: &str = "
Nayeem Chess Engine is a UCI chess engine for playing and analyzing.
It is derived from Stockfish, https://github.com/official-stockfish/Stockfish
It is released as free software licensed under the GNU GPLv3 License.
It is normally used with a graphical user interface (GUI) and implements
the Universal Chess Interface (UCI) protocol to communicate with a GUI, an API, etc.
For any further information, visit https://github.com/mnayeemdev/Nayeem-Chess-Engine#readme
or read the corresponding README.md and Copying.txt files distributed along with this program.
";

// Moves

pub fn move_name(m: Move, chess960: bool) -> String {
    if m.is_none() {
        return "(none)".into();
    }
    if m == Move::NULL {
        return "0000".into();
    }
    let (from, mut to) = (m.from_sq(), m.to_sq());
    if m.kind() == CASTLING && !chess960 {
        to = make_square(if to > from { 6 } else { 2 }, rank_of(from));
    }
    let mut s = square_name(from) + &square_name(to);
    if m.kind() == PROMOTION {
        s.push(b" pnbrqk"[m.promotion_type()] as char);
    }
    s
}

/// The legal move with this name, or `Move::NONE`.
pub fn to_move(pos: &Position, name: &str) -> Move {
    let name = name.to_ascii_lowercase();
    let list = MoveList::legal(pos);
    let found = list.as_slice().iter().find(|&&m| move_name(m, pos.is_chess960()) == name);
    found.copied().unwrap_or(Move::NONE)
}

// Output

/// The file with a copy of all input and output.
static LOG: Mutex<Option<File>> = Mutex::new(None);

fn log(prefix: &str, text: &str) {
    if let Some(file) = &mut *LOG.lock().unwrap_or_else(PoisonError::into_inner) {
        for line in text.lines() {
            // There is no good way to report that the disk is full
            let _ = writeln!(file, "{prefix} {line}");
        }
    }
}

/// Starts to write a log, or ends it if there is no name.
pub fn start_log(name: &str) {
    let file = (!name.is_empty()).then(|| {
        File::create(name).unwrap_or_else(|_| {
            eprintln!("Unable to open debug log file {name}");
            std::process::exit(1)
        })
    });
    *LOG.lock().unwrap_or_else(PoisonError::into_inner) = file;
}

/// Writes one or more lines without interruption by other threads.
pub fn say(text: &str) {
    let mut out = std::io::stdout().lock();
    // If the interface has closed the connection, the input ends as well
    let _ = out.write_all(format!("{text}\n").as_bytes()).and_then(|()| out.flush());
    log("<<", text);
}

/// Writes lines that interfaces show to the user.
pub fn say_info(text: &str) {
    let lines = text.lines().filter(|line| !line.trim().is_empty());
    let lines: Vec<String> = lines.map(|line| format!("info string {line}")).collect();
    if !lines.is_empty() {
        say(&lines.join("\n"));
    }
}

/// Writes the results of a search.
#[derive(Default)]
struct Output {
    /// Of the last report
    nodes: AtomicU64,
}

impl Listener for Output {
    fn on_no_moves(&self, score: Score) {
        say(&format!("info depth 0 score {score}"));
    }
    fn on_info(&self, i: &Info) {
        self.nodes.store(i.nodes, Relaxed);
        let mut s = format!(
            "info depth {} seldepth {} multipv {} score {}",
            i.depth, i.sel_depth, i.multi_pv, i.score
        );
        if !i.bound.is_empty() {
            s += &format!(" {}", i.bound);
        }
        if let Some(wdl) = &i.wdl {
            s += &format!(" wdl {wdl}");
        }
        s += &format!(
            " nodes {} nps {} hashfull {} tbhits {} time {} pv {}",
            i.nodes, i.nps, i.hashfull, i.tb_hits, i.time, i.pv
        );
        say(&s);
    }
    fn on_iteration(&self, depth: Depth, current: &str, number: usize) {
        say(&format!("info depth {depth} currmove {current} currmovenumber {number}"));
    }
    fn on_best_move(&self, best: &str, ponder: Option<&str>) {
        let ponder = ponder.map_or(String::new(), |m| format!(" ponder {m}"));
        say(&format!("bestmove {best}{ponder}"));
    }
    fn on_message(&self, message: &str) {
        say_info(message);
    }
}

/// Measures searches without output.
#[derive(Default)]
struct Measurement(Mutex<Totals>);

#[derive(Default)]
struct Totals {
    start: Option<Instant>,
    time: Duration,
    last_nodes: u64,
    nodes: u64,
}

impl Measurement {
    fn totals(&self) -> MutexGuard<'_, Totals> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Listener for Measurement {
    fn on_start(&self) {
        let mut t = self.totals();
        t.start = Some(Instant::now());
        t.last_nodes = 0;
    }
    fn on_info(&self, info: &Info) {
        self.totals().last_nodes = info.nodes;
    }
    fn on_best_move(&self, _: &str, _: Option<&str>) {
        let mut t = self.totals();
        let time = t.start.map_or(Duration::ZERO, |start| start.elapsed());
        t.time += time;
        t.nodes += t.last_nodes;
    }
}

// Input

/// The arguments of a command.
struct Words<'a>(&'a str);

/// The characters that separate words, the same as for `>>` in C++ (`isspace` in the C
/// locale, which the engine never changes). Unlike `char::is_ascii_whitespace` they
/// include the vertical tab.
fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\x0b' | '\x0c' | '\r')
}

impl<'a> Words<'a> {
    fn next(&mut self) -> Option<&'a str> {
        let rest = self.0.trim_start_matches(is_space);
        let end = rest.find(is_space).unwrap_or(rest.len());
        let (word, rest) = rest.split_at(end);
        self.0 = rest;
        (!word.is_empty()).then_some(word)
    }

    /// A number at the start of the next word. The rest remains, so "1.5" is the
    /// number 1 and the word ".5".
    fn number<T: TryFrom<i128>>(&mut self) -> Option<T> {
        let rest = self.0.trim_start_matches(is_space);
        let sign = rest.starts_with(['-', '+']) as usize;
        let digits = rest.bytes().skip(sign).take_while(u8::is_ascii_digit).count();
        let (number, rest) = rest.split_at(sign + digits);
        self.0 = rest;
        number.parse::<i128>().ok().and_then(|n| T::try_from(n).ok())
    }

    /// The rest of the line, for names of files that can contain spaces. Like
    /// `std::getline(is >> std::ws, rest)` in C++ it starts after the whitespace and
    /// ends before a line feed, and like Stockfish it leaves out spaces, tabs and
    /// carriage returns at the end.
    fn rest(&mut self) -> &'a str {
        let rest = self.0.trim_start_matches(is_space);
        let (line, after) = rest.split_once('\n').unwrap_or((rest, ""));
        self.0 = after;
        line.trim_end_matches([' ', '\t', '\r'])
    }
}

/// The command that is executed, for error messages.
static COMMAND: Mutex<String> = Mutex::new(String::new());

/// Without a valid position or limit, the only safe reaction is to stop.
fn critical_error(message: &str) -> ! {
    let command = COMMAND.lock().unwrap_or_else(PoisonError::into_inner).clone();
    say(&format!("info string CRITICAL ERROR: Command `{command}` failed. Reason: {message}\n"));
    std::process::exit(1)
}

fn parse_limits(words: &mut Words) -> Limits {
    // The search starts as early as possible
    let mut l = Limits { start_time: now(), ..Limits::default() };
    while let Some(word) = words.next() {
        let ok = match word {
            // Must be the last argument
            "searchmoves" => {
                while let Some(name) = words.next() {
                    l.search_moves.push(name.to_ascii_lowercase());
                }
                Some(())
            }
            "wtime" => words.number().map(|n| l.time[WHITE] = n),
            "btime" => words.number().map(|n| l.time[BLACK] = n),
            "winc" => words.number().map(|n| l.inc[WHITE] = n),
            "binc" => words.number().map(|n| l.inc[BLACK] = n),
            "movestogo" => words.number().map(|n| l.moves_to_go = n),
            "depth" => words.number().map(|n| l.depth = n),
            // Like in C++, a negative number wraps around: "-1" is no limit
            "nodes" => words
                .number::<i128>()
                .filter(|n| n.unsigned_abs() <= u64::MAX as u128)
                .map(|n| l.nodes = n as u64),
            "movetime" => words.number().map(|n| l.move_time = n),
            "mate" => words.number().map(|n| l.mate = n),
            "perft" => words.number().map(|n| l.perft = n),
            "infinite" => {
                l.infinite = true;
                Some(())
            }
            "ponder" => {
                l.ponder = true;
                Some(())
            }
            _ => Some(()),
        };
        if ok.is_none() {
            critical_error(&format!("Invalid argument for '{word}'"));
        }
    }
    // A time of zero would turn off the time management
    for t in l.time.iter_mut().chain([&mut l.move_time]) {
        if *t < 0 {
            *t = 1;
        }
    }
    l
}

fn position(engine: &mut Engine, words: &mut Words) {
    let mut fen = String::new();
    match words.next() {
        Some("startpos") => {
            fen += START_FEN;
            words.next(); // "moves"
        }
        Some("fen") => {
            while let Some(word) = words.next().filter(|&word| word != "moves") {
                fen += word;
                fen.push(' ');
            }
        }
        _ => return,
    }
    let moves: Vec<&str> = std::iter::from_fn(|| words.next()).collect();
    if let Err(e) = engine.set_position(&fen, &moves) {
        critical_error(&e.0);
    }
}

fn set_option(engine: &mut Engine, words: &mut Words) {
    let (name, value) = option_name_and_value(words);
    engine.set_option(&name, value);
}

/// The name, whose words are separated by one space, and the value, the rest of
/// the line, in which spaces are significant, for example in paths.
fn option_name_and_value<'a>(words: &mut Words<'a>) -> (String, &'a str) {
    words.next(); // "name"
    let name: Vec<&str> = std::iter::from_fn(|| words.next().filter(|&w| w != "value")).collect();
    (name.join(" "), words.rest())
}

fn perft(engine: &Engine, depth: Depth) -> u64 {
    let list = engine.perft(depth).unwrap_or_else(|e| critical_error(&e.0));
    let chess960 = engine.position().is_chess960();
    for &(m, n) in &list {
        say(&format!("{}: {n}", move_name(m, chess960)));
    }
    let nodes = list.iter().map(|x| x.1).sum();
    say(&format!("\nNodes searched: {nodes}\n"));
    nodes
}

fn evaluate(engine: &Engine) {
    let text = engine.trace_eval().unwrap_or_else(|e| critical_error(&e.0));
    say(&format!("\n{text}"));
}

/// Searches a list of positions. With one thread, the number of nodes identifies
/// the behaviour of a version.
fn run_bench(engine: &mut Engine, words: &mut Words) {
    let commands = bench::bench_commands(&engine.fen(), std::iter::from_fn(|| words.next()));
    let count = commands.iter().filter(|c| c.starts_with("go ") || *c == "eval").count();
    let output = Arc::new(Output::default());
    let usual = std::mem::replace(&mut engine.listener, output.clone());
    let mut start = Instant::now();
    let (mut number, mut nodes) = (0, 0);
    for command in &commands {
        let mut words = Words(command);
        match words.next() {
            Some(word @ ("go" | "eval")) => {
                number += 1;
                eprintln!("\nPosition: {number}/{count} ({})", engine.fen());
                if word == "eval" {
                    evaluate(engine);
                    continue;
                }
                let limits = parse_limits(&mut words);
                if limits.perft != 0 {
                    nodes += perft(engine, limits.perft);
                } else {
                    output.nodes.store(0, Relaxed);
                    engine.go(limits);
                    engine.wait();
                    nodes += output.nodes.load(Relaxed);
                }
            }
            Some("setoption") => set_option(engine, &mut words),
            Some("position") => position(engine, &mut words),
            Some("ucinewgame") => {
                engine.new_game();
                start = Instant::now();
            }
            _ => {}
        }
    }
    engine.listener = usual;
    let elapsed = start.elapsed().as_millis() as u64 + 1;
    eprintln!(
        "\n===========================\n\
         Total time (ms) : {elapsed}\n\
         Nodes searched  : {nodes}\n\
         Nodes/second    : {}",
        1000 * nodes / elapsed
    );
}

/// Measures the speed in conditions like in long games with many threads.
fn run_speedtest(engine: &mut Engine, words: &mut Words) {
    const WARMUP_POSITIONS: usize = 3;
    let setup = bench::SpeedTest::new([words.number(), words.number(), words.number()]);
    let count = setup.commands.iter().filter(|c| c.starts_with("go ")).count();

    let usual = std::mem::replace(&mut engine.listener, Arc::new(Measurement::default()));
    engine.quiet = true;
    engine.set_option("Threads", &setup.threads.to_string());
    engine.set_option("Hash", &setup.hash.to_string());
    engine.set_option("UCI_Chess960", "false");

    let run = |engine: &mut Engine, what: &str, limit: usize, after: &mut dyn FnMut(&Engine)| {
        let mut number = 0;
        for command in &setup.commands {
            let mut words = Words(command);
            match words.next() {
                Some("go") => {
                    number += 1;
                    eprint!("\r{what} {number}/{limit}");
                    engine.go(parse_limits(&mut words));
                    engine.wait();
                    after(engine);
                }
                Some("position") => position(engine, &mut words),
                _ => engine.new_game(),
            }
            if number == limit {
                break;
            }
        }
        eprintln!();
    };
    run(engine, "Warmup position", WARMUP_POSITIONS, &mut |_| {});

    // The hash table filled by a single search and by all searches of a game
    let mut single = Vec::new();
    let mut game = Vec::new();
    let measurement = Arc::new(Measurement::default());
    engine.listener = measurement.clone();
    engine.new_game();
    run(engine, "Position", count, &mut |engine| {
        single.push(engine.hashfull(0));
        game.push(engine.hashfull(999));
    });
    engine.listener = usual;
    engine.quiet = false;

    let summary = |values: &[usize]| {
        let max = values.iter().max().copied().unwrap_or(0);
        format!("{max}, {}", values.iter().sum::<usize>() / values.len().max(1))
    };
    let totals = measurement.totals();
    let time = (totals.time.as_millis() as u64).max(1);
    eprintln!(
        "===========================\n\
         Version                    : {}{}\n\
         Large pages                : {}\n\
         User invocation            : speedtest {}\n\
         Filled invocation          : speedtest {} {} {}\n\
         Available processors       : {}\n\
         Thread count               : {}\n\
         Thread binding             : none\n\
         TT size [MiB]              : {}\n\
         Hash max, avg [per mille]  : \n    \
             single search          : {}\n    \
             single game            : {}\n\
         Total nodes searched       : {}\n\
         Total search time [s]      : {}\n\
         Nodes/second               : {}",
        engine::name(),
        compiler_info(),
        if memory::has_large_pages() { "yes" } else { "no" },
        setup.invocation,
        setup.threads,
        setup.hash,
        setup.seconds,
        engine::processors(),
        setup.threads,
        setup.hash,
        summary(&single),
        summary(&game),
        totals.nodes,
        time as f64 / 1000.0,
        1000 * totals.nodes / time
    );
}

fn compiler_info() -> String {
    let features = [
        ("SSE41", cfg!(target_feature = "sse4.1")),
        ("POPCNT", cfg!(target_feature = "popcnt")),
        ("AVX2", cfg!(target_feature = "avx2")),
        ("BMI2", cfg!(target_feature = "bmi2")),
        ("AVXVNNI", cfg!(target_feature = "avxvnni")),
        ("DEBUG", cfg!(debug_assertions)),
    ];
    let features: String = features.iter().filter(|f| f.1).map(|f| format!(" {}", f.0)).collect();
    format!(
        "\nCompiled by                : {} for {}\n\
         Compilation settings       : 64bit{features}\n\
         Instructions for the NNUE  : {}\n\
         Source                     : {} {}",
        env!("NAYEEM_RUSTC"),
        env!("NAYEEM_TARGET"),
        Isa::detect().name(),
        env!("CARGO_PKG_VERSION"),
        env!("NAYEEM_COMMIT")
    )
}

/// Executes a command. Returns false if it was "quit".
fn execute(engine: &mut Engine, command: &str) -> bool {
    *COMMAND.lock().unwrap_or_else(PoisonError::into_inner) = command.into();
    let mut words = Words(command);
    let Some(word) = words.next() else { return true };
    match word {
        "quit" => {
            engine.stop();
            return false;
        }
        "stop" => engine.stop(),
        // The user has played the expected move, so the time runs from now on
        "ponderhit" => engine.ponderhit(),
        "uci" => {
            let (name, authors) = (engine::name(), engine::authors());
            say(&format!("id name {name}\nid author {authors}\n{}", engine.options));
            say("uciok");
        }
        "isready" => say("readyok"),
        "ucinewgame" => engine.new_game(),
        "setoption" => set_option(engine, &mut words),
        "position" => position(engine, &mut words),
        "go" => {
            say_info(&engine::processor_information());
            say_info(&engine.thread_information());
            let limits = parse_limits(&mut words);
            if limits.perft != 0 {
                perft(engine, limits.perft);
            } else {
                engine.go(limits);
            }
        }

        // Not part of the protocol
        "flip" => engine.flip().unwrap_or_else(|e| critical_error(&e.0)),
        "bench" => run_bench(engine, &mut words),
        "speedtest" => run_speedtest(engine, &mut words),
        "d" => say(&engine.show_position()),
        "eval" => evaluate(engine),
        "compiler" => say(&format!("{}\n", compiler_info())),
        "export_net" => {
            let file = words.rest();
            say(&engine.export_network(Some(file).filter(|f| !f.is_empty())));
        }
        "help" | "--help" | "license" | "--license" => say(HELP),
        _ if word.starts_with('#') => {}
        _ => say(&format!("Unknown command: '{command}'. Type help for more information.")),
    }
    true
}

/// Reads and executes commands until "quit" or the end of the input. If there
/// are arguments, they are the only command.
pub fn run() {
    use_utf8();
    say(&format!("{} by {}", engine::name(), engine::authors()));
    let mut engine = Engine::new(Arc::new(Output::default()));

    let arguments: Vec<String> =
        std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    if !arguments.is_empty() {
        execute(&mut engine, &arguments.join(" "));
        return engine.wait();
    }
    let mut input = std::io::stdin().lock();
    let mut line = Vec::new();
    loop {
        line.clear();
        if !matches!(input.read_until(b'\n', &mut line), Ok(1..)) {
            line = b"quit".into();
        }
        let command = decode(&line);
        let command = command.trim_end_matches(['\r', '\n']);
        log(">>", command);
        if !execute(&mut engine, command) {
            return engine.wait();
        }
    }
}

/// The text of a command. Old programs on Windows, for example Arena, do not
/// send names of files in UTF-8 but in the code page of the system.
fn decode(line: &[u8]) -> Cow<'_, str> {
    #[cfg(windows)]
    if std::str::from_utf8(line).is_err() {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn MultiByteToWideChar(
                code_page: u32,
                flags: u32,
                bytes: *const u8,
                bytes_len: i32,
                wide: *mut u16,
                wide_len: i32,
            ) -> i32;
        }
        const CP_ACP: u32 = 0;
        // A code page has at most one UTF-16 unit for a byte
        let mut wide = vec![0; line.len()];
        if let Ok(len) = i32::try_from(line.len()) {
            // SAFETY: Both pointers are valid for the given lengths.
            let n = unsafe {
                MultiByteToWideChar(CP_ACP, 0, line.as_ptr(), len, wide.as_mut_ptr(), len)
            };
            if n > 0 {
                return String::from_utf16_lossy(&wide[..n as usize]).into();
            }
        }
    }
    String::from_utf8_lossy(line)
}

/// Tells the console of Windows which encoding is used.
fn use_utf8() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            safe fn SetConsoleCP(code_page: u32) -> i32;
            safe fn SetConsoleOutputCP(code_page: u32) -> i32;
        }
        const UTF8: u32 = 65001;
        SetConsoleCP(UTF8);
        SetConsoleOutputCP(UTF8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_end_at_the_first_other_character() {
        let mut words = Words("  12 -5 1.5 x 99999999999");
        assert_eq!(words.number::<i32>(), Some(12));
        assert_eq!(words.number::<i32>(), Some(-5));
        assert_eq!(words.number::<i32>(), Some(1));
        assert_eq!(words.next(), Some(".5"));
        assert_eq!(words.number::<i32>(), None);
        assert_eq!(words.next(), Some("x"));
        assert_eq!(words.number::<i32>(), None);
        assert_eq!(words.next(), None);
        // A vertical tab separates numbers as in C++, for example in "go depth<VT>5"
        assert_eq!(Words("\x0b12\x0b").number::<i32>(), Some(12));
    }

    #[test]
    fn the_rest_keeps_inner_spaces() {
        let mut words = Words("export_net  my  exported net.nnue \t\r");
        assert_eq!(words.next(), Some("export_net"));
        assert_eq!(words.rest(), "my  exported net.nnue");
        assert_eq!(words.rest(), "");
        for empty in ["", "   ", " \t\r", "\x0b\x0c\n"] {
            assert_eq!(Words(empty).rest(), "", "{empty:?}");
        }
        assert_eq!(Words("\x0b a b\x0b").rest(), "a b\x0b");
        let mut words = Words(" first line \n second");
        assert_eq!(words.rest(), "first line");
        assert_eq!(words.next(), Some("second"));
    }

    #[test]
    fn option_values_keep_inner_spaces() {
        for (command, name, value) in [
            ("name SyzygyPath value chess  nets/syzygy", "SyzygyPath", "chess  nets/syzygy"),
            ("name NumaPolicy value a  b \t", "NumaPolicy", "a  b"),
            (
                "  name  Debug  Log File   value  \t log  file.txt\r",
                "Debug Log File",
                "log  file.txt",
            ),
            ("name EvalFile value \t ", "EvalFile", ""),
            ("name Clear Hash", "Clear Hash", ""),
            ("name MultiPV value 3", "MultiPV", "3"),
            ("name NumaPolicy value\x0bz", "NumaPolicy", "z"),
            ("\x0bname\x0bMultiPV\x0cvalue\x0b2", "MultiPV", "2"),
        ] {
            let (n, v) = option_name_and_value(&mut Words(command));
            assert_eq!((n.as_str(), v), (name, value), "{command:?}");
        }
    }

    #[test]
    fn limits() {
        let l = parse_limits(&mut Words("wtime -7 btime 5 depth 3 ponder searchmoves E2E4 d2d4"));
        assert_eq!((l.time, l.depth, l.ponder, l.infinite), ([1, 5], 3, true, false));
        assert_eq!(l.search_moves, ["e2e4", "d2d4"]);
    }

    #[test]
    fn move_names() {
        let fen = "r3k2r/1P6/8/8/8/8/8/R3K2R w KQkq - 0 1 ";
        for chess960 in [false, true] {
            let pos = Position::from_fen(fen, chess960).unwrap();
            for name in ["e1g1", "e1c1", "e1h1", "e1a1"] {
                let expected = chess960 == ["e1h1", "e1a1"].contains(&name);
                assert_eq!(to_move(&pos, name).kind() == CASTLING, expected);
            }
            for name in ["b7a8q", "B7B8N", "b7b8r", "b7b8b"] {
                let m = to_move(&pos, name);
                assert_eq!(move_name(m, chess960), name.to_ascii_lowercase());
            }
            assert!(to_move(&pos, "b7b8").is_none());
        }
    }
}
