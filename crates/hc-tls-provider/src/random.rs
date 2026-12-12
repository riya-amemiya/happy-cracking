use rand::TryRng;
use rand::rngs::SysRng;
use rustls::crypto::GetRandomFailed;

pub fn fill(buf: &mut [u8]) -> Result<(), GetRandomFailed> {
    SysRng.try_fill_bytes(buf).map_err(|_| GetRandomFailed)
}
