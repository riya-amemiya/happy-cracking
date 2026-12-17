use std::path::Path;

#[must_use]
pub fn fixture(name: &str) -> &'static [u8] {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(name);
    std::fs::read(path).expect("fixture exists").leak()
}
