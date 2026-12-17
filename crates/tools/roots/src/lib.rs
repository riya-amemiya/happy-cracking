mod tables;

pub use tables::TLS_SERVER_ROOTS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub subject: &'static [u8],
    pub subject_public_key_info: &'static [u8],
    pub name_constraints: Option<&'static [u8]>,
}
