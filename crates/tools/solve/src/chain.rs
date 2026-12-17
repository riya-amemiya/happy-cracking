use hc_args::Subcommand;
use hc_error::{Context, Result};

const MAX_OPERATIONS: usize = 50;
pub const MAX_OUTPUT_SIZE: usize = 50 * 1024 * 1024;

#[derive(Subcommand)]
pub enum ChainAction {
    #[command(about = "Apply a chain of operations")]
    Run {
        #[arg(help = "Input data")]
        input: String,
        #[arg(
            short,
            long,
            help = "Comma-separated list of operations (e.g. base64-decode,rot13,hex-encode)"
        )]
        ops: String,
    },
}

pub fn run(action: ChainAction) -> Result<()> {
    match action {
        ChainAction::Run { input, ops } => {
            println!("{}", chain(&input, &ops)?);
        }
    }
    Ok(())
}

fn apply_operation(input: &str, op: &str) -> Result<String> {
    match op {
        "base64-encode" => Ok(hc_encoding::base64::encode(input)),
        "base64-decode" => hc_encoding::base64::decode(input),
        "base32-encode" => Ok(hc_encoding::base32::encode(input)),
        "base32-decode" => hc_encoding::base32::decode(input),
        "hex-encode" => Ok(hc_encoding::hex::encode(input)),
        "hex-decode" => hc_encoding::hex::decode(input),
        "url-encode" => Ok(hc_encoding::url::encode(input)),
        "url-decode" => hc_encoding::url::decode(input),
        "binary-encode" => Ok(hc_encoding::binary::encode(input)),
        "binary-decode" => hc_encoding::binary::decode(input),
        "rot13" => Ok(hc_cipher::rot::rot13(input)),
        "rot47" => Ok(hc_cipher::rot::rot47(input)),
        "reverse" => Ok(hc_analysis::strtools::reverse(input)),
        "upper" => Ok(input.to_uppercase()),
        "lower" => Ok(input.to_lowercase()),
        _ => hc_error::bail!("Unknown operation: {op}"),
    }
}

pub fn chain(input: &str, ops: &str) -> Result<String> {
    chain_with_limit(input, ops, MAX_OUTPUT_SIZE)
}

pub fn chain_with_limit(input: &str, ops: &str, max_output: usize) -> Result<String> {
    if ops.trim().is_empty() {
        return Ok(input.to_string());
    }

    let op_count = ops.split(',').count();
    if op_count > MAX_OPERATIONS {
        hc_error::bail!("Too many operations: {op_count} (limit: {MAX_OPERATIONS})");
    }

    ops.split(',')
        .map(str::trim)
        .try_fold(input.to_string(), |current, op| {
            check_output_size(current.len(), max_output)?;
            let next = apply_operation(&current, op)
                .with_context(|| format!("Failed at operation '{op}'"))?;
            check_output_size(next.len(), max_output)?;
            Ok(next)
        })
}

fn check_output_size(len: usize, max_output: usize) -> Result<()> {
    if len > max_output {
        hc_error::bail!("Output size limit exceeded: {len} bytes (limit: {max_output} bytes)");
    }
    Ok(())
}
