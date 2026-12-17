pub const HIDE: u8 = 1;
pub const HIDE_SHORT: u8 = 2;
pub const REQUIRE_EQUALS: u8 = 4;
pub const HYPHEN: u8 = 8;
pub const HIDE_PV: u8 = 16;
pub const HIDE_DEFAULT: u8 = 32;
pub const EXCLUSIVE: u8 = 64;
pub const REQUIRED: u8 = 128;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Set,
    Append,
    SetTrue,
    Count,
    Help,
    Version,
}

#[derive(Clone, Copy)]
pub enum Kind {
    Flag,
    Text,
    Path,
    Checked(fn(&str) -> Result<(), String>),
    Choice(&'static [Choice]),
}

pub struct Choice {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub help: Option<&'static str>,
}

pub struct Spec {
    pub id: &'static str,
    pub short: Option<char>,
    pub long: Option<&'static str>,
    pub aliases: &'static [&'static str],
    pub index: usize,
    pub value: &'static str,
    pub action: Action,
    pub kind: Kind,
    pub min: usize,
    pub max: usize,
    pub bits: u8,
    pub conflicts: &'static [&'static str],
    pub overrides: &'static [&'static str],
    pub requires: &'static [&'static str],
    pub unless: &'static [&'static str],
    pub default: Option<&'static str>,
    pub missing: Option<&'static str>,
    pub terminator: Option<&'static str>,
    pub help: Option<&'static str>,
    pub long_help: Option<&'static str>,
}

pub struct Group {
    pub members: &'static [&'static str],
    pub conflicts: &'static [&'static str],
}

pub struct Command {
    pub name: &'static str,
    pub about: &'static str,
    pub after_help: Option<&'static str>,
    pub after_long_help: Option<&'static str>,
    pub word: Option<&'static str>,
    pub specs: &'static [Spec],
    pub groups: &'static [Group],
    pub subcommands: &'static [&'static Command],
    pub bits: u8,
    pub heading: Option<&'static str>,
    pub help_command: bool,
    pub help_when_empty: bool,
    pub unique: bool,
}

#[must_use]
pub const fn flag(id: &'static str, long: &'static str) -> Spec {
    Spec {
        id,
        short: None,
        long: Some(long),
        aliases: &[],
        index: 0,
        value: "",
        action: Action::SetTrue,
        kind: Kind::Flag,
        min: 0,
        max: 0,
        bits: 0,
        conflicts: &[],
        overrides: &[],
        requires: &[],
        unless: &[],
        default: None,
        missing: None,
        terminator: None,
        help: None,
        long_help: None,
    }
}

#[must_use]
pub const fn opt(id: &'static str, long: &'static str, value: &'static str) -> Spec {
    Spec {
        value,
        action: Action::Set,
        kind: Kind::Text,
        min: 1,
        max: 1,
        ..flag(id, long)
    }
}

#[must_use]
pub const fn positional(id: &'static str, index: usize) -> Spec {
    Spec {
        long: None,
        index,
        value: id,
        ..opt(id, id, id)
    }
}

#[must_use]
pub const fn choice(name: &'static str, aliases: &'static [&'static str]) -> Choice {
    Choice {
        name,
        aliases,
        help: None,
    }
}

#[must_use]
pub const fn described(name: &'static str, help: &'static str) -> Choice {
    Choice {
        name,
        aliases: &[],
        help: Some(help),
    }
}

impl Spec {
    #[must_use]
    pub const fn short(self, short: char) -> Spec {
        Spec {
            short: Some(short),
            ..self
        }
    }

    #[must_use]
    pub const fn short_only(self, short: char) -> Spec {
        Spec {
            short: Some(short),
            long: None,
            ..self
        }
    }

    #[must_use]
    pub const fn alias(self, aliases: &'static [&'static str]) -> Spec {
        Spec { aliases, ..self }
    }

    #[must_use]
    pub const fn bits(self, bits: u8) -> Spec {
        Spec { bits, ..self }
    }

    #[must_use]
    pub const fn conflicts(self, conflicts: &'static [&'static str]) -> Spec {
        Spec { conflicts, ..self }
    }

    #[must_use]
    pub const fn overrides(self, overrides: &'static [&'static str]) -> Spec {
        Spec { overrides, ..self }
    }

    #[must_use]
    pub const fn requires(self, requires: &'static [&'static str]) -> Spec {
        Spec { requires, ..self }
    }

    #[must_use]
    pub const fn unless(self, unless: &'static [&'static str]) -> Spec {
        Spec {
            unless,
            bits: self.bits & !REQUIRED,
            ..self
        }
    }

    #[must_use]
    pub const fn append(self) -> Spec {
        Spec {
            action: Action::Append,
            ..self
        }
    }

    #[must_use]
    pub const fn count(self) -> Spec {
        Spec {
            action: Action::Count,
            ..self
        }
    }

    #[must_use]
    pub const fn act(self, action: Action) -> Spec {
        Spec { action, ..self }
    }

    #[must_use]
    pub const fn kind(self, kind: Kind) -> Spec {
        Spec { kind, ..self }
    }

    #[must_use]
    pub const fn values(self, min: usize, max: usize) -> Spec {
        Spec { min, max, ..self }
    }

    #[must_use]
    pub const fn default(self, value: &'static str) -> Spec {
        Spec {
            default: Some(value),
            ..self
        }
    }

    #[must_use]
    pub const fn missing(self, value: &'static str) -> Spec {
        Spec {
            missing: Some(value),
            ..self
        }
    }

    #[must_use]
    pub const fn terminator(self, value: &'static str) -> Spec {
        Spec {
            terminator: Some(value),
            ..self
        }
    }

    #[must_use]
    pub const fn help(self, text: &'static str) -> Spec {
        Spec {
            help: Some(text),
            ..self
        }
    }

    #[must_use]
    pub const fn long_help(self, text: &'static str) -> Spec {
        Spec {
            long_help: Some(text),
            ..self
        }
    }

    #[must_use]
    pub fn takes_value(&self) -> bool {
        self.max > 0
    }

    #[must_use]
    pub fn is_positional(&self) -> bool {
        self.index > 0
    }

    #[must_use]
    pub fn has(&self, bit: u8) -> bool {
        self.bits & bit != 0
    }

    #[must_use]
    pub fn choices(&self) -> &'static [Choice] {
        match self.kind {
            Kind::Choice(choices) if self.takes_value() => choices,
            _ => &[],
        }
    }
}

impl Command {
    #[must_use]
    pub const fn new(name: &'static str, about: &'static str, specs: &'static [Spec]) -> Command {
        Command {
            name,
            about,
            after_help: None,
            after_long_help: None,
            word: None,
            specs,
            groups: &[],
            subcommands: &[],
            bits: 0,
            heading: None,
            help_command: false,
            help_when_empty: false,
            unique: false,
        }
    }

    #[must_use]
    pub const fn after_help(self, text: &'static str) -> Command {
        Command {
            after_help: Some(text),
            ..self
        }
    }

    #[must_use]
    pub const fn after_long_help(self, text: &'static str) -> Command {
        Command {
            after_long_help: Some(text),
            ..self
        }
    }

    #[must_use]
    pub const fn word(self, word: &'static str) -> Command {
        Command {
            word: Some(word),
            ..self
        }
    }

    #[must_use]
    pub const fn groups(self, groups: &'static [Group]) -> Command {
        Command { groups, ..self }
    }

    #[must_use]
    pub const fn subcommands(self, subcommands: &'static [&'static Command]) -> Command {
        Command {
            subcommands,
            ..self
        }
    }

    #[must_use]
    pub const fn bits(self, bits: u8) -> Command {
        Command { bits, ..self }
    }

    #[must_use]
    pub const fn heading(self, heading: &'static str) -> Command {
        Command {
            heading: Some(heading),
            ..self
        }
    }

    #[must_use]
    pub const fn help_command(self) -> Command {
        Command {
            help_command: true,
            ..self
        }
    }

    #[must_use]
    pub const fn help_when_empty(self) -> Command {
        Command {
            help_when_empty: true,
            ..self
        }
    }

    #[must_use]
    pub const fn unique(self) -> Command {
        Command {
            unique: true,
            ..self
        }
    }

    #[must_use]
    pub fn has(&self, bit: u8) -> bool {
        self.bits & bit != 0
    }

    #[must_use]
    pub fn has_long_help(&self) -> bool {
        self.after_long_help.is_some()
            || self.specs.iter().any(|spec| {
                !spec.has(HIDE)
                    && (spec.long_help.is_some()
                        || spec.has(HIDE_SHORT)
                        || (!spec.has(HIDE_PV)
                            && spec.choices().iter().any(|choice| choice.help.is_some())))
            })
    }

    #[must_use]
    pub fn find(&self, id: &str) -> usize {
        self.specs
            .iter()
            .position(|spec| spec.id == id)
            .unwrap_or(usize::MAX)
    }

    #[must_use]
    pub fn last_index(&self) -> usize {
        self.specs.iter().map(|spec| spec.index).max().unwrap_or(0)
    }

    #[must_use]
    pub fn rename(&self, text: &str, name: &str) -> String {
        match self.word {
            Some(word) => rename(text, word, name),
            None => text.to_owned(),
        }
    }
}

#[must_use]
pub fn rename(text: &str, word: &str, name: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    let mut i = 0;
    while let Some(pos) = text[i..].find(word) {
        let at = i + pos;
        let before = at.checked_sub(1).map(|j| bytes[j]);
        let after = bytes.get(at + word.len()).copied();
        let lone_before =
            before.is_none_or(|b| !(b.is_ascii_alphanumeric() || b"._|/-".contains(&b)));
        let lone_after = after.is_none_or(|b| !(b.is_ascii_alphanumeric() || b"_/)-".contains(&b)));
        if lone_before && lone_after {
            out.push_str(&text[last..at]);
            out.push_str(name);
            last = at + word.len();
        }
        i = at + word.len();
    }
    out.push_str(&text[last..]);
    out
}
