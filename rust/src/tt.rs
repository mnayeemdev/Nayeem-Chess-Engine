// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! The transposition table: results of earlier searches by position.
//!
//! All threads use it without locks. An entry is a single atomic number, so a
//! reader never sees parts of two entries, but the key and the entry can belong
//! to different positions. The search therefore checks everything it reads.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use crate::memory::{self, Buffer, Zeroed};
use crate::types::*;

const CLUSTER_SIZE: usize = 3;
const KEY_BITS: usize = 21;
const KEY_MASK: u64 = (1 << KEY_BITS) - 1;

const GENERATION_MASK: u8 = 31;
const BOUND_SHIFT: u32 = 5;
const PV_SHIFT: u32 = 7;

/// Three entries and the lower 21 bits of their keys.
#[repr(C, align(32))]
pub struct Cluster {
    keys: AtomicU64,
    entries: [AtomicU64; CLUSTER_SIZE],
}

// SAFETY: A cluster consists of atomic integers.
unsafe impl Zeroed for Cluster {}

/// An entry: depth (8 bits, relative to `DEPTH_NONE`), generation (5), bound
/// (2), PV flag (1), move (16), value (16) and static evaluation (16).
#[derive(Clone, Copy)]
struct Entry(u64);

impl Entry {
    #[inline(always)]
    fn depth8(self) -> i32 {
        self.0 as u8 as i32
    }
    #[inline(always)]
    fn flags(self) -> u8 {
        (self.0 >> 8) as u8
    }
    #[inline(always)]
    fn bound(self) -> Bound {
        self.flags() >> BOUND_SHIFT & 3
    }
    #[inline(always)]
    fn value(self) -> Value {
        (self.0 >> 32) as i16 as Value
    }
    #[inline(always)]
    fn age(self, generation: u8) -> i32 {
        (generation.wrapping_sub(self.flags()) & GENERATION_MASK) as i32
    }
    #[inline(always)]
    fn with_depth8(self, depth8: i32) -> Entry {
        Entry(self.0 & !255 | depth8 as u8 as u64)
    }
    #[inline(always)]
    fn with_move(self, m: Move) -> Entry {
        Entry(self.0 & !(0xFFFF << 16) | (m.0 as u64) << 16)
    }
}

#[derive(Clone, Copy)]
pub struct TtData {
    pub mv: Move,
    pub value: Value,
    pub eval: Value,
    pub depth: Depth,
    pub bound: Bound,
    pub is_pv: bool,
}

const MISS: TtData = TtData {
    mv: Move::NONE,
    value: VALUE_NONE,
    eval: VALUE_NONE,
    depth: DEPTH_NONE,
    bound: BOUND_NONE,
    is_pv: false,
};

/// The place where the result for a position belongs.
#[derive(Clone, Copy)]
pub struct TtWriter<'a> {
    cluster: &'a Cluster,
    index: usize,
    generation: u8,
}

impl TtWriter<'_> {
    #[allow(clippy::too_many_arguments)]
    pub fn write(self, k: Key, v: Value, pv: bool, b: Bound, d: Depth, m: Move, ev: Value) {
        let shift = KEY_BITS * self.index;
        let keys = self.cluster.keys.load(Relaxed);
        let difference = (keys >> shift ^ k) & KEY_MASK;
        let slot = &self.cluster.entries[self.index];
        let mut entry = Entry(slot.load(Relaxed));
        // Keep the old move of the same position if there is no new one
        if m.is_some() || difference != 0 {
            entry = entry.with_move(m);
        }
        let depth8 = d - DEPTH_NONE;
        if b == BOUND_EXACT
            || difference != 0
            || depth8 + 2 * pv as i32 > entry.depth8() - 4
            || entry.age(self.generation) != 0
        {
            debug_assert!((1..256).contains(&depth8));
            self.cluster.keys.store(keys ^ difference << shift, Relaxed);
            let flags = self.generation | b << BOUND_SHIFT | (pv as u8) << PV_SHIFT;
            entry = Entry(
                entry.0 & 0xFFFF << 16
                    | depth8 as u64
                    | (flags as u64) << 8
                    | (v as u16 as u64) << 32
                    | (ev as u16 as u64) << 48,
            );
        } else if entry.depth8() + DEPTH_NONE >= 5 && entry.bound() != BOUND_EXACT {
            let v = entry.value();
            if v.abs() < VALUE_INFINITE && is_decisive(v) {
                entry = entry.with_depth8((entry.depth8() - 1).max(0));
            }
        }
        slot.store(entry.0, Relaxed);
    }

    /// Lowers the stored depth, so that the entry is replaced earlier.
    pub fn penalize(self, penalty: i32) {
        let slot = &self.cluster.entries[self.index];
        let entry = Entry(slot.load(Relaxed));
        slot.store(entry.with_depth8((entry.depth8() - penalty).max(0)).0, Relaxed);
    }
}

/// The table during a search.
#[derive(Clone, Copy)]
pub struct TtView<'a> {
    clusters: &'a [Cluster],
    generation: u8,
}

impl<'a> TtView<'a> {
    #[inline(always)]
    fn cluster(self, key: Key) -> &'a Cluster {
        &self.clusters[((key as u128 * self.clusters.len() as u128) >> 64) as usize]
    }

    #[inline(always)]
    pub fn prefetch(self, key: Key) {
        prefetch(self.cluster(key));
    }

    /// Looks up a position. If it is not found, the writer refers to the least
    /// valuable entry of the cluster.
    #[inline(always)]
    pub fn probe(self, key: Key) -> (bool, TtData, TtWriter<'a>) {
        let cluster = self.cluster(key);
        let load = |i: usize| Entry(cluster.entries[i].load(Relaxed));
        let writer = |index| TtWriter { cluster, index, generation: self.generation };

        // Compare all three keys at once
        const LOW: u64 = 1 | 1 << KEY_BITS | 1 << (2 * KEY_BITS);
        const HIGH: u64 = LOW << (KEY_BITS - 1);
        let x = cluster.keys.load(Relaxed) ^ (LOW * (key & KEY_MASK));
        let matches = x.wrapping_sub(LOW) & !x & HIGH;
        if matches != 0 {
            let i = (matches.trailing_zeros() as usize / KEY_BITS).min(CLUSTER_SIZE - 1);
            let entry = load(i);
            if entry.depth8() == 0 {
                return (false, MISS, writer(i));
            }
            let data = TtData {
                mv: Move((entry.0 >> 16) as u16),
                value: entry.value(),
                eval: (entry.0 >> 48) as i16 as Value,
                depth: DEPTH_NONE + entry.depth8(),
                bound: entry.bound(),
                is_pv: entry.flags() >> PV_SHIFT != 0,
            };
            return (true, data, writer(i));
        }

        let worth = |i| load(i).depth8() - 8 * load(i).age(self.generation);
        let mut replace = 0;
        for i in 1..CLUSTER_SIZE {
            if worth(replace) > worth(i) {
                replace = i;
            }
        }
        (false, MISS, writer(replace))
    }

    /// How full the table is with entries up to a certain age, in per mille.
    pub fn hashfull(self, max_age: i32) -> usize {
        let used = |e: &&AtomicU64| {
            let entry = Entry(e.load(Relaxed));
            entry.depth8() != 0 && entry.age(self.generation) <= max_age
        };
        let sample = self.clusters[..1000].iter().flat_map(|c| &c.entries);
        sample.filter(used).count() / CLUSTER_SIZE
    }
}

pub struct TranspositionTable {
    clusters: Buffer<Cluster>,
    generation: u8,
}

impl TranspositionTable {
    /// An empty table with the given size in MiB. `None` without enough memory.
    pub fn new(mb: usize) -> Option<TranspositionTable> {
        let clusters = Buffer::try_new(mb.checked_mul(1024 * 1024 / size_of::<Cluster>())?)?;
        Some(TranspositionTable { clusters, generation: 0 })
    }

    pub fn clear(&mut self, threads: usize) {
        self.generation = 0;
        memory::fill(&mut self.clusters, threads, |c| {
            *c.keys.get_mut() = 0;
            for e in &mut c.entries {
                *e.get_mut() = 0;
            }
        });
    }

    /// Marks everything in the table as older than the next search.
    pub fn new_search(&mut self) {
        self.generation = (self.generation + 1) & GENERATION_MASK;
    }

    pub fn view(&self) -> TtView<'_> {
        TtView { clusters: &self.clusters, generation: self.generation }
    }
}

/// Loads the start of a value into the cache.
#[inline(always)]
pub fn prefetch<T>(x: &T) {
    #[cfg(target_arch = "x86_64")]
    // SAFETY: Prefetching has no effect other than on speed.
    unsafe {
        use core::arch::x86_64::*;
        _mm_prefetch::<_MM_HINT_T0>((x as *const T).cast());
    }
    #[cfg(not(target_arch = "x86_64"))]
    let _ = x;
}
