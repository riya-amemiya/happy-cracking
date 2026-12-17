pub mod complete;
pub mod help;
mod parse;
mod spec;
#[cfg(test)]
mod tests;

pub use parse::{Matches, Stop, Value, parse};
pub use spec::{
    Action, Choice, Command, EXCLUSIVE, Group, HIDE, HIDE_DEFAULT, HIDE_PV, HIDE_SHORT, HYPHEN,
    Kind, REQUIRE_EQUALS, REQUIRED, Spec, choice, described, flag, opt, positional, rename,
};
