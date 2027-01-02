// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2027 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! The engine: position, options, memory and threads, without a protocol.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::book::Book;
use crate::evaluate;
use crate::history::SharedHistories;
use crate::movegen::MoveList;
use crate::nnue::{self, Network};
use crate::options::{Change, Options};
use crate::perft;
use crate::position::{Position, PositionError};
use crate::search::{HIGHEST_ELO, LOWEST_ELO, Listener, RootMove};
use crate::syzygy::{self, Tables};
use crate::thread::{SearchOptions, SearchSetup, ThreadPool};
use crate::timeman::{Limits, TimeOptions};
use crate::tt::TranspositionTable;
use crate::types::*;
use crate::uci::{START_FEN, say, say_info, to_move};

const AUTHORS: &str =
    "Mohamed Nayeem, based on Stockfish by the Stockfish developers (see AUTHORS file)";
const MAX_HASH_MB: i64 = 33554432;

/// The network that is built into the program.
static EMBEDDED_NETWORK: &[u8] = include_bytes!(env!("NAYEEM_NET"));

/// Name of the engine, with the version of `Cargo.toml`. Versions that are not a release say so
/// with a suffix such as `-dev`.
pub fn name() -> String {
    concat!("Nayeem ", env!("CARGO_PKG_VERSION"), " Chess Engine").to_string()
}

pub fn authors() -> &'static str {
    AUTHORS
}

/// The number of threads that the system can run at the same time.
pub fn processors() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

pub fn max_threads() -> i64 {
    (4 * processors() as i64).max(1024)
}

pub fn max_hash() -> i64 {
    MAX_HASH_MB
}

pub fn processor_information() -> String {
    format!("Available processors: {}", processors())
}

/// Whether the value is a name, or a list of processors for each node, such as
/// "0-7,16-23:8-15,24-31".
fn is_numa_policy(policy: &str, processors: usize) -> bool {
    if ["auto", "system", "hardware", "none"].contains(&policy) {
        return true;
    }
    let mut used = vec![false; processors];
    let mut any = false;
    for part in policy.split([':', ',']) {
        // Empty entries are skipped, any other entry must be a number or a range
        if part.is_empty() {
            continue;
        }
        let (first, last) = part.split_once('-').unwrap_or((part, part));
        let (Some(first), Some(last)) = (processor_index(first), processor_index(last)) else {
            return false;
        };
        if last < first || last - first >= 1 << 20 {
            return false;
        }
        // Each processor must exist and can only be used once
        match used.get_mut(first..=last) {
            Some(range) if !range.contains(&true) => range.fill(true),
            _ => return false,
        }
        any = true;
    }
    any
}

/// A processor number as the C++ engine reads it (`str_to_size_t`): blanks
/// before and after, an optional plus sign and at least one digit.
fn processor_index(s: &str) -> Option<usize> {
    let blank = |c: char| matches!(c, ' ' | '\t' | '\n' | '\x0b' | '\x0c' | '\r');
    let s = s.trim_matches(blank);
    let digits = s.strip_prefix('+').unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

fn plural(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

pub struct Engine {
    pub options: Options,
    /// Receives the results of searches.
    pub listener: Arc<dyn Listener>,
    /// Do not report which network is used
    pub quiet: bool,
    pos: Box<Position>,
    threads: ThreadPool,
    tt: Arc<TranspositionTable>,
    shared: Arc<SharedHistories>,
    net: Arc<Network>,
    /// The file that `net` comes from
    net_file: String,
    tables: Arc<Tables>,
    book: Option<Book>,
    /// Folder of the executable
    directory: PathBuf,
    /// Whether there was a search since the memory was cleared
    dirty: bool,
    /// The search does not end by itself
    endless: bool,
}

/// Writes the zeros like C++, so that the system maps the memory now and not
/// during the first search. Only Windows needs it: there the memory of
/// `memory.rs` is mapped at its first use, elsewhere `allocate` writes the
/// zeros itself.
fn new_hash(mb: i64, threads: usize) -> Arc<TranspositionTable> {
    match TranspositionTable::new(mb as usize) {
        Some(mut tt) => {
            if cfg!(windows) {
                tt.clear(threads);
            }
            Arc::new(tt)
        }
        None => {
            eprintln!("Failed to allocate {mb}MB for transposition table.");
            std::process::exit(1);
        }
    }
}

impl Engine {
    pub fn new(listener: Arc<dyn Listener>) -> Engine {
        let mut options = Options::default();
        options.text("Debug Log File", "");
        options.text("NumaPolicy", "auto");
        options.spin("Threads", 1, 1, max_threads());
        options.spin("Hash", 16, 1, MAX_HASH_MB);
        options.button("Clear Hash");
        options.check("Ponder", false);
        options.spin("MultiPV", 1, 1, MAX_MOVES as i64);
        options.spin("Skill Level", 20, 0, 20);
        options.spin("Move Overhead", 10, 0, 5000);
        options.spin("nodestime", 0, 0, 10000);
        options.check("UCI_Chess960", false);
        options.check("UCI_LimitStrength", false);
        let (lowest, highest) = (LOWEST_ELO as i64, HIGHEST_ELO as i64);
        options.spin("UCI_Elo", lowest, lowest, highest);
        options.check("UCI_ShowWDL", false);
        options.text("SyzygyPath", "");
        options.spin("SyzygyProbeDepth", 1, 1, 100);
        options.check("Syzygy50MoveRule", true);
        options.spin("SyzygyProbeLimit", 7, 0, 7);
        options.text("EvalFile", nnue::DEFAULT_NAME);
        options.check("OwnBook", false);
        options.text("Book File", "Nayeem.bin");
        options.check("Best Book Move", false);

        let Some(net) = Network::parse(EMBEDDED_NETWORK) else {
            eprintln!("The network inside of the program is damaged.");
            std::process::exit(1);
        };
        let net: Arc<Network> = net.into();
        let mut pos = Box::new(Position::new());
        pos.set(START_FEN, false).expect("the start position is valid");
        let program = std::env::current_exe().unwrap_or_default();
        Engine {
            threads: ThreadPool::new(1, &net),
            tt: new_hash(options.number("Hash"), 1),
            options,
            listener,
            quiet: false,
            pos,
            shared: Arc::new(SharedHistories::new(1)),
            net,
            net_file: nnue::DEFAULT_NAME.into(),
            tables: Arc::new(Tables::new("")),
            book: None,
            directory: program.parent().map(Path::to_path_buf).unwrap_or_default(),
            dirty: false,
            endless: false,
        }
    }

    pub fn position(&self) -> &Position {
        &self.pos
    }
    pub fn fen(&self) -> String {
        self.pos.fen()
    }
    pub fn thread_information(&self) -> String {
        format!("Using {}", plural(self.threads.len(), "thread"))
    }
    /// Per mille of the hash table that was used in the last searches.
    pub fn hashfull(&self, max_age: i32) -> usize {
        self.tt.view().hashfull(max_age)
    }

    // Search

    pub fn stop(&self) {
        self.threads.signals.stop();
    }
    pub fn ponderhit(&self) {
        self.threads.signals.set_ponder(false);
    }
    /// Waits until the search has ended by itself.
    pub fn wait(&self) {
        self.threads.wait();
    }
    /// Waits for the end of a search with a limit, and stops one without.
    fn finish_search(&self) {
        if self.endless || self.threads.signals.pondering() {
            self.stop();
        }
        self.wait();
    }

    /// Starts a search and returns at once.
    pub fn go(&mut self, mut limits: Limits) {
        self.finish_search();
        self.dirty = true;
        self.verify_network();
        // 'mate' alone does not end a search, and neither does the opponent's clock
        let us = self.pos.side_to_move();
        self.endless = limits.infinite
            || (limits.depth == 0
                && limits.nodes == 0
                && limits.move_time == 0
                && limits.time[us] == 0);

        // Leave the book when the position repeats, so that it cannot steer the
        // game into a draw. Searches of certain moves are an analysis.
        if self.options.is_set("OwnBook")
            && !limits.infinite
            && limits.mate == 0
            && limits.search_moves.is_empty()
            && !self.pos.is_repetition(MAX_PLY)
            && let Some(book) = &mut self.book
        {
            limits.book_move = book.probe(&self.pos, self.options.is_set("Best Book Move"));
        }

        let mut moves: Vec<Move> =
            limits.search_moves.iter().map(|name| to_move(&self.pos, name)).collect();
        moves.retain(|m| m.is_some());
        if moves.is_empty() {
            moves = MoveList::legal(&self.pos).as_slice().to_vec();
        }
        let mut root_moves: Vec<RootMove> = moves.into_iter().map(RootMove::new).collect();

        let o = &self.options;
        let limited = o.is_set("UCI_LimitStrength");
        let options = SearchOptions {
            multi_pv: o.number("MultiPV") as usize,
            skill_level: o.number("Skill Level") as i32,
            elo: limited.then(|| o.number("UCI_Elo") as i32),
            show_wdl: o.is_set("UCI_ShowWDL"),
            time: TimeOptions {
                nodes_time: o.number("nodestime"),
                move_overhead: o.number("Move Overhead"),
                ponder: o.is_set("Ponder"),
            },
            tb: syzygy::Options {
                use_rule50: o.is_set("Syzygy50MoveRule"),
                probe_depth: o.number("SyzygyProbeDepth") as Depth,
                probe_limit: o.number("SyzygyProbeLimit") as i32,
            },
        };
        let never = || false;
        let tb =
            self.tables.rank_root_moves(options.tb, &mut self.pos, &mut root_moves, false, &never);
        idle(&mut self.tt).new_search();
        let setup = SearchSetup {
            options,
            limits,
            root_moves,
            tb,
            tables: self.tables.clone(),
            tt: self.tt.clone(),
            net: self.net.clone(),
            shared: self.shared.clone(),
            listener: self.listener.clone(),
        };
        self.threads.start_search(setup, &self.pos);
    }

    /// Forgets everything about the last game.
    pub fn new_game(&mut self) {
        self.finish_search();
        self.open_tables(); // Closes the files
        if self.dirty {
            self.clear();
        }
    }

    fn clear(&mut self) {
        let threads = self.threads.len();
        idle(&mut self.tt).clear(threads);
        idle(&mut self.shared).clear(threads);
        self.threads.clear(&self.net);
        self.dirty = false;
    }

    // Position

    /// Sets the position. In case of an error it is not usable.
    pub fn set_position(&mut self, fen: &str, moves: &[&str]) -> Result<(), PositionError> {
        self.pos.set(fen, self.options.is_set("UCI_Chess960"))?;
        for name in moves {
            let m = to_move(&self.pos, name);
            if m.is_none() {
                return Err(PositionError(format!("Illegal move: {name}")));
            }
            self.pos.do_move(m);
        }
        Ok(())
    }

    pub fn flip(&mut self) -> Result<(), PositionError> {
        let fen = self.pos.flipped_fen();
        self.pos.set(&fen, self.pos.is_chess960())
    }

    /// A copy of the position without the previous moves.
    fn fresh_position(&self) -> Result<Box<Position>, PositionError> {
        Position::from_fen(&self.pos.fen(), self.options.is_set("UCI_Chess960"))
    }

    /// The text for the command "d".
    pub fn show_position(&self) -> String {
        let mut s = self.pos.to_string();
        let pieces = self.pos.count_both(ALL_PIECES);
        if self.tables.max_cardinality >= pieces
            && !self.pos.can_castle(ANY_CASTLING)
            && let Ok(mut pos) = Position::from_fen(&self.pos.fen(), self.pos.is_chess960())
        {
            let show = |probe: Option<(i32, syzygy::ProbeState)>| match probe {
                Some((value, state)) => format!("{value:4} ({})", state as i32),
                None => format!("{:4} (0)", 0),
            };
            let wdl = show(self.tables.probe_wdl(&mut pos));
            let dtz = show(self.tables.probe_dtz(&mut pos));
            s += &format!("\nTablebases WDL: {wdl}\nTablebases DTZ: {dtz}");
        }
        s
    }

    /// The text for the command "eval".
    pub fn trace_eval(&self) -> Result<String, PositionError> {
        let pos = self.fresh_position()?;
        self.verify_network();
        Ok(evaluate::trace(&self.net, &pos))
    }

    pub fn perft(&self, depth: Depth) -> Result<Vec<(Move, u64)>, PositionError> {
        let mut pos = self.fresh_position()?;
        self.verify_network();
        Ok(perft::divide(&mut pos, depth))
    }

    // Options

    /// Sets an option and applies it. A running search is stopped.
    pub fn set_option(&mut self, name: &str, value: &str) {
        self.stop();
        self.wait();
        let name = match self.options.set(name, value) {
            Change::Set(name) => name,
            Change::Ignored => return,
            Change::Unknown => return say(&format!("No such option: {name}")),
        };
        match name {
            "Debug Log File" => crate::uci::start_log(self.options.string(name)),
            "NumaPolicy" => {
                let policy = self.options.string(name).to_string();
                // An invalid value is a critical error, like an invalid position
                if !is_numa_policy(&policy, processors()) {
                    say(&format!(
                        "info string CRITICAL ERROR: NumaPolicy: invalid value '{policy}'"
                    ));
                    std::process::exit(1);
                }
                // Starts again from scratch, like C++ with its new threads
                self.set_threads(self.options.number("Threads") as usize);
                say_info(&processor_information());
                say_info(&self.thread_information());
                if !["auto", "none"].contains(&policy.as_str()) {
                    say_info("NumaPolicy: this version does not bind threads to processors");
                }
            }
            "Threads" => {
                let threads = self.options.number(name) as usize;
                if self.dirty || threads != self.threads.len() {
                    self.set_threads(threads);
                }
                say_info(&self.thread_information());
            }
            "Hash" => self.set_hash(),
            "Clear Hash" => self.new_game(),
            "SyzygyPath" => self.open_tables(),
            "EvalFile" => self.load_network(),
            "OwnBook" | "Book File" => self.open_book(),
            _ => {}
        }
    }

    fn set_threads(&mut self, threads: usize) {
        // Free the memory first
        self.threads = ThreadPool::new(0, &self.net);
        self.threads = ThreadPool::new(threads, &self.net);
        self.shared = Arc::new(SharedHistories::new(threads));
        self.set_hash();
        self.dirty = false;
    }

    fn set_hash(&mut self) {
        // Free the memory first
        self.tt = new_hash(1, 1);
        self.tt = new_hash(self.options.number("Hash"), self.threads.len());
    }

    fn open_tables(&mut self) {
        self.tables = Arc::new(Tables::new(self.options.string("SyzygyPath")));
        if let Some(summary) = self.tables.summary() {
            say_info(&summary);
        }
    }

    /// Paths can be relative to the working directory or to the executable.
    fn candidates(&self, name: &str) -> [PathBuf; 2] {
        [PathBuf::from(name), self.directory.join(name)]
    }

    fn open_book(&mut self) {
        self.book = None;
        let name = self.options.string("Book File");
        if !self.options.is_set("OwnBook") || name.is_empty() {
            return;
        }
        self.book = self.candidates(name).iter().find_map(|path| Book::open(path));
        match &self.book {
            Some(book) => {
                say_info(&format!("Opening book {name} with {} entries", book.len()));
            }
            None => {
                say_info(&format!("Could not open book file {name}, playing without a book"));
            }
        }
    }

    // Network

    fn wanted_network(&self) -> &str {
        match self.options.string("EvalFile") {
            "" => nnue::DEFAULT_NAME,
            name => name,
        }
    }

    fn load_network(&mut self) {
        let name = self.wanted_network().to_string();
        if self.net_file != name {
            self.replace_network(name);
        }
        // Even if the network is the same
        idle(&mut self.shared).clear(self.threads.len());
        self.threads.clear(&self.net);
    }

    fn replace_network(&mut self, name: String) {
        let net = if name == nnue::DEFAULT_NAME {
            Network::parse(EMBEDDED_NETWORK)
        } else {
            let read = |path: &PathBuf| Network::parse(&std::fs::read(path).ok()?);
            self.candidates(&name).iter().find_map(read)
        };
        // Without success the next search ends with an error
        if let Some(net) = net {
            self.net = net.into();
            self.net_file = name;
        }
    }

    /// Reports the network. Ends the program if the wanted one is not usable.
    fn verify_network(&self) {
        let name = self.wanted_network();
        if name != self.net_file {
            say_info(&format!(
                "ERROR: Network evaluation parameters compatible with the engine must be \
                 available.\n\
                 ERROR: The network file {name} was not loaded successfully.\n\
                 ERROR: The UCI option EvalFile might need to specify the full path, including \
                 the directory name, to the network file.\n\
                 ERROR: The default net can be downloaded from: \
                 https://tests.stockfishchess.org/api/nn/{}\n\
                 ERROR: The engine will be terminated now.",
                nnue::DEFAULT_NAME
            ));
            std::process::exit(1);
        }
        if !self.quiet {
            say_info(&format!(
                "NNUE evaluation using {name} ({}MiB, {}, {})",
                self.net.size() >> 20,
                nnue::DIMENSIONS,
                self.net.isa().name()
            ));
        }
    }

    /// Writes the network that is built into the program.
    pub fn export_network(&self, name: Option<&str>) -> String {
        let name = name.unwrap_or(nnue::DEFAULT_NAME);
        match std::fs::write(name, EMBEDDED_NETWORK) {
            Ok(()) => format!("Network saved successfully to {name}"),
            Err(_) => "Failed to export a net".into(),
        }
    }
}

/// Access to shared memory while no search is running.
fn idle<T>(shared: &mut Arc<T>) -> &mut T {
    Arc::get_mut(shared).expect("only searches share the memory")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn name_carries_the_version() {
        let version = env!("CARGO_PKG_VERSION");
        assert_eq!(name(), format!("Nayeem {version} Chess Engine"));
        assert!(!name().contains("Preview"), "{}", name());
    }

    #[test]
    fn numa_policies() {
        for valid in [
            "auto",
            "none",
            "system",
            "hardware",
            "0",
            "0-7",
            "0-3:4-7",
            "0,2:1,3-5",
            "0, 1",
            "0,,1",
            "0::1",
            "0:",
            "0-1:2-3",
            "0:1:2:3",
            " 1 ",
            "+1",
            "0 - 3",
        ] {
            assert!(is_numa_policy(valid, 8), "{valid}");
        }
        for invalid in [
            "",
            "zzz",
            "0-",
            "-1",
            "8",
            "0-8",
            "3-1",
            "0:0",
            "0-3,2",
            "9999999999999999999999",
            "0,zzz",
            "0:zzz",
            "0 zzz",
            "0,3-1",
            "0,1-2-3",
            "0, ,1",
            "+",
            ":",
        ] {
            assert!(!is_numa_policy(invalid, 8), "{invalid}");
        }
    }

    /// Remembers the nodes of the last output of a search.
    #[derive(Default)]
    struct LastNodes(Mutex<u64>);

    impl Listener for LastNodes {
        fn on_info(&self, info: &crate::search::Info) {
            *self.0.lock().unwrap() = info.nodes;
        }
    }

    // Stockfish 1a257238: a previous search must not delay the first check of a node limit
    #[test]
    fn node_limit_is_checked_from_the_start() {
        let listener = Arc::new(LastNodes::default());
        let mut engine = Engine::new(listener.clone());
        engine.set_position(START_FEN, &[]).unwrap();
        engine.go(Limits { start_time: crate::timeman::now(), depth: 12, ..Limits::default() });
        engine.wait();
        engine.set_position(START_FEN, &["e2e4", "c7c5", "g1f3"]).unwrap();
        engine.go(Limits { start_time: crate::timeman::now(), nodes: 1, ..Limits::default() });
        engine.wait();
        let nodes = *listener.0.lock().unwrap();
        assert!(nodes < 10, "{nodes} nodes for a limit of 1");
    }
}
