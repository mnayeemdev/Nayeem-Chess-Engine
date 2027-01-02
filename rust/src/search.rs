// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2027 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! The search: iterative deepening of a principal variation search.
//!
//! Most numbers in this file were tuned by the Stockfish project with millions
//! of games. They are the same as in the C++ engine, and with one thread both
//! engines search exactly the same nodes.

use std::cmp::Reverse;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use crate::evaluate;
use crate::history::*;
use crate::memory::LargeBox;
use crate::movegen::MoveList;
use crate::movepick::{MovePicker, Tables};
use crate::nnue::Network;
use crate::nnue::accumulator::{AccumulatorCaches, AccumulatorStack};
use crate::position::Position;
use crate::score::{self, Score};
use crate::syzygy;
use crate::thread::{Counters, SearchContext};
use crate::timeman::{Limits, TimeManager};
use crate::tt::{TtData, TtView, prefetch};
use crate::types::*;

/// The interface sends more about the progress after this number of nodes.
const NODES_LIMIT_OUTPUT: u64 = 10_000_000;

const NON_PV: u8 = 0;
const PV: u8 = 1;
const ROOT: u8 = 2;

type SearchedList = ArrayVec<Move, 32>;

/// What the user sees of a search.
pub trait Listener: Send + Sync {
    fn on_start(&self) {}
    /// The position has no legal moves.
    fn on_no_moves(&self, _score: Score) {}
    fn on_info(&self, _info: &Info) {}
    fn on_iteration(&self, _depth: Depth, _current: &str, _number: usize) {}
    fn on_best_move(&self, _best: &str, _ponder: Option<&str>) {}
    fn on_message(&self, _message: &str) {}
}

pub struct Info {
    pub depth: Depth,
    pub sel_depth: i32,
    pub multi_pv: usize,
    pub score: Score,
    pub bound: &'static str,
    pub wdl: Option<String>,
    pub nodes: u64,
    pub nps: u64,
    pub hashfull: usize,
    pub tb_hits: u64,
    pub time: i64,
    pub pv: String,
}

/// A principal variation without allocation.
pub struct PvLine {
    moves: [Move; MAX_PLY as usize + 1],
    len: usize,
}

impl PvLine {
    const EMPTY: PvLine = PvLine { moves: [Move::NONE; MAX_PLY as usize + 1], len: 0 };

    fn as_slice(&self) -> &[Move] {
        &self.moves[..self.len]
    }
    fn set(&mut self, line: &[Move]) {
        self.len = line.len().min(MAX_PLY as usize);
        self.moves[..self.len].copy_from_slice(&line[..self.len]);
    }
}

/// What a node remembers while its successors are searched. Tables are given
/// by their index.
#[derive(Clone, Copy)]
struct Node {
    continuation: usize,
    continuation_correction: usize,
    capture_entry: usize,
    current_move: Move,
    excluded_move: Move,
    static_eval: Value,
    stat_score: i32,
    move_count: i32,
    cutoff_count: i32,
    reduction: i32,
    prior_null_fail_high: i32,
    /// The best gain in static evaluation of a reduced successor so far
    eval_record: Value,
    /// Running average of the gains in static evaluation of the quiet moves
    /// searched from this node
    sibling_gain: i32,
    in_check: bool,
    tt_pv: bool,
    tt_hit: bool,
    follow_pv: bool,
}

const EMPTY_NODE: Node = Node {
    continuation: 0,
    continuation_correction: 0,
    capture_entry: 0,
    current_move: Move::NONE,
    excluded_move: Move::NONE,
    static_eval: VALUE_ZERO,
    stat_score: 0,
    move_count: 0,
    cutoff_count: 0,
    reduction: 0,
    prior_null_fail_high: 0,
    eval_record: VALUE_ZERO,
    sibling_gain: 0,
    in_check: false,
    tt_pv: false,
    tt_hit: false,
    follow_pv: false,
};

/// The nodes on the way from the root. The seven in front of the root and the
/// two behind the deepest one avoid special cases.
const STACK_SIZE: usize = MAX_PLY as usize + 10;
const ROOT_INDEX: usize = 7;
const _: () = assert!(STACK_SIZE == 256);

/// A move at the root with everything known about it. The score is
/// `-VALUE_INFINITE` for all moves outside the principal variations.
#[derive(Clone)]
pub struct RootMove {
    pub effort: u64,
    pub score: Value,
    pub previous_score: Value,
    pub average_score: Value,
    pub mean_squared_score: Value,
    pub uci_score: Value,
    pub inexact_lower: bool,
    pub inexact_upper: bool,
    pub previous_score_exact: bool,
    pub sel_depth: i32,
    pub tb_rank: i32,
    pub tb_score: Value,
    pub pv: Vec<Move>,
    pub previous_pv: Vec<Move>,
}

impl RootMove {
    pub fn new(m: Move) -> RootMove {
        RootMove {
            effort: 0,
            score: -VALUE_INFINITE,
            previous_score: -VALUE_INFINITE,
            average_score: -VALUE_INFINITE,
            mean_squared_score: -VALUE_INFINITE * VALUE_INFINITE,
            uci_score: -VALUE_INFINITE,
            inexact_lower: false,
            inexact_upper: false,
            previous_score_exact: false,
            sel_depth: 0,
            tb_rank: 0,
            tb_score: VALUE_ZERO,
            pv: vec![m],
            previous_pv: vec![m],
        }
    }

    fn is_inexact(&self) -> bool {
        self.inexact_lower || self.inexact_upper
    }
    fn is_exact_loss(&self) -> bool {
        is_loss(self.score) && !self.is_inexact()
    }
    fn unset_inexact(&mut self) {
        (self.inexact_lower, self.inexact_upper) = (false, false);
    }
    /// Better moves have a lower key.
    fn order(&self) -> Reverse<(Value, Value)> {
        Reverse((self.score, self.previous_score))
    }

    fn update_pv(
        &mut self,
        value: Value,
        alpha: Value,
        beta: Value,
        sel_depth: i32,
        line: &[Move],
    ) {
        self.score = value;
        self.uci_score = value.clamp(alpha, beta);
        self.inexact_lower = value >= beta;
        self.inexact_upper = value <= alpha;
        self.sel_depth = sel_depth;
        self.pv.truncate(1);
        self.pv.extend_from_slice(line);
    }

    fn update_statistics(&mut self, value: Value, nodes: u64) {
        let previous_effort = self.effort.max(1);
        self.effort += nodes;

        // Moving averages, with more weight for searches with many nodes
        const SCALE: i64 = 32;
        let weight = (32 * nodes * 2 / (nodes * 2 + 3 * previous_effort)).clamp(12, 24) as i64;
        let average = |old: Value, new: i64, weight: i64| {
            ((new * weight + old as i64 * (SCALE - weight)) >> 5) as Value
        };
        let squared = value as i64 * value.abs() as i64;
        self.average_score = if self.average_score == -VALUE_INFINITE {
            value
        } else {
            average(self.average_score, value as i64, weight)
        };
        self.mean_squared_score = if self.mean_squared_score == -VALUE_INFINITE * VALUE_INFINITE {
            squared as Value
        } else {
            average(self.mean_squared_score, squared, weight.min(16))
        };
    }

    /// Tries to find a move to think about while the opponent thinks.
    fn extract_ponder_from_tt(&mut self, tt: TtView, pos: &mut Position) -> bool {
        debug_assert!(self.pv.len() == 1);
        pos.do_move(self.pv[0]);
        if !pos.is_draw(1) {
            let (_, data, _) = tt.probe(pos.key());
            if data.mv.is_some() && pos.legal(data.mv) {
                self.pv.push(data.mv);
            }
        }
        pos.undo_move(self.pv[0]);
        self.pv.len() > 1
    }
}

/// Limits the strength. A rating is converted into a level, which was fitted to
/// games against versions of the engine Stash. The levels 0 to 19 correspond
/// to about 1320 to 3190 Elo on the CCRL Blitz list.
#[derive(Clone, Copy)]
struct Skill {
    level: f64,
    best: Move,
}

pub const LOWEST_ELO: i32 = 1320;
pub const HIGHEST_ELO: i32 = 3190;

impl Skill {
    fn new(skill_level: i32, elo: Option<i32>) -> Skill {
        let level = match elo {
            Some(elo) => {
                let e = (elo - LOWEST_ELO) as f64 / (HIGHEST_ELO - LOWEST_ELO) as f64;
                (((37.2473 * e - 40.8525) * e + 22.2943) * e - 0.311438).clamp(0.0, 19.0)
            }
            None => skill_level as f64,
        };
        Skill { level, best: Move::NONE }
    }
    fn enabled(&self) -> bool {
        self.level < 20.0
    }
    fn time_to_pick(&self, depth: Depth) -> bool {
        depth == 1 + self.level as i32
    }

    /// Chooses among the best moves by a rule with a random part, which has
    /// more weight at low levels. Idea by Heinz van Saanen.
    fn pick_best(&mut self, root_moves: &[RootMove], multi_pv: usize, rng: &mut Rng) -> Move {
        let candidates = &root_moves[..multi_pv];
        let scores = || candidates.iter().map(|m| m.score);
        let top = scores().max().unwrap_or(0);
        let delta = (top - scores().min().unwrap_or(0)).min(PAWN_VALUE);
        let weakness = 120.0 - 2.0 * self.level;
        let mut max_score = -VALUE_INFINITE;
        for m in candidates {
            let random = (delta as u32).wrapping_mul(rng.random() as u32 % weakness as u32);
            let push = (weakness * (top - m.score) as f64 + random as f64) as i32 / 128;
            if m.score + push >= max_score {
                max_score = m.score + push;
                self.best = m.pv[0];
            }
        }
        self.best
    }
}

/// The random number generator xorshift64star.
pub struct Rng(u64);

impl Rng {
    pub fn from_time() -> Rng {
        let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        Rng(time.map_or(1, |t| t.as_nanos() as u64) | 1)
    }
    pub fn random(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(2685821657736338717)
    }
}

/// What the main thread remembers between the moves of a game.
pub struct Manager {
    time: TimeManager,
    calls: i32,
    iteration_values: [Value; 4],
    previous_time_reduction: f64,
    best_previous_average_score: Value,
    stop_on_ponderhit: bool,
    rng: Rng,
}

impl Manager {
    fn new() -> Manager {
        Manager {
            time: TimeManager::new(),
            calls: 0,
            iteration_values: [0; 4],
            previous_time_reduction: 0.85,
            best_previous_average_score: VALUE_INFINITE,
            stop_on_ponderhit: false,
            rng: Rng::from_time(),
        }
    }

    fn clear(&mut self) {
        self.best_previous_average_score = VALUE_INFINITE;
        self.previous_time_reduction = 0.85;
        self.iteration_values = [VALUE_ZERO; 4];
        self.time.clear();
    }
}

/// The memory of a thread.
pub struct ThreadData {
    index: usize,
    histories: LargeBox<Histories>,
    pos: Box<Position>,
    accumulators: AccumulatorStack,
    caches: AccumulatorCaches,
    /// The best line of each node, which its predecessor reads
    lines: Box<[PvLine]>,
    /// Used by the main thread only
    manager: Manager,
}

impl ThreadData {
    pub fn new(index: usize, net: &Network) -> ThreadData {
        let mut histories = LargeBox::<Histories>::new();
        histories.clear();
        ThreadData {
            index,
            histories,
            pos: Box::new(Position::new()),
            accumulators: AccumulatorStack::new(),
            caches: AccumulatorCaches::new(net),
            lines: (0..STACK_SIZE).map(|_| PvLine::EMPTY).collect(),
            manager: Manager::new(),
        }
    }

    /// Forgets everything, before a new game or with a new network.
    pub fn clear(&mut self, net: &Network) {
        self.histories.clear();
        self.caches.clear(net);
        self.manager.clear();
    }
}

/// The result of a thread.
pub struct SearchResult {
    pub root_moves: Vec<RootMove>,
    pub depth: Depth,
}

/// A running search of one thread.
struct Search<'a> {
    // Shared with the other threads
    cx: &'a SearchContext,
    stop: &'a AtomicBool,
    tt: TtView<'a>,
    net: &'a Network,
    shared: &'a SharedHistories,
    counters: &'a Counters,

    // Memory of this thread
    pos: &'a mut Position,
    own: &'a mut Histories,
    accumulators: &'a mut AccumulatorStack,
    caches: &'a mut AccumulatorCaches,
    lines: &'a mut [PvLine],
    manager: &'a mut Manager,

    thread_index: usize,
    is_main: bool,
    nodes: u64,
    sel_depth: i32,
    null_min_ply: i32,
    root_depth: Depth,
    seek_mate: bool,
    pv_index: usize,
    pv_last: usize,
    limits: Limits,
    root_moves: Vec<RootMove>,
    /// The line that the last iteration found, which is searched first
    last_line: PvLine,
    reductions: [i32; MAX_MOVES],
    stack: [Node; STACK_SIZE],
}

/// Runs a search in the main thread, including the start of the other threads,
/// and announces the best move.
pub fn run_main(data: &mut ThreadData, cx: &std::sync::Arc<SearchContext>) {
    let mut s = Search::new(data, cx);
    let us = s.pos.side_to_move();
    let game_ply = s.pos.game_ply();
    s.manager.stop_on_ponderhit = false;
    // A countdown left from the previous search would delay the first check of a node limit
    s.manager.calls = 0;
    s.manager.time.init(&mut s.limits, us, game_ply, cx.options.time);
    cx.listener.on_start();

    if s.root_moves.is_empty() {
        let v = if s.pos.checkers() != 0 { -VALUE_MATE } else { VALUE_DRAW };
        cx.listener.on_no_moves(Score::new(v, s.pos));
        cx.signals.wait(|ponder| ponder || s.limits.infinite);
        cx.listener.on_best_move("(none)", None);
        return;
    }

    let chess960 = s.pos.is_chess960();
    let book_move = s.limits.book_move;
    if book_move.is_some() && s.root_moves.iter().any(|m| m.pv[0] == book_move) {
        cx.signals.wait(|ponder| ponder);
        // Credit the increment like after a search
        if s.limits.npmsec != 0 {
            s.manager.time.use_up(-s.limits.inc[us]);
        }
        cx.listener.on_best_move(&crate::uci::move_name(book_move, chess960), None);
        return;
    }

    cx.start_helpers();
    let mut pv_sent = s.iterative_deepening();

    // The best move must not be sent before "stop" or "ponderhit"
    cx.signals.wait(|ponder| ponder || s.limits.infinite);
    cx.signals.stop();
    let helpers = cx.wait_for_helpers();

    if s.limits.npmsec != 0 {
        s.manager.time.use_up(cx.nodes_searched() as i64 - s.limits.inc[us]);
    }

    if s.limits.depth == 0 && !cx.skill().enabled() {
        let own =
            SearchResult { root_moves: std::mem::take(&mut s.root_moves), depth: s.root_depth };
        let mut results = vec![own];
        results.extend(helpers);
        let best = best_thread(&results);
        pv_sent &= best == 0;
        let best = results.swap_remove(best);
        (s.root_moves, s.root_depth) = (best.root_moves, best.depth);
    }

    s.manager.iteration_values = [s.root_moves[0].score; 4];
    s.manager.best_previous_average_score = s.root_moves[0].average_score;

    if s.root_moves[0].pv.len() == 1 && s.root_moves[0].extract_ponder_from_tt(s.tt, s.pos) {
        pv_sent = false;
    }
    if !pv_sent {
        s.output_pv(s.root_depth);
    }
    let name = |m: &Move| crate::uci::move_name(*m, chess960);
    let pv = &s.root_moves[0].pv;
    cx.listener.on_best_move(&name(&pv[0]), pv.get(1).map(name).as_deref());
}

/// Runs a search in another thread.
pub fn run_helper(data: &mut ThreadData, cx: &SearchContext) -> SearchResult {
    let mut s = Search::new(data, cx);
    s.iterative_deepening();
    SearchResult { root_moves: s.root_moves, depth: s.root_depth }
}

/// The threads vote for their best move, weighted by the score.
fn best_thread(results: &[SearchResult]) -> usize {
    let first = |i: usize| &results[i].root_moves[0];
    let min_score = (0..results.len()).map(|i| first(i).score).min().unwrap_or(0);
    let votes = |m: Move| -> i64 {
        let same = (0..results.len()).map(first).filter(|r| r.pv[0] == m);
        same.map(|r| (r.score - min_score + 14) as i64).sum()
    };
    // Scores of aborted searches can be wrong wins or losses
    let decisive = |r: &RootMove| is_decisive(r.score) && !r.is_inexact();
    let mut best = 0;
    for i in 0..results.len() {
        let (old, new) = (first(best), first(i));
        let (old_votes, new_votes) = (votes(old.pv[0]), votes(new.pv[0]));
        let better = if decisive(old) {
            // The shortest mate or conversion
            decisive(new) && new.score.abs() > old.score.abs()
        } else {
            decisive(new)
                || (new.score != -VALUE_INFINITE
                    && !is_loss(new.score)
                    && (new_votes > old_votes
                        || (new_votes == old_votes && new.pv.len() > old.pv.len())))
        };
        if better {
            best = i;
        }
    }
    best
}

fn interpolate(x: f64, x0: f64, x1: f64, y0: f64, y1: f64) -> f64 {
    y0 + (y1 - y0) * (x - x0) / (x1 - x0)
}

/// Draws get a small random component to avoid blindness for repetitions.
#[inline(always)]
fn value_draw(nodes: u64) -> Value {
    VALUE_DRAW - 1 + (nodes & 2) as Value
}

/// Converts "plies to mate from the root" to "plies to mate from the current
/// position". Other scores are unchanged.
#[inline(always)]
fn value_to_tt(v: Value, ply: i32) -> Value {
    if is_win(v) {
        v + ply
    } else if is_loss(v) {
        v - ply
    } else {
        v
    }
}

/// The inverse of `value_to_tt`. Mates and wins that the 50 move rule may
/// prevent become the highest score that is not a proven win.
#[inline(always)]
fn value_from_tt(v: Value, ply: i32, rule50: i32) -> Value {
    if !is_valid(v) {
        return VALUE_NONE;
    }
    if is_win(v) {
        if (is_mate(v) && VALUE_MATE - v > 100 - rule50) || VALUE_TB - v > 100 - rule50 {
            return VALUE_TB_WIN_IN_MAX_PLY - 1;
        }
        return v - ply;
    }
    if is_loss(v) {
        if (is_mated(v) && VALUE_MATE + v > 100 - rule50) || VALUE_TB + v > 100 - rule50 {
            return VALUE_TB_LOSS_IN_MAX_PLY + 1;
        }
        return v + ply;
    }
    v
}

/// How many nodes the main thread searches before it checks the limits again. With a node limit
/// at least every 0.1 % of the nodes. The minimum is taken in 64 bits: above 2^41 nodes the
/// quotient does not fit into an `i32`.
fn calls_between_checks(nodes: u64) -> i32 {
    if nodes != 0 { (nodes / 1024).min(512) as i32 } else { 512 }
}

#[inline(always)]
fn corrected(v: Value, correction: i32) -> Value {
    (v + correction / 131072).clamp(VALUE_TB_LOSS_IN_MAX_PLY + 1, VALUE_TB_WIN_IN_MAX_PLY - 1)
}

/// Whether the bound of the entry agrees with the value being above or below.
#[inline(always)]
fn bound_fits(tt: &TtData, above: bool) -> bool {
    tt.bound & if above { BOUND_LOWER } else { BOUND_UPPER } != 0
}

#[inline(always)]
fn supports_eval_adjustment(tt: &TtData, static_eval: Value) -> bool {
    is_valid(tt.value) && bound_fits(tt, tt.value > static_eval)
}

/// `history` divided by a number that depends on the depth.
#[inline(always)]
fn lmr_history(history: i32, depth: Depth) -> i32 {
    const SCALE: i64 = 1 << 32;
    static MULTIPLIERS: [i32; 17] = {
        let mut table = [0; 17];
        let mut d = 0;
        while d <= 16 {
            let divisor = 2989 + 6 * (d - 9) * (d - 8);
            table[d as usize] = ((SCALE + divisor - 1) / divisor) as i32;
            d += 1;
        }
        table
    };
    (history as i64 * MULTIPLIERS[depth.clamp(0, 16) as usize] as i64 / SCALE) as i32
}

/// With tablebases, root moves are searched in groups of the same rank, and
/// all wins or losses together.
fn same_tb_group(a: &RootMove, b: &RootMove) -> bool {
    a.tb_rank == b.tb_rank || (is_decisive(a.tb_score) && a.tb_score == b.tb_score)
}

/// If the best move has no exact mate score, the move with the best tablebase
/// rank goes to the front.
fn promote_best_tb_move(moves: &mut [RootMove], pv_index: usize, stop: bool) {
    let best = &moves[0];
    if !best.is_inexact()
        && (is_mate(best.score) || (is_mated(best.score) && (pv_index > 0 || !stop)))
    {
        return;
    }
    let mut last =
        moves.iter().skip(1).position(|m| !same_tb_group(m, best)).map_or(moves.len(), |i| i + 1);

    // Proven losses are never promoted
    if best.tb_score < 0 {
        let lost = |m: &RootMove| is_mated(m.score) && m.is_exact_loss();
        if let Some(i) = (1..last.min(pv_index + 1)).find(|&i| lost(&moves[i])) {
            last = i;
        }
    }
    let mut i = 0;
    for j in 1..last {
        if moves[j].tb_rank > moves[i].tb_rank {
            i = j;
        }
    }
    if i == 0 {
        return;
    }
    moves[..=i].rotate_right(1);
    // The promoted move may be unsearched or partially searched
    let best = &mut moves[0];
    if best.score == -VALUE_INFINITE || is_mated(best.score) {
        best.score = best.tb_score;
        best.uci_score = best.tb_score;
        best.unset_inexact();
    }
}

/// Keeps scores of an aborted search from spoiling the results for the lines
/// that were completed.
fn recover_aborted_multi_pv(moves: &mut [RootMove], pv_index: usize, multi_pv: usize) {
    let (done, rest) = moves.split_at_mut(pv_index);
    let completed = &done[pv_index - 1];
    let current = &mut rest[0];
    let completed_loss = is_loss(completed.score);

    if (completed_loss && current.order() < completed.order()) || current.is_exact_loss() {
        // The previous score can be used if it is exact and not better
        if current.previous_score != -VALUE_INFINITE
            && current.previous_score_exact
            && current.previous_score <= completed.score
        {
            current.score = current.previous_score;
            current.uci_score = current.previous_score;
            current.pv = current.previous_pv.clone();
            current.unset_inexact();
            current.previous_score = -VALUE_INFINITE;
        } else {
            if completed_loss {
                current.score = completed.score;
                current.uci_score = completed.score;
                current.previous_score = -VALUE_INFINITE;
                current.pv.truncate(1);
            }
            current.inexact_upper = completed_loss;
            current.inexact_lower = !completed_loss;
        }
    }
    for m in &mut moves[pv_index + 1..multi_pv] {
        if m.is_exact_loss() {
            m.inexact_lower = true;
        }
    }
}

impl<'a> Search<'a> {
    fn new(data: &'a mut ThreadData, cx: &'a SearchContext) -> Search<'a> {
        cx.copy_root_position(&mut data.pos);
        data.accumulators.reset();
        let mut reductions = [0; MAX_MOVES];
        for (i, r) in reductions.iter_mut().enumerate().skip(1) {
            *r = (2872.0 / 128.0 * (i as f64).ln()) as i32;
        }
        Search {
            cx,
            stop: &cx.signals.stop,
            tt: cx.tt.view(),
            net: &cx.net,
            shared: &cx.shared,
            counters: cx.counters(data.index),
            pos: &mut data.pos,
            own: &mut data.histories,
            accumulators: &mut data.accumulators,
            caches: &mut data.caches,
            lines: &mut data.lines,
            manager: &mut data.manager,
            thread_index: data.index,
            is_main: data.index == 0,
            nodes: 0,
            sel_depth: 0,
            null_min_ply: 0,
            root_depth: 0,
            seek_mate: false,
            pv_index: 0,
            pv_last: 0,
            limits: cx.limits.clone(),
            root_moves: cx.root_moves.clone(),
            last_line: PvLine::EMPTY,
            reductions,
            stack: [EMPTY_NODE; STACK_SIZE],
        }
    }

    #[inline(always)]
    fn stopped(&self) -> bool {
        self.stop.load(Relaxed)
    }
    #[inline(always)]
    fn node(&self, i: usize) -> &Node {
        &self.stack[i & (STACK_SIZE - 1)]
    }
    #[inline(always)]
    fn node_mut(&mut self, i: usize) -> &mut Node {
        &mut self.stack[i & (STACK_SIZE - 1)]
    }
    #[inline(always)]
    fn line_mut(&mut self, i: usize) -> &mut PvLine {
        &mut self.lines[i]
    }
    fn elapsed(&self) -> i64 {
        self.manager.time.elapsed(|| self.cx.nodes_searched())
    }

    /// Searches with increasing depth until the time is used up, the user stops
    /// the search or the depth limit is reached. Returns whether the final
    /// result was sent to the user.
    fn iterative_deepening(&mut self) -> bool {
        let mut last_best_line: Vec<Move> = Vec::new();
        let mut last_best_depth = 0;
        let mut last_best_score = -VALUE_INFINITE;
        let mut time_reduction = 1.0;
        let mut best_move_changes = 0.0;
        let mut iteration = 0;

        for i in 0..ROOT_INDEX {
            self.stack[i].static_eval = VALUE_NONE;
        }

        // With limited strength the choice is made among several good moves
        let mut skill = self.cx.skill();
        let mut multi_pv = self.cx.options.multi_pv;
        if skill.enabled() {
            multi_pv = multi_pv.max(4);
        }
        multi_pv = multi_pv.min(self.root_moves.len());

        let mut search_again = 0;
        let mut total_effort = 0;
        let mut pv_sent = false;

        for table in &mut self.own.low_ply {
            table.fill(Stat(105));
        }
        for h in self.own.main.as_flattened_mut() {
            h.0 = (h.0 as i32 * 720 / 1024) as i16;
        }

        while self.root_depth + 1 < MAX_PLY
            && !self.stopped()
            && !(self.limits.depth != 0 && self.is_main && self.root_depth >= self.limits.depth)
        {
            self.root_depth += 1;
            let seek_mate_threshold = 750 + 220000 / (self.root_depth * self.root_depth);
            if self.is_main {
                pv_sent = false;
            }
            for (i, m) in self.root_moves.iter_mut().enumerate() {
                m.previous_score = m.score;
                m.previous_pv.clone_from(&m.pv);
                m.previous_score_exact = i < multi_pv;
            }
            let mut pv_first = 0;
            self.pv_last = 0;
            if !self.cx.signals.increase_depth.load(Relaxed) {
                search_again += 1;
            }

            // A full search for each line
            self.pv_index = 0;
            while self.pv_index < multi_pv {
                // Find the moves that are searched together
                if !self.cx.tb.root_in_tb {
                    self.pv_last = self.root_moves.len();
                } else if self.pv_index == self.pv_last {
                    pv_first = self.pv_last;
                    let group = &self.root_moves[pv_first..];
                    let same = |m: &&RootMove| same_tb_group(m, &group[0]);
                    self.pv_last += 1 + group.iter().skip(1).take_while(same).count();
                }

                let current = &self.root_moves[self.pv_index];
                self.last_line.set(&current.previous_pv);
                self.sel_depth = 0;
                self.seek_mate = if self.cx.tb.root_in_tb {
                    is_decisive(current.tb_score)
                } else {
                    current.previous_score != -VALUE_INFINITE
                        && current.previous_score.abs() >= seek_mate_threshold
                };

                self.search_with_window(multi_pv, search_again);

                let stopped = self.stopped();
                if stopped && self.pv_index > 0 {
                    recover_aborted_multi_pv(&mut self.root_moves, self.pv_index, multi_pv);
                }
                self.root_moves[pv_first..=self.pv_index].sort_by_key(RootMove::order);
                if self.cx.tb.root_in_tb
                    && is_decisive(self.root_moves[0].tb_score)
                    && (self.pv_index + 1 == multi_pv || self.stopped())
                {
                    let stopped = self.stopped();
                    promote_best_tb_move(&mut self.root_moves, self.pv_index, stopped);
                }

                if self.is_main
                    && !self.stopped()
                    && (self.pv_index + 1 == multi_pv || self.nodes > NODES_LIMIT_OUTPUT)
                {
                    self.output_pv(self.root_depth);
                    pv_sent = self.pv_index + 1 == multi_pv;
                }
                if self.is_main && self.pv_index == 0 {
                    total_effort = self.nodes;
                }
                if self.stopped() {
                    break;
                }
                self.pv_index += 1;
            }

            let stopped = self.stopped();
            let best = &mut self.root_moves[0];
            let forgotten_mate = is_mate_or_mated(last_best_score)
                && (best.score.abs() < last_best_score.abs() || best.is_inexact());

            if !stopped {
                if last_best_line.first() != Some(&best.pv[0]) {
                    last_best_depth = self.root_depth;
                }
                // Keep a shorter mate of an earlier iteration
                if !forgotten_mate {
                    last_best_line.clone_from(&best.pv);
                    last_best_score = best.score;
                }
            }

            // A loss found by an aborted search may have a refutation, so return
            // to the result of the previous iteration, also for lost mates
            let aborted_loss = stopped && self.pv_index == 0 && best.is_exact_loss();
            if aborted_loss || (best.score != -VALUE_INFINITE && forgotten_mate) {
                if let Some(&m) = last_best_line.first() {
                    if let Some(i) = self.root_moves.iter().position(|r| r.pv[0] == m) {
                        self.root_moves[..=i].rotate_right(1);
                    }
                    let best = &mut self.root_moves[0];
                    best.score = last_best_score;
                    best.uci_score = last_best_score;
                    best.pv.clone_from(&last_best_line);
                    best.unset_inexact();
                    if self.is_main {
                        pv_sent = false;
                    }
                } else if aborted_loss {
                    best.inexact_lower = true;
                }
            }

            let best_score = self.root_moves[0].score;
            if self.limits.mate != 0
                && !self.stopped()
                && is_mate_or_mated(best_score)
                && VALUE_MATE - best_score.abs() <= 2 * self.limits.mate
            {
                self.cx.signals.stop();
            }
            if !self.is_main {
                continue;
            }

            if skill.enabled() && skill.time_to_pick(self.root_depth) {
                skill.pick_best(&self.root_moves, multi_pv, &mut self.manager.rng);
            }

            // Is there time for the next iteration?
            if self.limits.use_time_management()
                && !self.stopped()
                && !self.manager.stop_on_ponderhit
            {
                let effort = self.root_moves[0].effort * 100000 / total_effort.max(1);
                let previous_average = self.manager.best_previous_average_score;
                let falling_eval = ((11.48
                    + 2.30 * (previous_average - best_score) as f64
                    + 1.1 * (self.manager.iteration_values[iteration] - best_score) as f64)
                    / 100.0)
                    .clamp(0.576, 1.728);

                // Use less time if the best move is stable
                let stable = (self.root_depth - last_best_depth) as f64;
                time_reduction = interpolate(stable, 4.96, 18.79, 0.639, 1.712).clamp(0.629, 1.544);
                let reduction =
                    (1.468 + self.manager.previous_time_reduction) / (2.284 * time_reduction);
                best_move_changes /= 2.0;
                best_move_changes += self.cx.take_best_move_changes() as f64;
                let instability = 1.077 + 2.229 * best_move_changes / self.cx.thread_count() as f64;
                let best_effort =
                    interpolate(effort as f64, 75800.0, 104510.0, 0.969, 0.714).clamp(0.693, 0.838);

                let mut total = self.manager.time.optimum() as f64
                    * falling_eval
                    * reduction
                    * instability
                    * best_effort;
                // Show something for a moment if there is only one move
                if self.root_moves.len() == 1 {
                    total = total.min(500.0 * self.limits.npmsec.max(1) as f64);
                }

                let elapsed = self.elapsed() as f64;
                if elapsed > total.min(self.manager.time.maximum() as f64)
                    || self.root_moves[multi_pv - 1].score >= mate_in(3)
                    || best_score == mated_in(2)
                {
                    // While pondering, wait for "ponderhit" or "stop"
                    if self.cx.signals.pondering() {
                        self.manager.stop_on_ponderhit = true;
                    } else {
                        self.cx.signals.stop();
                    }
                } else {
                    let increase = self.cx.signals.pondering() || elapsed <= total * 0.50;
                    self.cx.signals.increase_depth.store(increase, Relaxed);
                }
            }

            // Check movetime here as well: extending a tablebase PV takes time but no nodes,
            // so check_limits() may notice the limit several iterations late.
            if self.limits.move_time != 0
                && !self.cx.signals.pondering()
                && self.elapsed() >= self.limits.move_time
            {
                self.cx.signals.stop();
            }
            self.manager.iteration_values[iteration] = best_score;
            iteration = (iteration + 1) & 3;
        }

        if !self.is_main {
            return false;
        }
        self.manager.previous_time_reduction = time_reduction;

        // With limited strength, exchange the best move with the chosen one
        if skill.enabled() {
            let pick = if skill.best.is_some() {
                skill.best
            } else {
                skill.pick_best(&self.root_moves, multi_pv, &mut self.manager.rng)
            };
            if pick != self.root_moves[0].pv[0] {
                let best_score = self.root_moves[0].score;
                if let Some(i) = self.root_moves.iter().position(|r| r.pv[0] == pick) {
                    self.root_moves.swap(0, i);
                }
                let m = &mut self.root_moves[0];
                // Do not show a loss that is exact but too short
                if m.score == -VALUE_INFINITE {
                    if is_loss(m.previous_score) && m.previous_score < best_score {
                        m.score = m.previous_score;
                        m.uci_score = m.previous_score;
                        m.pv = m.previous_pv.clone();
                        (m.inexact_lower, m.inexact_upper) = (true, false);
                    }
                } else if is_loss(m.score) && m.score < best_score {
                    (m.inexact_lower, m.inexact_upper) = (true, false);
                }
                pv_sent = false;
            }
        }
        pv_sent
    }

    /// Searches one line with a small window around the expected score, which
    /// grows until the score is inside.
    fn search_with_window(&mut self, multi_pv: usize, search_again: i32) {
        let current = &self.root_moves[self.pv_index];
        let average = current.average_score;
        let mut delta =
            5 + (self.thread_index % 8) as i32 + current.mean_squared_score.abs() / 11172;
        let mut alpha = (average - delta).max(-VALUE_INFINITE);
        let mut beta = (average + delta).min(VALUE_INFINITE);
        let mut failed_high = 0;
        loop {
            // At least one real increment for every four repeated iterations
            let depth = (self.root_depth - failed_high - 3 * (search_again + 1) / 4).max(1);
            let best_value = self.search::<ROOT>(ROOT_INDEX, alpha, beta, depth, false);

            // The sort is stable, and all moves but the best have the same score
            self.root_moves[self.pv_index..self.pv_last].sort_by_key(RootMove::order);
            if self.stopped() || (best_value > alpha && best_value < beta) {
                return;
            }
            if self.is_main && multi_pv == 1 && self.nodes > NODES_LIMIT_OUTPUT {
                self.output_pv(self.root_depth);
            }
            if best_value <= alpha {
                beta = alpha;
                alpha = (best_value - delta).max(-VALUE_INFINITE);
                failed_high = 0;
                if self.is_main {
                    self.manager.stop_on_ponderhit = false;
                }
            } else {
                alpha = (beta - delta).max(alpha);
                beta = (best_value + delta).min(VALUE_INFINITE);
                failed_high += 1;
            }
            delta += 49 * delta / 128;
        }
    }

    // Moves

    fn do_move(&mut self, m: Move, gives_check: bool, capture: bool, ss: usize) {
        self.tt.prefetch(self.pos.prefetch_key(m));
        let (pc, to) = (self.pos.moved_piece(m), m.to_sq());
        let i = piece_to(pc, to);
        for distance in [1, 3, 5] {
            let table = self.node(ss - distance).continuation_correction;
            prefetch(&self.own.continuation_correction[table & 1023][i]);
        }
        if capture {
            let threats = self.pos.threats_by(ALL_PIECES);
            self.node_mut(ss).capture_entry = capture_index(self.pos, m, threats);
        }
        self.nodes += 1;
        self.counters.nodes.store(self.nodes, Relaxed);

        let dirties = self.accumulators.push(self.pos);
        let shared = self.shared;
        self.pos.do_move_tracked(m, gives_check, dirties, |keys, pc, to| {
            shared.prefetch(keys, pc, to);
        });
        let node = self.node_mut(ss);
        node.current_move = m;
        node.continuation = continuation(node.in_check, capture, pc, to);
        node.continuation_correction = i;
    }

    fn undo_move(&mut self, m: Move) {
        self.pos.undo_move(m);
        self.accumulators.pop();
    }

    fn evaluate(&mut self) -> Value {
        evaluate::evaluate(self.net, self.pos, self.accumulators, self.caches)
    }

    // Histories

    /// Expected error of the static evaluation, scaled by 131072. Inlined into the two
    /// searches, as GCC does for Stockfish; LLVM kept it apart.
    #[inline(always)]
    fn correction_value(&self, ss: usize) -> i32 {
        let pawn = self.shared.pawn_correction(self.pos).get();
        let minor = self.shared.minor_correction(self.pos).get();
        let white = self.shared.non_pawn_correction(self.pos, WHITE).get();
        let black = self.shared.non_pawn_correction(self.pos, BLACK).get();
        let m = self.node(ss - 1).current_move;
        let continuation = if m.is_ok() {
            let i = piece_to(self.pos.piece_on(m.to_sq()), m.to_sq());
            8335 * self.continuation_correction(ss - 2, i)
                + 8337 * self.continuation_correction(ss - 4, i)
                + 6237 * self.continuation_correction(ss - 6, i)
        } else {
            76511
        };
        14120 * pawn + 9650 * minor + 12401 * (white + black) + continuation
    }

    #[inline(always)]
    fn continuation_correction(&self, node: usize, i: usize) -> i32 {
        let table = self.node(node).continuation_correction;
        self.own.continuation_correction[table & 1023][i].get()
    }

    fn update_correction_history(&mut self, ss: usize, bonus: i32) {
        self.shared.pawn_correction(self.pos).add(bonus);
        self.shared.minor_correction(self.pos).add(bonus * 144 / 128);
        self.shared.non_pawn_correction(self.pos, WHITE).add(bonus * 179 / 128);
        self.shared.non_pawn_correction(self.pos, BLACK).add(bonus * 179 / 128);
        let m = self.node(ss - 1).current_move;
        if m.is_ok() {
            let i = piece_to(self.pos.piece_on(m.to_sq()), m.to_sq());
            for (distance, weight) in [(2, 124), (4, 70), (6, 32)] {
                let table = self.node(ss - distance).continuation_correction;
                self.own.continuation_correction[table & 1023][i].add(bonus * weight / 128);
            }
        }
    }

    /// Updates the tables for the current move after moves of previous plies.
    fn update_continuation_histories(&self, ss: usize, pc: Piece, to: Square, bonus: i32) {
        let mut positive = 0;
        for (distance, weight) in [(1, 511), (2, 345), (3, 151), (4, 257), (6, 203)] {
            if self.node(ss).in_check && distance > 2 {
                break;
            }
            let node = self.node(ss - distance);
            if node.current_move.is_ok() {
                let entry = &self.shared.continuation(node.continuation)[piece_to(pc, to)];
                positive += (entry.get() > 0) as i32;
                // Scale up the update for consistently positive history
                let multiplier = 96 + 5 * positive;
                let near = 73 * (distance < 2) as i32;
                entry.add(bonus * weight * multiplier / 65536 + near);
            }
        }
    }

    fn update_quiet_histories(&mut self, ss: usize, m: Move, bonus: i32) {
        let us = self.pos.side_to_move();
        self.own.main[us & 1][m.0 as usize].add(bonus);
        if let Some(table) = self.own.low_ply.get_mut(ss - ROOT_INDEX) {
            table[m.0 as usize].add(bonus * 734 / 1024);
        }
        let (pc, to) = (self.pos.moved_piece(m), m.to_sq());
        self.update_continuation_histories(ss, pc, to, bonus * 795 / 1024);
        let weight = if bonus > -5 { 1056 } else { 423 };
        self.shared.pawn(self.pos)[piece_to(pc, to)].add(bonus * weight / 1024);
    }

    /// Updates the tables when a best move was found.
    #[allow(clippy::too_many_arguments)]
    fn update_all_histories(
        &mut self,
        ss: usize,
        best: Move,
        prev_sq: Square,
        quiets: &SearchedList,
        captures: &SearchedList,
        depth: Depth,
        tt_move: Move,
    ) {
        let threats = self.pos.threats_by(ALL_PIECES);
        let mut bonus = (133 * depth - 85).min(1379)
            + 378 * (best == tt_move) as i32
            + 38 * self.node(ss - 1).stat_score / 1024;
        let malus = (968 * depth - 235).min(2244);
        // In C++ this is an unsigned product of 64 bits
        let count = (quiets.len() + captures.len()) as u64;
        bonus = bonus.wrapping_add(((bonus as i64 as u64).wrapping_mul(count) / 256) as i32);

        if !self.pos.capture_stage(best) {
            self.update_quiet_histories(ss, best, bonus * 903 / 1024);
            let mut malus = malus * 1168 / 1024;
            for &m in quiets.as_slice() {
                malus = malus * 922 / 1024;
                self.update_quiet_histories(ss, m, -malus);
            }
        } else {
            self.own.capture[capture_index(self.pos, best, threats)].add(bonus * 1423 / 1024);
        }

        // Extra penalty for an early quiet move of the opponent
        let previous = self.node(ss - 1);
        if previous.move_count == 1 + previous.tt_hit as i32
            && self.pos.captured_piece() == NO_PIECE
        {
            let pc = self.pos.piece_on(prev_sq);
            self.update_continuation_histories(ss - 1, pc, prev_sq, -malus * 704 / 1024);
        }
        for &m in captures.as_slice() {
            self.own.capture[capture_index(self.pos, m, threats)].add(-malus * 1380 / 1024);
        }
    }

    // The search

    /// Whether the moves go back and forth, to avoid extensions without end.
    fn is_shuffling(&self, m: Move, ss: usize) -> bool {
        if self.pos.capture_stage(m) || self.pos.rule50_count() < 10 {
            return false;
        }
        if self.pos.rep_window() < 6 || ss - ROOT_INDEX < 20 {
            return false;
        }
        let (m2, m4) = (self.node(ss - 2).current_move, self.node(ss - 4).current_move);
        // The squares of "none" and "null" are 0 and 0, or 1 and 1
        let raw_from = |m: Move| m.0 >> 6 & 63;
        let raw_to = |m: Move| m.0 & 63;
        raw_from(m) == raw_to(m2) && raw_from(m2) == raw_to(m4)
    }

    #[inline(always)]
    fn reduction(&self, improving: bool, depth: Depth, move_count: i32) -> i32 {
        let scale =
            self.reductions[depth as usize & 255] * self.reductions[move_count as usize & 255];
        scale + (!improving) as i32 * scale * 193 / 512 + 961
    }

    fn tables(&self) -> Tables<'_> {
        Tables { pos: self.pos, own: self.own, shared: self.shared }
    }

    /// The value of the position for the side to move. `ss` is the index of
    /// the node, `cut_node` whether it is expected to fail high.
    fn search<const NODE: u8>(
        &mut self,
        ss: usize,
        mut alpha: Value,
        mut beta: Value,
        mut depth: Depth,
        cut_node: bool,
    ) -> Value {
        let pv_node = NODE != NON_PV;
        let root_node = NODE == ROOT;
        let all_node = !(pv_node || cut_node);

        if depth <= 0 {
            return if pv_node {
                self.qsearch::<true>(ss, alpha, beta)
            } else {
                self.qsearch::<false>(ss, alpha, beta)
            };
        }
        depth = depth.min(MAX_PLY - 1);
        debug_assert!(-VALUE_INFINITE <= alpha && alpha < beta && beta <= VALUE_INFINITE);
        debug_assert!(pv_node || alpha == beta - 1);
        debug_assert!(!(pv_node && cut_node));
        let ply = (ss - ROOT_INDEX) as i32;

        // Can the side to move force a repetition?
        if !root_node && alpha < VALUE_DRAW && self.pos.upcoming_repetition(ply) {
            alpha = value_draw(self.nodes);
            if alpha >= beta {
                return alpha;
            }
        }

        // Step 1. Initialize the node
        let in_check = self.pos.checkers() != 0;
        let previous = *self.node(ss - 1);
        let follow_pv = root_node
            || (previous.follow_pv
                && self.last_line.as_slice().get(ply as usize - 1) == Some(&previous.current_move));
        let node = self.node_mut(ss);
        node.in_check = in_check;
        node.move_count = 0;
        node.follow_pv = follow_pv;
        if self.is_main {
            self.check_time();
        }
        if pv_node && self.sel_depth < ply + 1 {
            self.sel_depth = ply + 1;
        }

        if !root_node {
            // Step 2. Aborted search or immediate draw
            if self.stopped() || self.pos.is_draw(ply) || ply >= MAX_PLY {
                return if ply >= MAX_PLY && !in_check {
                    self.evaluate()
                } else {
                    value_draw(self.nodes)
                };
            }
            // Step 3. Mate distance pruning: a shorter mate was already found
            alpha = alpha.max(mated_in(ply));
            beta = beta.min(mate_in(ply + 1));
            if alpha >= beta {
                return alpha;
            }
        }

        let us = self.pos.side_to_move();
        let prior_capture = self.pos.captured_piece() != NO_PIECE;
        let excluded_move = self.node(ss).excluded_move;
        let prior_reduction = previous.reduction;
        let prev_sq =
            if previous.current_move.is_ok() { previous.current_move.to_sq() } else { SQ_NONE };
        self.node_mut(ss - 1).reduction = 0;
        self.node_mut(ss).stat_score = 0;
        self.node_mut(ss + 2).cutoff_count = 0;
        self.node_mut(ss + 1).prior_null_fail_high = 0;
        self.node_mut(ss).eval_record = VALUE_NONE;
        self.node_mut(ss).sibling_gain = self.node(ss - 2).sibling_gain;

        let mut best_value = -VALUE_INFINITE;
        let mut max_value = VALUE_INFINITE;
        let correction_value = self.correction_value(ss);

        // Step 4. Transposition table lookup
        let key = self.pos.key();
        let (tt_hit, mut tt, tt_writer) = self.tt.probe(key);
        if root_node {
            tt.mv = self.root_moves[self.pv_index].pv[0];
        }
        tt.value = value_from_tt(tt.value, ply, self.pos.rule50_count());
        let node = self.node_mut(ss);
        node.tt_hit = tt_hit;
        if excluded_move.is_none() {
            node.tt_pv = pv_node || tt.is_pv;
        }
        let mut tt_pv = node.tt_pv;
        let tt_capture = tt.mv.is_some() && self.pos.capture_stage(tt.mv);

        // Step 5. Static evaluation
        let mut unadjusted_eval = VALUE_NONE;
        let mut static_eval;
        let mut eval;
        if in_check {
            static_eval = self.node(ss - 2).static_eval;
            eval = static_eval;
        } else if excluded_move.is_some() {
            static_eval = self.node(ss).static_eval;
            unadjusted_eval = static_eval;
            eval = static_eval;
        } else {
            unadjusted_eval = if is_valid(tt.eval) { tt.eval } else { self.evaluate() };
            static_eval = corrected(unadjusted_eval, correction_value);
            eval = static_eval;
            // The value in the table can be a better evaluation
            if supports_eval_adjustment(&tt, static_eval) {
                eval = tt.value;
            }
            if !tt_hit {
                let (none, depth) = (Move::NONE, DEPTH_UNSEARCHED);
                tt_writer.write(key, VALUE_NONE, tt_pv, BOUND_NONE, depth, none, unadjusted_eval);
            }
        }
        self.node_mut(ss).static_eval = static_eval;

        // Did the evaluation become better for us with our last move, or worse
        // for the opponent with theirs?
        let eval_change = if is_valid(previous.static_eval) && is_valid(static_eval) {
            previous.static_eval + static_eval
        } else {
            0
        };
        let mut improving = static_eval > self.node(ss - 2).static_eval;
        let opponent_worsening = eval_change > 0;

        // Adjust the depth if the reduction of the last move was wrong
        if prior_reduction >= 3 && !opponent_worsening {
            depth += 1;
        }
        if prior_reduction >= 2 && depth >= 2 && eval_change > 166 {
            depth -= 1;
        }
        // A reduced move whose gain in static evaluation beats that of every
        // reduced move before it gets one ply back. The moves of a singular
        // search do not count.
        if prior_reduction >= 1
            && !in_check
            && !previous.in_check
            && previous.excluded_move.is_none()
        {
            let gain = -eval_change;
            let record = &mut self.node_mut(ss - 1).eval_record;
            if !is_valid(*record) {
                *record = gain;
            } else if gain > *record {
                *record = gain;
                depth += 1;
            }
        }

        // Step 6. Cutoff with the value from the table
        if !pv_node
            && excluded_move.is_none()
            && is_valid(tt.value)
            && tt.depth > depth - (tt.value <= beta) as i32
        {
            let fails_high = tt.value >= beta;
            if bound_fits(&tt, fails_high) && (cut_node == fails_high || depth > 4) {
                if tt.mv.is_some() && fails_high {
                    if !tt_capture {
                        self.update_quiet_histories(ss, tt.mv, 142 * depth);
                    }
                    if prev_sq != SQ_NONE && previous.move_count < 5 && !prior_capture {
                        let pc = self.pos.piece_on(prev_sq);
                        self.update_continuation_histories(ss - 1, pc, prev_sq, -2240);
                    }
                }
                // The same position can have another value close to the 50 move rule
                if self.pos.rule50_count() < 96 {
                    if depth >= 7
                        && tt.mv.is_some()
                        && self.pos.legal(tt.mv)
                        && !is_decisive(tt.value)
                    {
                        // Check that the position after the move agrees
                        let (_, next, _) = self.tt.probe(self.pos.key_after(tt.mv));
                        if !is_valid(next.value) || fails_high == (-next.value >= beta) {
                            return tt.value;
                        }
                    } else {
                        return tt.value;
                    }
                }
            } else if depth > 5 {
                // The entry is useless if only the bound prevented the cutoff
                tt_writer.penalize(1);
            }
        }

        // Step 7. Tablebases
        if !root_node && excluded_move.is_none() && self.can_probe_tablebase(depth) {
            if self.is_main {
                self.manager.calls = 0;
            }
            if let Some((wdl, _)) = self.cx.tables.probe_wdl(self.pos) {
                self.counters.tb_hits.fetch_add(1, Relaxed);
                let draw_range = self.cx.tb.use_rule50 as i32;
                let (value, bound) = if wdl < -draw_range {
                    (-VALUE_TB + ply, BOUND_UPPER)
                } else if wdl > draw_range {
                    (VALUE_TB - ply, BOUND_LOWER)
                } else {
                    (VALUE_DRAW + 2 * wdl, BOUND_EXACT)
                };
                if bound == BOUND_EXACT
                    || (if bound == BOUND_LOWER { value >= beta } else { value <= alpha })
                {
                    let (v, d) = (value_to_tt(value, ply), (depth + 6).min(MAX_PLY - 1));
                    tt_writer.write(key, v, tt_pv, bound, d, Move::NONE, unadjusted_eval);
                    return value;
                }
                if pv_node {
                    if bound == BOUND_LOWER {
                        best_value = value;
                        alpha = alpha.max(best_value);
                    } else {
                        max_value = value;
                    }
                }
            }
        }

        if !in_check {
            // Improve the order of quiet moves by the change of the evaluation
            if previous.current_move.is_ok() && !previous.in_check && !prior_capture {
                let mut change = (-eval_change).clamp(-191, 177) + 60;

                // Judge the move against its siblings, as a pending threat can make
                // every move lose eval. The running average of the siblings starts
                // from the one two plies earlier.
                let baseline = self.node(ss - 1).sibling_gain;
                self.node_mut(ss - 1).sibling_gain += (change - baseline) / 4;
                change -= baseline;

                let pc = self.pos.piece_on(prev_sq);
                let grandparent = self.node(ss - 2);
                if grandparent.current_move.is_ok() {
                    self.shared.continuation(grandparent.continuation)[piece_to(pc, prev_sq)]
                        .add(change * 4 + 112);
                }

                self.own.main[us ^ 1][previous.current_move.0 as usize].add(change * 10);
                if !tt_hit && type_of(pc) != PAWN && previous.current_move.kind() != PROMOTION {
                    self.shared.pawn(self.pos)[piece_to(pc, prev_sq)].add(change * 14);
                }
            }

            // Step 8. Razoring: only captures can help if the evaluation is very low
            if all_node && eval < alpha - 339 * depth && !self.seek_mate {
                return self.qsearch::<false>(ss, alpha, beta);
            }

            // Step 9. Futility pruning: the evaluation is far above beta
            if !tt_pv
                && depth < if self.seek_mate { 6 } else { 19 }
                && eval >= beta
                && (tt.mv.is_none() || tt_capture)
                && !is_loss(beta)
                && !is_win(eval)
            {
                let factor = (45 + depth * 4).min(87) - 20 * !tt_hit as i32;
                let margin = factor * depth
                    - (2790 * improving as i32 + 316 * opponent_worsening as i32) * factor / 1024
                    + correction_value.abs() / 187260;
                if eval - margin >= beta {
                    return (702 * beta + 322 * eval) / 1024;
                }
            }

            // Step 10. Null move: is the position good enough to skip a move?
            if cut_node
                && static_eval + 50 * self.node(ss).prior_null_fail_high
                    >= beta - 14 * depth - 46 * improving as i32 + 368
                && excluded_move.is_none()
                && self.pos.non_pawn_material(us) != 0
                && ply >= self.null_min_ply
                && beta >= -2028
            {
                let mut r = 7 + depth / 3 + ((static_eval - beta) / 261).clamp(0, ply / 2)
                    - (self.thread_index & 1) as i32;
                r -= self.seek_mate as i32 * r / 2;
                self.pos.do_null_move();
                let node = self.node_mut(ss);
                node.current_move = Move::NULL;
                node.continuation = 0;
                node.continuation_correction = 0;
                let null_value = -self.search::<NON_PV>(ss + 1, -beta, -beta + 1, depth - r, false);
                self.pos.undo_null_move();

                if null_value >= beta && !is_win(null_value) {
                    if self.null_min_ply != 0 || depth < 16 {
                        self.node_mut(ss).prior_null_fail_high += 1;
                        // Our side to move is probably worth at least the static evaluation
                        return null_value.max(static_eval);
                    }
                    // Verify at high depth, without null moves for some plies
                    self.null_min_ply = ply + 3 * (depth - r) / 4;
                    let v = self.search::<NON_PV>(ss, beta - 1, beta, depth - r, false);
                    self.null_min_ply = 0;
                    // The search of the same node has changed these
                    (tt_pv, static_eval) = (self.node(ss).tt_pv, self.node(ss).static_eval);
                    if v >= beta {
                        self.node_mut(ss).prior_null_fail_high += 1;
                        return null_value;
                    }
                } else if null_value >= beta - 57 && depth >= 2 {
                    // Almost: a real move is likely to reach beta
                    depth -= 1;
                }
            }
            improving |= static_eval >= beta;

            // Step 11. Reduce the depth without a move from the table
            if !all_node && depth >= 6 && tt.mv.is_none() {
                depth -= 1;
            }

            // Load the histories that the quiet moves of our pieces will need
            let pawn = self.shared.pawn(self.pos);
            let history1 = self.shared.continuation(self.node(ss - 1).continuation);
            let history2 = self.shared.continuation(self.node(ss - 2).continuation);
            for pt in PAWN..=KING {
                for s in [SQ_A1, SQ_A5] {
                    let i = piece_to(make_piece(us, pt), s);
                    prefetch(&pawn[i]);
                    prefetch(&history1[i]);
                    prefetch(&history2[i]);
                }
            }

            // Step 12. ProbCut: a capture that reaches much more than beta with a
            // reduced search
            let cut_beta = beta + 242 - 66 * improving as i32;
            if depth >= 3
                && beta != VALUE_INFINITE
                && !is_decisive(beta)
                && !(is_valid(tt.value) && tt.value < cut_beta)
            {
                let mut mp = MovePicker::for_prob_cut(self.pos, tt.mv, cut_beta - static_eval);
                let cut_depth = depth - if improving { 5 } else { 3 };
                loop {
                    let m = mp.next(self.tables());
                    if m.is_none() {
                        break;
                    }
                    if m == excluded_move {
                        continue;
                    }
                    self.do_move(m, self.pos.gives_check(m), true, ss);
                    let mut value = -self.qsearch::<false>(ss + 1, -cut_beta, -cut_beta + 1);
                    if value >= cut_beta && cut_depth > 0 {
                        value = -self.search::<NON_PV>(
                            ss + 1,
                            -cut_beta,
                            -cut_beta + 1,
                            cut_depth,
                            !cut_node,
                        );
                    }
                    self.undo_move(m);
                    if value >= cut_beta {
                        let (v, d) = (value_to_tt(value, ply), cut_depth + 1);
                        tt_writer.write(key, v, tt_pv, BOUND_LOWER, d, m, unadjusted_eval);
                        if !is_decisive(value) {
                            return value - (cut_beta - beta);
                        }
                    }
                }
            }
        }

        // Step 13. A small ProbCut idea
        let cut_beta = beta + 404;
        if tt.bound & BOUND_LOWER != 0
            && tt.depth >= depth - 4
            && tt.value >= cut_beta
            && !is_decisive(beta)
            && is_valid(tt.value)
            && !is_decisive(tt.value)
            && !self.seek_mate
        {
            return cut_beta;
        }

        let continuations = [1, 2, 3, 4, 5, 6].map(|i| self.node(ss - i).continuation);
        let shared = self.shared;
        let history1 = shared.continuation(continuations[0]);
        let history2 = shared.continuation(continuations[1]);
        let mut mp = MovePicker::new(self.pos, tt.mv, depth, ply, continuations);
        let mut captures_searched = SearchedList::new();
        let mut quiets_searched = SearchedList::new();
        let mut value = best_value;
        let mut best_move = Move::NONE;
        let mut move_count = 0;

        // Step 14. Loop through all moves
        loop {
            let m = mp.next(self.tables());
            if m.is_none() {
                break;
            }
            if m == excluded_move {
                continue;
            }
            // At the root, search only the moves of the current group that are
            // not part of an earlier line
            if root_node {
                let moves = &self.root_moves[self.pv_index..self.pv_last];
                if !moves.iter().any(|r| r.pv[0] == m) {
                    continue;
                }
            }
            move_count += 1;
            self.node_mut(ss).move_count = move_count;
            if root_node && self.is_main && self.nodes > NODES_LIMIT_OUTPUT {
                let name = crate::uci::move_name(m, self.pos.is_chess960());
                let number = move_count as usize + self.pv_index;
                self.cx.listener.on_iteration(depth, &name, number);
            }
            if pv_node {
                self.line_mut(ss + 1).len = 0;
            }

            let mut extension = 0;
            let capture = self.pos.capture_stage(m);
            let gives_check = self.pos.gives_check(m);
            let moved_piece = self.pos.moved_piece(m);
            let to = m.to_sq();
            let i = piece_to(moved_piece, to);
            let mut new_depth = depth - 1;

            let mut r = self.reduction(improving, depth, move_count);
            if pv_node {
                r -= 532;
            }
            if tt_pv {
                r += 958;
            }

            // Step 15. Pruning at shallow depth
            if !root_node
                && self.pos.non_pawn_material(us) != 0
                && best_value != -VALUE_INFINITE
                && !is_loss(best_value)
            {
                if move_count >= (3 + depth * depth) / (2 - improving as i32) {
                    mp.skip_quiet_moves();
                }
                let mut lmr_depth = new_depth - r / 1024;
                if capture || gives_check {
                    let threats = self.pos.threats_by(ALL_PIECES);
                    let history = self.own.capture[capture_index(self.pos, m, threats)].get();
                    if !gives_check && lmr_depth < 8 {
                        let futility_value = static_eval
                            + 234
                            + 238 * lmr_depth
                            + piece_value(self.pos.piece_on(to))
                            + 117 * history / 1024;
                        if futility_value <= alpha {
                            continue;
                        }
                    }
                    // Avoid pruning sacrifices of the last piece for stalemate
                    let margin = 173 * depth + history * 33 / 1024;
                    if (alpha >= VALUE_DRAW
                        || self.pos.non_pawn_material(us) != piece_value(moved_piece))
                        && !self.pos.see_ge(m, -margin)
                    {
                        continue;
                    }
                } else if !follow_pv || !pv_node {
                    let mut history = (961 * history1[i].get()
                        + 923 * history2[i].get()
                        + 1012 * shared.pawn(self.pos)[i].get())
                        / 1024;
                    if history < -4346 * depth {
                        continue;
                    }
                    history += 69 * self.own.main[us & 1][m.0 as usize].get() / 32;
                    lmr_depth += lmr_history(history, depth);
                    let futility_value =
                        static_eval + 112 * lmr_depth + 86 * (static_eval > alpha) as i32 + 152;
                    if !in_check && lmr_depth < 12 && futility_value <= alpha {
                        if best_value <= futility_value && !is_win(futility_value) {
                            best_value = futility_value;
                        }
                        continue;
                    }
                    lmr_depth = lmr_depth.max(0);
                    if !self.pos.see_ge(m, -25 * lmr_depth * lmr_depth) {
                        continue;
                    }
                }
            }

            // Step 16. Extend the move from the table if all others are worse,
            // which a search without it shows
            if !root_node
                && m == tt.mv
                && excluded_move.is_none()
                && depth >= 6 + tt_pv as i32
                && is_valid(tt.value)
                && !is_decisive(tt.value)
                && tt.bound & BOUND_LOWER != 0
                && tt.depth >= depth - 3
                && !self.is_shuffling(m, ss)
                && !self.seek_mate
            {
                let singular_beta =
                    tt.value - (947 + 970 * (tt_pv && !pv_node) as i32) * depth / 1024;
                self.node_mut(ss).excluded_move = m;
                let singular_depth = new_depth / 2;
                value = self.search::<NON_PV>(
                    ss,
                    singular_beta - 1,
                    singular_beta,
                    singular_depth,
                    cut_node,
                );
                self.node_mut(ss).excluded_move = Move::NONE;
                tt_pv = self.node(ss).tt_pv;

                if value < singular_beta {
                    let adjustment = correction_value.abs() / 201447;
                    let quiet = !tt_capture as i32;
                    let deep = (ply > self.root_depth) as i32;
                    let double_margin = -2 + 191 * pv_node as i32
                        - 161 * quiet
                        - adjustment
                        - 383 * self.own.tt_move.get() / 32768
                        - deep * 37;
                    let triple_margin = 70 + 267 * pv_node as i32 - 198 * quiet + 79 * tt_pv as i32
                        - adjustment
                        - deep * 42;
                    extension = 1
                        + (value < singular_beta - double_margin) as i32
                        + (value < singular_beta - triple_margin) as i32;
                    depth += 1;
                } else if value >= beta && !is_decisive(value) {
                    // Several moves fail high, so this node most likely does
                    self.own.tt_move.add(-396 - 102 * depth);
                    if !in_check && value > static_eval {
                        let bonus = ((value - static_eval) * 755 / 1024).min(274);
                        self.update_correction_history(ss, bonus);
                    }
                    return value;
                } else if tt.value >= beta || cut_node {
                    // Other moves are good as well
                    extension = -3;
                }
            }

            let nodes_before = self.nodes;

            // Step 17. Make the move
            self.do_move(m, gives_check, capture, ss);
            new_depth += extension;

            // Step 18. Reduce late moves
            if pv_node || depth > 1 {
                if tt_pv {
                    r -= 3188
                        + pv_node as i32 * 986
                        + (is_valid(tt.value) && tt.value > alpha) as i32 * 889
                        + (tt.depth >= depth) as i32 * (834 + cut_node as i32 * 933);
                }
                r += 696;
                r -= move_count * 70;
                r -= correction_value.abs() / 25622;
                if cut_node {
                    r += 4267 + 1031 * tt.mv.is_none() as i32;
                }
                if tt_capture {
                    r += 1057;
                }
                let cutoffs = self.node(ss + 1).cutoff_count;
                if cutoffs > 1 {
                    r += 257 + 1061 * (cutoffs > 2) as i32 + 1154 * all_node as i32;
                } else if m == tt.mv {
                    r -= 1909;
                }
                let stat_score = if capture {
                    let entry = self.node(ss).capture_entry;
                    (973 * piece_value(self.pos.captured_piece())
                        + 124 * self.own.capture[entry & 0x3FFF].get())
                        / 128
                } else {
                    (2236 * self.own.main[us & 1][m.0 as usize].get()
                        + 1160 * history1[i].get()
                        + 1082 * history2[i].get())
                        / 1024
                };
                self.node_mut(ss).stat_score = stat_score;
                r -= stat_score * 429 / 4096;
                if !capture && alpha != -VALUE_INFINITE && !is_decisive(alpha) {
                    r += 3 * (alpha - eval).clamp(-64, 96);
                }
                if all_node {
                    r += r * 268 / (256 * depth + 286);
                }
                if self.seek_mate && r > 0 {
                    r += if gives_check { -r } else { r } / 4;
                }
            }

            if depth >= 2 && move_count > 1 {
                // A negative reduction is a limited extension
                let most = if ply < 2 * self.root_depth { 2 } else { 0 };
                let d = (new_depth + (-r / 1024).min(most)).max(1) + pv_node as i32;
                self.node_mut(ss).reduction = new_depth - d;
                value = -self.search::<NON_PV>(ss + 1, -(alpha + 1), -alpha, d, true);
                self.node_mut(ss).reduction = 0;

                // Search again with full depth if the move is better than expected
                if value > alpha {
                    let deeper = d < new_depth && value > best_value + 58;
                    let shallower = value < best_value + 8;
                    new_depth += deeper as i32 - shallower as i32;
                    if new_depth > d {
                        value = -self.search::<NON_PV>(
                            ss + 1,
                            -(alpha + 1),
                            -alpha,
                            new_depth,
                            !cut_node,
                        );
                    }
                    self.update_continuation_histories(ss, moved_piece, to, 1305);
                }
            } else if !pv_node || move_count > 1 {
                // Step 19. Full depth without reductions
                if tt.mv.is_none() {
                    r += 1244;
                }
                let d = new_depth - (r > 5210) as i32 * (1 + (new_depth > 2) as i32);
                value = -self.search::<NON_PV>(ss + 1, -(alpha + 1), -alpha, d, !cut_node);
            }

            // Step 20. Full window for the first move and for better ones
            if pv_node && (move_count == 1 || value > alpha) {
                self.line_mut(ss + 1).len = 0;
                if root_node
                    || (m == tt.mv
                        && ((is_valid(tt.value) && is_decisive(tt.value) && tt.depth > 0)
                            || tt.depth > 1))
                {
                    new_depth = new_depth.max(1);
                }
                value = -self.search::<PV>(ss + 1, -beta, -alpha, new_depth, false);
            }

            // Step 21. Undo the move
            self.undo_move(m);
            debug_assert!(value > -VALUE_INFINITE && value < VALUE_INFINITE);

            // Step 22. Is it a new best move? The value of an aborted search
            // cannot be trusted.
            if self.stopped() {
                return VALUE_ZERO;
            }
            if root_node {
                let nodes = self.nodes - nodes_before;
                let line = self.lines[ss + 1].as_slice();
                if let Some(rm) = self.root_moves.iter_mut().find(|r| r.pv[0] == m) {
                    rm.update_statistics(value, nodes);
                    if move_count == 1 || value > alpha {
                        rm.update_pv(value, alpha, beta, self.sel_depth, line);
                        if move_count > 1 && self.pv_index == 0 {
                            self.counters.best_move_changes.fetch_add(1, Relaxed);
                        }
                    } else {
                        // Keeps the order, because the sort is stable
                        rm.score = -VALUE_INFINITE;
                    }
                }
            }

            // Sometimes prefer a later move with an equal value
            let inc = (value == best_value
                && ply + 2 >= self.root_depth
                && self.nodes & 14 == 0
                && !is_win(value.abs() + 1)) as Value;
            if value + inc > best_value {
                best_value = value;
                if value + inc > alpha {
                    best_move = m;
                    if pv_node && !root_node {
                        self.extend_line(ss, m);
                    }
                    if value < beta {
                        // Search the other moves less deeply
                        if depth > 3 && depth < 12 && !is_decisive(value) {
                            depth -= 3;
                        }
                        alpha = value;
                    } else {
                        self.node_mut(ss).cutoff_count += (extension < 2 || pv_node) as i32;
                        break;
                    }
                }
            }
            if m != best_move && move_count <= 32 {
                if capture { &mut captures_searched } else { &mut quiets_searched }.push(m);
            }
        }

        // Step 23. Mate, stalemate and statistics
        debug_assert!(
            move_count != 0
                || !in_check
                || excluded_move.is_some()
                || MoveList::legal(self.pos).is_empty()
        );
        if !is_decisive(best_value)
            && best_value > beta
            && alpha != -VALUE_INFINITE
            && !is_decisive(alpha)
        {
            best_value = (best_value * depth + beta) / (depth + 1);
        }
        if move_count == 0 {
            best_value = if excluded_move.is_some() {
                alpha
            } else if in_check {
                mated_in(ply)
            } else {
                VALUE_DRAW
            };
        } else if best_move.is_some() {
            self.update_all_histories(
                ss,
                best_move,
                prev_sq,
                &quiets_searched,
                &captures_searched,
                depth + (!in_check && static_eval <= best_value) as i32,
                tt.mv,
            );
            if !pv_node {
                self.own.tt_move.add(if best_move == tt.mv { 948 } else { -786 });
            }
        } else if !prior_capture && prev_sq != SQ_NONE {
            // Bonus for the quiet move that led here
            let previous = self.node(ss - 1);
            let mut scale = -235 - previous.stat_score / 109;
            scale += (59 * depth).min(431);
            scale += 200 * (previous.move_count > 8) as i32;
            scale += 152 * (!in_check && best_value <= static_eval - 111) as i32;
            scale += 153 * (!previous.in_check && best_value <= -previous.static_eval - 64) as i32;
            let last_move = previous.current_move;
            let bonus = (148 * depth - 83).min(1217) * scale.max(0);
            let pc = self.pos.piece_on(prev_sq);
            // Without a bonus only the entry with the constant of its own changes. The others
            // stay as they are, and what is not written stays in the caches of the other threads.
            if bonus == 0 {
                let node = self.node(ss - 2);
                if node.current_move.is_ok() {
                    self.shared.continuation(node.continuation)[piece_to(pc, prev_sq)].add(73);
                }
            } else {
                self.update_continuation_histories(ss - 1, pc, prev_sq, bonus * 286 / 16384);
                self.own.main[us ^ 1][last_move.0 as usize].add(bonus * 212 / 32768);
                if type_of(pc) != PAWN && last_move.kind() != PROMOTION {
                    self.shared.pawn(self.pos)[piece_to(pc, prev_sq)].add(bonus * 329 / 8192);
                }
            }
        } else if prev_sq != SQ_NONE {
            // Bonus for the capture that led here
            let entry = self.node(ss - 1).capture_entry;
            self.own.capture[entry & 0x3FFF].add(847);
        }

        if pv_node {
            best_value = best_value.min(max_value);
        }
        if best_value <= alpha {
            let previous_pv = self.node(ss - 1).tt_pv;
            self.node_mut(ss).tt_pv |= previous_pv;
        }

        // Step 24. Store the result
        if excluded_move.is_none() && !(root_node && self.pv_index != 0) {
            let bound = if best_value >= beta {
                BOUND_LOWER
            } else if pv_node && best_move.is_some() {
                BOUND_EXACT
            } else {
                BOUND_UPPER
            };
            let d = if move_count != 0 { depth } else { (depth + 6).min(MAX_PLY - 1) };
            let v = value_to_tt(best_value, ply);
            let tt_pv = self.node(ss).tt_pv;
            tt_writer.write(key, v, tt_pv, bound, d, best_move, unadjusted_eval);
        }

        // Learn from the error of the static evaluation
        if !in_check
            && !(best_move.is_some() && self.pos.capture(best_move))
            && (best_value > static_eval) == best_move.is_some()
        {
            let weight = if best_move.is_some() { 12 } else { 19 };
            let limit = CORRECTION_LIMIT / 4;
            let bonus = ((best_value - static_eval) * depth * weight / 128).clamp(-limit, limit);
            self.update_correction_history(ss, 1057 * bonus / 1024);
        }
        debug_assert!(best_value > -VALUE_INFINITE && best_value < VALUE_INFINITE);
        best_value
    }

    /// Sets the line of a node to a move followed by the line of the next node.
    fn extend_line(&mut self, ss: usize, m: Move) {
        let (head, tail) = self.lines.split_at_mut(ss + 1);
        let (line, next) = (&mut head[ss], &tail[0]);
        let n = next.len.min(MAX_PLY as usize);
        line.moves[0] = m;
        line.moves[1..=n].copy_from_slice(&next.moves[..n]);
        line.len = n + 1;
    }

    fn can_probe_tablebase(&self, depth: Depth) -> bool {
        let tb = &self.cx.tb;
        if tb.cardinality == 0 {
            return false;
        }
        let pieces = self.pos.count_both(ALL_PIECES);
        pieces <= tb.cardinality
            && (pieces < tb.cardinality || depth >= tb.probe_depth)
            && self.pos.rule50_count() == 0
            && !self.pos.can_castle(ANY_CASTLING)
    }

    /// Searches only captures, or evasions of a check, because the evaluation
    /// is misleading while pieces can be captured.
    fn qsearch<const PV_NODE: bool>(&mut self, ss: usize, mut alpha: Value, beta: Value) -> Value {
        debug_assert!(-VALUE_INFINITE <= alpha && alpha < beta && beta <= VALUE_INFINITE);
        debug_assert!(PV_NODE || alpha == beta - 1);
        let ply = (ss - ROOT_INDEX) as i32;

        if alpha < VALUE_DRAW && self.pos.upcoming_repetition(ply) {
            alpha = value_draw(self.nodes);
            if alpha >= beta {
                return alpha;
            }
        }

        // Step 1. Initialize the node
        let in_check = self.pos.checkers() != 0;
        self.node_mut(ss).in_check = in_check;
        if PV_NODE {
            self.line_mut(ss + 1).len = 0;
            self.line_mut(ss).len = 0;
            self.sel_depth = self.sel_depth.max(ply + 1);
        }

        // Step 2. Immediate draw or maximum depth
        if self.pos.is_draw(ply) || ply >= MAX_PLY {
            return if ply >= MAX_PLY && !in_check { self.evaluate() } else { VALUE_DRAW };
        }

        // Step 3. Transposition table lookup
        let key = self.pos.key();
        let (tt_hit, mut tt, tt_writer) = self.tt.probe(key);
        self.node_mut(ss).tt_hit = tt_hit;
        tt.value = value_from_tt(tt.value, ply, self.pos.rule50_count());
        if !PV_NODE
            && tt.depth >= DEPTH_QS
            && is_valid(tt.value)
            && bound_fits(&tt, tt.value >= beta)
        {
            return tt.value;
        }

        // Step 4. Static evaluation. The side to move does not have to capture.
        let mut unadjusted_eval = VALUE_NONE;
        let mut best_value = -VALUE_INFINITE;
        let mut futility_base = -VALUE_INFINITE;
        if !in_check {
            let correction_value = self.correction_value(ss);
            unadjusted_eval = if is_valid(tt.eval) { tt.eval } else { self.evaluate() };
            let static_eval = corrected(unadjusted_eval, correction_value);
            self.node_mut(ss).static_eval = static_eval;
            best_value = static_eval;
            if supports_eval_adjustment(&tt, static_eval) && !is_decisive(tt.value) {
                best_value = tt.value;
            }
            if best_value >= beta {
                best_value = (478 * best_value + 546 * beta) / 1024;
                if !tt_hit {
                    let (none, depth) = (Move::NONE, DEPTH_UNSEARCHED);
                    tt_writer.write(
                        key,
                        VALUE_NONE,
                        false,
                        BOUND_NONE,
                        depth,
                        none,
                        unadjusted_eval,
                    );
                }
                return best_value;
            }
            alpha = alpha.max(best_value);
            futility_base = static_eval + 316;
        }

        let previous = self.node(ss - 1);
        let last_move = previous.current_move;
        let prev_sq = if last_move.is_ok() { last_move.to_sq() } else { SQ_NONE };
        let continuations = [previous.continuation, 0, 0, 0, 0, 0];
        let mut mp = MovePicker::new(self.pos, tt.mv, DEPTH_QS, ply, continuations);
        let mut best_move = Move::NONE;
        let mut move_count = 0;

        // Step 5. Loop through the moves
        loop {
            let m = mp.next(self.tables());
            if m.is_none() {
                break;
            }
            let gives_check = self.pos.gives_check(m);
            let capture = self.pos.capture_stage(m);
            move_count += 1;

            // Step 6. Pruning
            if best_value != -VALUE_INFINITE && !is_loss(best_value) {
                if !gives_check
                    && m.to_sq() != prev_sq
                    && futility_base != -VALUE_INFINITE
                    && !is_loss(futility_base)
                {
                    if move_count > 2 {
                        continue;
                    }
                    let futility_value = futility_base + piece_value(self.pos.piece_on(m.to_sq()));
                    if futility_value <= alpha {
                        best_value = best_value.max(futility_value);
                        continue;
                    }
                    if !self.pos.see_ge(m, alpha - futility_base) {
                        best_value = best_value.max(alpha.min(futility_base));
                        continue;
                    }
                }
                if !capture || !self.pos.see_ge(m, -74) {
                    continue;
                }
            }

            // Step 7. Make and search the move
            self.do_move(m, gives_check, capture, ss);
            let value = -self.qsearch::<PV_NODE>(ss + 1, -beta, -alpha);
            self.undo_move(m);

            // Step 8. Is it a new best move?
            if value > best_value {
                best_value = value;
                if value > alpha {
                    best_move = m;
                    if PV_NODE {
                        self.extend_line(ss, m);
                    }
                    if value >= beta {
                        break;
                    }
                    alpha = value;
                }
            }
        }

        // Step 9. Mate and stalemate. The latter only if it is likely.
        if move_count == 0 {
            if in_check {
                debug_assert!(MoveList::legal(self.pos).is_empty());
                return mated_in(ply);
            }
            let us = self.pos.side_to_move();
            let pushes =
                if us == WHITE { self.pos.of(us, PAWN) << 8 } else { self.pos.of(us, PAWN) >> 8 };
            if pushes & !self.pos.pieces() == 0
                && self.pos.non_pawn_material(us) == 0
                && type_of(self.pos.captured_piece()) >= KNIGHT
                && MoveList::legal(self.pos).is_empty()
            {
                best_value = VALUE_DRAW;
            }
        }
        if !is_decisive(best_value) && best_value > beta {
            best_value = (482 * best_value + 542 * beta) / 1024;
        }

        // Step 10. Store the result
        let bound = if best_value >= beta { BOUND_LOWER } else { BOUND_UPPER };
        let v = value_to_tt(best_value, ply);
        tt_writer.write(key, v, tt.is_pv, bound, DEPTH_QS, best_move, unadjusted_eval);
        best_value
    }

    // Time and output

    /// Stops the search when a limit is reached.
    #[inline(always)]
    fn check_time(&mut self) {
        self.manager.calls -= 1;
        if self.manager.calls <= 0 {
            self.check_limits();
        }
    }

    #[cold]
    fn check_limits(&mut self) {
        let limit = self.limits.nodes;
        self.manager.calls = calls_between_checks(limit);
        let elapsed = self.elapsed();
        if self.cx.signals.pondering() {
            return;
        }
        if (self.limits.use_time_management()
            && (elapsed > self.manager.time.maximum() || self.manager.stop_on_ponderhit))
            || (self.limits.move_time != 0 && elapsed >= self.limits.move_time)
            || (limit != 0 && self.cx.nodes_searched() >= limit)
        {
            self.cx.signals.stop();
        }
    }

    /// Sends the principal variations to the user.
    fn output_pv(&mut self, depth: Depth) {
        let cx = self.cx;
        let nodes = cx.nodes_searched();
        let multi_pv = cx.options.multi_pv.min(self.root_moves.len());
        let tb_moves = if cx.tb.root_in_tb { self.root_moves.len() } else { 0 };
        let tb_hits = cx.tb_hits() + tb_moves as u64;
        for i in 0..multi_pv {
            let m = &self.root_moves[i];
            let use_previous = m.score == -VALUE_INFINITE;
            if depth == 1 && use_previous && i > 0 {
                continue;
            }
            let d = if use_previous { (depth - 1).max(1) } else { depth };
            let mut v = if use_previous { m.previous_score } else { m.uci_score };
            if v == -VALUE_INFINITE {
                v = VALUE_ZERO;
            }
            let is_tb_score = cx.tb.root_in_tb && !is_mate_or_mated(v);
            if is_tb_score {
                v = m.tb_score;
            }
            // Extend the line to the mate if the result comes from tablebases
            if is_decisive(v)
                && !is_mate_or_mated(v)
                && !use_previous
                && (!m.is_inexact() || is_tb_score)
            {
                syzygy::extend_pv(
                    cx,
                    &self.limits,
                    self.pos,
                    &mut self.root_moves[i],
                    &mut v,
                    multi_pv,
                );
            }
            let m = &self.root_moves[i];
            let line = if use_previous { &m.previous_pv } else { &m.pv };
            let chess960 = self.pos.is_chess960();
            let names: Vec<String> =
                line.iter().map(|&m| crate::uci::move_name(m, chess960)).collect();
            let bound = if is_tb_score || use_previous {
                ""
            } else if m.inexact_lower {
                "lowerbound"
            } else if m.inexact_upper {
                "upperbound"
            } else {
                ""
            };
            let time = self.manager.time.elapsed_time().max(1);
            cx.listener.on_info(&Info {
                depth: d,
                sel_depth: m.sel_depth,
                multi_pv: i + 1,
                score: Score::new(v, self.pos),
                bound,
                wdl: cx.options.show_wdl.then(|| score::wdl(v, self.pos)),
                nodes,
                nps: nodes * 1000 / time as u64,
                hashfull: self.tt.hashfull(0),
                tb_hits,
                time,
                pv: names.join(" "),
            });
        }
    }
}

impl SearchContext {
    fn skill(&self) -> Skill {
        Skill::new(self.options.skill_level, self.options.elo)
    }
}

#[cfg(test)]
mod tests {
    use super::calls_between_checks;

    #[test]
    fn limits_are_checked_often_enough_with_any_node_limit() {
        assert_eq!(calls_between_checks(0), 512);
        assert_eq!(calls_between_checks(100_000), 97);
        assert_eq!(calls_between_checks(2_000_000_000_000), 512);
        // Before Stockfish 2c1bfa01 this gave a negative count and a check at every node
        assert_eq!(calls_between_checks(3_000_000_000_000), 512);
        assert_eq!(calls_between_checks(u64::MAX), 512);
    }
}
