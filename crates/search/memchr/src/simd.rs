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
