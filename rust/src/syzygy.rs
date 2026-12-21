// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! Probing of Syzygy endgame tablebases, which were invented by Ronald de Man.
//!
//! There are two files for a combination of pieces: WDL files with the result,
//! and DTZ files with the distance to the next capture or pawn move. Files are
//! mapped into memory when they are needed for the first time. All accesses
//! are checked, so a damaged file cannot cause reads outside of it.

use std::collections::HashMap;
use std::fs::File;
use std::hash::{BuildHasherDefault, Hasher};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

use crate::attacks::attacks_bb;
use crate::bitboard::*;
use crate::movegen::MoveList;
use crate::position::Position;
use crate::search::RootMove;
use crate::thread::SearchContext;
use crate::timeman::Limits;
use crate::types::*;

/// Results for the side to move: -2 loss, -1 loss that the 50 move rule makes
/// a draw, 0 draw, 1 win that the 50 move rule makes a draw, 2 win
pub type Wdl = i32;

const TB_PIECES: usize = 7;
/// Twice the maximum distance, large enough for all tables
const MAX_DTZ: i32 = 1 << 18;

// Flags of a table. All but the last one refer to DTZ tables.
const STM: u8 = 1;
const MAPPED: u8 = 2;
const WIN_PLIES: u8 = 4;
const LOSS_PLIES: u8 = 8;
const WIDE: u8 = 16;
const SINGLE_VALUE: u8 = 128;

const SYMBOLS: usize = 4096;
const PIECE_LETTERS: &[u8; 7] = b" PNBRQK";

/// How a probe succeeded.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProbeState {
    Ok = 1,
    /// The DTZ table has only positions with the other side to move.
    ChangeStm = -1,
    /// The best move is a capture or pawn move.
    ZeroingBestMove = 2,
}

/// The options for the search.
#[derive(Clone, Copy, Default)]
pub struct Options {
    pub use_rule50: bool,
    pub probe_depth: Depth,
    pub probe_limit: i32,
}

/// How the search uses the tables.
#[derive(Clone, Copy, Default)]
pub struct Config {
    pub cardinality: i32,
    pub root_in_tb: bool,
    pub dtz_ranked: bool,
    pub use_rule50: bool,
    pub probe_depth: Depth,
}

/// The distance before a move that resets the counter of the 50 move rule.
fn dtz_before_zeroing(wdl: Wdl) -> i32 {
    match wdl {
        2 => 1,
        1 => 101,
        -1 => -101,
        -2 => -1,
        _ => 0,
    }
}

fn off_diagonal(s: Square) -> i32 {
    rank_of(s) as i32 - file_of(s) as i32
}

// Reading numbers. Outside of the file everything is zero.

fn u16_le(data: &[u8], at: usize) -> u16 {
    data.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
}
fn u32_le(data: &[u8], at: usize) -> u32 {
    data.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}
fn u32_be(data: &[u8], at: usize) -> u32 {
    u32_le(data, at).swap_bytes()
}

/// Tables to convert positions into numbers.
struct Indices {
    pawns: [i32; 64],
    b1h1h7: [i32; 64],
    a1d1d4: [i32; 64],
    kings: [[i32; 64]; 10],
    /// Ways to choose k from n elements
    binomial: [[i32; 64]; 6],
    lead_pawn: [[i32; 64]; 6],
    lead_pawns_size: [[i32; 4]; 6],
}

impl Indices {
    fn new() -> Box<Indices> {
        let mut t = Box::new(Indices {
            pawns: [0; 64],
            b1h1h7: [0; 64],
            a1d1d4: [0; 64],
            kings: [[0; 64]; 10],
            binomial: [[0; 64]; 6],
            lead_pawn: [[0; 64]; 6],
            lead_pawns_size: [[0; 4]; 6],
        });

        // Squares below the diagonal a1-h8
        for (code, s) in (0..64).filter(|&s| off_diagonal(s) < 0).enumerate() {
            t.b1h1h7[s] = code as i32;
        }

        // The triangle a1-d1-d4, with the diagonal at the end
        let triangle = |sign: i32| {
            (0..28).filter(move |&s| off_diagonal(s).signum() == sign && file_of(s) < 4)
        };
        for (code, s) in triangle(-1).chain(triangle(0)).enumerate() {
            t.a1d1d4[s] = code as i32;
        }

        // The 462 placements of two kings with the first one in the triangle.
        // If it is on the diagonal, the other one is not above it. Both kings on
        // the diagonal come last.
        let mut both_on_diagonal = Vec::new();
        let mut code = 0;
        for index in 0..10 {
            for s1 in 0..28 {
                // The square b1 has the index 0, like all squares outside
                if t.a1d1d4[s1] != index || (index == 0 && s1 != 1) {
                    continue;
                }
                for s2 in 0..64 {
                    if (attacks_bb(KING, s1, 0) | bb(s1)) & bb(s2) != 0
                        || (off_diagonal(s1) == 0 && off_diagonal(s2) > 0)
                    {
                        continue;
                    }
                    if off_diagonal(s1) == 0 && off_diagonal(s2) == 0 {
                        both_on_diagonal.push((index as usize, s2));
                    } else {
                        t.kings[index as usize][s2] = code;
                        code += 1;
                    }
                }
            }
        }
        for (index, s2) in both_on_diagonal {
            t.kings[index][s2] = code;
            code += 1;
        }

        t.binomial[0][0] = 1;
        for n in 1..64 {
            for k in 0..=n.min(5) {
                let with = if k > 0 { t.binomial[k - 1][n - 1] } else { 0 };
                let without = if k < n { t.binomial[k][n - 1] } else { 0 };
                t.binomial[k][n] = with + without;
            }
        }

        // The squares a2 to h7 in the order of the leading pawn, which is the
        // one closest to the edge and then the one with the lowest rank
        let mut available = 47;
        for count in 1..=5 {
            for file in 0..4 {
                let mut index = 0;
                for rank in 1..7 {
                    let s = make_square(file, rank);
                    if count == 1 {
                        t.pawns[s] = available;
                        t.pawns[s ^ 7] = available - 1;
                        available -= 2;
                    }
                    t.lead_pawn[count][s] = index;
                    index += t.binomial[count - 1][t.pawns[s] as usize];
                }
                t.lead_pawns_size[count][file] = index;
            }
        }
        t
    }
}

/// Describes how the values for one side to move and file are compressed. The
/// positions of the parts are offsets in the file.
#[derive(Clone, Default)]
struct PairsData {
    flags: u8,
    /// Length of the shortest symbol, or the value if all are equal
    min_sym_len: u8,
    block_size: usize,
    /// There is an entry of the sparse index for this number of values
    span: usize,
    lowest_sym: usize,
    /// Pairs of 12 bit symbols
    tree: Vec<[u8; 3]>,
    block_length: usize,
    block_length_size: usize,
    sparse_index: usize,
    sparse_index_size: usize,
    blocks: usize,
    data: usize,
    data_end: usize,
    /// The lowest symbol for each length, padded to 64 bits
    base64: Vec<u64>,
    /// Number of values of each symbol, minus one
    sym_len: Vec<u8>,
    /// The order of the pieces defines the groups
    pieces: [u8; TB_PIECES],
    group_index: [u64; TB_PIECES + 1],
    /// Zero marks the end
    group_len: [usize; TB_PIECES + 1],
    /// Where the values for each result start in the map of a DTZ table
    map_index: [u16; 4],
}

impl PairsData {
    fn left(&self, symbol: usize) -> usize {
        let t = self.tree[symbol];
        (t[1] as usize & 15) << 8 | t[0] as usize
    }
    fn right(&self, symbol: usize) -> usize {
        let t = self.tree[symbol];
        (t[2] as usize) << 4 | t[1] as usize >> 4
    }

    /// Pieces of the same kind form a group, except for the leading one. This
    /// also computes the factors for the numbers of the groups.
    fn set_groups(&mut self, t: &Table, ix: &Indices, order: [i32; 2], file: usize) {
        let mut n = 0;
        let mut first = if t.has_pawns {
            0
        } else if t.has_unique_pieces {
            3
        } else {
            2
        };
        self.group_len = [0; TB_PIECES + 1];
        self.group_len[0] = 1;
        for i in 1..t.piece_count {
            first -= 1;
            if first <= 0 && self.pieces[i] != self.pieces[i - 1] {
                n += 1;
            }
            self.group_len[n] += 1;
        }
        n += 1;

        let both = t.has_pawns && t.pawn_count[1] > 0;
        let mut next = if both { 2 } else { 1 };
        let mut free = 64 - self.group_len[0] - if both { self.group_len[1] } else { 0 };
        let mut index = 1u64;
        let mut k = 0;
        while next < n || k == order[0] || k == order[1] {
            let len = |i: usize| self.group_len[i].min(5);
            let (group, ways) = if k == order[0] {
                let ways = if t.has_pawns {
                    ix.lead_pawns_size[len(0)][file]
                } else if t.has_unique_pieces {
                    31332
                } else {
                    462
                };
                (0, ways)
            } else if k == order[1] {
                (1, ix.binomial[len(1)][48 - self.group_len[0]])
            } else {
                let ways = ix.binomial[len(next)][free];
                free -= self.group_len[next];
                next += 1;
                (next - 1, ways)
            };
            self.group_index[group] = index;
            index = index.wrapping_mul(ways as u64);
            k += 1;
        }
        self.group_index[n] = index;
    }

    /// Reads the sizes and symbols and returns the offset behind them.
    fn set_sizes(&mut self, data: &[u8], mut at: usize) -> Option<usize> {
        self.flags = *data.get(at)?;
        at += 1;
        if self.flags & SINGLE_VALUE != 0 {
            self.min_sym_len = *data.get(at)?;
            return Some(at + 1);
        }
        let groups = self.group_len.iter().position(|&n| n == 0)?;
        let size = self.group_index[groups];
        let header = data.get(at..at + 9)?;
        if header[0] >= 64 || header[1] >= 64 {
            return None;
        }
        self.block_size = 1 << header[0];
        self.span = 1 << header[1];
        self.sparse_index_size = size.div_ceil(self.span as u64) as usize;
        self.blocks = u32_le(data, at + 3) as usize;
        self.block_length_size = self.blocks + header[2] as usize;
        let max_sym_len = header[7];
        self.min_sym_len = header[8];
        if self.min_sym_len == 0 || self.min_sym_len > max_sym_len || max_sym_len >= 64 {
            return None;
        }
        at += 9;

        // The code is canonical: longer symbols have lower numbers
        let lengths = (max_sym_len - self.min_sym_len) as usize + 1;
        self.lowest_sym = at;
        data.get(at..at + 2 * lengths)?;
        self.base64 = vec![0; lengths];
        let lowest = |i: usize| u16_le(data, at + 2 * i) as u64;
        for i in (0..lengths - 1).rev() {
            let next = self.base64[i + 1];
            self.base64[i] = next.wrapping_add(lowest(i)).wrapping_sub(lowest(i + 1)) / 2;
            if self.base64[i].wrapping_mul(2) < next {
                return None;
            }
        }
        for (i, b) in self.base64.iter_mut().enumerate() {
            *b = b.checked_shl(64 - i as u32 - self.min_sym_len as u32).unwrap_or(0);
        }
        at += 2 * lengths;

        // Each symbol stands for a value or for two other symbols
        data.get(at..at + 2)?;
        let symbols = u16_le(data, at) as usize;
        at += 2;
        if symbols > SYMBOLS {
            return None;
        }
        self.tree = vec![[0, 0xF0, 0xFF]; SYMBOLS];
        for (t, bytes) in self.tree.iter_mut().zip(data.get(at..at + 3 * symbols)?.chunks(3)) {
            t.copy_from_slice(bytes);
        }
        self.sym_len = vec![0; SYMBOLS];
        let mut state = vec![Visit::New; SYMBOLS];
        for symbol in 0..symbols {
            if state[symbol] == Visit::New {
                self.sym_len[symbol] = self.symbol_length(symbol, &mut state)?;
            }
        }
        Some(at + 3 * symbols + symbols % 2)
    }

    /// Number of values of a symbol, minus one. `None` if it contains itself.
    fn symbol_length(&mut self, symbol: usize, state: &mut [Visit]) -> Option<u8> {
        state[symbol] = Visit::Open;
        let mut sum = 0;
        let right = self.right(symbol);
        if right != 0xFFF {
            for child in [self.left(symbol), right] {
                match state[child] {
                    Visit::Open => return None,
                    Visit::New => self.sym_len[child] = self.symbol_length(child, state)?,
                    Visit::Done => {}
                }
            }
            let children = [self.left(symbol), right].map(|c| self.sym_len[c]);
            sum = children[0].wrapping_add(children[1]).wrapping_add(1);
        }
        state[symbol] = Visit::Done;
        Some(sum)
    }

    /// The value with a certain number.
    ///
    /// The values are compressed in blocks with a Huffman code whose symbols
    /// stand for one or more values.
    fn decompress(&self, file: &[u8], index: u64) -> i32 {
        if self.flags & SINGLE_VALUE != 0 {
            return self.min_sym_len as i32;
        }

        // The sparse index leads to a position close to the wanted value
        let span = self.span as u64;
        let entry = self.sparse_index + 6 * (index / span) as usize;
        let mut block = u32_le(file, entry) as usize;
        let mut offset = u16_le(file, entry + 4) as i64 + (index % span) as i64 - (span / 2) as i64;
        let length = |block: usize| u16_le(file, self.block_length + 2 * block) as i64;
        block = block.min(self.block_length_size.saturating_sub(1));
        while offset < 0 && block > 0 {
            block -= 1;
            offset += length(block) + 1;
        }
        while offset > length(block) && block + 1 < self.block_length_size {
            offset -= length(block) + 1;
            block += 1;
        }

        // Skip symbols until the one with the value
        let mut at = self.data + block * self.block_size;
        let end = self.data_end;
        let read = |at: usize| if at + 4 <= end { u32_be(file, at) as u64 } else { 0 };
        let mut buffer = if at + 8 <= end { read(at) << 32 | read(at + 4) } else { 0 };
        at += 8;
        let mut bits = 64;
        let mut symbol;
        loop {
            let last = self.base64.len() - 1;
            let len = self.base64.iter().position(|&b| buffer >= b).unwrap_or(last);
            let real_len = len as u32 + self.min_sym_len as u32;
            let number = buffer.wrapping_sub(self.base64[len]) >> (64 - real_len);
            let lowest = u16_le(file, self.lowest_sym + 2 * len) as u64;
            symbol = number.wrapping_add(lowest) as usize & (SYMBOLS - 1);
            let count = self.sym_len[symbol] as i64 + 1;
            if offset < count {
                break;
            }
            offset -= count;
            buffer <<= real_len;
            bits -= real_len as i32;
            if bits <= 32 {
                bits += 32;
                buffer |= read(at) << (64 - bits);
                at += 4;
            }
        }

        // Follow the pairs to the value
        while self.sym_len[symbol] != 0 {
            let left = self.left(symbol);
            let count = self.sym_len[left] as i64 + 1;
            if offset < count {
                symbol = left;
            } else {
                offset -= count;
                symbol = self.right(symbol);
            }
        }
        self.left(symbol) as i32
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Visit {
    New,
    Open,
    Done,
}

/// A file with its index, read when it is used for the first time.
struct MappedTable {
    file: mapping::Map,
    /// By side to move, then file of the leading pawn
    items: [[PairsData; 4]; 2],
    /// Start of the map of values in DTZ tables
    map: usize,
}

/// A combination of pieces.
struct Table {
    code: String,
    key: Key,
    /// With colours exchanged
    key2: Key,
    piece_count: usize,
    has_pawns: bool,
    has_unique_pieces: bool,
    /// Of the leading and the other colour
    pawn_count: [i32; 2],
    wdl: OnceLock<Option<Box<MappedTable>>>,
    dtz: OnceLock<Option<Box<MappedTable>>>,
}

impl Table {
    fn new(code: String) -> Table {
        let mut pos = Position::new();
        // The king of the side not to move may be in check, which is an error
        // that does not matter here
        let _ = pos.set_endgame(&code, BLACK);
        let key2 = pos.material_key();
        let _ = pos.set_endgame(&code, WHITE);
        let count = |c| pos.count(c, PAWN);
        // The side with fewer pawns leads, which compresses better
        let white_leads = count(BLACK) == 0 || (count(WHITE) != 0 && count(BLACK) >= count(WHITE));
        let leading = if white_leads { WHITE } else { BLACK };
        let unique = |c| (PAWN..KING).any(|pt| pos.count(c, pt) == 1);
        Table {
            code,
            key: pos.material_key(),
            key2,
            piece_count: pos.count_both(ALL_PIECES) as usize,
            has_pawns: pos.typ(PAWN) != 0,
            has_unique_pieces: unique(WHITE) || unique(BLACK),
            pawn_count: [count(leading), count(leading ^ 1)],
            wdl: OnceLock::new(),
            dtz: OnceLock::new(),
        }
    }

    fn open(&self, paths: &[PathBuf], ix: &Indices, dtz: bool) -> Option<Box<MappedTable>> {
        let name = format!("{}.{}", self.code, if dtz { "rtbz" } else { "rtbw" });
        let path = find(paths, &name)?;
        let fail = |what: &str| -> ! {
            eprintln!("{what} {}", path.display());
            std::process::exit(1)
        };
        // Without the right to read it, or if another program locks it, the
        // file counts as missing
        let file = match mapping::Map::new(&File::open(&path).ok()?) {
            Ok(file) => file,
            Err(e) => fail(&format!("Could not map ({e})")),
        };
        if file.len() % 64 != 16 {
            fail("Corrupt tablebase file");
        }
        let magic: [u8; 4] = if dtz { [0xD7, 0x66, 0x0C, 0xA5] } else { [0x71, 0xE8, 0x23, 0x5D] };
        if file[..4] != magic {
            fail("Corrupted table in file");
        }
        match self.read(&file, ix, dtz) {
            Some((items, map)) => Some(Box::new(MappedTable { file, items, map })),
            None => fail("Corrupted table in file"),
        }
    }

    /// Reads the index of a file.
    fn read(&self, data: &[u8], ix: &Indices, dtz: bool) -> Option<([[PairsData; 4]; 2], usize)> {
        const SPLIT: u8 = 1;
        const HAS_PAWNS: u8 = 2;
        let mut items: [[PairsData; 4]; 2] = Default::default();
        let mut at = 4;
        let flags = *data.get(at)?;
        let split = self.key != self.key2;
        if self.has_pawns != (flags & HAS_PAWNS != 0) || split != (flags & SPLIT != 0) {
            return None;
        }
        at += 1;
        let sides = if !dtz && split { 2 } else { 1 };
        let files = if self.has_pawns { 4 } else { 1 };
        let both = self.has_pawns && self.pawn_count[1] > 0;

        for file in 0..files {
            let header = data.get(at..at + 1 + both as usize + self.piece_count)?;
            let (order, pieces) = header.split_at(1 + both as usize);
            for (side, item) in items.iter_mut().take(sides).enumerate() {
                let part = |b: u8| if side == 0 { b & 15 } else { b >> 4 };
                let d = &mut item[file];
                for (p, &b) in d.pieces.iter_mut().zip(pieces) {
                    *p = part(b);
                }
                let second = if both { part(order[1]) } else { 15 };
                d.set_groups(self, ix, [part(order[0]) as i32, second as i32], file);
            }
            at += header.len();
        }
        at += at % 2;

        for file in 0..files {
            for item in items.iter_mut().take(sides) {
                at = item[file].set_sizes(data, at)?;
            }
        }

        // The values of DTZ tables are sorted by frequency for each result
        let map = at;
        if dtz {
            for d in &mut items[0][..files] {
                if d.flags & MAPPED == 0 {
                    continue;
                }
                if d.flags & WIDE != 0 {
                    at += at % 2;
                    for index in &mut d.map_index {
                        *index = ((at - map) / 2 + 1) as u16;
                        data.get(at..at + 2)?;
                        at += 2 * u16_le(data, at) as usize + 2;
                    }
                } else {
                    for index in &mut d.map_index {
                        *index = (at - map + 1) as u16;
                        at += *data.get(at)? as usize + 1;
                    }
                }
            }
            at += at % 2;
        }

        let mut part = |size: usize, count: usize, align: usize| -> Option<usize> {
            let start = at.next_multiple_of(align);
            at = start.checked_add(size.checked_mul(count)?)?;
            (at <= data.len()).then_some(start)
        };
        for file in 0..files {
            for item in items.iter_mut().take(sides) {
                item[file].sparse_index = part(6, item[file].sparse_index_size, 1)?;
            }
        }
        for file in 0..files {
            for item in items.iter_mut().take(sides) {
                item[file].block_length = part(2, item[file].block_length_size, 1)?;
            }
        }
        for file in 0..files {
            for item in items.iter_mut().take(sides) {
                let d = &mut item[file];
                d.data = part(d.block_size, d.blocks, 64)?;
                d.data_end = d.data + d.block_size * d.blocks;
            }
        }
        Some((items, map))
    }
}

/// The value of a DTZ table in plies.
fn map_dtz(t: &MappedTable, file: usize, value: i32, wdl: Wdl) -> i32 {
    let d = &t.items[0][file];
    let mut value = value as usize;
    if d.flags & MAPPED != 0 {
        let index = d.map_index[[1, 3, 0, 2, 0][(wdl + 2) as usize]] as usize + value;
        value = if d.flags & WIDE != 0 {
            u16_le(&t.file, t.map + 2 * index) as usize
        } else {
            t.file.get(t.map + index).copied().unwrap_or(0) as usize
        };
    }
    // Some tables count moves instead of plies
    if (wdl == 2 && d.flags & WIN_PLIES == 0)
        || (wdl == -2 && d.flags & LOSS_PLIES == 0)
        || wdl.abs() == 1
    {
        value *= 2;
    }
    value as i32 + 1
}

/// Keys are random numbers and do not need another hash function.
#[derive(Default)]
struct KeyHasher(u64);

impl Hasher for KeyHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, _: &[u8]) {
        unreachable!("only used for keys");
    }
    fn write_u64(&mut self, key: u64) {
        self.0 = key;
    }
}

/// All tables that were found.
pub struct Tables {
    paths: Vec<PathBuf>,
    indices: Box<Indices>,
    tables: Vec<Table>,
    by_key: HashMap<Key, usize, BuildHasherDefault<KeyHasher>>,
    /// The number of pieces of the largest table
    pub max_cardinality: i32,
    wdl_files: usize,
    dtz_files: usize,
}

fn find(paths: &[PathBuf], name: &str) -> Option<PathBuf> {
    paths.iter().map(|p| p.join(name)).find(|p| p.is_file() && File::open(p).is_ok())
}

impl Tables {
    /// Looks for files in the directories, which are separated by ";" on
    /// Windows and by ":" on other systems.
    pub fn new(paths: &str) -> Tables {
        let separator = if cfg!(windows) { ';' } else { ':' };
        let paths = paths.split(separator).filter(|p| !p.is_empty());
        let mut tables = Tables {
            paths: paths.map(|p| Path::new(p).to_path_buf()).collect(),
            indices: Indices::new(),
            tables: Vec::new(),
            by_key: HashMap::default(),
            max_cardinality: 0,
            wdl_files: 0,
            dtz_files: 0,
        };
        if tables.paths.is_empty() {
            return tables;
        }

        // All combinations with the stronger side first
        let mut sides: [Vec<Vec<PieceType>>; 6] = Default::default();
        sides[0].push(vec![]);
        for n in 1..=5 {
            for i in 0..sides[n - 1].len() {
                let pieces = sides[n - 1][i].clone();
                for pt in PAWN..=*pieces.last().unwrap_or(&QUEEN) {
                    sides[n].push([&pieces[..], &[pt]].concat());
                }
            }
        }
        for strong in 1..=5 {
            for weak in 0..=strong.min(5 - strong) {
                for a in &sides[strong] {
                    for b in &sides[weak] {
                        if strong > weak || b <= a {
                            tables.add(a, b);
                        }
                    }
                }
            }
        }
        tables
    }

    fn add(&mut self, strong: &[PieceType], weak: &[PieceType]) {
        let name = |side: &[PieceType]| -> String {
            side.iter().map(|&pt| PIECE_LETTERS[pt] as char).collect()
        };
        let code = format!("K{}vK{}", name(strong), name(weak));
        if find(&self.paths, &format!("{code}.rtbz")).is_some() {
            self.dtz_files += 1;
        }
        if find(&self.paths, &format!("{code}.rtbw")).is_none() {
            return;
        }
        self.wdl_files += 1;
        self.max_cardinality = self.max_cardinality.max((strong.len() + weak.len() + 2) as i32);
        let table = Table::new(code);
        for key in [table.key, table.key2] {
            self.by_key.insert(key, self.tables.len());
        }
        self.tables.push(table);
    }

    /// What was found, or nothing if there is no path.
    pub fn summary(&self) -> Option<String> {
        (!self.paths.is_empty()).then(|| {
            format!(
                "Found {} WDL and {} DTZ tablebase files (up to {}-man).",
                self.wdl_files, self.dtz_files, self.max_cardinality
            )
        })
    }

    /// Looks up a position without regard to captures. The WDL result is given
    /// for DTZ tables. `Err` if the table is for the other side to move.
    fn probe_table(&self, pos: &Position, wdl: Option<Wdl>) -> Option<Result<i32, ProbeState>> {
        if pos.count_both(ALL_PIECES) == 2 {
            return Some(Ok(0));
        }
        let t = &self.tables[*self.by_key.get(&pos.material_key())?];
        let is_dtz = wdl.is_some();
        let mapped = if is_dtz { &t.dtz } else { &t.wdl };
        let mapped = mapped.get_or_init(|| t.open(&self.paths, &self.indices, is_dtz));
        let mapped = mapped.as_deref()?;

        // Tables have the stronger side as white. If both sides have the same
        // pieces, there is only a table for white to move.
        let us = pos.side_to_move();
        let symmetric = t.key == t.key2;
        let flip = (symmetric && us == BLACK) || pos.material_key() != t.key;
        let (flip_color, flip_squares) = if flip { (8, 56) } else { (0, 0) };
        let stm = flip as usize ^ us;
        let item = |stm: usize, file: usize| {
            &mapped.items[if is_dtz { 0 } else { stm }][if t.has_pawns { file } else { 0 }]
        };

        let ix = &*self.indices;
        let mut squares = [0; TB_PIECES];
        let mut pieces = [0; TB_PIECES];
        let mut size = 0;
        let mut lead_pawns = 0;
        let mut file = 0;
        if t.has_pawns {
            let pc = item(0, 0).pieces[0] as Piece ^ flip_color;
            lead_pawns = pos.of(color_of(pc), PAWN);
            let mut b = lead_pawns;
            while b != 0 {
                squares[size] = pop_lsb(&mut b) ^ flip_squares;
                size += 1;
            }
            // The first maximum, like in the generator
            let mut lead = 0;
            for i in 1..size {
                if ix.pawns[squares[i]] > ix.pawns[squares[lead]] {
                    lead = i;
                }
            }
            squares.swap(0, lead);
            file = file_of(squares[0]).min(7 - file_of(squares[0]));
        }
        let lead_count = size;
        if is_dtz && (item(0, file).flags & STM) as usize != stm && !(symmetric && !t.has_pawns) {
            return Some(Err(ProbeState::ChangeStm));
        }

        let mut b = pos.pieces() ^ lead_pawns;
        while b != 0 {
            let s = pop_lsb(&mut b);
            squares[size] = s ^ flip_squares;
            pieces[size] = pos.piece_on(s) ^ flip_color;
            size += 1;
        }

        // Bring the pieces into the order of the table
        let d = item(stm, file);
        for i in lead_count..size - 1 {
            for j in i + 1..size {
                if d.pieces[i] as Piece == pieces[j] {
                    pieces.swap(i, j);
                    squares.swap(i, j);
                    break;
                }
            }
        }

        // Mirror the board so that the leading piece is on the files a to d
        let squares = &mut squares[..size];
        if file_of(squares[0]) > 3 {
            squares.iter_mut().for_each(|s| *s ^= 7);
        }
        let mut index: i64;
        if t.has_pawns {
            index = ix.lead_pawn[lead_count][squares[0]] as i64;
            squares[1..lead_count].sort_by_key(|&s| ix.pawns[s]);
            for i in 1..lead_count {
                index += ix.binomial[i][ix.pawns[squares[i]] as usize] as i64;
            }
        } else {
            // Without pawns also bring it into the triangle a1-d1-d4
            if rank_of(squares[0]) > 3 {
                squares.iter_mut().for_each(|s| *s ^= 56);
            }
            let first = (0..d.group_len[0]).find(|&i| off_diagonal(squares[i]) != 0);
            if let Some(i) = first.filter(|&i| off_diagonal(squares[i]) > 0) {
                squares[i..].iter_mut().for_each(|s| *s = (*s >> 3 | *s << 3) & 63);
            }
            let (s0, s1) = (squares[0], squares[1]);
            if t.has_unique_pieces {
                // Three different pieces lead
                let s2 = squares[2];
                let adjust1 = (s1 > s0) as i64;
                let adjust2 = (s2 > s0) as i64 + (s2 > s1) as i64;
                let (r0, r1, r2) = (rank_of(s0) as i64, rank_of(s1) as i64, rank_of(s2) as i64);
                let third = s2 as i64 - adjust2;
                index = if off_diagonal(s0) != 0 {
                    (ix.a1d1d4[s0] as i64 * 63 + s1 as i64 - adjust1) * 62 + third
                } else if off_diagonal(s1) != 0 {
                    (6 * 63 + r0 * 28 + ix.b1h1h7[s1] as i64) * 62 + third
                } else if off_diagonal(s2) != 0 {
                    6 * 63 * 62
                        + 4 * 28 * 62
                        + r0 * 7 * 28
                        + (r1 - adjust1) * 28
                        + ix.b1h1h7[s2] as i64
                } else {
                    6 * 63 * 62
                        + 4 * 28 * 62
                        + 4 * 7 * 28
                        + r0 * 7 * 6
                        + (r1 - adjust1) * 6
                        + (r2 - adjust2)
                };
            } else {
                index = ix.kings[ix.a1d1d4[s0] as usize][s1] as i64;
            }
        }

        // Then the other groups, sorted by square
        let mut index = (index as u64).wrapping_mul(d.group_index[0]);
        let mut start = d.group_len[0];
        let mut remaining_pawns = t.has_pawns && t.pawn_count[1] > 0;
        for group in 1.. {
            let len = d.group_len[group];
            if len == 0 {
                break;
            }
            let (before, rest) = squares.split_at_mut(start);
            let group_squares = &mut rest[..len];
            group_squares.sort_unstable();
            let mut n = 0;
            for (i, &s) in group_squares.iter().enumerate() {
                let adjust = before.iter().filter(|&&other| s > other).count();
                let place = s as i32 - adjust as i32 - 8 * remaining_pawns as i32;
                n += ix.binomial[(i + 1).min(5)][place as usize & 63] as u64;
            }
            remaining_pawns = false;
            index = index.wrapping_add(n.wrapping_mul(d.group_index[group]));
            start += len;
        }

        let value = d.decompress(&mapped.file, index);
        Some(Ok(match wdl {
            None => value - 2,
            Some(wdl) => map_dtz(mapped, if t.has_pawns { file } else { 0 }, value, wdl),
        }))
    }

    /// The result of a position including captures, whose results the tables do
    /// not contain if they are the best moves. With `ZEROING` also pawn moves.
    fn search<const ZEROING: bool>(&self, pos: &mut Position) -> Option<(Wdl, ProbeState)> {
        let mut best = -2;
        let list = MoveList::legal(pos);
        let mut count = 0;
        for &m in list.as_slice() {
            if !pos.capture(m) && !(ZEROING && type_of(pos.moved_piece(m)) == PAWN) {
                continue;
            }
            count += 1;
            pos.do_move(m);
            let result = self.search::<false>(pos);
            pos.undo_move(m);
            let value = -result?.0;
            if value > best {
                best = value;
                if value >= 2 {
                    return Some((value, ProbeState::ZeroingBestMove));
                }
            }
        }

        // The table is not needed, and possibly wrong, if all moves were searched
        let no_more_moves = count != 0 && count == list.len();
        let value = if no_more_moves { best } else { self.probe_table(pos, None)?.ok()? };
        if best >= value {
            let zeroing = best > 0 || no_more_moves;
            return Some((
                best,
                if zeroing { ProbeState::ZeroingBestMove } else { ProbeState::Ok },
            ));
        }
        Some((value, ProbeState::Ok))
    }

    /// The result of a position, or `None` if a table is missing.
    pub fn probe_wdl(&self, pos: &mut Position) -> Option<(Wdl, ProbeState)> {
        self.search::<false>(pos)
    }

    /// The distance to the next capture or pawn move in plies, negative for
    /// losses, plus 100 if the 50 move rule makes it a draw. It can be one too
    /// low. The result -1 also means that the side to move is mated.
    pub fn probe_dtz(&self, pos: &mut Position) -> Option<(i32, ProbeState)> {
        let (wdl, mut state) = self.search::<true>(pos)?;
        if wdl == 0 {
            return Some((0, state));
        }
        if state == ProbeState::ZeroingBestMove {
            return Some((dtz_before_zeroing(wdl), state));
        }
        match self.probe_table(pos, Some(wdl))? {
            Ok(dtz) => return Some(((dtz + 100 * (wdl.abs() == 1) as i32) * wdl.signum(), state)),
            Err(other) => state = other,
        }

        // The table is for the other side, so find the best move
        let mut min_dtz = 0xFFFF;
        for &m in MoveList::legal(pos).as_slice() {
            let zeroing = pos.capture(m) || type_of(pos.moved_piece(m)) == PAWN;
            pos.do_move(m);
            let result = if zeroing {
                self.search::<false>(pos).map(|(wdl, s)| (dtz_before_zeroing(wdl), s))
            } else {
                self.probe_dtz(pos)
            };
            let mate = pos.checkers() != 0 && MoveList::legal(pos).is_empty();
            pos.undo_move(m);
            let (dtz, new_state) = result?;
            state = new_state;
            let mut dtz = -dtz;
            if dtz == 1 && mate {
                min_dtz = 1;
            }
            if !zeroing {
                dtz += dtz.signum();
            }
            if dtz < min_dtz && dtz.signum() == wdl.signum() {
                min_dtz = dtz;
            }
        }
        Some((if min_dtz == 0xFFFF { -1 } else { min_dtz }, state))
    }

    /// Ranks the moves at the root with DTZ tables. Returns false if a table is
    /// missing or there is no time.
    fn rank_by_dtz(
        &self,
        pos: &mut Position,
        moves: &mut [RootMove],
        rule50: bool,
        rank_dtz: bool,
        abort: &dyn Fn() -> bool,
    ) -> bool {
        const HALF: i32 = MAX_DTZ / 2;
        let count50 = pos.rule50_count();
        let repeated = pos.has_repeated();
        let bound = if rule50 { HALF - 100 } else { 1 };
        for rm in moves {
            let m = rm.pv[0];
            pos.do_move(m);
            let dtz = if pos.rule50_count() == 0 {
                self.probe_wdl(pos).map(|(wdl, _)| dtz_before_zeroing(-wdl))
            } else if (rule50 && pos.is_draw(1)) || pos.is_repetition(1) {
                Some(0)
            } else {
                self.probe_dtz(pos).map(|(dtz, _)| -dtz - dtz.signum())
            };
            let mate = pos.checkers() != 0 && MoveList::legal(pos).is_empty();
            pos.undo_move(m);
            if abort() {
                return false;
            }
            let Some(mut dtz) = dtz else { return false };
            if mate && dtz == 2 {
                dtz = 1;
            }

            // Certain wins are equal, and so are losses without a chance for a draw
            let by_distance = if rank_dtz { dtz } else { 0 };
            let r = if dtz > 0 {
                if dtz + count50 <= 99 && !repeated {
                    MAX_DTZ - by_distance
                } else {
                    HALF - (dtz + count50)
                }
            } else if dtz < 0 {
                if -dtz * 2 + count50 < 100 {
                    -MAX_DTZ - by_distance
                } else {
                    -HALF + (-dtz + count50)
                }
            } else {
                0
            };
            rm.tb_rank = r;
            // Wins that are draws by the 50 move rule get up to half a pawn
            rm.tb_score = if r >= bound {
                VALUE_TB
            } else if r > 0 {
                (r - (HALF - 200)).max(3) * PAWN_VALUE / 200
            } else if r == 0 {
                VALUE_DRAW
            } else if r > -bound {
                (r + (HALF - 200)).min(-3) * PAWN_VALUE / 200
            } else {
                -VALUE_TB
            };
        }
        true
    }

    /// Ranks the moves at the root without DTZ tables.
    fn rank_by_wdl(&self, pos: &mut Position, moves: &mut [RootMove], rule50: bool) -> bool {
        for rm in moves {
            let m = rm.pv[0];
            pos.do_move(m);
            let wdl = if (rule50 && pos.is_draw(1)) || pos.is_repetition(1) {
                Some(0)
            } else {
                self.probe_wdl(pos).map(|(wdl, _)| -wdl)
            };
            pos.undo_move(m);
            let Some(wdl) = wdl else { return false };
            rm.tb_rank = [-MAX_DTZ, -MAX_DTZ + 101, 0, MAX_DTZ - 101, MAX_DTZ][(wdl + 2) as usize];
            let shown = if rule50 { wdl } else { 2 * wdl.signum() };
            rm.tb_score = [-VALUE_TB, VALUE_DRAW - 2, VALUE_DRAW, VALUE_DRAW + 2, VALUE_TB]
                [(shown + 2) as usize];
        }
        true
    }

    /// Ranks and sorts the moves at the root if the position is in the tables,
    /// and decides how the search uses the tables.
    pub fn rank_root_moves(
        &self,
        options: Options,
        pos: &mut Position,
        moves: &mut [RootMove],
        rank_dtz: bool,
        abort: &dyn Fn() -> bool,
    ) -> Config {
        if moves.is_empty() {
            return Config::default();
        }
        let mut config = Config {
            cardinality: options.probe_limit,
            root_in_tb: false,
            dtz_ranked: false,
            use_rule50: options.use_rule50,
            probe_depth: options.probe_depth,
        };
        if config.cardinality > self.max_cardinality {
            config.cardinality = self.max_cardinality;
            config.probe_depth = 0;
        }
        let mut dtz_available = true;
        if config.cardinality >= pos.count_both(ALL_PIECES) && !pos.can_castle(ANY_CASTLING) {
            let rule50 = options.use_rule50;
            let rank_dtz = rank_dtz || pos.dtz_is_dtm();
            config.root_in_tb = self.rank_by_dtz(pos, moves, rule50, rank_dtz, abort);
            if !config.root_in_tb && !abort() {
                dtz_available = false;
                config.root_in_tb = self.rank_by_wdl(pos, moves, rule50);
            }
        }
        if config.root_in_tb {
            config.dtz_ranked = dtz_available;
            moves.sort_by_key(|m| std::cmp::Reverse(m.tb_rank));
            // Probe during the search only to find a win without DTZ tables
            if dtz_available || moves[0].tb_score <= VALUE_DRAW {
                config.cardinality = 0;
            }
        } else {
            moves.iter_mut().for_each(|m| m.tb_rank = 0);
        }
        config
    }
}

/// Corrects and extends the line of a move with a score from the tables. It is
/// kept as long as it does not change the result, and then continued with the
/// best moves to the mate.
pub fn extend_pv(
    cx: &SearchContext,
    limits: &Limits,
    root: &Position,
    rm: &mut RootMove,
    v: &mut Value,
    multi_pv: usize,
) {
    let start = Instant::now();
    let overhead = cx.options.time.move_overhead as f64;
    let options = cx.options.tb;
    let rule50 = options.use_rule50;
    // Use at most half of the time that is reserved for communication
    let abort = || {
        limits.npmsec == 0
            && limits.use_time_management()
            && 2.0 * multi_pv as f64 * start.elapsed().as_secs_f64() * 1000.0 >= overhead
    };
    if abort() {
        return;
    }

    // The line can be longer than the history of a position, which is no
    // problem because the moves are never undone
    let mut pos = Box::new(Position::new());
    (*pos).clone_from(root);
    pos.do_move(rm.pv[0]);
    let legal = |pos: &Position| -> Vec<RootMove> {
        MoveList::legal(pos).as_slice().iter().map(|&m| RootMove::new(m)).collect()
    };

    // Step 1. Follow the line as long as its moves are among the best ones
    let mut ply = 1;
    while ply < rm.pv.len() {
        let m = rm.pv[ply];
        let mut moves = legal(&pos);
        let config = cx.tables.rank_root_moves(options, &mut pos, &mut moves, false, &abort);
        let rank = moves.iter().find(|r| r.pv[0] == m).map(|r| r.tb_rank);
        if rank != moves.first().map(|r| r.tb_rank) {
            break;
        }
        ply += 1;
        pos.do_move(m);
        let n = ply as i32;
        if config.root_in_tb && ((rule50 && pos.is_draw(n)) || pos.is_repetition(n)) {
            pos.undo_move(m);
            ply -= 1;
            break;
        }
        if config.root_in_tb && abort() {
            break;
        }
    }
    rm.pv.truncate(ply);

    // Step 2. Continue with the moves of minimal distance
    while !(rule50 && pos.is_draw(0)) {
        if abort() {
            break;
        }
        let mut moves = legal(&pos);
        for r in &mut moves {
            // For equal distances prefer moves after which the opponent has few
            // moves and no captures
            pos.do_move(r.pv[0]);
            for &reply in MoveList::legal(&pos).as_slice() {
                r.tb_rank -= if pos.capture(reply) { 100 } else { 1 };
            }
            pos.undo_move(r.pv[0]);
        }
        if moves.is_empty() {
            break;
        }
        moves.sort_by_key(|m| std::cmp::Reverse(m.tb_rank));
        let config = cx.tables.rank_root_moves(options, &mut pos, &mut moves, true, &abort);
        if !config.root_in_tb {
            break;
        }
        if moves[0].tb_score == VALUE_DRAW && (!config.dtz_ranked || !rule50) {
            *v = VALUE_DRAW;
            break;
        }
        if !config.dtz_ranked {
            break;
        }
        rm.pv.push(moves[0].pv[0]);
        pos.do_move(moves[0].pv[0]);
    }

    // The line can end in a draw if the 50 move counter is high at the root
    if if rule50 { pos.is_draw(0) } else { pos.is_repetition(0) } {
        *v = VALUE_DRAW;
    }
    if abort() {
        cx.listener.on_message(
            "Syzygy based PV extension requires more time, increase Move Overhead as needed.",
        );
    }
}

/// Files in memory. The content is loaded by the system when it is used.
mod mapping {
    use std::ffi::c_void;
    use std::fs::File;
    use std::io;
    use std::ops::Deref;
    use std::ptr::null_mut;

    pub struct Map {
        address: *const u8,
        len: usize,
    }

    // SAFETY: The memory is only read.
    unsafe impl Send for Map {}
    unsafe impl Sync for Map {}

    impl Deref for Map {
        type Target = [u8];
        #[inline(always)]
        fn deref(&self) -> &[u8] {
            // SAFETY: The mapping has this length and exists until `drop`. Like
            // the C++ engine, this relies on nobody changing the tablebase files
            // while they are in use.
            unsafe { std::slice::from_raw_parts(self.address, self.len) }
        }
    }

    #[cfg(windows)]
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateFileMappingW(
            file: *mut c_void,
            security: *const c_void,
            protect: u32,
            size_high: u32,
            size_low: u32,
            name: *const u16,
        ) -> *mut c_void;
        fn MapViewOfFile(
            mapping: *mut c_void,
            access: u32,
            offset_high: u32,
            offset_low: u32,
            size: usize,
        ) -> *mut c_void;
        fn UnmapViewOfFile(address: *const c_void) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    #[cfg(windows)]
    impl Map {
        pub fn new(file: &File) -> io::Result<Map> {
            use std::os::windows::io::AsRawHandle;
            const PAGE_READONLY: u32 = 2;
            const FILE_MAP_READ: u32 = 4;
            let len = file.metadata()?.len() as usize;
            // SAFETY: The handle of the file is valid. The view keeps the
            // mapping alive, so its handle can be closed.
            let address = unsafe {
                let handle = file.as_raw_handle().cast();
                let mapping =
                    CreateFileMappingW(handle, null_mut(), PAGE_READONLY, 0, 0, null_mut());
                if mapping.is_null() {
                    return Err(io::Error::last_os_error());
                }
                let address = MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, len);
                CloseHandle(mapping);
                address
            };
            if address.is_null() {
                return Err(io::Error::last_os_error());
            }
            Ok(Map { address: address.cast(), len })
        }
    }

    #[cfg(windows)]
    impl Drop for Map {
        fn drop(&mut self) {
            // SAFETY: The view was created by `new` and is not used any more.
            unsafe { UnmapViewOfFile(self.address.cast()) };
        }
    }

    #[cfg(unix)]
    unsafe extern "C" {
        fn mmap(
            address: *mut c_void,
            length: usize,
            protection: i32,
            flags: i32,
            file: i32,
            offset: i64,
        ) -> *mut c_void;
        fn munmap(address: *mut c_void, length: usize) -> i32;
        fn madvise(address: *mut c_void, length: usize, advice: i32) -> i32;
    }

    #[cfg(unix)]
    impl Map {
        pub fn new(file: &File) -> io::Result<Map> {
            use std::os::fd::AsRawFd;
            const PROT_READ: i32 = 1;
            const MAP_SHARED: i32 = 1;
            const MADV_RANDOM: i32 = 1;
            let len = file.metadata()?.len() as usize;
            // SAFETY: Creates a new mapping of an open file.
            let address =
                unsafe { mmap(null_mut(), len, PROT_READ, MAP_SHARED, file.as_raw_fd(), 0) };
            if address as isize == -1 {
                return Err(io::Error::last_os_error());
            }
            // SAFETY: The range was just mapped. The advice changes only speed.
            unsafe { madvise(address, len, MADV_RANDOM) };
            Ok(Map { address: address.cast(), len })
        }
    }

    #[cfg(unix)]
    impl Drop for Map {
        fn drop(&mut self) {
            // SAFETY: The range was mapped by `new` and is not used any more.
            unsafe { munmap(self.address.cast_mut().cast(), self.len) };
        }
    }
}
