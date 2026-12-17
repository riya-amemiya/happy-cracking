use hc_args::Subcommand;
use hc_error::Result;

#[derive(Subcommand)]
pub enum AtbashAction {
    #[command(about = "Apply Atbash cipher (A↔Z, B↔Y, ...)")]
    Transform {
        #[arg(help = "Input text")]
        input: String,
    },
}

pub fn run(action: AtbashAction) -> Result<()> {
    match action {
        AtbashAction::Transform { input } => {
            println!("{}", transform(&input));
        }
    }
    Ok(())
}

// 符号付き比較と分岐なしの選択に揃えると、LLVM が SSE2 などのベクトル命令へ自動ベクトル化する。
// `&&` にすると自動ベクトル化の結果が遅くなるため、ビット演算の `&` を使う
#[allow(clippy::needless_bitwise_bool)]
fn atbash_bytes(bytes: &mut [u8]) {
    for b in bytes {
        let c = *b;
        let s = c as i8;
        let upper = (s > b'A' as i8 - 1) & (s < b'Z' as i8 + 1);
        let lower = (s > b'a' as i8 - 1) & (s < b'z' as i8 + 1);
        *b = if upper {
            (b'A' + b'Z').wrapping_sub(c)
        } else if lower {
            (b'a' + b'z').wrapping_sub(c)
        } else {
            c
        };
    }
}

#[must_use]
pub fn transform(input: &str) -> String {
    let mut bytes = input.as_bytes().to_vec();
    atbash_bytes(&mut bytes);
    String::from_utf8(bytes).expect("atbash transform preserves UTF-8 validity")
}
