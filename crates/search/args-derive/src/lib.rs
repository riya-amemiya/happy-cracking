mod case;
mod item;
mod table;

use proc_macro::TokenStream;

fn refusal(message: &str) -> String {
    format!("::core::compile_error!({message:?});")
}

fn expand(code: Result<String, String>) -> TokenStream {
    code.unwrap_or_else(|message| refusal(&message))
        .parse()
        .or_else(|_| refusal("the derived code does not parse").parse())
        .unwrap_or_default()
}

#[proc_macro_derive(Subcommand, attributes(command, arg))]
pub fn subcommand(input: TokenStream) -> TokenStream {
    expand(item::read(input).and_then(|item| table::subcommand(&item)))
}

#[proc_macro_derive(ValueEnum)]
pub fn value_enum(input: TokenStream) -> TokenStream {
    expand(item::read(input).and_then(|item| table::value_enum(&item)))
}

#[cfg(test)]
mod tests {
    use super::refusal;

    #[test]
    fn a_refusal_is_a_compile_error_with_the_message_as_a_string_literal() {
        assert_eq!(
            refusal("the enum \"A\" has no variant"),
            "::core::compile_error!(\"the enum \\\"A\\\" has no variant\");"
        );
    }
}
