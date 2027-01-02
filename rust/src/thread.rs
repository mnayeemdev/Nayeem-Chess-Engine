// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2027 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! The threads of the search. They wait for jobs and keep their memory between
//! searches.

use std::ops::Deref;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::thread::JoinHandle;

use crate::history::SharedHistories;
use crate::nnue::Network;
use crate::position::Position;
use crate::search::{self, Listener, RootMove, SearchResult, ThreadData};
use crate::syzygy;
use crate::timeman::{Limits, TimeOptions};
use crate::tt::TranspositionTable;

/// The recursion of the search needs a lot of stack.
const STACK_BYTES: usize = if cfg!(debug_assertions) { 64 << 20 } else { 16 << 20 };

/// What the interface tells the threads during a search.
#[derive(Default)]
#[repr(align(128))]
pub struct Signals {
    pub stop: AtomicBool,
    pub increase_depth: AtomicBool,
    ponder: AtomicBool,
    lock: Mutex<()>,
    changed: Condvar,
}

impl Signals {
    pub fn stop(&self) {
        self.set(|| self.stop.store(true, Relaxed));
    }
    pub fn set_ponder(&self, ponder: bool) {
        self.set(|| self.ponder.store(ponder, Relaxed));
    }
    pub fn pondering(&self) -> bool {
        self.ponder.load(Relaxed)
    }
    fn set(&self, change: impl Fn()) {
        let _guard = lock(&self.lock);
        change();
        self.changed.notify_all();
    }

    /// Waits until the search is stopped or `condition` is false. It depends
    /// on whether the engine ponders.
    pub fn wait(&self, condition: impl Fn(bool) -> bool) {
        let mut guard = lock(&self.lock);
        while !self.stop.load(Relaxed) && condition(self.pondering()) {
            guard = self.changed.wait(guard).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

/// Statistics of one thread that others read.
#[derive(Default)]
#[repr(align(128))]
pub struct Counters {
    pub nodes: AtomicU64,
    pub tb_hits: AtomicU64,
    pub best_move_changes: AtomicU64,
}

/// The options that a search uses.
#[derive(Clone, Default)]
pub struct SearchOptions {
    pub multi_pv: usize,
    pub skill_level: i32,
    /// Set if the strength is limited to a rating
    pub elo: Option<i32>,
    pub show_wdl: bool,
    pub time: TimeOptions,
    pub tb: syzygy::Options,
}

/// What a search needs.
pub struct SearchSetup {
    pub options: SearchOptions,
    pub limits: Limits,
    pub root_moves: Vec<RootMove>,
    pub tb: syzygy::Config,
    pub tables: Arc<syzygy::Tables>,
    pub tt: Arc<TranspositionTable>,
    pub net: Arc<Network>,
    pub shared: Arc<SharedHistories>,
    pub listener: Arc<dyn Listener>,
}

/// Everything that the threads share during one search.
pub struct SearchContext {
    setup: SearchSetup,
    /// The root position, of which each thread makes its own copy
    root_pos: Arc<Mutex<Box<Position>>>,
    pub signals: Arc<Signals>,
    slots: Vec<Arc<Slot>>,
    /// Refers to this context itself, for the jobs of the other threads
    this: Weak<SearchContext>,
}

impl Deref for SearchContext {
    type Target = SearchSetup;
    #[inline(always)]
    fn deref(&self) -> &SearchSetup {
        &self.setup
    }
}

impl SearchContext {
    pub fn copy_root_position(&self, pos: &mut Position) {
        pos.clone_from(&lock(&self.root_pos));
    }
    pub fn counters(&self, index: usize) -> &Counters {
        &self.slots[index].counters
    }
    pub fn thread_count(&self) -> usize {
        self.slots.len()
    }
    pub fn nodes_searched(&self) -> u64 {
        self.slots.iter().map(|s| s.counters.nodes.load(Relaxed)).sum()
    }
    pub fn tb_hits(&self) -> u64 {
        self.slots.iter().map(|s| s.counters.tb_hits.load(Relaxed)).sum()
    }
    /// The number of changes since the last call.
    pub fn take_best_move_changes(&self) -> u64 {
        self.slots.iter().map(|s| s.counters.best_move_changes.swap(0, Relaxed)).sum()
    }

    pub fn start_helpers(&self) {
        for slot in &self.slots[1..] {
            let Some(cx) = self.this.upgrade() else { return };
            slot.run(Box::new(move |data, result| *result = Some(search::run_helper(data, &cx))));
        }
    }
    pub fn wait_for_helpers(&self) -> Vec<SearchResult> {
        self.slots[1..].iter().filter_map(|s| s.wait().result.take()).collect()
    }
}

type Job = Box<dyn FnOnce(&mut ThreadData, &mut Option<SearchResult>) + Send>;

#[derive(Default)]
struct State {
    busy: bool,
    exit: bool,
    job: Option<Job>,
    result: Option<SearchResult>,
}

/// The connection to a thread.
#[derive(Default)]
struct Slot {
    counters: Counters,
    state: Mutex<State>,
    changed: Condvar,
}

/// A panic aborts the program, so the data is never left in a bad state.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Slot {
    /// Waits until the thread has nothing to do.
    fn wait(&self) -> MutexGuard<'_, State> {
        let guard = lock(&self.state);
        self.changed.wait_while(guard, |s| s.busy).unwrap_or_else(PoisonError::into_inner)
    }

    fn run(&self, job: Job) {
        let mut state = self.wait();
        state.busy = true;
        state.job = Some(job);
        self.changed.notify_all();
    }

    fn work(&self, mut data: ThreadData) {
        loop {
            let guard = lock(&self.state);
            let mut state = self
                .changed
                .wait_while(guard, |s| s.job.is_none() && !s.exit)
                .unwrap_or_else(PoisonError::into_inner);
            let Some(job) = state.job.take() else { return };
            drop(state);
            let mut result = None;
            job(&mut data, &mut result);
            let mut state = lock(&self.state);
            state.result = result;
            state.busy = false;
            self.changed.notify_all();
        }
    }
}

pub struct ThreadPool {
    slots: Vec<Arc<Slot>>,
    handles: Vec<JoinHandle<()>>,
    pub signals: Arc<Signals>,
    /// The root position of the searches, allocated once per pool: a new
    /// allocation of its 150 KB for every search made Windows map the memory
    /// again each time (37 page faults per search). Written only by
    /// `start_search` after `wait`, when no thread of the pool runs, and read
    /// by the threads of that search when they start.
    root_pos: Arc<Mutex<Box<Position>>>,
}

impl ThreadPool {
    pub fn new(count: usize, net: &Arc<Network>) -> ThreadPool {
        let mut pool = ThreadPool {
            slots: Vec::new(),
            handles: Vec::new(),
            signals: Arc::default(),
            root_pos: Arc::new(Mutex::new(Box::new(Position::new()))),
        };
        for index in 0..count {
            let slot = Arc::new(Slot::default());
            // The thread allocates its memory itself, which puts it close to it
            lock(&slot.state).busy = true;
            let (own_slot, net) = (slot.clone(), net.clone());
            let start = move || {
                let data = ThreadData::new(index, &net);
                drop(net);
                lock(&own_slot.state).busy = false;
                own_slot.changed.notify_all();
                own_slot.work(data);
            };
            let builder = std::thread::Builder::new().stack_size(STACK_BYTES);
            match builder.name(format!("search {index}")).spawn(start) {
                Ok(handle) => pool.handles.push(handle),
                Err(e) => {
                    eprintln!("Failed to create search thread: {e}");
                    std::process::exit(1);
                }
            }
            pool.slots.push(slot);
        }
        pool.wait();
        pool
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// Waits until no thread is working.
    pub fn wait(&self) {
        for slot in &self.slots {
            drop(slot.wait());
        }
    }

    /// Clears the memory of all threads.
    pub fn clear(&self, net: &Arc<Network>) {
        for slot in &self.slots {
            let net = net.clone();
            slot.run(Box::new(move |data, _| data.clear(&net)));
        }
        self.wait();
    }

    /// Starts a search. It ends with a call of `Listener::on_best_move`.
    pub fn start_search(&self, setup: SearchSetup, root_pos: &Position) {
        self.wait();
        let mut root = lock(&self.root_pos);
        (**root).clone_from(root_pos);
        drop(root);
        for slot in &self.slots {
            slot.counters.nodes.store(0, Relaxed);
            slot.counters.tb_hits.store(0, Relaxed);
            slot.counters.best_move_changes.store(0, Relaxed);
        }
        self.signals.stop.store(false, Relaxed);
        self.signals.increase_depth.store(true, Relaxed);
        self.signals.set_ponder(setup.limits.ponder);
        let cx = Arc::new_cyclic(|this| SearchContext {
            setup,
            root_pos: self.root_pos.clone(),
            signals: self.signals.clone(),
            slots: self.slots.clone(),
            this: this.clone(),
        });
        self.slots[0].run(Box::new(move |data, _| search::run_main(data, &cx)));
    }
}

impl Drop for ThreadPool {
    fn drop(&mut self) {
        self.signals.stop();
        for slot in &self.slots {
            slot.wait().exit = true;
            slot.changed.notify_all();
        }
        for handle in self.handles.drain(..) {
            // An error means that the thread panicked, which aborts anyway
            let _ = handle.join();
        }
    }
}
