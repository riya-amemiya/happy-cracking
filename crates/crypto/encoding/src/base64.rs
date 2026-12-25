use hc_args::Subcommand;
use hc_error::{Context, Result};

#[derive(Subcommand)]
pub enum Base64Action {
    #[command(about = "Encode to Base64")]
    Encode {
        #[arg(help = "Input text")]
        input: String,
    },
    #[command(about = "Decode from Base64")]
    Decode {
        #[arg(help = "Base64 encoded string")]
        input: String,
    },
}

pub fn run(action: Base64Action) -> Result<()> {
    match action {
        Base64Action::Encode { input } => {
            println!("{}", encode(&input));
        }
        Base64Action::Decode { input } => {
            println!("{}", decode(&input)?);
        }
    }
    Ok(())
}

fn text(letters: Vec<u8>) -> String {
    String::from_utf8(letters).expect("Base64 alphabet is ASCII")
}

#[must_use]
pub fn encode(input: &str) -> String {
    text(radixty::encode(input.as_bytes()))
}

#[must_use]
pub fn encode_url_safe(input: &[u8]) -> String {
    text(radixty::encode_url_safe(input))
}

fn checked(decoded: Result<Vec<u8>, radixty::Error>, length: usize) -> Result<Vec<u8>> {
    decoded.map_err(|error| match error {
        radixty::Error::Byte(byte) => {
            hc_error::err!("Invalid Base64 character: {}", byte as char)
        }
        radixty::Error::Padding => hc_error::err!("Invalid Base64 padding"),
        radixty::Error::Length => hc_error::err!("Invalid Base64 length: {length}"),
        radixty::Error::TrailingBits => hc_error::err!("Invalid Base64 trailing bits"),
    })
}

fn decode_bytes(input: &str) -> Result<Vec<u8>> {
    if !input.len().is_multiple_of(4) {
        hc_error::bail!("Invalid Base64 length: {}", input.len());
    }
    checked(radixty::decode(input.as_bytes()), input.len())
}

pub fn decode_url_safe(input: &str) -> Result<Vec<u8>> {
    checked(radixty::decode_url_safe(input.as_bytes()), input.len())
}

pub fn decode(input: &str) -> Result<String> {
    let decoded = decode_bytes(input.trim()).context("Failed to decode Base64")?;
    String::from_utf8(decoded).context("Decoded data is not valid UTF-8")
}
