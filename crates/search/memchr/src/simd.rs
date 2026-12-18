#[cfg(target_arch = "x86_64")]
#[inline]
pub(crate) fn high_bits<const N: usize>(v: &[u8; N]) -> u64 {
    #[cfg(target_feature = "avx2")]
    unsafe {
        high_bits_avx2(v)
    }
    #[cfg(not(target_feature = "avx2"))]
    unsafe {
        high_bits_sse2(v)
    }
}

#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
#[target_feature(enable = "avx2")]
#[inline]
fn high_bits_avx2<const N: usize>(v: &[u8; N]) -> u64 {
    use core::arch::x86_64::{__m256i, _mm256_movemask_epi8};
    let mut m = 0;
    for (k, lane) in v.as_chunks::<32>().0.iter().enumerate() {
        let lane = unsafe { core::mem::transmute::<[u8; 32], __m256i>(*lane) };
        m |= u64::from(_mm256_movemask_epi8(lane).cast_unsigned()) << (32 * k);
    }
    m
}

#[cfg(all(target_arch = "x86_64", not(target_feature = "avx2")))]
#[target_feature(enable = "sse2")]
#[inline]
fn high_bits_sse2<const N: usize>(v: &[u8; N]) -> u64 {
    use core::arch::x86_64::{__m128i, _mm_movemask_epi8};
    let mut m = 0;
    for (k, lane) in v.as_chunks::<16>().0.iter().enumerate() {
        let lane = unsafe { core::mem::transmute::<[u8; 16], __m128i>(*lane) };
        m |= u64::from(_mm_movemask_epi8(lane).cast_unsigned()) << (16 * k);
    }
    m
}

#[cfg(target_arch = "aarch64")]
#[inline]
pub(crate) fn high_bits<const N: usize>(v: &[u8; N]) -> u64 {
    use core::arch::aarch64::{
        uint8x16_t, vaddv_u8, vandq_u8, vcltzq_s8, vget_high_u8, vget_low_u8, vld1q_s8, vld1q_u8,
    };
    const BITS: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];
    let mut m = 0;
    for (k, lane) in v.as_chunks::<16>().0.iter().enumerate() {
        let bits = unsafe {
            let lane: uint8x16_t = vandq_u8(
                vcltzq_s8(vld1q_s8(lane.as_ptr().cast())),
                vld1q_u8(BITS.as_ptr()),
            );
            u64::from(vaddv_u8(vget_low_u8(lane))) | u64::from(vaddv_u8(vget_high_u8(lane))) << 8
        };
        m |= bits << (16 * k);
    }
    m
}
