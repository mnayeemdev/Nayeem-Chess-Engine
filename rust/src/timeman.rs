// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Decides how long to think about a move.

use std::sync::LazyLock;
use std::time::Instant;

use crate::types::*;

/// Milliseconds
pub type Time = i64;

const NO_BOUND: Time = Time::MAX / 2;

/// Milliseconds since the start of the program.
pub fn now() -> Time {
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    START.elapsed().as_millis() as Time
}

/// The conditions of the command "go".
#[derive(Clone, Default)]
pub struct Limits {
    pub search_moves: Vec<String>,
    pub time: [Time; 2],
    pub inc: [Time; 2],
    pub start_time: Time,
    pub move_time: Time,
    pub moves_to_go: i32,
    pub depth: i32,
    pub mate: i32,
    pub perft: i32,
    pub nodes: u64,
    pub infinite: bool,
    pub ponder: bool,
    /// Nodes per millisecond, if nodes are counted instead of time
    pub npmsec: Time,
    /// Move from the opening book, which is played without a search
    pub book_move: Move,
}

impl Limits {
    pub fn use_time_management(&self) -> bool {
        self.time != [0, 0]
    }
}

/// The options that affect the time.
#[derive(Clone, Copy, Default)]
pub struct TimeOptions {
    pub nodes_time: Time,
    pub move_overhead: Time,
    pub ponder: bool,
}

pub struct TimeManager {
    start: Time,
    optimum: Time,
    maximum: Time,
    use_nodes: bool,
    available_nodes: i64,
    previous_moves_to_go: i32,
    cyclic_budget: i64,
    /// Depends on the time at the start of the game, negative if not known yet
    original_adjustment: f64,
}

impl TimeManager {
    pub fn new() -> TimeManager {
        TimeManager {
            start: 0,
            optimum: NO_BOUND,
            maximum: NO_BOUND,
            use_nodes: false,
            available_nodes: -1,
            previous_moves_to_go: 0,
            cyclic_budget: 0,
            original_adjustment: -1.0,
        }
    }

    /// Forgets the game.
    pub fn clear(&mut self) {
        self.available_nodes = -1;
        self.previous_moves_to_go = 0;
        self.original_adjustment = -1.0;
    }

    pub fn optimum(&self) -> Time {
        self.optimum
    }
    pub fn maximum(&self) -> Time {
        self.maximum
    }
    /// Milliseconds since the start of the search, or searched nodes.
    pub fn elapsed(&self, nodes: impl FnOnce() -> u64) -> Time {
        if self.use_nodes { nodes() as Time } else { self.elapsed_time() }
    }
    pub fn elapsed_time(&self) -> Time {
        now() - self.start
    }
    /// Subtracts nodes from the budget for the game.
    pub fn use_up(&mut self, nodes: i64) {
        debug_assert!(self.use_nodes);
        self.available_nodes = (self.available_nodes - nodes).max(0);
    }

    /// Computes the time for a move. There are two cases: a number of moves in
    /// the remaining time, or the rest of the game, possibly with an increment.
    pub fn init(&mut self, limits: &mut Limits, us: Color, ply: i32, options: TimeOptions) {
        let npmsec = options.nodes_time;
        let mut move_overhead = options.move_overhead;
        self.start = limits.start_time;
        self.use_nodes = npmsec != 0;
        if self.use_nodes {
            limits.move_time *= npmsec;
        }
        if limits.time[us] == 0 {
            (self.optimum, self.maximum) = (NO_BOUND, NO_BOUND);
            return;
        }

        // Convert time to nodes. The budget is only filled up at the start of
        // the game and when a new time control begins.
        if self.use_nodes {
            if self.available_nodes == -1 {
                self.available_nodes = npmsec * limits.time[us];
                self.cyclic_budget = npmsec * (limits.time[us] - limits.inc[us]);
            } else if limits.moves_to_go > 0
                && limits.moves_to_go > self.previous_moves_to_go
                && self.cyclic_budget > 0
            {
                self.available_nodes += self.cyclic_budget;
            }
            self.previous_moves_to_go = limits.moves_to_go;
            limits.time[us] = self.available_nodes;
            limits.inc[us] *= npmsec;
            limits.npmsec = npmsec;
            move_overhead *= npmsec;
        }

        let time = limits.time[us];
        let scale = if self.use_nodes { npmsec } else { 1 };
        let scaled_time = (time / scale).max(1);

        let mut moves = if limits.moves_to_go != 0 { limits.moves_to_go.min(50) } else { 50 };
        if scaled_time < 1000 && limits.moves_to_go == 0 {
            moves = (scaled_time as f64 * 0.05) as i32;
        }
        let m = moves as Time;
        let left = (time + limits.inc[us] * (m - 1) - move_overhead * (2 + m)).max(1);

        let ply = ply as f64;
        let share = |x: f64| x * time as f64 / left as f64;
        let (mut optimum_scale, maximum_scale);
        if limits.moves_to_go == 0 {
            if self.original_adjustment < 0.0 {
                self.original_adjustment = 0.3272 * (left as f64 / scale as f64).log10() - 0.4141;
            }
            let log_time = (scaled_time as f64 / 1000.0).log10();
            let optimum_constant = (0.0029869 + 0.00033554 * log_time).min(0.004905);
            let maximum_constant = (3.3744 + 3.0608 * log_time).max(3.1441);
            optimum_scale = (0.012112 + (ply + 3.22713).powf(0.46866) * optimum_constant)
                .min(share(0.19404))
                * self.original_adjustment;
            maximum_scale = (maximum_constant + ply / 12.352).min(6.873);
        } else {
            optimum_scale = ((0.88 + ply / 116.4) / moves as f64).min(share(0.88));
            maximum_scale = 1.3 + 0.11 * moves as f64;
        }

        // Think less when behind on the clock
        if !self.use_nodes && limits.moves_to_go != 1 {
            let other = limits.time[us ^ 1];
            let advantage = (time - other) as f64 / (1.0 + time as f64 + other as f64);
            optimum_scale *= 1.0 + 0.9 * advantage.min(0.0);
        }

        self.optimum = (optimum_scale * left as f64).max(1.0) as Time;
        let optimum = self.optimum as f64;
        let limit = 0.8097 * time as f64 - move_overhead as f64;
        self.maximum = limit.min(maximum_scale * optimum).max(optimum) as Time;
        if options.ponder {
            self.optimum += self.optimum / 4;
        }
    }
}
