use std::fmt;
use std::sync::Mutex;

mod cache;
mod codec;
mod record;
mod schedule;
mod stream;
mod suites;

pub use hc_roots::Anchor;
pub use hc_x509::ServerName;
pub use stream::Stream;

use cache::Cache;

pub struct Config {
    anchors: Option<&'static [Anchor]>,
    cache: Mutex<Cache>,
}

impl Config {
    #[must_use]
    pub fn new(anchors: &'static [Anchor]) -> Self {
        Self {
            anchors: Some(anchors),
            cache: Mutex::new(Cache::default()),
        }
    }

    #[must_use]
    pub fn insecure() -> Self {
        Self {
            anchors: None,
            cache: Mutex::new(Cache::default()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Decode,
    UnexpectedMessage,
    IllegalParameter,
    UnsupportedExtension,
    HandshakeFailure,
    ProtocolVersion,
    Downgrade,
    BadRecordMac,
    RecordOverflow,
    MessageTooLarge,
    NoCertificate,
    Certificate(hc_x509::Error),
    BadSignature,
    BadFinished,
    AlertReceived(u8),
    Random,
    Internal,
}

impl Error {
    fn alert(self) -> Option<u8> {
        match self {
            Self::AlertReceived(_) => None,
            Self::Decode | Self::MessageTooLarge => Some(50),
            Self::UnexpectedMessage => Some(10),
            Self::IllegalParameter | Self::Downgrade => Some(47),
            Self::UnsupportedExtension => Some(110),
            Self::HandshakeFailure => Some(40),
            Self::ProtocolVersion => Some(70),
            Self::BadRecordMac => Some(20),
            Self::RecordOverflow => Some(22),
            Self::NoCertificate | Self::Certificate(_) => Some(42),
            Self::BadSignature | Self::BadFinished => Some(51),
            Self::Random | Self::Internal => Some(80),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Decode => f.write_str("peer sent a message that does not decode"),
            Self::UnexpectedMessage => f.write_str("peer sent an unexpected message"),
            Self::IllegalParameter => f.write_str("peer sent an illegal parameter"),
            Self::UnsupportedExtension => f.write_str("peer sent an extension it may not send"),
            Self::HandshakeFailure => f.write_str("peer chose parameters that were not offered"),
            Self::ProtocolVersion => f.write_str("peer chose a protocol version below TLS 1.2"),
            Self::Downgrade => f.write_str("peer signalled a downgrade from TLS 1.3"),
            Self::BadRecordMac => f.write_str("a record failed to decrypt"),
            Self::RecordOverflow => f.write_str("a record is longer than allowed"),
            Self::MessageTooLarge => f.write_str("a handshake message is longer than 65535 bytes"),
            Self::NoCertificate => f.write_str("peer sent no certificate"),
            Self::Certificate(err) => write!(f, "invalid peer certificate: {err}"),
            Self::BadSignature => f.write_str("the handshake signature does not verify"),
            Self::BadFinished => f.write_str("the Finished message does not verify"),
            Self::AlertReceived(description) => write!(f, "received fatal alert {description}"),
            Self::Random => f.write_str("failed to get random bytes"),
            Self::Internal => f.write_str("internal error"),
        }
    }
}

impl std::error::Error for Error {}
