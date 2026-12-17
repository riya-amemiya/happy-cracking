#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RandomError;

pub fn fill(buf: &mut [u8]) -> Result<(), RandomError> {
    hc_noise::random::secret(buf).map_err(|_| RandomError)
}
