// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! The neural network for the evaluation.
//!
//! The first layer adds a row of 1024 weights for every active feature. After
//! it there are 92 small networks ("layer stacks"), one of which is chosen by
//! the material. Everything is computed with integers.

pub mod accumulator;
pub mod features;
pub mod simd;

use crate::bitboard::*;
use crate::position::Position;
use crate::types::*;
use accumulator::{AccumulatorCaches, AccumulatorStack};
use simd::Isa;

pub const DEFAULT_NAME: &str = "nn-68c2eb0df1cd.nnue";
/// Number of features and outputs of the layers
pub const DIMENSIONS: &str = "(131952, 1024, 32, 32, 1)";

/// Outputs of the first layer for each side, and of the two hidden layers
pub const L1: usize = 1024;
pub const L2: usize = 32;
pub const L3: usize = 32;
const WEIGHT_SCALE_BITS: i32 = 6;
const HIDDEN_ONE: i64 = 128;

const VERSION: u32 = 0x6A448AFA;
const STACK_TABLE_HASH: u32 = 0x5A7AB1E5;
const TRANSFORMER_HASH: u32 = 0xA3060B95;
const STACK_HASH: u32 = 0x63337116;
const NETWORK_HASH: u32 = TRANSFORMER_HASH ^ STACK_HASH ^ STACK_TABLE_HASH;
const RAW_STACKS: usize = 192;

/// The weights of one feature. For the variants of the code that add rows in
/// pairs (SSSE3, AVX2, AVX-VNNI), they are stored with an offset of 128, `w ^ -128`, see
/// `simd::update_accumulator`.
#[repr(C, align(64))]
#[derive(Clone)]
pub struct Row(pub [i8; L1]);

/// Four rows of threats or pawn pairs that belong together, see
/// `features::threat_features_of_rows`. Aligned to their size, so that
/// `RowLists::turn` can change a row to another one of its block on the
/// address.
#[repr(C, align(4096))]
#[derive(Clone)]
pub struct RowBlock(pub [Row; 4]);

const _: () = assert!(
    size_of::<RowBlock>() == 4 * size_of::<Row>()
        && align_of::<RowBlock>() == size_of::<RowBlock>()
);

/// The first layer for one side, before the activation.
#[repr(C, align(64))]
#[derive(Clone)]
pub struct Accumulation(pub [i16; L1]);

impl Accumulation {
    pub fn zero() -> Accumulation {
        Accumulation([0; L1])
    }
}

/// The first layer for both sides after the activation.
#[repr(C, align(64))]
pub struct Transformed {
    pub values: [u8; L1],
    /// One bit for every four values, set if one of them is not zero
    pub nonzero: [u64; L1 / 256],
}

impl Transformed {
    pub fn zero() -> Transformed {
        Transformed { values: [0; L1], nonzero: [0; L1 / 256] }
    }
}

/// The layers after the first one. Weights are stored by groups of four inputs,
/// then outputs, then the inputs in the group.
#[repr(C, align(64))]
#[derive(Clone)]
pub struct LayerStack {
    fc0_biases: [i32; L2],
    fc0_weights: [i8; L1 * L2],
    fc1_biases: [i32; L3],
    fc1_weights: [i8; 2 * L2 * L3],
    fc2_weights: [i8; 2 * L2 + 2 * L3],
    fc2_bias: i32,
}

pub struct Network {
    isa: Isa,
    biases: Accumulation,
    /// The rows of threats, followed by those of pawn pairs, in the order of
    /// `features::threat_features_of_rows` and `pair_features_of_rows`. An
    /// array of known length: the rows are formed without checks, see
    /// `features::row_at`.
    threats: Box<[RowBlock; features::THREAT_ROWS / 4]>,
    psq: Vec<Row>,
    stacks: Vec<LayerStack>,
    /// The stack for each class of positions
    stack_index: [u8; RAW_STACKS],
}

/// Reads little-endian numbers from a file in memory.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, tail) = self.0.split_at_checked(n)?;
        self.0 = tail;
        Some(head)
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.bytes(4)?.try_into().ok()?))
    }
    fn i32s<const N: usize>(&mut self) -> Option<[i32; N]> {
        let b = self.bytes(4 * N)?;
        Some(core::array::from_fn(|i| {
            i32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]])
        }))
    }
    /// Rows of weights, each changed by an exclusive or with `offset`.
    fn rows(&mut self, n: usize, offset: u8) -> Option<Vec<Row>> {
        let b = self.bytes(n * L1)?;
        let mut rows = Vec::with_capacity(n);
        for chunk in b.as_chunks::<L1>().0 {
            let mut row = Row([0; L1]);
            copy_row(&mut row, chunk, offset);
            rows.push(row);
        }
        Some(rows)
    }
    /// Weights of a layer, which are stored by output, then input.
    fn weights<const N: usize>(
        &mut self,
        inputs: usize,
        place: impl Fn(usize) -> usize,
    ) -> Option<[i8; N]> {
        let mut weights = [0; N];
        let outputs = N / inputs;
        for (o, row) in self.bytes(N)?.chunks_exact(inputs).enumerate() {
            for (i, &w) in row.iter().enumerate() {
                let i = place(i);
                weights[i / 4 * outputs * 4 + o * 4 + i % 4] = w as i8;
            }
        }
        Some(weights)
    }
}

/// The weights of a row of the file, changed by an exclusive or with `offset`.
fn copy_row(row: &mut Row, weights: &[u8], offset: u8) {
    for (w, &x) in row.0.iter_mut().zip(weights) {
        *w = (x ^ offset) as i8;
    }
}

/// The rows of threats and pawn pairs in memory, from those of the file, which
/// are numbered by feature: every row gets the weights of its feature, changed
/// by `offset`. Some features have several rows, others none, as in
/// Stockfish's `FeatureTransformer::read_rows`.
fn threat_rows(
    threats: &[u8],
    pairs: &[u8],
    offset: u8,
) -> Option<Box<[RowBlock; features::THREAT_ROWS / 4]>> {
    let sources = (features::threat_features_of_rows().into_iter().map(|f| (threats, f)))
        .chain(features::pair_features_of_rows().into_iter().map(|f| (pairs, f)));
    let mut blocks = vec![RowBlock([const { Row([0; L1]) }; 4]); features::THREAT_ROWS / 4];
    let rows = blocks.iter_mut().flat_map(|block| block.0.iter_mut());
    let mut count = 0;
    for (row, (file, feature)) in rows.zip(sources) {
        copy_row(row, file.get(feature as usize * L1..)?.get(..L1)?, offset);
        count += 1;
    }
    (count == features::THREAT_ROWS).then_some(())?;
    blocks.into_boxed_slice().try_into().ok()
}

impl Network {
    /// Reads a network file. The result is `None` if it is damaged or made for
    /// another architecture.
    pub fn parse(data: &[u8]) -> Option<Box<Network>> {
        Network::parse_for(data, Isa::detect())
    }

    /// The same with a given variant of the code, for tests. It is limited to
    /// what the processor can do.
    pub(crate) fn parse_for(data: &[u8], isa: Isa) -> Option<Box<Network>> {
        let isa = isa.min(Isa::detect());
        let mut r = Reader(data);
        if r.u32()? != VERSION || r.u32()? != NETWORK_HASH {
            return None;
        }
        let description = r.u32()? as usize;
        r.bytes(description)?;

        // Classes of positions that are too rare share the stack of another one
        if r.u32()? != STACK_TABLE_HASH || r.u32()? != RAW_STACKS as u32 {
            return None;
        }
        let stored = r.u32()? as usize;
        if stored == 0 || stored > RAW_STACKS {
            return None;
        }
        let table = r.bytes(2 * RAW_STACKS)?;
        let fallback: [usize; RAW_STACKS] =
            core::array::from_fn(|i| u16::from_le_bytes([table[2 * i], table[2 * i + 1]]) as usize);
        let mut stack_index = [0; RAW_STACKS];
        let mut count = 0;
        for i in 0..RAW_STACKS {
            if fallback[i] == i {
                stack_index[i] = count as u8;
                count += 1;
            }
        }
        if count != stored {
            return None;
        }
        for i in 0..RAW_STACKS {
            let f = fallback[i];
            if f >= RAW_STACKS || fallback[f] != f {
                return None;
            }
            stack_index[i] = stack_index[f];
        }

        if r.u32()? != TRANSFORMER_HASH {
            return None;
        }
        let raw = r.bytes(2 * L1)?;
        let mut biases = Accumulation::zero();
        let order = simd::accumulation_order(isa);
        for i in 0..L1 {
            let source = i / 32 * 32 + order[i % 32 / 8] * 8 + i % 8;
            biases.0[i] = i16::from_le_bytes([raw[2 * source], raw[2 * source + 1]]);
        }
        // The code that adds rows in pairs with maddubs wants unsigned weights
        let offset = if isa.paired() { 0x80 } else { 0 };
        let threats = r.bytes(features::THREAT_DIMENSIONS * L1)?;
        let pairs = r.bytes(features::PAIR_DIMENSIONS * L1)?;
        let threats = threat_rows(threats, pairs, offset)?;
        let psq = r.rows(features::PSQ_DIMENSIONS, offset)?;

        let mut stacks = Vec::with_capacity(stored);
        let place = |i| simd::activation_order(isa, i);
        for _ in 0..stored {
            if r.u32()? != STACK_HASH {
                return None;
            }
            let fc0_biases = r.i32s()?;
            let fc0_weights = r.weights(L1, |i| i)?;
            let fc1_biases = r.i32s()?;
            let fc1_weights = r.weights(2 * L2, place)?;
            let [fc2_bias] = r.i32s()?;
            let fc2_weights = r.weights(2 * L2 + 2 * L3, place)?;
            stacks.push(LayerStack {
                fc0_biases,
                fc0_weights,
                fc1_biases,
                fc1_weights,
                fc2_weights,
                fc2_bias,
            });
        }
        r.0.is_empty().then(|| Box::new(Network { isa, biases, threats, psq, stacks, stack_index }))
    }

    pub fn isa(&self) -> Isa {
        self.isa
    }

    /// Memory for the weights in bytes.
    pub fn size(&self) -> usize {
        size_of::<Accumulation>()
            + size_of_val(&*self.threats)
            + self.psq.len() * size_of::<Row>()
            + self.stacks.len() * size_of::<LayerStack>()
    }

    /// The stack for a position, by number of pieces, queens, sides of the board
    /// with pawns, and whether a side has more than one piece besides the king.
    fn layer_stack(&self, pos: &Position) -> usize {
        const QUEEN_SIDE_BB: Bitboard = 0x0F0F_0F0F_0F0F_0F0F;
        let us = pos.side_to_move();
        let band = (pos.count_both(ALL_PIECES) as usize - 1) / 4;
        let queens = 2 * (pos.of(us, QUEEN) != 0) as usize + (pos.of(us ^ 1, QUEEN) != 0) as usize;
        let pawns = pos.typ(PAWN);
        let layout = (pawns & QUEEN_SIDE_BB == 0) as usize + (pawns & !QUEEN_SIDE_BB == 0) as usize;
        let officers = pos.pieces() & !pos.typ2(PAWN, KING);
        let many = more_than_one(officers & pos.color(WHITE))
            || more_than_one(officers & pos.color(BLACK));
        self.stack_index[((band * 4 + queens) * 3 + layout) * 2 + many as usize] as usize
    }

    /// The evaluation for the side to move. `pos` must be the position that
    /// the accumulators have reached.
    pub fn evaluate(
        &self,
        pos: &Position,
        accumulators: &mut AccumulatorStack,
        caches: &mut AccumulatorCaches,
    ) -> Value {
        let input = accumulators.transform(self, pos, caches);
        simd::propagate(self.isa, &self.stacks[self.layer_stack(pos)], input)
    }

    /// The evaluation by every stack, and the number of the right one.
    pub fn evaluate_all(&self, pos: &Position) -> (Vec<Value>, usize) {
        let mut caches = AccumulatorCaches::new(self);
        let mut accumulators = AccumulatorStack::new();
        let input = accumulators.transform(self, pos, &mut caches);
        let values = self.stacks.iter().map(|s| simd::propagate(self.isa, s, input)).collect();
        (values, self.layer_stack(pos))
    }
}
