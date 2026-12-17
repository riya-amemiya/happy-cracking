# Adding a Command

1. Create a new module in the `src/` directory of the crate under `crates/crypto/` or `crates/tools/` that fits it, and declare it in that crate's `src/lib.rs`
2. Define an action enum with `#[derive(Subcommand)]` of `hc_args`, and give the crate `hc-args = { workspace = true, features = ["derive"] }` when it has none yet
3. Implement `run()` function and core logic functions
4. Re-export the module in `crates/app/happy-cracking/src/crypto/mod.rs`
5. Add the subcommand to `Commands` enum in `crates/app/happy-cracking/src/main.rs` (in appropriate category)
6. Add integration tests in the `tests/` directory of the crate that holds the module
7. Run `cargo fmt` and `cargo clippy --workspace -- -D warnings` before committing

The command also needs a row in the table of its category in `README.md`, because `readme_documents_every_cli_command` in `crates/app/happy-cracking/tests/cli_help_test.rs` fails for a command of `--help` that `README.md` does not name in backticks, and a section in the user guide of its category under `docs/readme/`. [Command line](../architecture/command-line.md) describes how `main.rs` reaches the `run()` of a module.

## Pattern for New Crypto Modules

```rust
use hc_args::Subcommand;
use hc_error::{Context, Result};

#[derive(Subcommand)]
pub enum MyAction {
    #[command(about = "Description")]
    Operation {
        #[arg(help = "Help text")]
        input: String,
    },
}

pub fn run(action: MyAction) -> Result<()> {
    match action {
        MyAction::Operation { input } => {
            println!("{}", my_function(&input)?);
        }
    }
    Ok(())
}

pub fn my_function(input: &str) -> Result<String> {
    // Implementation
}
```
