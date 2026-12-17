use rustls::crypto::GetRandomFailed;

pub fn fill(buf: &mut [u8]) -> Result<(), GetRandomFailed> {
    hc_noise::random::secret(buf).map_err(|_| GetRandomFailed)
}
