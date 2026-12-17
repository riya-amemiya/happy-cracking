use std::num::ParseIntError;
use std::path::PathBuf;
use std::str::FromStr;

use crate::parse::{Matches, Value};
use crate::spec::{Action, Command, Kind, REQUIRED, Spec, flag};

pub const HELP: Spec = flag("help", "help")
    .short('h')
    .act(Action::Help)
    .help("Print help");

pub trait Subcommand: Sized {
    const COMMANDS: &'static [&'static Command];

    fn pick(name: &str, matches: Matches) -> Result<Self, Matches>;

    fn from_matches(matches: &mut Matches) -> Option<Self> {
        let (name, sub) = matches.subcommand()?;
        Self::pick(name, sub).ok()
    }
}

pub trait Field: Sized {
    const KIND: Kind;
    const ACTION: Action = Action::Set;
    const REQUIRED: bool = true;
    const MAX: usize = 1;

    fn found(values: Vec<Value>) -> Self;

    fn text(text: &str) -> Self;

    fn absent() -> Self;
}

fn first(values: Vec<Value>) -> String {
    values.into_iter().find_map(Value::text).unwrap_or_default()
}

fn whole<T: FromStr<Err = ParseIntError>>(text: &str) -> Result<(), String> {
    text.parse::<T>()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn ranged(text: &str, low: i64, high: i64) -> Result<(), String> {
    let value = text.parse::<i64>().map_err(|error| error.to_string())?;
    if (low..=high).contains(&value) {
        Ok(())
    } else {
        Err(format!("{value} is not in {low}..={high}"))
    }
}

impl Field for String {
    const KIND: Kind = Kind::Text;

    fn found(values: Vec<Value>) -> Self {
        first(values)
    }

    fn text(text: &str) -> Self {
        text.to_owned()
    }

    fn absent() -> Self {
        String::new()
    }
}

impl Field for PathBuf {
    const KIND: Kind = Kind::Path;

    fn found(values: Vec<Value>) -> Self {
        values.into_iter().find_map(Value::path).unwrap_or_default()
    }

    fn text(text: &str) -> Self {
        PathBuf::from(text)
    }

    fn absent() -> Self {
        PathBuf::new()
    }
}

impl Field for bool {
    const KIND: Kind = Kind::Flag;
    const ACTION: Action = Action::SetTrue;
    const REQUIRED: bool = false;
    const MAX: usize = 0;

    fn found(_: Vec<Value>) -> Self {
        true
    }

    fn text(text: &str) -> Self {
        text == "true"
    }

    fn absent() -> Self {
        false
    }
}

macro_rules! whole {
    ($($ty:ty),*) => {$(
        impl Field for $ty {
            const KIND: Kind = Kind::Checked(whole::<$ty>);

            fn found(values: Vec<Value>) -> Self {
                Self::text(&first(values))
            }

            fn text(text: &str) -> Self {
                text.parse().unwrap_or_default()
            }

            fn absent() -> Self {
                0
            }
        }
    )*};
}

macro_rules! ranged {
    ($($ty:ty),*) => {$(
        impl Field for $ty {
            const KIND: Kind = Kind::Checked(|text| {
                ranged(text, i64::from(<$ty>::MIN), i64::from(<$ty>::MAX))
            });

            fn found(values: Vec<Value>) -> Self {
                Self::text(&first(values))
            }

            fn text(text: &str) -> Self {
                text.parse().unwrap_or_default()
            }

            fn absent() -> Self {
                0
            }
        }
    )*};
}

whole!(usize, u64);
ranged!(u8, u32, i32);

impl<T: Field> Field for Option<T> {
    const KIND: Kind = T::KIND;
    const ACTION: Action = T::ACTION;
    const REQUIRED: bool = false;
    const MAX: usize = T::MAX;

    fn found(values: Vec<Value>) -> Self {
        Some(T::found(values))
    }

    fn text(text: &str) -> Self {
        Some(T::text(text))
    }

    fn absent() -> Self {
        None
    }
}

impl<T: Field> Field for Vec<T> {
    const KIND: Kind = T::KIND;
    const ACTION: Action = Action::Append;
    const REQUIRED: bool = false;
    const MAX: usize = T::MAX;

    fn found(values: Vec<Value>) -> Self {
        values
            .into_iter()
            .map(|value| T::found(vec![value]))
            .collect()
    }

    fn text(text: &str) -> Self {
        vec![T::text(text)]
    }

    fn absent() -> Self {
        Vec::new()
    }
}

#[must_use]
pub const fn arg<T: Field>(
    id: &'static str,
    index: usize,
    long: Option<&'static str>,
    value: &'static str,
    default: Option<&'static str>,
) -> Spec {
    Spec {
        long,
        index,
        value,
        action: T::ACTION,
        kind: T::KIND,
        min: if T::MAX == 0 { 0 } else { 1 },
        max: T::MAX,
        bits: if T::REQUIRED && default.is_none() {
            REQUIRED
        } else {
            0
        },
        default,
        ..flag(id, "")
    }
}

pub fn field<T: Field>(matches: &mut Matches, id: &str) -> T {
    matches.take(id).map_or_else(T::absent, T::found)
}

pub fn field_or<T: Field>(matches: &mut Matches, id: &str, default: &str) -> T {
    matches.take(id).map_or_else(|| T::text(default), T::found)
}

#[must_use]
pub const fn total(parts: &[&[&Command]]) -> usize {
    let mut sum = 0;
    let mut part = 0;
    while part < parts.len() {
        sum += parts[part].len();
        part += 1;
    }
    sum
}

#[must_use]
pub const fn join<const N: usize>(parts: &[&'static [&'static Command]]) -> [&'static Command; N] {
    const NONE: Command = Command::new("", "", &[]);
    let mut all = [&NONE; N];
    let mut at = 0;
    let mut part = 0;
    while part < parts.len() {
        let mut i = 0;
        while i < parts[part].len() {
            all[at] = parts[part][i];
            at += 1;
            i += 1;
        }
        part += 1;
    }
    all
}

#[must_use]
pub const fn width(value: i128) -> usize {
    let mut rest = value.unsigned_abs();
    let mut count = if value < 0 { 2 } else { 1 };
    while rest >= 10 {
        rest /= 10;
        count += 1;
    }
    count
}

#[must_use]
pub const fn decimal<const N: usize>(value: i128) -> [u8; N] {
    let mut digits = [b'-'; N];
    let mut rest = value.unsigned_abs();
    let sign = if value < 0 { 1 } else { 0 };
    let mut at = N;
    while at > sign {
        at -= 1;
        digits[at] = b'0' + (rest % 10) as u8;
        rest /= 10;
    }
    digits
}

#[must_use]
pub const fn ascii(bytes: &'static [u8]) -> &'static str {
    match std::str::from_utf8(bytes) {
        Ok(text) => text,
        Err(_) => "",
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::PathBuf;

    use super::{HELP, ascii, decimal, width};
    use crate::help::{self, Paint};
    use crate::{Command, REQUIRED, Stop, Subcommand, ValueEnum};

    #[derive(ValueEnum, Debug, PartialEq)]
    enum Encoding {
        Ascii,
        Utf16le,
        Both,
    }

    #[derive(ValueEnum, Debug, PartialEq)]
    enum Only {
        One,
    }

    #[derive(Subcommand, Debug, PartialEq)]
    enum Text {
        #[command(about = "Extract printable strings")]
        Extract {
            #[arg(help = "The file to read")]
            file: PathBuf,
            #[arg(short = 'n', long, default_value_t = 4, help = "Minimum length")]
            min_len: usize,
            #[arg(long, value_enum, default_value_t = Encoding::Ascii, help = "Encoding")]
            encoding: Encoding,
            #[arg(short, long, help = "Print the offsets")]
            offsets: bool,
        },
        #[command(about = "Rotate letters")]
        Rotate {
            #[arg(help = "The text")]
            input: String,
            #[arg(short, long, default_value = "13", help = "The shift")]
            shift: i32,
            #[arg(long, help = "The rounds")]
            rounds: Option<u8>,
            #[arg(long = "word", help = "A word to keep")]
            words: Vec<String>,
            #[arg(long, default_value = "both", help = "The alphabet")]
            alphabet: Encoding,
        },
        #[command(about = "Forge a token")]
        ForgeNone {
            #[arg(required_unless_present = "payload", help = "The token")]
            token: Option<String>,
            #[arg(short, long, help = "The payload")]
            payload: Option<String>,
        },
        #[command(about = "Print the alphabets")]
        List,
    }

    #[derive(Subcommand, Debug, PartialEq)]
    enum Number {
        #[command(about = "Add two numbers")]
        Add {
            #[arg(help = "The left number")]
            left: u64,
            #[arg(help = "The right number")]
            right: u32,
        },
        #[command(about = "Pick the only choice")]
        Pick {
            #[arg(long, value_enum, help = "The choice")]
            only: Only,
        },
    }

    #[derive(Subcommand, Debug, PartialEq)]
    enum Top {
        #[command(about = "Text tools")]
        Text {
            #[command(subcommand)]
            action: Text,
        },
        #[command(name = "num", about = "Number tools")]
        Number {
            #[command(subcommand)]
            action: Number,
        },
    }

    #[derive(Subcommand, Debug, PartialEq)]
    enum Flat {
        #[command(flatten)]
        Text(Text),
        #[command(flatten)]
        Number(Number),
    }

    static TOP: Command = Command::new("top", "", &[HELP])
        .subcommands(Top::COMMANDS)
        .bits(REQUIRED);

    static FLAT: Command = Command::new("flat", "", &[HELP])
        .subcommands(Flat::COMMANDS)
        .bits(REQUIRED);

    fn arguments(words: &[&str]) -> Vec<OsString> {
        words.iter().map(OsString::from).collect()
    }

    fn read<T: Subcommand>(cmd: &'static Command, words: &[&str]) -> T {
        let refused = |_| format!("{words:?} was refused");
        let mut matches = crate::parse(cmd, cmd.name, arguments(words))
            .map_err(refused)
            .unwrap_or_else(|message| panic!("{message}"));
        T::from_matches(&mut matches).expect("a subcommand of the enum")
    }

    fn refusal(cmd: &'static Command, words: &[&str]) -> String {
        match crate::parse(cmd, cmd.name, arguments(words)) {
            Err(Stop::Error(text)) => text,
            Err(_) => "help or version".to_owned(),
            Ok(_) => "accepted".to_owned(),
        }
    }

    fn names(commands: &[&Command]) -> Vec<&'static str> {
        commands.iter().map(|command| command.name).collect()
    }

    #[test]
    fn each_variant_is_a_subcommand_named_in_kebab_case() {
        assert_eq!(
            names(Text::COMMANDS),
            ["extract", "rotate", "forge-none", "list"]
        );
    }

    #[test]
    fn the_about_key_is_the_about_text_of_the_subcommand() {
        assert_eq!(Text::COMMANDS[0].about, "Extract printable strings");
    }

    #[test]
    fn the_name_key_replaces_the_kebab_case_name() {
        assert_eq!(names(Top::COMMANDS), ["text", "num"]);
    }

    #[test]
    fn a_field_without_a_long_or_short_name_is_a_positional() {
        assert_eq!(
            read::<Flat>(&FLAT, &["add", "7", "9"]),
            Flat::Number(Number::Add { left: 7, right: 9 })
        );
    }

    #[test]
    fn an_absent_option_takes_the_value_of_default_value_t() {
        assert_eq!(
            read::<Flat>(&FLAT, &["extract", "a.bin"]),
            Flat::Text(Text::Extract {
                file: PathBuf::from("a.bin"),
                min_len: 4,
                encoding: Encoding::Ascii,
                offsets: false,
            })
        );
    }

    #[test]
    fn an_absent_option_parses_the_text_of_default_value() {
        assert_eq!(
            read::<Flat>(&FLAT, &["rotate", "abc"]),
            Flat::Text(Text::Rotate {
                input: "abc".to_owned(),
                shift: 13,
                rounds: None,
                words: Vec::new(),
                alphabet: Encoding::Both,
            })
        );
    }

    #[test]
    fn a_bare_long_key_takes_the_field_name_in_kebab_case() {
        assert_eq!(
            read::<Flat>(&FLAT, &["extract", "a.bin", "--min-len", "6"]),
            Flat::Text(Text::Extract {
                file: PathBuf::from("a.bin"),
                min_len: 6,
                encoding: Encoding::Ascii,
                offsets: false,
            })
        );
    }

    #[test]
    fn a_short_key_with_a_letter_takes_that_letter() {
        assert_eq!(
            read::<Flat>(&FLAT, &["extract", "a.bin", "-n", "8"]),
            Flat::Text(Text::Extract {
                file: PathBuf::from("a.bin"),
                min_len: 8,
                encoding: Encoding::Ascii,
                offsets: false,
            })
        );
    }

    #[test]
    fn a_long_key_with_a_name_takes_that_name() {
        assert!(
            refusal(&FLAT, &["rotate", "abc", "--words", "a"])
                .starts_with("error: unexpected argument '--words' found\n")
        );
    }

    #[test]
    fn a_bare_short_key_takes_the_first_letter_of_the_field() {
        assert_eq!(
            read::<Flat>(&FLAT, &["extract", "a.bin", "-o"]),
            Flat::Text(Text::Extract {
                file: PathBuf::from("a.bin"),
                min_len: 4,
                encoding: Encoding::Ascii,
                offsets: true,
            })
        );
    }

    #[test]
    fn a_value_enum_reads_the_kebab_case_name_of_a_variant() {
        assert_eq!(
            read::<Flat>(&FLAT, &["extract", "a.bin", "--encoding", "utf16le"]),
            Flat::Text(Text::Extract {
                file: PathBuf::from("a.bin"),
                min_len: 4,
                encoding: Encoding::Utf16le,
                offsets: false,
            })
        );
    }

    #[test]
    fn a_value_enum_with_one_variant_reads_that_variant() {
        assert_eq!(
            read::<Flat>(&FLAT, &["pick", "--only", "one"]),
            Flat::Number(Number::Pick { only: Only::One })
        );
    }

    #[test]
    fn a_value_that_is_no_variant_is_refused_with_the_possible_values() {
        assert_eq!(
            refusal(&FLAT, &["extract", "a.bin", "--encoding", "asci"]),
            "error: invalid value 'asci' for '--encoding <ENCODING>'\n  \
             [possible values: ascii, utf16le, both]\n\n  \
             tip: a similar value exists: 'ascii'\n\n\
             For more information, try '--help'.\n"
        );
    }

    #[test]
    fn an_option_field_and_a_vec_field_hold_what_was_given() {
        assert_eq!(
            read::<Flat>(
                &FLAT,
                &[
                    "rotate",
                    "abc",
                    "--rounds",
                    "2",
                    "--word",
                    "a",
                    "--word",
                    "b",
                    "--shift=-1"
                ]
            ),
            Flat::Text(Text::Rotate {
                input: "abc".to_owned(),
                shift: -1,
                rounds: Some(2),
                words: vec!["a".to_owned(), "b".to_owned()],
                alphabet: Encoding::Both,
            })
        );
    }

    #[test]
    fn an_integer_outside_the_range_of_its_type_is_refused() {
        assert_eq!(
            refusal(&FLAT, &["rotate", "abc", "--rounds", "300"]),
            "error: invalid value '300' for '--rounds <ROUNDS>': 300 is not in 0..=255\n\n\
             For more information, try '--help'.\n"
        );
    }

    #[test]
    fn a_word_that_is_no_integer_is_refused_with_the_error_of_the_parse() {
        assert_eq!(
            refusal(&FLAT, &["add", "x", "1"]),
            "error: invalid value 'x' for '<LEFT>': invalid digit found in string\n\n\
             For more information, try '--help'.\n"
        );
    }

    #[test]
    fn a_field_without_a_default_is_required() {
        assert_eq!(
            refusal(&FLAT, &["add", "1"]),
            "error: the following required arguments were not provided:\n  <RIGHT>\n\n\
             Usage: flat add <LEFT> <RIGHT>\n\nFor more information, try '--help'.\n"
        );
    }

    #[test]
    fn a_repeated_option_of_a_derived_command_is_refused() {
        assert!(
            refusal(&FLAT, &["rotate", "abc", "-s", "1", "-s", "2"]).starts_with(
                "error: the argument '--shift <SHIFT>' cannot be used multiple times\n"
            )
        );
    }

    #[test]
    fn required_unless_present_lets_the_field_be_absent_with_the_other() {
        assert_eq!(
            read::<Flat>(&FLAT, &["forge-none", "--payload", "{}"]),
            Flat::Text(Text::ForgeNone {
                token: None,
                payload: Some("{}".to_owned()),
            })
        );
    }

    #[test]
    fn required_unless_present_misses_the_field_without_the_other() {
        assert_eq!(
            refusal(&FLAT, &["forge-none"]),
            "error: the following required arguments were not provided:\n  <TOKEN>\n\n\
             Usage: flat forge-none <TOKEN>\n\nFor more information, try '--help'.\n"
        );
    }

    #[test]
    fn a_variant_without_fields_is_a_subcommand_without_arguments() {
        assert_eq!(read::<Flat>(&FLAT, &["list"]), Flat::Text(Text::List));
    }

    #[test]
    fn a_subcommand_field_nests_the_commands_of_its_type() {
        assert_eq!(
            read::<Top>(&TOP, &["num", "add", "1", "2"]),
            Top::Number {
                action: Number::Add { left: 1, right: 2 }
            }
        );
    }

    #[test]
    fn a_nesting_subcommand_shows_its_help_when_no_subcommand_follows() {
        assert!(matches!(
            crate::parse(&TOP, "top", arguments(&["text"])),
            Err(Stop::Missing { cmd, name }) if cmd.name == "text" && name == "top text"
        ));
    }

    #[test]
    fn a_nesting_subcommand_offers_the_help_subcommand() {
        assert!(matches!(
            crate::parse(&TOP, "top", arguments(&["text", "help", "rotate"])),
            Err(Stop::Help { cmd, name, .. }) if cmd.name == "rotate" && name == "top text rotate"
        ));
    }

    #[test]
    fn a_flattened_enum_offers_the_commands_of_every_variant_in_order() {
        assert_eq!(
            names(Flat::COMMANDS),
            ["extract", "rotate", "forge-none", "list", "add", "pick"]
        );
    }

    #[test]
    fn the_help_of_a_derived_command_names_values_in_capitals_and_shows_the_defaults() {
        let text = help::render(
            Text::COMMANDS[0],
            "flat extract",
            false,
            100,
            Paint::new(false),
        );
        assert_eq!(
            text,
            "Extract printable strings\n\n\
             Usage: flat extract [OPTIONS] <FILE>\n\n\
             Arguments:\n  <FILE>  The file to read\n\n\
             Options:\n  \
             -n, --min-len <MIN_LEN>    Minimum length [default: 4]\n      \
             --encoding <ENCODING>  Encoding [default: ascii] \
             [possible values: ascii, utf16le, both]\n  \
             -o, --offsets              Print the offsets\n  \
             -h, --help                 Print help\n"
        );
    }

    #[test]
    fn width_counts_the_digits_and_the_sign() {
        assert_eq!(width(0), 1);
        assert_eq!(width(255), 3);
        assert_eq!(width(-12), 3);
    }

    #[test]
    fn decimal_writes_the_digits_after_the_sign() {
        assert_eq!(decimal::<1>(0), *b"0");
        assert_eq!(decimal::<3>(255), *b"255");
        assert_eq!(decimal::<3>(-12), *b"-12");
    }

    #[test]
    fn ascii_reads_bytes_as_text() {
        assert_eq!(ascii(b"42"), "42");
        assert_eq!(ascii(&[0xff]), "");
    }
}
