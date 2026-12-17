use hc_tls_provider::random::fill;

#[test]
fn fill_writes_different_bytes_on_each_call() {
    let mut a = [0u8; 32];
    let mut b = [0u8; 32];
    fill(&mut a).unwrap();
    fill(&mut b).unwrap();
    assert_ne!(a, b);
}

#[test]
fn fill_accepts_an_empty_buffer() {
    assert!(fill(&mut []).is_ok());
}
