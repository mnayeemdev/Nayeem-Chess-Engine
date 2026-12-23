// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! The computing part of the network, once in plain Rust and once with vector
//! instructions. All variants give the same integers.
//!
//! A build for a certain processor uses the vector code directly. Otherwise the
//! processor is asked when the network is loaded. Processors with SSSE3 but
//! without AVX2 use 128 bit vectors, which keep the order of the scalar code.
//! Processors without SSSE3 use the scalar code.

use super::{Accumulation, L1, L2, L3, LayerStack, Row, Transformed};

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Isa {
    Scalar,
    /// 128 bit vectors with SSE2 and the SSSE3 instruction `pmaddubsw`
    Ssse3,
    Avx2,
    /// AVX2 with the AVX-VNNI instructions for 256 bit vectors
    AvxVnni,
}

impl Isa {
    pub fn name(self) -> &'static str {
        match self {
            Isa::Scalar => "scalar",
            Isa::Ssse3 => "SSSE3",
            Isa::Avx2 => "AVX2",
            Isa::AvxVnni => "AVX-VNNI",
        }
    }

    /// The best variant for this processor. The environment variable
    /// `NAYEEM_SIMD` can exclude the better ones, to test the others.
    pub fn detect() -> Isa {
        let limit = match std::env::var("NAYEEM_SIMD").as_deref() {
            Ok("scalar") => Isa::Scalar,
            Ok("ssse3") => Isa::Ssse3,
            Ok("avx2") => Isa::Avx2,
            _ => Isa::AvxVnni,
        };
        let best = [Isa::AvxVnni, Isa::Avx2, Isa::Ssse3].into_iter();
        best.filter(|&isa| isa <= limit).find(|isa| isa.available()).unwrap_or(Isa::Scalar).select()
    }

    /// Whether the processor has the instructions of this variant.
    fn available(self) -> bool {
        #[cfg(target_arch = "x86_64")]
        return match self {
            Isa::Scalar => true,
            Isa::Ssse3 => is_x86_feature_detected!("ssse3"),
            Isa::Avx2 => is_x86_feature_detected!("avx2"),
            Isa::AvxVnni => is_x86_feature_detected!("avx2") && is_x86_feature_detected!("avxvnni"),
        };
        #[cfg(not(target_arch = "x86_64"))]
        return self == Isa::Scalar;
    }

    /// The variant to use, known to the compiler if the build is made for a
    /// processor that has the best one.
    #[inline(always)]
    fn select(self) -> Isa {
        if cfg!(all(target_arch = "x86_64", target_feature = "avxvnni")) && !cfg!(test) {
            Isa::AvxVnni
        } else {
            self
        }
    }
}

// SAFETY of the calls below: a network has the variants `Ssse3`, `Avx2` and
// `AvxVnni` only if `Isa::detect` found the instructions or the build requires
// them, see `Network::parse`.

/// `to = from - removed + added`
#[inline(always)]
pub fn update(
    isa: Isa,
    from: &Accumulation,
    to: &mut Accumulation,
    removed: &[&Row],
    added: &[&Row],
) {
    match isa.select() {
        Isa::Scalar => scalar::update(from, to, removed, added),
        #[cfg(target_arch = "x86_64")]
        Isa::Ssse3 => unsafe { ssse3::apply(&raw const from.0, &raw mut to.0, removed, added) },
        #[cfg(target_arch = "x86_64")]
        _ => unsafe { avx2::apply(&raw const from.0, &raw mut to.0, removed, added) },
        #[cfg(not(target_arch = "x86_64"))]
        _ => unreachable!(),
    }
}

/// `acc = acc - removed + added`
#[inline(always)]
pub fn update_in_place(isa: Isa, acc: &mut Accumulation, removed: &[&Row], added: &[&Row]) {
    match isa.select() {
        Isa::Scalar => scalar::apply(acc, removed, added),
        #[cfg(target_arch = "x86_64")]
        isa => {
            // One pointer for reading and writing: under Stacked Borrows a separate
            // `&raw const` would lose its permission when the `&raw mut` is taken.
            let acc = &raw mut acc.0;
            if isa == Isa::Ssse3 {
                unsafe { ssse3::apply(acc.cast_const(), acc, removed, added) }
            } else {
                unsafe { avx2::apply(acc.cast_const(), acc, removed, added) }
            }
        }
        #[cfg(not(target_arch = "x86_64"))]
        _ => unreachable!(),
    }
}

/// Adds or subtracts whole accumulations: `to = a + b - c`
pub fn combine(a: &Accumulation, b: &Accumulation, c: &Accumulation, to: &mut Accumulation) {
    for i in 0..L1 {
        to.0[i] = a.0[i].wrapping_add(b.0[i]).wrapping_sub(c.0[i]);
    }
}

/// Clips both accumulations, multiplies their halves, and marks in `nonzero`
/// the groups of four outputs that are not all zero.
#[inline(always)]
pub fn transform(isa: Isa, us: &Accumulation, them: &Accumulation, out: &mut Transformed) {
    match isa.select() {
        Isa::Scalar => scalar::transform(us, them, out),
        #[cfg(target_arch = "x86_64")]
        Isa::Ssse3 => unsafe { ssse3::transform(us, them, out) },
        #[cfg(target_arch = "x86_64")]
        _ => unsafe { avx2::transform(us, them, out) },
        #[cfg(not(target_arch = "x86_64"))]
        _ => unreachable!(),
    }
}

/// The layers after the feature transformer.
#[inline(always)]
pub fn propagate(isa: Isa, stack: &LayerStack, input: &Transformed) -> i32 {
    let (out, skip) = match isa.select() {
        Isa::Scalar => scalar::propagate(stack, input),
        #[cfg(target_arch = "x86_64")]
        Isa::Ssse3 => unsafe { ssse3::propagate(stack, input) },
        #[cfg(target_arch = "x86_64")]
        Isa::Avx2 => unsafe { avx2::propagate(stack, input) },
        #[cfg(target_arch = "x86_64")]
        Isa::AvxVnni => unsafe { avx2::propagate_vnni(stack, input) },
        #[cfg(not(target_arch = "x86_64"))]
        _ => unreachable!(),
    };
    ((out + skip) as i64 * 600 / (super::HIDDEN_ONE * (1 << super::WEIGHT_SCALE_BITS) * 2)) as i32
}

/// Order of the 16 byte blocks of an accumulation. The code for 256 bit vectors
/// widens the weights within 128 bit lanes, which exchanges the middle blocks.
pub fn accumulation_order(isa: Isa) -> [usize; 4] {
    if isa < Isa::Avx2 { [0, 1, 2, 3] } else { [0, 2, 1, 3] }
}

/// Place of an input of the second and third layer. The code for 256 bit
/// vectors packs the activations within 128 bit lanes and leaves them in that
/// order.
pub fn activation_order(isa: Isa, i: usize) -> usize {
    if isa < Isa::Avx2 {
        return i;
    }
    let chunk = i % 32 / 4;
    i / 32 * 32 + (chunk % 2 * 4 + chunk / 2) * 4 + i % 4
}

/// The activation of the outputs of a layer: squared and linear, clipped.
#[inline(always)]
fn activate<const BITS: i32>(x: i32) -> (u8, u8) {
    let clipped = x.clamp(-32768, 32767);
    (((clipped * clipped) >> (2 * BITS + 7)).min(127) as u8, (x >> BITS).clamp(0, 127) as u8)
}

mod scalar {
    use super::*;

    pub fn update(from: &Accumulation, to: &mut Accumulation, removed: &[&Row], added: &[&Row]) {
        to.0 = from.0;
        apply(to, removed, added);
    }

    pub fn apply(acc: &mut Accumulation, removed: &[&Row], added: &[&Row]) {
        for row in removed {
            for i in 0..L1 {
                acc.0[i] = acc.0[i].wrapping_sub(row.0[i] as i16);
            }
        }
        for row in added {
            for i in 0..L1 {
                acc.0[i] = acc.0[i].wrapping_add(row.0[i] as i16);
            }
        }
    }

    pub fn transform(us: &Accumulation, them: &Accumulation, out: &mut Transformed) {
        const HALF: usize = L1 / 2;
        for (acc, out) in [us, them].into_iter().zip(out.values.as_chunks_mut::<HALF>().0) {
            let (a, b) = acc.0.split_at(HALF);
            for i in 0..HALF {
                let product = a[i].clamp(0, 255) as u32 * b[i].clamp(0, 255) as u32;
                out[i] = (product / 512) as u8;
            }
        }
        out.nonzero = [0; L1 / 256];
        for (i, group) in out.values.as_chunks::<4>().0.iter().enumerate() {
            let any = *group != [0; 4];
            out.nonzero[i / 64] |= (any as u64) << (i % 64);
        }
    }

    pub fn propagate(stack: &LayerStack, input: &Transformed) -> (i32, i32) {
        let mut out0 = stack.fc0_biases;
        for (word, &nonzero) in input.nonzero.iter().enumerate() {
            let mut bits = nonzero;
            while bits != 0 {
                let chunk = word * 64 + crate::bitboard::pop_lsb(&mut bits);
                let x = &input.values[chunk * 4..chunk * 4 + 4];
                add_chunk(&mut out0, x, &stack.fc0_weights[chunk * L2 * 4..][..L2 * 4]);
            }
        }
        let mut hidden = [0; 2 * L2 + 2 * L3];
        for i in 0..L2 {
            (hidden[i], hidden[L2 + i]) =
                activate::<{ crate::nnue::WEIGHT_SCALE_BITS + 1 }>(out0[i]);
        }
        let mut out1 = stack.fc1_biases;
        for (chunk, x) in hidden[..2 * L2].as_chunks::<4>().0.iter().enumerate() {
            add_chunk(&mut out1, x, &stack.fc1_weights[chunk * L3 * 4..][..L3 * 4]);
        }
        for i in 0..L3 {
            (hidden[2 * L2 + i], hidden[2 * L2 + L3 + i]) =
                activate::<{ crate::nnue::WEIGHT_SCALE_BITS }>(out1[i]);
        }
        let products = hidden.iter().zip(&stack.fc2_weights).map(|(&x, &w)| x as i32 * w as i32);
        (stack.fc2_bias + products.sum::<i32>(), out0[L2 - 2] - out0[L2 - 1])
    }

    /// Adds the products of four inputs with their weights for each output.
    #[inline(always)]
    fn add_chunk(out: &mut [i32; 32], x: &[u8], weights: &[i8]) {
        let x: [i32; 4] = core::array::from_fn(|k| x[k] as i32);
        for (sum, w) in out.iter_mut().zip(weights.as_chunks::<4>().0) {
            *sum +=
                x[0] * w[0] as i32 + x[1] * w[1] as i32 + x[2] * w[2] as i32 + x[3] * w[3] as i32;
        }
    }
}

/// The same as `avx2` with 128 bit vectors. Only `_mm_maddubs_epi16` needs
/// SSSE3, the rest is SSE2. These vectors keep the order of the scalar code.
#[cfg(target_arch = "x86_64")]
mod ssse3 {
    use core::arch::x86_64::*;

    use super::*;

    /// Vectors that are kept in registers at the same time
    const REGS: usize = 8;
    /// Values in these vectors
    const TILE: usize = REGS * 8;
    type Tile = [__m128i; REGS];

    /// Loads the part of the row that is needed after this one.
    #[inline(always)]
    unsafe fn prefetch_next(row: *const i8) {
        // SAFETY: Prefetching works with any address.
        unsafe { _mm_prefetch::<_MM_HINT_T0>(row.wrapping_add(TILE)) }
    }

    /// Adds or subtracts two rows. The sum of two weights fits into 16 bits.
    #[inline]
    #[target_feature(enable = "ssse3")]
    unsafe fn pair<const ADD: bool>(acc: &mut Tile, a: *const i8, b: *const i8) {
        // SAFETY: The caller passes pointers to `TILE` aligned weights.
        unsafe {
            prefetch_next(a);
            prefetch_next(b);
            let ones = _mm_set1_epi8(1);
            for k in 0..REGS / 2 {
                let a = _mm_load_si128(a.cast::<__m128i>().add(k));
                let b = _mm_load_si128(b.cast::<__m128i>().add(k));
                let lo = _mm_maddubs_epi16(ones, _mm_unpacklo_epi8(a, b));
                let hi = _mm_maddubs_epi16(ones, _mm_unpackhi_epi8(a, b));
                if ADD {
                    acc[2 * k] = _mm_add_epi16(acc[2 * k], lo);
                    acc[2 * k + 1] = _mm_add_epi16(acc[2 * k + 1], hi);
                } else {
                    acc[2 * k] = _mm_sub_epi16(acc[2 * k], lo);
                    acc[2 * k + 1] = _mm_sub_epi16(acc[2 * k + 1], hi);
                }
            }
        }
    }

    #[inline]
    #[target_feature(enable = "ssse3")]
    unsafe fn single<const ADD: bool>(acc: &mut Tile, row: *const i8) {
        // SAFETY: The caller passes a pointer to `TILE` aligned weights.
        unsafe {
            prefetch_next(row);
            let zero = _mm_setzero_si128();
            for k in 0..REGS / 2 {
                let w = _mm_load_si128(row.cast::<__m128i>().add(k));
                let lo = _mm_srai_epi16::<8>(_mm_unpacklo_epi8(zero, w));
                let hi = _mm_srai_epi16::<8>(_mm_unpackhi_epi8(zero, w));
                if ADD {
                    acc[2 * k] = _mm_add_epi16(acc[2 * k], lo);
                    acc[2 * k + 1] = _mm_add_epi16(acc[2 * k + 1], hi);
                } else {
                    acc[2 * k] = _mm_sub_epi16(acc[2 * k], lo);
                    acc[2 * k + 1] = _mm_sub_epi16(acc[2 * k + 1], hi);
                }
            }
        }
    }

    /// Adds one row and subtracts another.
    #[inline]
    #[target_feature(enable = "ssse3")]
    unsafe fn difference(acc: &mut Tile, add: *const i8, sub: *const i8) {
        // SAFETY: The caller passes pointers to `TILE` aligned weights.
        unsafe {
            prefetch_next(add);
            prefetch_next(sub);
            // The bias that makes the weights unsigned cancels out
            let bias = _mm_set1_epi8(-128);
            let signs = _mm_set1_epi16(-255); // pairs of +1 and -1
            for k in 0..REGS / 2 {
                let a = _mm_xor_si128(_mm_load_si128(add.cast::<__m128i>().add(k)), bias);
                let s = _mm_xor_si128(_mm_load_si128(sub.cast::<__m128i>().add(k)), bias);
                let lo = _mm_maddubs_epi16(_mm_unpacklo_epi8(a, s), signs);
                let hi = _mm_maddubs_epi16(_mm_unpackhi_epi8(a, s), signs);
                acc[2 * k] = _mm_add_epi16(acc[2 * k], lo);
                acc[2 * k + 1] = _mm_add_epi16(acc[2 * k + 1], hi);
            }
        }
    }

    /// `from` and `to` must point to accumulations, which can be the same.
    #[target_feature(enable = "ssse3")]
    pub unsafe fn apply(
        from: *const [i16; L1],
        to: *mut [i16; L1],
        removed: &[&Row],
        added: &[&Row],
    ) {
        for j in (0..L1).step_by(TILE) {
            // SAFETY: `j + TILE <= L1`, and rows and accumulations have `L1`
            // elements and an alignment of 64 bytes.
            unsafe {
                let row = |r: &Row| r.0.as_ptr().add(j);
                let source = from.cast::<i16>().add(j).cast::<__m128i>();
                let mut acc: Tile = [_mm_setzero_si128(); REGS];
                for k in 0..REGS {
                    acc[k] = _mm_load_si128(source.add(k));
                }

                let (pairs, odd_removed) = removed.as_chunks::<2>();
                for [a, b] in pairs {
                    pair::<false>(&mut acc, row(a), row(b));
                }
                let (pairs, odd_added) = added.as_chunks::<2>();
                for [a, b] in pairs {
                    pair::<true>(&mut acc, row(a), row(b));
                }
                match (odd_removed.first(), odd_added.first()) {
                    (Some(r), Some(a)) => difference(&mut acc, row(a), row(r)),
                    (Some(r), None) => single::<false>(&mut acc, row(r)),
                    (None, Some(a)) => single::<true>(&mut acc, row(a)),
                    (None, None) => {}
                }

                let target = to.cast::<i16>().add(j).cast::<__m128i>();
                for k in 0..REGS {
                    _mm_store_si128(target.add(k), acc[k]);
                }
            }
        }
    }

    #[target_feature(enable = "ssse3")]
    pub unsafe fn transform(us: &Accumulation, them: &Accumulation, out: &mut Transformed) {
        const HALF: usize = L1 / 2;
        let zero = _mm_setzero_si128();
        let max = _mm_set1_epi16(255);
        let values = out.values.as_mut_ptr();
        let nonzero = out.nonzero.as_mut_ptr().cast::<u8>();
        for (p, acc) in [us, them].into_iter().enumerate() {
            let a = acc.0.as_ptr();
            for j in (0..HALF).step_by(32) {
                // SAFETY: All offsets are within the `L1` elements of the arrays,
                // which are aligned to 64 bytes. `nonzero` has `L1 / 32` bytes.
                unsafe {
                    let load = |i: usize| _mm_load_si128(a.add(i).cast::<__m128i>());
                    // (a * 2^7 * b) / 2^16 = a * b / 512. A negative b gives a
                    // negative product, which is set to zero when packing.
                    let clip = |v| _mm_slli_epi16::<7>(_mm_max_epi16(_mm_min_epi16(v, max), zero));
                    let mut mask = 0;
                    for h in 0..2 {
                        let i = j + 16 * h;
                        let a0 = clip(load(i));
                        let a1 = clip(load(i + 8));
                        let b0 = _mm_min_epi16(load(i + HALF), max);
                        let b1 = _mm_min_epi16(load(i + HALF + 8), max);
                        let v = _mm_packus_epi16(_mm_mulhi_epi16(a0, b0), _mm_mulhi_epi16(a1, b1));
                        _mm_store_si128(values.add(p * HALF + i).cast(), v);
                        let bits = _mm_movemask_ps(_mm_castsi128_ps(_mm_cmpgt_epi32(v, zero)));
                        mask |= bits << (4 * h);
                    }
                    *nonzero.add((p * HALF + j) / 32) = mask as u8;
                }
            }
        }
    }

    #[inline]
    #[target_feature(enable = "ssse3")]
    unsafe fn add_products(sum: __m128i, x: __m128i, w: __m128i) -> __m128i {
        // Inputs are at most 127, so the sum of two products fits into 16 bits
        let pairs = _mm_maddubs_epi16(x, w);
        _mm_add_epi32(sum, _mm_madd_epi16(pairs, _mm_set1_epi16(1)))
    }

    /// Squared and linear activation of 32 values, each as two vectors.
    #[inline]
    #[target_feature(enable = "ssse3")]
    unsafe fn activate32<const BITS: i32, const SQUARE_SHIFT: i32>(
        x: &[__m128i; 8],
    ) -> ([__m128i; 2], [__m128i; 2]) {
        let zero = _mm_setzero_si128();
        let w: [__m128i; 4] = core::array::from_fn(|k| _mm_packs_epi32(x[2 * k], x[2 * k + 1]));
        let s = w.map(|w| _mm_srli_epi16::<SQUARE_SHIFT>(_mm_mulhi_epi16(w, w)));
        // The maximum before packing instead of after it, as SSE2 has no
        // maximum of bytes. Packing keeps zero and the order.
        let c = w.map(|w| _mm_max_epi16(_mm_srai_epi16::<BITS>(w), zero));
        (
            [_mm_packs_epi16(s[0], s[1]), _mm_packs_epi16(s[2], s[3])],
            [_mm_packs_epi16(c[0], c[1]), _mm_packs_epi16(c[2], c[3])],
        )
    }

    /// One 32 bit element of a vector.
    #[inline(always)]
    fn element<const IMM: i32>(v: __m128i) -> i32 {
        // SAFETY: SSE2 is part of every x86-64 processor.
        unsafe { _mm_cvtsi128_si32(_mm_shuffle_epi32::<IMM>(v)) }
    }

    #[target_feature(enable = "ssse3")]
    pub unsafe fn propagate(stack: &LayerStack, input: &Transformed) -> (i32, i32) {
        // SAFETY: The weights and biases are aligned to 64 bytes, and all offsets
        // are within the arrays: a chunk is below `L1 / 4` in the first layer, and
        // below `2 * L2 / 4` in the second.
        unsafe {
            let load = |p: *const i32| -> [__m128i; 8] {
                core::array::from_fn(|k| _mm_load_si128(p.cast::<__m128i>().add(k)))
            };
            let values = input.values.as_ptr();
            let weights = stack.fc0_weights.as_ptr();
            // The 8 sums of the 32 outputs fill half of the registers, and their
            // additions do not depend on each other.
            let mut acc = load(stack.fc0_biases.as_ptr());
            for word in 0..L1 / 256 {
                let mut bits = input.nonzero[word];
                let values = values.add(word * 256);
                let weights = weights.add(word * 256 * L2);
                while bits != 0 {
                    let i = crate::bitboard::pop_lsb(&mut bits);
                    let x = _mm_set1_epi32(values.add(i * 4).cast::<i32>().read_unaligned());
                    let w = weights.add(i * L2 * 4).cast::<__m128i>();
                    for k in 0..8 {
                        acc[k] = add_products(acc[k], x, _mm_load_si128(w.add(k)));
                    }
                }
            }
            let skip = element::<2>(acc[7]) - element::<3>(acc[7]);

            let (h0, h1) = activate32::<7, 5>(&acc);
            let mut hidden = [0i32; 16];
            let h = hidden.as_mut_ptr().cast::<__m128i>();
            for (k, v) in [h0[0], h0[1], h1[0], h1[1]].into_iter().enumerate() {
                _mm_storeu_si128(h.add(k), v);
            }

            let weights = stack.fc1_weights.as_ptr().cast::<__m128i>();
            let mut acc = load(stack.fc1_biases.as_ptr());
            for (i, &x) in hidden.iter().enumerate() {
                let x = _mm_set1_epi32(x);
                for k in 0..8 {
                    acc[k] = add_products(acc[k], x, _mm_load_si128(weights.add(i * 8 + k)));
                }
            }
            let (h2, h3) = activate32::<6, 3>(&acc);

            let weights = stack.fc2_weights.as_ptr().cast::<__m128i>();
            let mut sum = _mm_setzero_si128();
            let inputs = [h0[0], h0[1], h1[0], h1[1], h2[0], h2[1], h3[0], h3[1]];
            for (k, h) in inputs.into_iter().enumerate() {
                sum = add_products(sum, h, _mm_load_si128(weights.add(k)));
            }
            let s = _mm_add_epi32(sum, _mm_shuffle_epi32::<0b01_00_11_10>(sum));
            let s = _mm_add_epi32(s, _mm_shuffle_epi32::<0b10_11_00_01>(s));
            (stack.fc2_bias + _mm_cvtsi128_si32(s), skip)
        }
    }
}

#[cfg(target_arch = "x86_64")]
mod avx2 {
    use core::arch::x86_64::*;

    use super::*;

    /// Vectors that are kept in registers at the same time
    const REGS: usize = 8;
    /// Values in these vectors
    const TILE: usize = REGS * 16;
    type Tile = [__m256i; REGS];

    /// Loads the part of the row that is needed after this one.
    #[inline(always)]
    unsafe fn prefetch_next(row: *const i8) {
        // SAFETY: Prefetching works with any address.
        unsafe {
            _mm_prefetch::<_MM_HINT_T0>(row.wrapping_add(TILE));
            _mm_prefetch::<_MM_HINT_T0>(row.wrapping_add(TILE + 64));
        }
    }

    /// Adds or subtracts two rows. The sum of two weights fits into 16 bits.
    #[inline]
    #[target_feature(enable = "avx2")]
    unsafe fn pair<const ADD: bool>(acc: &mut Tile, a: *const i8, b: *const i8) {
        // SAFETY: The caller passes pointers to `TILE` aligned weights.
        unsafe {
            prefetch_next(a);
            prefetch_next(b);
            let ones = _mm256_set1_epi8(1);
            for k in 0..REGS / 2 {
                let a = _mm256_load_si256(a.cast::<__m256i>().add(k));
                let b = _mm256_load_si256(b.cast::<__m256i>().add(k));
                let lo = _mm256_maddubs_epi16(ones, _mm256_unpacklo_epi8(a, b));
                let hi = _mm256_maddubs_epi16(ones, _mm256_unpackhi_epi8(a, b));
                if ADD {
                    acc[2 * k] = _mm256_add_epi16(acc[2 * k], lo);
                    acc[2 * k + 1] = _mm256_add_epi16(acc[2 * k + 1], hi);
                } else {
                    acc[2 * k] = _mm256_sub_epi16(acc[2 * k], lo);
                    acc[2 * k + 1] = _mm256_sub_epi16(acc[2 * k + 1], hi);
                }
            }
        }
    }

    #[inline]
    #[target_feature(enable = "avx2")]
    unsafe fn single<const ADD: bool>(acc: &mut Tile, row: *const i8) {
        // SAFETY: The caller passes a pointer to `TILE` aligned weights.
        unsafe {
            prefetch_next(row);
            let zero = _mm256_setzero_si256();
            for k in 0..REGS / 2 {
                let w = _mm256_load_si256(row.cast::<__m256i>().add(k));
                let lo = _mm256_srai_epi16::<8>(_mm256_unpacklo_epi8(zero, w));
                let hi = _mm256_srai_epi16::<8>(_mm256_unpackhi_epi8(zero, w));
                if ADD {
                    acc[2 * k] = _mm256_add_epi16(acc[2 * k], lo);
                    acc[2 * k + 1] = _mm256_add_epi16(acc[2 * k + 1], hi);
                } else {
                    acc[2 * k] = _mm256_sub_epi16(acc[2 * k], lo);
                    acc[2 * k + 1] = _mm256_sub_epi16(acc[2 * k + 1], hi);
                }
            }
        }
    }

    /// Adds one row and subtracts another.
    #[inline]
    #[target_feature(enable = "avx2")]
    unsafe fn difference(acc: &mut Tile, add: *const i8, sub: *const i8) {
        // SAFETY: The caller passes pointers to `TILE` aligned weights.
        unsafe {
            prefetch_next(add);
            prefetch_next(sub);
            // The bias that makes the weights unsigned cancels out
            let bias = _mm256_set1_epi8(-128);
            let signs = _mm256_set1_epi16(-255); // pairs of +1 and -1
            for k in 0..REGS / 2 {
                let a = _mm256_xor_si256(_mm256_load_si256(add.cast::<__m256i>().add(k)), bias);
                let s = _mm256_xor_si256(_mm256_load_si256(sub.cast::<__m256i>().add(k)), bias);
                let lo = _mm256_maddubs_epi16(_mm256_unpacklo_epi8(a, s), signs);
                let hi = _mm256_maddubs_epi16(_mm256_unpackhi_epi8(a, s), signs);
                acc[2 * k] = _mm256_add_epi16(acc[2 * k], lo);
                acc[2 * k + 1] = _mm256_add_epi16(acc[2 * k + 1], hi);
            }
        }
    }

    /// `from` and `to` must point to accumulations, which can be the same.
    #[target_feature(enable = "avx2")]
    pub unsafe fn apply(
        from: *const [i16; L1],
        to: *mut [i16; L1],
        removed: &[&Row],
        added: &[&Row],
    ) {
        for j in (0..L1).step_by(TILE) {
            // SAFETY: `j + TILE <= L1`, and rows and accumulations have `L1`
            // elements and an alignment of 64 bytes.
            unsafe {
                let row = |r: &Row| r.0.as_ptr().add(j);
                let source = from.cast::<i16>().add(j).cast::<__m256i>();
                let mut acc: Tile = [_mm256_setzero_si256(); REGS];
                for k in 0..REGS {
                    acc[k] = _mm256_load_si256(source.add(k));
                }

                let (pairs, odd_removed) = removed.as_chunks::<2>();
                for [a, b] in pairs {
                    pair::<false>(&mut acc, row(a), row(b));
                }
                let (pairs, odd_added) = added.as_chunks::<2>();
                for [a, b] in pairs {
                    pair::<true>(&mut acc, row(a), row(b));
                }
                match (odd_removed.first(), odd_added.first()) {
                    (Some(r), Some(a)) => difference(&mut acc, row(a), row(r)),
                    (Some(r), None) => single::<false>(&mut acc, row(r)),
                    (None, Some(a)) => single::<true>(&mut acc, row(a)),
                    (None, None) => {}
                }

                let target = to.cast::<i16>().add(j).cast::<__m256i>();
                for k in 0..REGS {
                    _mm256_store_si256(target.add(k), acc[k]);
                }
            }
        }
    }

    #[target_feature(enable = "avx2")]
    pub unsafe fn transform(us: &Accumulation, them: &Accumulation, out: &mut Transformed) {
        const HALF: usize = L1 / 2;
        let zero = _mm256_setzero_si256();
        let max = _mm256_set1_epi16(255);
        let values = out.values.as_mut_ptr();
        let nonzero = out.nonzero.as_mut_ptr().cast::<u8>();
        for (p, acc) in [us, them].into_iter().enumerate() {
            let a = acc.0.as_ptr();
            for j in (0..HALF).step_by(32) {
                // SAFETY: All offsets are within the `L1` elements of the arrays,
                // which are aligned to 64 bytes. `nonzero` has `L1 / 32` bytes.
                unsafe {
                    let load = |i: usize| _mm256_load_si256(a.add(i).cast::<__m256i>());
                    // (a * 2^7 * b) / 2^16 = a * b / 512. A negative b gives a
                    // negative product, which is set to zero when packing.
                    let clip = |v| {
                        _mm256_slli_epi16::<7>(_mm256_max_epi16(_mm256_min_epi16(v, max), zero))
                    };
                    let a0 = clip(load(j));
                    let a1 = clip(load(j + 16));
                    let b0 = _mm256_min_epi16(load(j + HALF), max);
                    let b1 = _mm256_min_epi16(load(j + HALF + 16), max);
                    let v =
                        _mm256_packus_epi16(_mm256_mulhi_epi16(a0, b0), _mm256_mulhi_epi16(a1, b1));
                    _mm256_store_si256(values.add(p * HALF + j).cast(), v);
                    let mask = _mm256_movemask_ps(_mm256_castsi256_ps(_mm256_cmpgt_epi32(v, zero)));
                    *nonzero.add((p * HALF + j) / 32) = mask as u8;
                }
            }
        }
    }

    #[inline]
    #[target_feature(enable = "avx2")]
    unsafe fn add_products(sum: __m256i, x: __m256i, w: __m256i) -> __m256i {
        // Inputs are at most 127, so the sum of two products fits into 16 bits
        let pairs = _mm256_maddubs_epi16(x, w);
        _mm256_add_epi32(sum, _mm256_madd_epi16(pairs, _mm256_set1_epi16(1)))
    }

    #[inline]
    #[target_feature(enable = "avx2,avxvnni")]
    unsafe fn add_products_vnni(sum: __m256i, x: __m256i, w: __m256i) -> __m256i {
        _mm256_dpbusd_avx_epi32(sum, x, w)
    }

    /// Squared and linear activation of 32 values.
    #[inline]
    #[target_feature(enable = "avx2")]
    unsafe fn activate32<const BITS: i32, const SQUARE_SHIFT: i32>(
        x: &[__m256i; 4],
    ) -> (__m256i, __m256i) {
        let w0 = _mm256_packs_epi32(x[0], x[1]);
        let w1 = _mm256_packs_epi32(x[2], x[3]);
        let s0 = _mm256_srli_epi16::<SQUARE_SHIFT>(_mm256_mulhi_epi16(w0, w0));
        let s1 = _mm256_srli_epi16::<SQUARE_SHIFT>(_mm256_mulhi_epi16(w1, w1));
        let c0 = _mm256_srai_epi16::<BITS>(w0);
        let c1 = _mm256_srai_epi16::<BITS>(w1);
        (
            _mm256_packs_epi16(s0, s1),
            _mm256_max_epi8(_mm256_packs_epi16(c0, c1), _mm256_setzero_si256()),
        )
    }

    macro_rules! propagate {
        ($name:ident, $features:literal, $add:ident) => {
            #[target_feature(enable = $features)]
            pub unsafe fn $name(stack: &LayerStack, input: &Transformed) -> (i32, i32) {
                // SAFETY: The weights and biases are aligned to 64 bytes, and all
                // offsets are within the arrays: a chunk is below `L1 / 4` in the
                // first layer, and below `2 * L2 / 4` in the second.
                unsafe {
                    let load = |p: *const i32| -> [__m256i; 4] {
                        core::array::from_fn(|k| _mm256_load_si256(p.cast::<__m256i>().add(k)))
                    };
                    let zero = _mm256_setzero_si256();
                    let values = input.values.as_ptr();
                    let weights = stack.fc0_weights.as_ptr();
                    // Two sums, because the instructions depend on each other
                    let mut acc = load(stack.fc0_biases.as_ptr());
                    let mut acc2 = [zero; 4];
                    for word in 0..L1 / 256 {
                        let mut bits = input.nonzero[word];
                        let values = values.add(word * 256);
                        let weights = weights.add(word * 256 * L2);
                        let chunk = |i: usize| {
                            let x = values.add(i * 4).cast::<i32>().read_unaligned();
                            (_mm256_set1_epi32(x), weights.add(i * L2 * 4).cast::<__m256i>())
                        };
                        while bits != 0 {
                            let (x, w) = chunk(crate::bitboard::pop_lsb(&mut bits));
                            for k in 0..4 {
                                acc[k] = $add(acc[k], x, _mm256_load_si256(w.add(k)));
                            }
                            if bits == 0 {
                                break;
                            }
                            let (x, w) = chunk(crate::bitboard::pop_lsb(&mut bits));
                            for k in 0..4 {
                                acc2[k] = $add(acc2[k], x, _mm256_load_si256(w.add(k)));
                            }
                        }
                    }
                    for k in 0..4 {
                        acc[k] = _mm256_add_epi32(acc[k], acc2[k]);
                    }
                    let last = _mm256_extracti128_si256::<1>(acc[3]);
                    let skip = _mm_extract_epi32::<2>(last) - _mm_extract_epi32::<3>(last);

                    let (h0, h1) = activate32::<7, 5>(&acc);
                    let mut hidden = [0i32; 16];
                    _mm256_storeu_si256(hidden.as_mut_ptr().cast(), h0);
                    _mm256_storeu_si256(hidden.as_mut_ptr().cast::<__m256i>().add(1), h1);

                    let weights = stack.fc1_weights.as_ptr().cast::<__m256i>();
                    let mut acc = load(stack.fc1_biases.as_ptr());
                    let mut acc2 = [zero; 4];
                    for i in (0..16).step_by(2) {
                        let x0 = _mm256_set1_epi32(hidden[i]);
                        let x1 = _mm256_set1_epi32(hidden[i + 1]);
                        for k in 0..4 {
                            let w0 = _mm256_load_si256(weights.add(i * 4 + k));
                            let w1 = _mm256_load_si256(weights.add(i * 4 + 4 + k));
                            acc[k] = $add(acc[k], x0, w0);
                            acc2[k] = $add(acc2[k], x1, w1);
                        }
                    }
                    for k in 0..4 {
                        acc[k] = _mm256_add_epi32(acc[k], acc2[k]);
                    }
                    let (h2, h3) = activate32::<6, 3>(&acc);

                    let weights = stack.fc2_weights.as_ptr().cast::<__m256i>();
                    let mut sum = zero;
                    for (k, h) in [h0, h1, h2, h3].into_iter().enumerate() {
                        sum = $add(sum, h, _mm256_load_si256(weights.add(k)));
                    }
                    let s = _mm_add_epi32(
                        _mm256_castsi256_si128(sum),
                        _mm256_extracti128_si256::<1>(sum),
                    );
                    let s = _mm_add_epi32(s, _mm_shuffle_epi32::<0b01_00_11_10>(s));
                    let s = _mm_add_epi32(s, _mm_shuffle_epi32::<0b10_11_00_01>(s));
                    (stack.fc2_bias + _mm_cvtsi128_si32(s), skip)
                }
            }
        };
    }

    propagate!(propagate, "avx2", add_products);
    propagate!(propagate_vnni, "avx2,avxvnni", add_products_vnni);
}
