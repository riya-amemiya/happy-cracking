use std::fs::File;
use std::io::{self, Read};
use std::sync::OnceLock;

static SOURCE: OnceLock<File> = OnceLock::new();

pub fn fill(bytes: &mut [u8]) -> io::Result<()> {
    let file = if let Some(file) = SOURCE.get() {
        file
    } else {
        let file = File::open("/dev/urandom")?;
        SOURCE.get_or_init(|| file)
    };
    (&*file).read_exact(bytes)
}
