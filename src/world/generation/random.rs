#[derive(Clone, PartialEq, Eq)]
pub struct JavaRandom(u64);

impl JavaRandom {
    pub fn new(seed: i64) -> Self {
        Self((seed as u64 ^ 0x5deece66d) & ((1 << 48) - 1))
    }

    pub(crate) fn bits(&mut self, count: u32) -> u32 {
        self.0 = self.0.wrapping_mul(0x5deece66d).wrapping_add(11) & ((1 << 48) - 1);
        (self.0 >> (48 - count)) as u32
    }

    /// Consume the 256 nextInt(5) draws of a surface ray. Only the bottom
    /// five can produce bedrock. Java rejects the top three 31-bit draws.
    pub(crate) fn bedrock_mask(&mut self) -> u8 {
        #[cfg(target_arch = "x86_64")]
        let must_scan = !std::is_x86_feature_detected!("avx2") || {
            // SAFETY: the right operand is reached only on an AVX2 CPU.
            unsafe { low_bits_may_reject(self.0 as u32) }
        };
        #[cfg(not(target_arch = "x86_64"))]
        let must_scan = true;
        if must_scan {
            for _ in 0..248 {
                self.bounded(5);
            }
        } else {
            const ADD: u64 = jump(0, 248);
            const MUL: u64 = jump(1, 248).wrapping_sub(ADD);
            self.0 = self.0.wrapping_mul(MUL).wrapping_add(ADD) & ((1 << 48) - 1);
        }
        for _ in 0..3 {
            self.bounded(5);
        }
        let mut mask = 0;
        for y in (0..5).rev() {
            mask |= u8::from(y <= self.bounded(5)) << y;
        }
        mask
    }

    pub(crate) fn advance(&mut self, mut draws: usize) {
        let (mut mul, mut add) = (0x5deece66du64, 11u64);
        while draws != 0 {
            if draws & 1 != 0 {
                self.0 = self.0.wrapping_mul(mul).wrapping_add(add);
            }
            add = add.wrapping_mul(mul.wrapping_add(1));
            mul = mul.wrapping_mul(mul);
            draws >>= 1;
        }
        self.0 &= (1 << 48) - 1;
    }

    pub(crate) fn long(&mut self) -> i64 {
        let upper = i64::from(self.bits(32)) << 32;
        upper.wrapping_add(i64::from(self.bits(32) as i32))
    }

    pub(crate) fn double(&mut self) -> f64 {
        let high = u64::from(self.bits(26)) << 27;
        (high | u64::from(self.bits(27))) as f64 / (1u64 << 53) as f64
    }

    pub(crate) fn bounded(&mut self, bound: i32) -> i32 {
        loop {
            let bits = self.bits(31) as i32;
            if bound & (bound - 1) == 0 {
                return ((i64::from(bits) * i64::from(bound)) >> 31) as i32;
            }
            let value = bits % bound;
            if (bits - value).wrapping_add(bound - 1) >= 0 {
                return value;
            }
        }
    }
}

const fn jump(mut state: u64, count: usize) -> u64 {
    let mut i = 0;
    while i < count {
        state = state.wrapping_mul(0x5deece66d).wrapping_add(11);
        i += 1;
    }
    state
}

// A rejected nextInt(5) must also have its low 32 bits in the last
// 3 * 2^17 values. Eight independent LCG lanes check that necessary
// condition. Any possible rejection falls back to the full 48-bit RNG.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn low_bits_may_reject(state: u32) -> bool {
    use std::arch::x86_64::*;
    const fn coefficients(start: u64) -> [i32; 8] {
        let mut a = [0; 8];
        let mut i = 0;
        while i < 8 {
            a[i] = if start == 0 {
                jump(0, i + 1)
            } else {
                jump(1, i + 1).wrapping_sub(jump(0, i + 1))
            } as i32;
            i += 1;
        }
        a
    }
    const MUL: [i32; 8] = coefficients(1);
    const ADD: [i32; 8] = coefficients(0);
    // SAFETY: both arrays contain the full 32 bytes read by loadu.
    let (mul, add) = unsafe {
        (
            _mm256_loadu_si256(MUL.as_ptr().cast()),
            _mm256_loadu_si256(ADD.as_ptr().cast()),
        )
    };
    let mut lanes = _mm256_add_epi32(
        _mm256_mullo_epi32(_mm256_set1_epi32(state as i32), mul),
        add,
    );
    let stride = _mm256_set1_epi32(MUL[7]);
    let offset = _mm256_set1_epi32(ADD[7]);
    let mut maximum = lanes;
    for _ in 1..31 {
        lanes = _mm256_add_epi32(_mm256_mullo_epi32(lanes, stride), offset);
        maximum = _mm256_max_epu32(maximum, lanes);
    }
    let limit = _mm256_set1_epi32(0xfffa0000u32 as i32);
    let candidate = _mm256_cmpeq_epi32(_mm256_max_epu32(maximum, limit), maximum);
    _mm256_movemask_epi8(candidate) != 0
}
#[cfg(test)]
mod random_tests {
    use super::JavaRandom;

    #[test]
    fn surface_rng_preserves_rejection_and_continuation() {
        // Invert the 48-bit LCG to put a rejected draw at chosen positions.
        for first in [1, 2, 127, 248, 249, 253, 256] {
            let mut state = ((1u64 << 31) - 3) << 17;
            for _ in 0..first {
                state = state.wrapping_sub(11).wrapping_mul(0xdfe05bcb1365) & ((1 << 48) - 1);
            }
            let mut fast = JavaRandom(state);
            let mut serial = fast.clone();
            let mut expected = 0;
            for y in (0..256).rev() {
                if y <= serial.bounded(5) {
                    expected |= 1 << y;
                }
            }
            assert_eq!(fast.bedrock_mask(), expected);
            assert_eq!(fast.0, serial.0);
        }
    }
}
