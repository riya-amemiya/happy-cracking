#[cfg(all(test, feature = "derive"))]
extern crate self as hc_args;

pub mod complete;
#[cfg(feature = "derive")]
mod derive;
pub mod help;
mod parse;
mod reader;
mod spec;
#[cfg(test)]
mod tests;

#[cfg(feature = "derive")]
pub use derive::{
    Field, HELP, Subcommand, arg, ascii, decimal, field, field_or, join, total, width,
};
#[cfg(feature = "derive")]
pub use hc_args_derive::{Subcommand, ValueEnum};
pub use parse::{Matches, Stop, Value, parse};
pub use reader::{Reader, Token};
pub use spec::{
    Action, Choice, Command, EXCLUSIVE, Group, HIDE, HIDE_DEFAULT, HIDE_PV, HIDE_SHORT, HYPHEN,
    Kind, REQUIRE_EQUALS, REQUIRED, Spec, choice, described, flag, opt, positional, rename,
};
