use std::ffi::OsString;

use crate::help::{self, Paint};
use crate::{Action, Command, HIDE, HYPHEN, Matches, REQUIRED, Spec, Stop, flag, opt, positional};

static READ_SPECS: &[Spec] = &[
    positional("id", 1).bits(REQUIRED).help("The id"),
    opt("lines", "lines", "N").help("The number of lines"),
    flag("help", "help").act(Action::Help).help("Print help"),
];

static READ: Command = Command::new("read", "Print a tab", READ_SPECS);

static SERVER: Command = Command::new("server", "Run the server", &[]).bits(HIDE);

static LIST: Command = Command::new("list", "Print the tabs", &[]).heading("Remote commands");

static TOOL_SPECS: &[Spec] = &[flag("help", "help").act(Action::Help).help("Print help")];

static TOOL: Command = Command::new("tool", "", TOOL_SPECS).subcommands(&[&READ, &SERVER, &LIST]);

static STRICT: Command = Command::new("strict", "", TOOL_SPECS)
    .subcommands(&[&READ, &SERVER])
    .bits(REQUIRED);

fn arguments(words: &[&str]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
}

fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut escape = false;
    for ch in text.chars() {
        if ch == '\x1b' {
            escape = true;
        } else if escape {
            escape = ch != 'm';
        } else {
            out.push(ch);
        }
    }
    out
}

fn refusal(cmd: &'static Command, words: &[&str]) -> String {
    match crate::parse(cmd, cmd.name, arguments(words)) {
        Err(Stop::Error(text)) => plain(&text),
        Err(_) => "help or version".to_owned(),
        Ok(_) => "accepted".to_owned(),
    }
}

fn parsed(cmd: &'static Command, words: &[&str]) -> Matches {
    let refused = |_| format!("{words:?} was refused");
    crate::parse(cmd, cmd.name, arguments(words))
        .map_err(refused)
        .unwrap_or_else(|message| panic!("{message}"))
}

#[test]
fn a_missing_required_argument_is_refused_with_its_name() {
    assert_eq!(
        refusal(&READ, &["--lines", "3"]),
        "error: the following required arguments were not provided:\n  <id>\n\n\
         Usage: read --lines <N> <id>\n\nFor more information, try '--help'.\n"
    );
}

#[test]
fn a_required_argument_that_is_given_is_accepted() {
    let mut matches = parsed(&READ, &["7"]);
    assert_eq!(matches.texts("id"), ["7"]);
}

#[test]
fn a_subcommand_parses_the_rest_of_the_arguments() {
    let mut matches = parsed(&TOOL, &["read", "7", "--lines", "2"]);
    let (name, mut sub) = matches.subcommand().expect("a subcommand");
    assert_eq!(name, "read");
    assert_eq!(sub.name(), "tool read");
    assert_eq!(sub.texts("id"), ["7"]);
    assert_eq!(sub.parsed::<usize>("lines"), Some(2));
}

#[test]
fn a_missing_required_argument_of_a_subcommand_names_the_subcommand() {
    assert_eq!(
        refusal(&TOOL, &["read"]),
        "error: the following required arguments were not provided:\n  <id>\n\n\
         Usage: tool read <id>\n\nFor more information, try '--help'.\n"
    );
}

#[test]
fn an_optional_subcommand_may_be_left_out() {
    let mut matches = parsed(&TOOL, &[]);
    assert!(matches.subcommand().is_none());
}

#[test]
fn a_missing_required_subcommand_lists_the_visible_subcommands() {
    assert_eq!(
        refusal(&STRICT, &[]),
        "error: 'strict' requires a subcommand but one was not provided\n  \
         [subcommands: read]\n\nUsage: strict <COMMAND>\n\n\
         For more information, try '--help'.\n"
    );
}

#[test]
fn a_hidden_subcommand_still_parses() {
    let mut matches = parsed(&TOOL, &["server"]);
    assert_eq!(matches.subcommand().map(|(name, _)| name), Some("server"));
}

#[test]
fn the_help_lists_visible_subcommands_under_their_headings() {
    let text = help::render(&TOOL, "tool", true, 80, Paint::new(false));
    assert!(text.starts_with("Usage: tool [COMMAND]\n\nCommands:\n  read  Print a tab\n\n"));
    assert!(text.contains("\n\nRemote commands:\n  list  Print the tabs\n\n"));
    assert!(!text.contains("server"));
}

#[test]
fn the_help_shows_a_required_positional_in_angle_brackets() {
    let text = help::render(&READ, "tool read", true, 80, Paint::new(false));
    assert!(
        text.starts_with("Print a tab\n\nUsage: tool read [OPTIONS] <id>\n\nArguments:\n  <id>")
    );
}

static PASS: Command = Command::new("pass", "Hand the arguments over", &[]).bits(HYPHEN);

static RUN_SPECS: &[Spec] = &[
    positional("file", 1).bits(REQUIRED),
    positional("command", 2).append().bits(HYPHEN),
    flag("enter", "enter"),
    flag("help", "help").act(Action::Help),
];

static RUN: Command = Command::new("run", "", RUN_SPECS);

static OUTER: Command = Command::new("outer", "", TOOL_SPECS).subcommands(&[&PASS, &RUN]);

#[test]
fn a_hyphen_subcommand_keeps_its_arguments_unparsed() {
    let mut matches = parsed(&OUTER, &["pass", "--", "-x", "--help"]);
    let (_, mut sub) = matches.subcommand().expect("a subcommand");
    assert_eq!(sub.raw(), arguments(&["--", "-x", "--help"]));
}

#[test]
fn an_unknown_dash_word_fills_a_hyphen_positional() {
    let mut matches = parsed(&RUN, &["demo", "-la", "--enter", "--color"]);
    assert_eq!(matches.texts("command"), ["-la", "--enter", "--color"]);
    assert!(!matches.has("enter"));
}

#[test]
fn a_known_option_before_a_hyphen_positional_stays_an_option() {
    let mut matches = parsed(&RUN, &["demo", "--enter", "ls", "-l"]);
    assert!(matches.has("enter"));
    assert_eq!(matches.texts("command"), ["ls", "-l"]);
}

#[test]
fn an_unknown_option_before_a_plain_positional_is_refused() {
    assert!(refusal(&RUN, &["-x"]).starts_with("error: unexpected argument '-x' found"));
}

static ENCODE_SPECS: &[Spec] = &[
    positional("input", 1).bits(REQUIRED).help("Text to encode"),
    opt("count", "count", "COUNT").help("How many times"),
    flag("help", "help")
        .short('h')
        .act(Action::Help)
        .help("Print help"),
];

static ENCODE: Command = Command::new("encode", "Encode text", ENCODE_SPECS).unique();

static DECODE: Command = Command::new("decode", "Decode text", ENCODE_SPECS).unique();

static CODEC: Command = Command::new("codec", "Encode and decode", TOOL_SPECS)
    .subcommands(&[&ENCODE, &DECODE])
    .bits(REQUIRED)
    .help_command()
    .help_when_empty()
    .after_help("See the guide.");

fn stop(cmd: &'static Command, words: &[&str]) -> Stop {
    crate::parse(cmd, cmd.name, arguments(words))
        .err()
        .unwrap_or_else(|| panic!("{words:?} was accepted"))
}

#[test]
fn a_command_that_shows_its_help_when_empty_stops_without_arguments() {
    assert!(matches!(
        stop(&CODEC, &[]),
        Stop::Missing { cmd, name } if cmd.name == "codec" && name == "codec"
    ));
}

#[test]
fn a_lone_double_dash_counts_as_no_arguments() {
    assert!(matches!(stop(&CODEC, &["--"]), Stop::Missing { .. }));
}

#[test]
fn a_subcommand_keeps_a_command_that_shows_its_help_when_empty_from_stopping() {
    let mut matches = parsed(&CODEC, &["encode", "flag"]);
    let (name, mut sub) = matches.subcommand().expect("a subcommand");
    assert_eq!(name, "encode");
    assert_eq!(sub.texts("input"), ["flag"]);
}

#[test]
fn the_help_subcommand_asks_for_the_long_help_of_the_command_it_names() {
    assert!(matches!(
        stop(&CODEC, &["help", "encode"]),
        Stop::Help { cmd, name, long: true } if cmd.name == "encode" && name == "codec encode"
    ));
}

#[test]
fn the_help_subcommand_alone_asks_for_the_help_of_its_command() {
    assert!(matches!(
        stop(&CODEC, &["help"]),
        Stop::Help { cmd, name, long: true } if cmd.name == "codec" && name == "codec"
    ));
}

#[test]
fn the_help_subcommand_can_name_itself() {
    assert!(matches!(
        stop(&CODEC, &["help", "help"]),
        Stop::Help { cmd, name, .. } if cmd.name == "help" && name == "codec help"
    ));
}

#[test]
fn the_help_subcommand_refuses_a_word_that_names_no_subcommand() {
    assert_eq!(
        refusal(&CODEC, &["help", "nope"]),
        "error: unrecognized subcommand 'nope'\n\nUsage: codec <COMMAND>\n\n\
         For more information, try '--help'.\n"
    );
}

#[test]
fn a_command_without_the_help_subcommand_reads_help_as_a_subcommand_name() {
    assert!(refusal(&STRICT, &["help"]).starts_with("error: unrecognized subcommand 'help'"));
}

#[test]
fn the_help_lists_the_help_subcommand_after_the_subcommands() {
    let text = help::render(&CODEC, "codec", false, 80, Paint::new(false));
    assert!(text.contains(
        "\n\nCommands:\n  encode  Encode text\n  decode  Decode text\n  \
         help    Print this message or the help of the given subcommand(s)\n\n"
    ));
}

#[test]
fn the_help_ends_with_the_text_that_follows_the_options() {
    let text = help::render(&CODEC, "codec", false, 80, Paint::new(false));
    assert!(text.ends_with("\n\nOptions:\n      --help  Print help\n\nSee the guide.\n"));
}

static NOTED: Command = Command::new("noted", "", TOOL_SPECS)
    .after_help("Short note.")
    .after_long_help("Long note.");

#[test]
fn the_long_help_ends_with_its_own_text_when_it_has_one() {
    let short = help::render(&NOTED, "noted", false, 80, Paint::new(false));
    let long = help::render(&NOTED, "noted", true, 80, Paint::new(false));
    assert!(short.ends_with("\n\nShort note.\n"));
    assert!(long.ends_with("\n\nLong note.\n"));
}

static DETAILED_SPECS: &[Spec] = &[opt("level", "level", "N")
    .help("The level")
    .long_help("The level, from 1 to 9")];

static DETAILED: Command = Command::new("detailed", "", DETAILED_SPECS);

#[test]
fn a_command_has_long_help_when_an_argument_or_the_command_has_longer_text() {
    assert!(NOTED.has_long_help());
    assert!(DETAILED.has_long_help());
    assert!(!CODEC.has_long_help());
}

#[test]
fn a_misspelled_subcommand_lists_the_similar_names_in_ascending_likeness() {
    assert_eq!(
        refusal(&CODEC, &["encod"]),
        "error: unrecognized subcommand 'encod'\n\n  \
         tip: some similar subcommands exist: 'decode', 'encode'\n\n\
         Usage: codec <COMMAND>\n\nFor more information, try '--help'.\n"
    );
}

#[test]
fn a_misspelled_help_subcommand_is_suggested() {
    assert_eq!(
        refusal(&CODEC, &["hel"]),
        "error: unrecognized subcommand 'hel'\n\n  \
         tip: a similar subcommand exists: 'help'\n\n\
         Usage: codec <COMMAND>\n\nFor more information, try '--help'.\n"
    );
}

#[test]
fn a_subcommand_name_after_a_double_dash_gets_a_tip_to_remove_the_dashes() {
    assert_eq!(
        refusal(&CODEC, &["--", "encode", "flag"]),
        "error: unexpected argument 'encode' found\n\n  \
         tip: subcommand 'encode' exists; to use it, remove the '--' before it\n\n\
         Usage: codec <COMMAND>\n\nFor more information, try '--help'.\n"
    );
}

#[test]
fn another_word_after_a_double_dash_is_an_unrecognized_subcommand() {
    assert_eq!(
        refusal(&CODEC, &["--", "nope"]),
        "error: unrecognized subcommand 'nope'\n\n  \
         tip: a similar subcommand exists: 'encode'\n\n\
         Usage: codec <COMMAND>\n\nFor more information, try '--help'.\n"
    );
}

#[test]
fn a_surplus_plain_word_gets_no_tip_to_pass_it_as_a_value() {
    assert_eq!(
        refusal(&CODEC, &["encode", "a", "b"]),
        "error: unexpected argument 'b' found\n\nUsage: codec encode [OPTIONS] <input>\n\n\
         For more information, try '--help'.\n"
    );
}

#[test]
fn an_unknown_dash_word_gets_the_tip_to_pass_it_as_a_value() {
    assert_eq!(
        refusal(&CODEC, &["encode", "-x"]),
        "error: unexpected argument '-x' found\n\n  \
         tip: to pass '-x' as a value, use '-- -x'\n\n\
         Usage: codec encode [OPTIONS] <input>\n\nFor more information, try '--help'.\n"
    );
}

#[test]
fn a_surplus_word_is_reported_before_the_bad_value_of_an_earlier_argument() {
    static CHECKED_SPECS: &[Spec] = &[positional("number", 1)
        .bits(REQUIRED)
        .kind(crate::Kind::Checked(|_| Err("not a number".to_owned())))];
    static CHECKED: Command = Command::new("checked", "", CHECKED_SPECS);
    assert!(refusal(&CHECKED, &["a", "b"]).starts_with("error: unexpected argument 'b' found"));
}

#[test]
fn a_repeated_option_of_a_unique_command_is_refused() {
    assert_eq!(
        refusal(&CODEC, &["encode", "--count", "1", "--count", "2", "flag"]),
        "error: the argument '--count <COUNT>' cannot be used multiple times\n\n\
         Usage: codec encode [OPTIONS] <input>\n\nFor more information, try '--help'.\n"
    );
}

#[test]
fn a_repeated_option_of_another_command_keeps_its_last_value() {
    let mut matches = parsed(&READ, &["7", "--lines", "1", "--lines", "2"]);
    assert_eq!(matches.parsed::<usize>("lines"), Some(2));
}

static FORGE_SPECS: &[Spec] = &[
    positional("token", 1)
        .bits(REQUIRED)
        .unless(&["payload"])
        .help("The token"),
    opt("payload", "payload", "PAYLOAD").help("The payload"),
];

static FORGE: Command = Command::new("forge", "", FORGE_SPECS);

#[test]
fn an_argument_required_unless_another_is_present_is_missed_when_both_are_absent() {
    assert_eq!(
        refusal(&FORGE, &[]),
        "error: the following required arguments were not provided:\n  <token>\n\n\
         Usage: forge <token>\n\nFor more information, try '--help'.\n"
    );
}

#[test]
fn an_argument_required_unless_another_is_present_may_be_left_out_with_the_other() {
    let mut matches = parsed(&FORGE, &["--payload", "{}"]);
    assert!(!matches.has("token"));
    assert_eq!(matches.texts("payload"), ["{}"]);
}

#[test]
fn the_help_shows_an_argument_required_unless_another_is_present_as_optional() {
    let text = help::render(&FORGE, "forge", false, 80, Paint::new(false));
    assert!(text.starts_with("Usage: forge [OPTIONS] [token]\n"));
}

static ROTOR_SPECS: &[Spec] = &[
    opt("rotors", "rotors", "ROTORS")
        .default("I II III")
        .help("The rotors"),
    opt("plugboard", "plugboard", "PAIRS")
        .default("")
        .help("The pairs"),
    opt("shift", "shift", "SHIFT")
        .default("3")
        .help("The shift"),
];

static ROTOR: Command = Command::new("rotor", "", ROTOR_SPECS);

#[test]
fn the_help_quotes_a_default_that_is_empty_or_holds_a_space() {
    let text = help::render(&ROTOR, "rotor", false, 80, Paint::new(false));
    assert!(text.contains("The rotors [default: \"I II III\"]\n"));
    assert!(text.contains("The pairs [default: \"\"]\n"));
    assert!(text.contains("The shift [default: 3]\n"));
}
