use std::ffi::OsString;
use std::fmt::Write as _;
use std::io;
use std::path::PathBuf;

use crate::help::{self, Paint};
use crate::spec::{
    Action, Command, EXCLUSIVE, HIDE, HYPHEN, Kind, REQUIRE_EQUALS, REQUIRED, Spec, positional,
};

pub enum Stop {
    Help {
        cmd: &'static Command,
        name: String,
        long: bool,
    },
    Missing {
        cmd: &'static Command,
        name: String,
    },
    Version,
    Error(String),
}

pub(crate) static HELP: Command = Command::new(
    "help",
    "Print this message or the help of the given subcommand(s)",
    &[positional("COMMAND", 1)
        .append()
        .help("Print help for the subcommand(s)")],
);

#[derive(Debug)]
pub enum Value {
    Flag,
    Count(u8),
    Text(String),
    Path(PathBuf),
    Choice(usize),
}

impl Value {
    #[must_use]
    pub fn text(self) -> Option<String> {
        if let Value::Text(text) = self {
            Some(text)
        } else {
            None
        }
    }

    #[must_use]
    pub fn path(self) -> Option<PathBuf> {
        if let Value::Path(path) = self {
            Some(path)
        } else {
            None
        }
    }

    #[must_use]
    pub fn choice(self) -> Option<usize> {
        if let Value::Choice(index) = self {
            Some(index)
        } else {
            None
        }
    }

    #[must_use]
    pub fn count(&self) -> Option<u8> {
        if let Value::Count(count) = self {
            Some(*count)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Key {
    Arg(usize),
    Group(usize),
}

struct Entry {
    key: Key,
    groups: Vec<Vec<Value>>,
}

enum Step {
    Done,
    Opt(usize),
    NotConsumed,
}

#[derive(Clone, Copy)]
enum State {
    Done,
    Opt(usize),
    Pos(usize),
}

struct Parser<'a> {
    cmd: &'static Command,
    name: &'a str,
    entries: Vec<Entry>,
    pending: Option<(usize, Vec<OsString>)>,
    subcommand: Option<(&'static Command, Vec<OsString>)>,
}

pub struct Matches {
    cmd: &'static Command,
    name: String,
    entries: Vec<Entry>,
    subcommand: Option<Box<Matches>>,
    raw: Vec<OsString>,
}

pub fn parse(cmd: &'static Command, name: &str, args: Vec<OsString>) -> Result<Matches, Stop> {
    if cmd.has(HYPHEN) {
        return Ok(Matches {
            cmd,
            name: name.to_owned(),
            entries: Vec::new(),
            subcommand: None,
            raw: args,
        });
    }
    let mut parser = Parser {
        cmd,
        name,
        entries: Vec::new(),
        pending: None,
        subcommand: None,
    };
    parser.walk(args)?;
    parser.resolve()?;
    if cmd.help_when_empty && parser.subcommand.is_none() && parser.entries.is_empty() {
        return Err(Stop::Missing {
            cmd,
            name: name.to_owned(),
        });
    }
    parser.validate()?;
    let subcommand = match parser.subcommand.take() {
        Some((sub, rest)) => Some(Box::new(parse(sub, &format!("{name} {}", sub.name), rest)?)),
        None => None,
    };
    Ok(Matches {
        cmd,
        name: name.to_owned(),
        entries: parser.entries,
        subcommand,
        raw: Vec::new(),
    })
}

#[cfg(unix)]
fn os(bytes: &[u8]) -> OsString {
    use std::os::unix::ffi::OsStrExt;
    std::ffi::OsStr::from_bytes(bytes).to_owned()
}

#[cfg(not(unix))]
fn os(bytes: &[u8]) -> OsString {
    OsString::from(String::from_utf8_lossy(bytes).into_owned())
}

fn long_index(cmd: &Command, name: &str) -> Option<usize> {
    cmd.specs
        .iter()
        .position(|spec| spec.long == Some(name) || spec.aliases.contains(&name))
}

fn paint() -> Paint {
    Paint::new(help::use_color(&io::stderr()))
}

fn start_error(paint: Paint) -> String {
    format!("{}error:{} ", paint.error, paint.reset)
}

fn finish_error(paint: Paint, mut text: String, usage: Option<&str>) -> Stop {
    if let Some(usage) = usage {
        text.push_str("\n\n");
        text.push_str(usage);
    }
    let _ = write!(
        text,
        "\n\nFor more information, try '{}--help{}'.\n",
        paint.literal, paint.reset
    );
    Stop::Error(text)
}

fn jaro(a: &str, b: &str) -> f64 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let range = (a.len().max(b.len()) / 2).saturating_sub(1);
    let mut a_flags = vec![false; a.len()];
    let mut b_flags = vec![false; b.len()];
    let mut matches = 0_usize;
    for (i, ch) in a.iter().enumerate() {
        let low = i.saturating_sub(range);
        let high = b.len().min(i + range + 1);
        if let Some(j) = (low..high).find(|&j| b[j] == *ch && !b_flags[j]) {
            a_flags[i] = true;
            b_flags[j] = true;
            matches += 1;
        }
    }
    if matches == 0 {
        return 0.0;
    }
    let matched_b = b.iter().zip(&b_flags).filter(|(_, flag)| **flag);
    let transpositions = a
        .iter()
        .zip(&a_flags)
        .filter(|(_, flag)| **flag)
        .zip(matched_b)
        .filter(|((x, _), (y, _))| x != y)
        .count()
        / 2;
    let m = matches as f64;
    (m / a.len() as f64 + m / b.len() as f64 + (matches - transpositions) as f64 / m) / 3.0
}

fn did_you_mean<'c>(value: &str, candidates: impl Iterator<Item = &'c str>) -> Option<&'c str> {
    let mut best: Option<(f64, &str)> = None;
    for candidate in candidates {
        let score = jaro(value, candidate);
        if score > 0.7 && best.is_none_or(|(top, _)| score >= top) {
            best = Some((score, candidate));
        }
    }
    best.map(|(_, candidate)| candidate)
}

fn similar<'c>(value: &str, candidates: impl Iterator<Item = &'c str>) -> Vec<&'c str> {
    let mut scored: Vec<(f64, &str)> = candidates
        .map(|candidate| (jaro(value, candidate), candidate))
        .filter(|(score, _)| *score > 0.7)
        .collect();
    scored.sort_by(|a, b| a.0.total_cmp(&b.0));
    scored.into_iter().map(|(_, candidate)| candidate).collect()
}

fn unrecognized(cmd: &Command, name: &str, word: &str, similar: &[&str]) -> Stop {
    let paint = paint();
    let mut text = start_error(paint);
    let _ = write!(
        text,
        "unrecognized subcommand '{}{word}{}'",
        paint.invalid, paint.reset
    );
    match similar {
        [] => {}
        [one] => {
            let _ = write!(
                text,
                "\n\n  {}tip:{} a similar subcommand exists: '{}{one}{}'",
                paint.valid, paint.reset, paint.valid, paint.reset
            );
        }
        many => {
            let listed: Vec<String> = many
                .iter()
                .map(|other| format!("'{}{other}{}'", paint.valid, paint.reset))
                .collect();
            let _ = write!(
                text,
                "\n\n  {}tip:{} some similar subcommands exist: {}",
                paint.valid,
                paint.reset,
                listed.join(", ")
            );
        }
    }
    let usage = format!(
        "{}Usage:{} {}",
        paint.header,
        paint.reset,
        usage_line(cmd, name, &[], &[], paint)
    );
    if cmd.specs.iter().any(|spec| spec.action == Action::Help) {
        finish_error(paint, text, Some(&usage))
    } else {
        let _ = write!(text, "\n\n{usage}\n");
        Stop::Error(text)
    }
}

fn invalid_value(cmd: &Command, bad: &str, i: usize) -> Stop {
    let paint = paint();
    let display = help::display(&cmd.specs[i]);
    let mut text = start_error(paint);
    if bad.is_empty() {
        let _ = write!(
            text,
            "a value is required for '{}{display}{}' but none was supplied",
            paint.invalid, paint.reset
        );
    } else {
        let _ = write!(
            text,
            "invalid value '{}{bad}{}' for '{}{display}{}'",
            paint.invalid, paint.reset, paint.literal, paint.reset
        );
    }
    let names: Vec<&str> = cmd.specs[i]
        .choices()
        .iter()
        .map(|choice| choice.name)
        .collect();
    if !names.is_empty() {
        let listed: Vec<String> = names
            .iter()
            .map(|name| format!("{}{name}{}", paint.valid, paint.reset))
            .collect();
        let _ = write!(text, "\n  [possible values: {}]", listed.join(", "));
    }
    if let Some(similar) = did_you_mean(bad, names.into_iter()) {
        let _ = write!(
            text,
            "\n\n  {}tip:{} a similar value exists: '{}{similar}{}'",
            paint.valid, paint.reset, paint.valid, paint.reset
        );
    }
    finish_error(paint, text, None)
}

fn keys(cmd: &Command, ids: &[&str]) -> Vec<Key> {
    ids.iter().map(|id| Key::Arg(cmd.find(id))).collect()
}

fn groups_of(cmd: &Command, i: usize) -> impl Iterator<Item = usize> + '_ {
    let id = cmd.specs[i].id;
    cmd.groups
        .iter()
        .enumerate()
        .filter(move |(_, group)| group.members.contains(&id))
        .map(|(g, _)| g)
}

fn direct(cmd: &Command, key: Key) -> Vec<Key> {
    match key {
        Key::Group(g) => keys(cmd, cmd.groups[g].conflicts),
        Key::Arg(i) => {
            let spec = &cmd.specs[i];
            let mut list = keys(cmd, spec.conflicts);
            for g in groups_of(cmd, i) {
                let group = &cmd.groups[g];
                list.extend(keys(cmd, group.conflicts));
                list.extend(
                    group
                        .members
                        .iter()
                        .filter(|id| **id != spec.id)
                        .map(|id| Key::Arg(cmd.find(id))),
                );
            }
            list.extend(keys(cmd, spec.overrides));
            list
        }
    }
}

fn gather(cmd: &Command, potential: &[(Key, Vec<Key>)], key: Key) -> Vec<Key> {
    let own = potential
        .iter()
        .find(|(other, _)| *other == key)
        .map_or_else(|| direct(cmd, key), |(_, list)| list.clone());
    let mut found = Vec::new();
    for (other, list) in potential {
        if *other == key {
            continue;
        }
        if own.contains(other) {
            found.push(*other);
        }
        if list.contains(&key) {
            found.push(*other);
        }
    }
    found
}

fn unroll(cmd: &Command, i: usize) -> Vec<usize> {
    let mut seen = Vec::new();
    let mut stack = vec![i];
    let mut out = Vec::new();
    while let Some(arg) = stack.pop() {
        if seen.contains(&arg) {
            continue;
        }
        seen.push(arg);
        for id in cmd.specs[arg].requires {
            let required = cmd.find(id);
            if !cmd.specs[required].requires.is_empty() {
                stack.push(required);
            }
            out.push(required);
        }
    }
    out
}

fn members(cmd: &Command, g: usize) -> Vec<usize> {
    cmd.groups[g]
        .members
        .iter()
        .map(|id| cmd.find(id))
        .collect()
}

fn needs_options(cmd: &Command) -> bool {
    cmd.specs.iter().any(|spec| {
        !spec.is_positional()
            && !spec.has(HIDE)
            && !spec.has(REQUIRED)
            && !matches!(spec.action, Action::Help | Action::Version)
    })
}

pub(crate) fn usage_line(
    cmd: &Command,
    name: &str,
    used: &[Key],
    required: &[usize],
    paint: Paint,
) -> String {
    let mut all = Vec::new();
    let marked = (0..cmd.specs.len()).filter(|&i| cmd.specs[i].has(REQUIRED));
    for r in required.iter().copied().chain(marked) {
        all.extend(unroll(cmd, r).into_iter().map(Key::Arg));
        all.push(Key::Arg(r));
    }
    all.extend_from_slice(used);
    let shown_groups: Vec<usize> = (0..cmd.groups.len())
        .filter(|&g| all.contains(&Key::Group(g)))
        .collect();
    let skipped: Vec<usize> = shown_groups.iter().flat_map(|&g| members(cmd, g)).collect();
    let mut opts: Vec<String> = Vec::new();
    let mut slots: Vec<Option<String>> = vec![None; cmd.last_index() + 1];
    for key in &all {
        let Key::Arg(i) = *key else {
            continue;
        };
        if skipped.contains(&i) {
            continue;
        }
        let text = help::stylized(&cmd.specs[i], true, paint);
        if cmd.specs[i].is_positional() {
            slots[cmd.specs[i].index] = Some(text);
        } else if !opts.contains(&text) {
            opts.push(text);
        }
    }
    for (i, spec) in cmd.specs.iter().enumerate() {
        if spec.is_positional()
            && !spec.has(HIDE)
            && !skipped.contains(&i)
            && slots[spec.index].is_none()
        {
            slots[spec.index] = Some(help::stylized(spec, false, paint));
        }
    }
    let mut out = format!("{}{name}{} ", paint.literal, paint.reset);
    if used.is_empty() && needs_options(cmd) {
        out.push_str("[OPTIONS] ");
    }
    for text in opts {
        out.push_str(&text);
        out.push(' ');
    }
    for &g in &shown_groups {
        let names: Vec<String> = members(cmd, g)
            .into_iter()
            .map(|i| help::display(&cmd.specs[i]))
            .collect();
        let _ = write!(out, "<{}> ", names.join("|"));
    }
    for text in slots.into_iter().flatten() {
        out.push_str(&text);
        out.push(' ');
    }
    if !cmd.subcommands.is_empty() {
        out.push_str(if cmd.has(REQUIRED) {
            "<COMMAND> "
        } else {
            "[COMMAND] "
        });
    }
    out.truncate(out.trim_end().len());
    out
}

impl Parser<'_> {
    fn walk(&mut self, args: Vec<OsString>) -> Result<(), Stop> {
        let specs = self.cmd.specs;
        let mut state = State::Done;
        let mut position = 1;
        let mut trailing = false;
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            if !trailing {
                let bytes = arg.as_encoded_bytes();
                let hyphen = match state {
                    State::Opt(i) | State::Pos(i) => specs[i].has(HYPHEN),
                    State::Done => self.loose(position, bytes),
                };
                if !hyphen {
                    let step = if bytes == b"--" {
                        trailing = true;
                        continue;
                    } else if let Some(rest) = bytes.strip_prefix(b"--") {
                        Some(self.long(rest)?)
                    } else if bytes.len() > 1 && bytes[0] == b'-' {
                        Some(self.short(&bytes[1..])?)
                    } else {
                        None
                    };
                    if let Some(step) = step {
                        state = match step {
                            Step::Opt(i) => State::Opt(i),
                            Step::Done | Step::NotConsumed => State::Done,
                        };
                        continue;
                    }
                }
                if let State::Opt(i) = state {
                    state = self.value(i, arg);
                    continue;
                }
                if position == 1 && !self.cmd.subcommands.is_empty() {
                    self.resolve()?;
                    if self.cmd.help_command && arg == "help" {
                        return Err(self.help_of(args));
                    }
                    let sub = self.subcommand_named(&arg)?;
                    self.subcommand = Some((sub, args.collect()));
                    return Ok(());
                }
            }
            let Some(i) = specs.iter().position(|spec| spec.index == position) else {
                let _ = self.resolve();
                return Err(self.surplus(&arg, trailing));
            };
            self.resolve()?;
            self.pending = Some((i, vec![arg]));
            if specs[i].action == Action::Append {
                state = State::Pos(i);
            } else {
                position += 1;
                state = State::Done;
            }
        }
        Ok(())
    }

    fn loose(&self, position: usize, bytes: &[u8]) -> bool {
        let specs = self.cmd.specs;
        if !specs
            .iter()
            .any(|spec| spec.index == position && spec.has(HYPHEN))
        {
            return false;
        }
        if let Some(rest) = bytes.strip_prefix(b"--") {
            let name = rest.split(|&b| b == b'=').next().unwrap_or_default();
            !rest.is_empty()
                && str::from_utf8(name)
                    .ok()
                    .and_then(|name| long_index(self.cmd, name))
                    .is_none()
        } else {
            bytes.len() > 1
                && bytes[0] == b'-'
                && String::from_utf8_lossy(&bytes[1..])
                    .chars()
                    .any(|c| !specs.iter().any(|spec| spec.short == Some(c)))
        }
    }

    fn similar_subcommands(&self, word: &str) -> Vec<&'static str> {
        let names = self
            .cmd
            .subcommands
            .iter()
            .filter(|sub| !sub.has(HIDE))
            .map(|sub| sub.name)
            .chain(self.cmd.help_command.then_some(HELP.name));
        similar(word, names)
    }

    fn subcommand_named(&self, arg: &OsString) -> Result<&'static Command, Stop> {
        let word = arg.to_string_lossy();
        if let Some(sub) = self.cmd.subcommands.iter().find(|sub| sub.name == word) {
            return Ok(sub);
        }
        Err(unrecognized(
            self.cmd,
            self.name,
            &word,
            &self.similar_subcommands(&word),
        ))
    }

    fn surplus(&self, arg: &OsString, trailing: bool) -> Stop {
        let word = arg.to_string_lossy();
        if !trailing || self.cmd.subcommands.is_empty() {
            return self.unknown(&word, None, &[], false);
        }
        let named = self.cmd.subcommands.iter().any(|sub| sub.name == word)
            || (self.cmd.help_command && word == HELP.name);
        if named {
            let paint = paint();
            let mut text = start_error(paint);
            let _ = write!(
                text,
                "unexpected argument '{}{word}{}' found\n\n  {}tip:{} subcommand '{}{word}{}' exists; to use it, remove the '{}--{}' before it",
                paint.invalid,
                paint.reset,
                paint.valid,
                paint.reset,
                paint.valid,
                paint.reset,
                paint.invalid,
                paint.reset
            );
            return finish_error(paint, text, Some(&self.usage(&[], &[], paint)));
        }
        let similar = self.similar_subcommands(&word);
        if similar.is_empty() && self.cmd.specs.iter().any(Spec::is_positional) {
            self.unknown(&word, None, &[], false)
        } else {
            unrecognized(self.cmd, self.name, &word, &similar)
        }
    }

    fn help_of(&self, words: impl Iterator<Item = OsString>) -> Stop {
        let mut cmd = self.cmd;
        let mut name = self.name.to_owned();
        for word in words {
            let word = word.to_string_lossy();
            let next = if cmd.help_command && word == HELP.name {
                Some(&HELP)
            } else {
                cmd.subcommands.iter().copied().find(|sub| sub.name == word)
            };
            let Some(next) = next else {
                return unrecognized(cmd, &name, &word, &[]);
            };
            name = format!("{name} {}", next.name);
            cmd = next;
        }
        Stop::Help {
            cmd,
            name,
            long: true,
        }
    }

    fn value(&mut self, i: usize, arg: OsString) -> State {
        let spec = &self.cmd.specs[i];
        if spec
            .terminator
            .is_some_and(|end| arg.as_encoded_bytes() == end.as_bytes())
        {
            return State::Done;
        }
        let pending = self.pending.get_or_insert_with(|| (i, Vec::new()));
        pending.1.push(arg);
        if pending.1.len() < spec.max {
            State::Opt(i)
        } else {
            State::Done
        }
    }

    fn long(&mut self, rest: &[u8]) -> Result<Step, Stop> {
        let (name, attached) = match rest.iter().position(|&b| b == b'=') {
            Some(at) => (&rest[..at], Some(&rest[at + 1..])),
            None => (rest, None),
        };
        let Some(i) = std::str::from_utf8(name)
            .ok()
            .and_then(|name| long_index(self.cmd, name))
        else {
            let _ = self.resolve();
            return Err(self.unknown_long(&String::from_utf8_lossy(name)));
        };
        if self.cmd.specs[i].takes_value() {
            self.opt_value(i, attached, attached.is_some(), true)
        } else if let Some(value) = attached {
            let specs = self.cmd.specs;
            let mut used: Vec<Key> = self
                .entries
                .iter()
                .map(|entry| entry.key)
                .filter(|key| match key {
                    Key::Arg(j) => !specs[*j].has(HIDE),
                    Key::Group(_) => true,
                })
                .collect();
            used.push(Key::Arg(i));
            let _ = self.resolve();
            let paint = paint();
            let mut text = start_error(paint);
            let _ = write!(
                text,
                "unexpected value '{}{}{}' for '{}{}{}' found; no more were expected",
                paint.invalid,
                String::from_utf8_lossy(value),
                paint.reset,
                paint.literal,
                help::display(&specs[i]),
                paint.reset
            );
            Err(finish_error(
                paint,
                text,
                Some(&self.usage(&used, &[], paint)),
            ))
        } else {
            self.react(i, Vec::new(), true)
        }
    }

    fn short(&mut self, rest: &[u8]) -> Result<Step, Stop> {
        let valid = match std::str::from_utf8(rest) {
            Ok(text) => text.len(),
            Err(e) => e.valid_up_to(),
        };
        let text = std::str::from_utf8(&rest[..valid]).unwrap_or_default();
        for (at, c) in text.char_indices() {
            let Some(i) = self.cmd.specs.iter().position(|spec| spec.short == Some(c)) else {
                let _ = self.resolve();
                return Err(self.unknown(&format!("-{c}"), None, &[], true));
            };
            if !self.cmd.specs[i].takes_value() {
                self.react(i, Vec::new(), false)?;
                continue;
            }
            let (attached, eq) = match &rest[at + c.len_utf8()..] {
                [] => (None, false),
                [b'=', value @ ..] => (Some(value), true),
                value => (Some(value), false),
            };
            match self.opt_value(i, attached, eq, false)? {
                Step::NotConsumed => {}
                step => return Ok(step),
            }
        }
        if valid < rest.len() {
            let _ = self.resolve();
            let arg = format!("-{}", String::from_utf8_lossy(&rest[valid..]));
            return Err(self.unknown(&arg, None, &[], true));
        }
        Ok(Step::Done)
    }

    fn opt_value(
        &mut self,
        i: usize,
        attached: Option<&[u8]>,
        eq: bool,
        long: bool,
    ) -> Result<Step, Stop> {
        if self.cmd.specs[i].has(REQUIRE_EQUALS) && !eq {
            self.react(i, Vec::new(), long)?;
            return Ok(if attached.is_some() {
                Step::NotConsumed
            } else {
                Step::Done
            });
        }
        if let Some(value) = attached {
            return self.react(i, vec![os(value)], long);
        }
        self.resolve()?;
        self.pending = Some((i, Vec::new()));
        Ok(Step::Opt(i))
    }

    fn resolve(&mut self) -> Result<(), Stop> {
        if let Some((i, raw)) = self.pending.take() {
            self.react(i, raw, true)?;
        }
        Ok(())
    }

    fn react(&mut self, i: usize, raw: Vec<OsString>, long: bool) -> Result<Step, Stop> {
        self.resolve()?;
        let spec = &self.cmd.specs[i];
        if spec.min > 0 && raw.is_empty() {
            return Err(invalid_value(self.cmd, "", i));
        }
        let raw = match spec.missing {
            Some(missing) if raw.is_empty() => vec![OsString::from(missing)],
            _ => raw,
        };
        match spec.action {
            Action::Help => {
                return Err(Stop::Help {
                    cmd: self.cmd,
                    name: self.name.to_owned(),
                    long,
                });
            }
            Action::Version => return Err(Stop::Version),
            Action::Count => {
                let count = self
                    .entries
                    .iter()
                    .find(|entry| entry.key == Key::Arg(i))
                    .and_then(|entry| entry.groups.iter().flatten().find_map(Value::count))
                    .unwrap_or(0)
                    .saturating_add(1);
                self.remove(Key::Arg(i));
                self.start(i);
                self.push(i, Value::Count(count));
                return Ok(Step::Done);
            }
            Action::SetTrue => {
                self.once(i)?;
                self.remove(Key::Arg(i));
                self.start(i);
                self.push(i, Value::Flag);
                return Ok(Step::Done);
            }
            Action::Set => {
                self.once(i)?;
                self.remove(Key::Arg(i));
                self.start(i);
            }
            Action::Append => self.start(i),
        }
        for value in raw {
            let value = self.convert(i, value)?;
            self.push(i, value);
        }
        Ok(Step::Done)
    }

    fn convert(&self, i: usize, raw: OsString) -> Result<Value, Stop> {
        let spec = &self.cmd.specs[i];
        match spec.kind {
            Kind::Path => {
                return if raw.is_empty() {
                    Err(invalid_value(self.cmd, "", i))
                } else {
                    Ok(Value::Path(PathBuf::from(raw)))
                };
            }
            Kind::Choice(choices) => {
                let text = raw
                    .into_string()
                    .map_err(|raw| invalid_value(self.cmd, &raw.to_string_lossy(), i))?;
                return choices
                    .iter()
                    .position(|choice| {
                        choice.name == text || choice.aliases.contains(&text.as_str())
                    })
                    .map(Value::Choice)
                    .ok_or_else(|| invalid_value(self.cmd, &text, i));
            }
            Kind::Flag | Kind::Text | Kind::Checked(_) => {}
        }
        let text = raw.into_string().map_err(|_| self.invalid_utf8())?;
        let Kind::Checked(check) = spec.kind else {
            return Ok(Value::Text(text));
        };
        match check(&text) {
            Ok(()) => Ok(Value::Text(text)),
            Err(e) => {
                let paint = paint();
                let mut message = start_error(paint);
                let _ = write!(
                    message,
                    "invalid value '{}{text}{}' for '{}{}{}': {e}",
                    paint.invalid,
                    paint.reset,
                    paint.literal,
                    help::display(spec),
                    paint.reset
                );
                Err(finish_error(paint, message, None))
            }
        }
    }

    fn has(&self, key: Key) -> bool {
        self.entries.iter().any(|entry| entry.key == key)
    }

    fn once(&self, i: usize) -> Result<(), Stop> {
        if self.cmd.unique && self.has(Key::Arg(i)) {
            Err(self.conflict(i, &[i], &[]))
        } else {
            Ok(())
        }
    }

    fn remove(&mut self, key: Key) {
        self.entries.retain(|entry| entry.key != key);
    }

    fn start(&mut self, i: usize) {
        let cmd = self.cmd;
        let spec = &cmd.specs[i];
        for id in spec.overrides {
            self.remove(Key::Arg(cmd.find(id)));
        }
        for (j, other) in cmd.specs.iter().enumerate() {
            if other.overrides.contains(&spec.id) {
                self.remove(Key::Arg(j));
            }
        }
        match self
            .entries
            .iter_mut()
            .find(|entry| entry.key == Key::Arg(i))
        {
            Some(entry) => entry.groups.push(Vec::new()),
            None => self.entries.push(Entry {
                key: Key::Arg(i),
                groups: vec![Vec::new()],
            }),
        }
        for g in groups_of(cmd, i) {
            if !self.has(Key::Group(g)) {
                self.entries.push(Entry {
                    key: Key::Group(g),
                    groups: Vec::new(),
                });
            }
        }
    }

    fn push(&mut self, i: usize, value: Value) {
        if let Some(group) = self
            .entries
            .iter_mut()
            .find(|entry| entry.key == Key::Arg(i))
            .and_then(|entry| entry.groups.last_mut())
        {
            group.push(value);
        }
    }

    fn usage(&self, used: &[Key], required: &[usize], paint: Paint) -> String {
        format!(
            "{}Usage:{} {}",
            paint.header,
            paint.reset,
            usage_line(self.cmd, self.name, used, required, paint)
        )
    }

    fn explicit(&self) -> Vec<usize> {
        self.entries
            .iter()
            .filter_map(|entry| match entry.key {
                Key::Arg(i) => Some(i),
                Key::Group(_) => None,
            })
            .collect()
    }

    fn shown(&self) -> Vec<Key> {
        self.explicit()
            .into_iter()
            .filter(|&i| !self.cmd.specs[i].has(HIDE))
            .map(Key::Arg)
            .collect()
    }

    fn missing_subcommand(&self) -> Stop {
        let paint = paint();
        let mut text = start_error(paint);
        let _ = write!(
            text,
            "'{}{}{}' requires a subcommand but one was not provided",
            paint.invalid, self.name, paint.reset
        );
        let names: Vec<String> = self
            .cmd
            .subcommands
            .iter()
            .filter(|sub| !sub.has(HIDE))
            .map(|sub| format!("{}{}{}", paint.valid, sub.name, paint.reset))
            .collect();
        if !names.is_empty() {
            let _ = write!(text, "\n  [subcommands: {}]", names.join(", "));
        }
        finish_error(paint, text, Some(&self.usage(&[], &[], paint)))
    }

    fn invalid_utf8(&self) -> Stop {
        let paint = paint();
        let mut text = start_error(paint);
        text.push_str("invalid UTF-8 was detected in one or more arguments");
        finish_error(paint, text, Some(&self.usage(&[], &[], paint)))
    }

    fn unknown(&self, arg: &str, similar: Option<&str>, used: &[Key], dashed: bool) -> Stop {
        let paint = paint();
        let mut text = start_error(paint);
        let _ = write!(
            text,
            "unexpected argument '{}{arg}{}' found",
            paint.invalid, paint.reset
        );
        if let Some(similar) = similar {
            let _ = write!(
                text,
                "\n\n  {}tip:{} a similar argument exists: '{}{similar}{}'",
                paint.valid, paint.reset, paint.valid, paint.reset
            );
        } else if dashed && self.cmd.specs.iter().any(Spec::is_positional) {
            let _ = write!(
                text,
                "\n\n  {}tip:{} to pass '{}{arg}{}' as a value, use '{}-- {arg}{}'",
                paint.valid, paint.reset, paint.invalid, paint.reset, paint.valid, paint.reset
            );
        }
        finish_error(paint, text, Some(&self.usage(used, &[], paint)))
    }

    fn unknown_long(&mut self, name: &str) -> Stop {
        let candidates = self
            .cmd
            .specs
            .iter()
            .flat_map(|spec| spec.long.into_iter().chain(spec.aliases.iter().copied()));
        let similar = did_you_mean(name, candidates);
        if let Some(i) = similar.and_then(|long| long_index(self.cmd, long)) {
            self.start(i);
        }
        let similar = similar.map(|long| format!("--{long}"));
        self.unknown(
            &format!("--{name}"),
            similar.as_deref(),
            &self.shown(),
            true,
        )
    }

    fn conflict(&self, i: usize, others: &[usize], used: &[Key]) -> Stop {
        let specs = self.cmd.specs;
        let paint = paint();
        let display = help::display(&specs[i]);
        let others: Vec<String> = others.iter().map(|&j| help::display(&specs[j])).collect();
        let mut text = start_error(paint);
        if others.len() == 1 && others[0] == display {
            let _ = write!(
                text,
                "the argument '{}{display}{}' cannot be used multiple times",
                paint.invalid, paint.reset
            );
        } else {
            let _ = write!(
                text,
                "the argument '{}{display}{}' cannot be used with",
                paint.invalid, paint.reset
            );
            match others.as_slice() {
                [] => text.push_str(" one or more of the other specified arguments"),
                [other] => {
                    let _ = write!(text, " '{}{other}{}'", paint.invalid, paint.reset);
                }
                many => {
                    text.push(':');
                    for other in many {
                        let _ = write!(text, "\n  {}{other}{}", paint.invalid, paint.reset);
                    }
                }
            }
        }
        finish_error(paint, text, Some(&self.usage(used, &[], paint)))
    }

    fn validate(&self) -> Result<(), Stop> {
        let cmd = self.cmd;
        let specs = cmd.specs;
        if cmd.has(REQUIRED) && self.subcommand.is_none() {
            return Err(self.missing_subcommand());
        }
        let potential: Vec<(Key, Vec<Key>)> = self
            .entries
            .iter()
            .map(|entry| (entry.key, direct(cmd, entry.key)))
            .collect();
        let args = self.explicit();
        if args.len() > 1
            && let Some(&i) = args.iter().find(|&&i| specs[i].has(EXCLUSIVE))
        {
            return Err(self.conflict(i, &[], &[]));
        }
        for &i in &args {
            let found = gather(cmd, &potential, Key::Arg(i));
            if found.is_empty() {
                continue;
            }
            let mut conflicting: Vec<usize> = Vec::new();
            for key in found {
                let unrolled = match key {
                    Key::Arg(j) => vec![j],
                    Key::Group(g) => members(cmd, g),
                };
                for j in unrolled {
                    if !conflicting.contains(&j) {
                        conflicting.push(j);
                    }
                }
            }
            let kept: Vec<usize> = args
                .iter()
                .copied()
                .filter(|&j| !specs[j].has(HIDE) && !conflicting.contains(&j))
                .collect();
            let mut used: Vec<Key> = kept
                .iter()
                .flat_map(|&j| specs[j].requires.iter().map(|id| cmd.find(id)))
                .filter(|j| !kept.contains(j) && !conflicting.contains(j))
                .map(Key::Arg)
                .collect();
            used.extend(kept.into_iter().map(Key::Arg));
            return Err(self.conflict(i, &conflicting, &used));
        }
        let unmet = |i: usize| {
            !specs[i].unless.is_empty()
                && !specs[i]
                    .unless
                    .iter()
                    .any(|id| self.has(Key::Arg(cmd.find(id))))
        };
        let mut required: Vec<usize> = (0..specs.len())
            .filter(|&i| specs[i].has(REQUIRED) || unmet(i))
            .collect();
        for &i in &args {
            for r in unroll(cmd, i) {
                if !required.contains(&r) {
                    required.push(r);
                }
            }
        }
        let exclusive = args.iter().any(|&i| specs[i].has(EXCLUSIVE));
        let missing: Vec<usize> = required
            .iter()
            .copied()
            .filter(|&r| !self.has(Key::Arg(r)))
            .filter(|&r| {
                !exclusive
                    && gather(cmd, &potential, Key::Arg(r)).is_empty()
                    && groups_of(cmd, r).all(|g| gather(cmd, &potential, Key::Group(g)).is_empty())
            })
            .collect();
        if missing.is_empty() {
            return Ok(());
        }
        let mut opts: Vec<String> = Vec::new();
        let mut slots: Vec<Option<String>> = vec![None; cmd.last_index() + 1];
        let wanted = required
            .iter()
            .flat_map(|&r| unroll(cmd, r).into_iter().chain([r]))
            .chain(missing.iter().copied());
        for r in wanted {
            if self.has(Key::Arg(r)) {
                continue;
            }
            let text = help::display_required(&specs[r]);
            if specs[r].is_positional() {
                slots[specs[r].index] = Some(text);
            } else if !opts.contains(&text) {
                opts.push(text);
            }
        }
        opts.extend(slots.into_iter().flatten());
        let paint = paint();
        let mut text = start_error(paint);
        text.push_str("the following required arguments were not provided:");
        for item in opts {
            let _ = write!(text, "\n  {}{item}{}", paint.valid, paint.reset);
        }
        let mut used = self.shown();
        used.extend(missing.into_iter().map(Key::Arg));
        Err(finish_error(
            paint,
            text,
            Some(&self.usage(&used, &required, paint)),
        ))
    }
}

impl Matches {
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn has(&self, id: &str) -> bool {
        let key = Key::Arg(self.cmd.find(id));
        self.entries.iter().any(|entry| entry.key == key)
    }

    pub fn take(&mut self, id: &str) -> Option<Vec<Value>> {
        let key = Key::Arg(self.cmd.find(id));
        let at = self.entries.iter().position(|entry| entry.key == key)?;
        Some(
            self.entries
                .remove(at)
                .groups
                .into_iter()
                .flatten()
                .collect(),
        )
    }

    pub fn one(&mut self, id: &str) -> Option<Value> {
        self.take(id)?.into_iter().next()
    }

    pub fn texts(&mut self, id: &str) -> Vec<String> {
        self.take(id)
            .unwrap_or_default()
            .into_iter()
            .filter_map(Value::text)
            .collect()
    }

    pub fn paths(&mut self, id: &str) -> Vec<PathBuf> {
        self.take(id)
            .unwrap_or_default()
            .into_iter()
            .filter_map(Value::path)
            .collect()
    }

    pub fn parsed<T: std::str::FromStr>(&mut self, id: &str) -> Option<T> {
        self.one(id)?.text()?.parse().ok()
    }

    pub fn occurrences(&mut self, id: &str) -> Option<Vec<Vec<String>>> {
        let key = Key::Arg(self.cmd.find(id));
        let at = self.entries.iter().position(|entry| entry.key == key)?;
        Some(
            self.entries
                .remove(at)
                .groups
                .into_iter()
                .map(|group| group.into_iter().filter_map(Value::text).collect())
                .collect(),
        )
    }

    pub fn subcommand(&mut self) -> Option<(&'static str, Matches)> {
        self.subcommand.take().map(|sub| (sub.cmd.name, *sub))
    }

    pub fn raw(&mut self) -> Vec<OsString> {
        std::mem::take(&mut self.raw)
    }

    #[must_use]
    pub fn error(&self, message: &str) -> Stop {
        let paint = paint();
        let mut text = start_error(paint);
        text.push_str(message);
        let usage = format!(
            "{}Usage:{} {}",
            paint.header,
            paint.reset,
            usage_line(self.cmd, &self.name, &[], &[], paint)
        );
        finish_error(paint, text, Some(&usage))
    }
}
