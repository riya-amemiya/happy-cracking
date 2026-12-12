use std::hint::black_box;

#[must_use]
pub fn eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    black_box(a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y))) == 0
}

#[must_use]
pub fn mask_u64(choice: bool) -> u64 {
    0u64.wrapping_sub(u64::from(black_box(choice)))
}
