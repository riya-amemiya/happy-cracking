//! Shared filesystem, gitignore, and I/O helpers used by `hgrep` and `hfind`.

pub use hc_charset as encoding;
pub mod gitconfig;
pub use hc_gnu as gnu;
pub mod grep;
pub mod ignore;
pub mod nfc;
pub mod pcre;
pub mod re;

#[cfg(unix)]
pub mod unixhome;
pub use hc_walker as walker;
