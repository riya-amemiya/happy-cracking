use hc_noise::random::fill;

#[test]
fn fills_the_buffer() {
    let mut a = [0u8; 64];
    let mut b = [0u8; 64];
    fill(&mut a).unwrap();
    fill(&mut b).unwrap();
    assert_ne!(a, [0; 64]);
    assert_ne!(a, b);
}

#[test]
fn empty_buffer_is_fine() {
    fill(&mut []).unwrap();
}
