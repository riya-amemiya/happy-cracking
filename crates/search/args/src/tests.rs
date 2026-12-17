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
