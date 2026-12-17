use std::ffi::OsString;
use std::fmt::Write as _;
use std::io;
use std::num::{NonZeroUsize, ParseIntError};
use std::path::PathBuf;
use std::time::Duration;

use super::cli::{
    self, Action, COLOR_VALUES, ColorWhen, EXCLUSIVE, EXECS, EXECS_CONFLICTS, Exec,
    FILE_TYPE_VALUES, FLAG_IDS, Flags, HIDE, HYPERLINK_VALUES, HYPHEN, HyperlinkWhen, Kind, Opts,
    REQUIRE_EQUALS, SPECS, STRIP_CWD_VALUES,
};
use super::complete::{SHELL_VALUES, Shell};
use super::exec::CommandSet;
#[cfg(unix)]
use super::filter::OwnerFilter;
use super::filter::SizeFilter;
use super::help::{self, Paint};

pub(super) enum Stop {
    Help(bool),
    Version,
    Error(String),
}

enum Value {
    Flag,
    Count(u8),
    Text(String),
    Path(PathBuf),
    Num(usize),
    Threads(NonZeroUsize),
    Millis(Duration),
    Size(SizeFilter),
    #[cfg(unix)]
    Owner(OwnerFilter),
    Choice(usize),
}

impl Value {
    fn text(self) -> Option<String> {
        if let Value::Text(text) = self {
            Some(text)
        } else {
            None
        }
    }

    fn path(self) -> Option<PathBuf> {
        if let Value::Path(path) = self {
            Some(path)
        } else {
            None
        }
    }

    fn num(self) -> Option<usize> {
        if let Value::Num(num) = self {
            Some(num)
        } else {
            None
        }
    }

    fn threads(self) -> Option<NonZeroUsize> {
        if let Value::Threads(threads) = self {
            Some(threads)
        } else {
            None
        }
    }

    fn millis(self) -> Option<Duration> {
        if let Value::Millis(time) = self {
            Some(time)
        } else {
            None
        }
    }

    fn size(self) -> Option<SizeFilter> {
        if let Value::Size(size) = self {
            Some(size)
        } else {
            None
        }
    }

    #[cfg(unix)]
    fn owner(self) -> Option<OwnerFilter> {
        if let Value::Owner(owner) = self {
            Some(owner)
        } else {
            None
        }
    }

    fn choice(self) -> Option<usize> {
        if let Value::Choice(index) = self {
            Some(index)
        } else {
            None
        }
    }

    fn count(&self) -> Option<u8> {
        if let Value::Count(count) = self {
            Some(*count)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Key {
    Arg(usize),
    Group,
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
    name: &'a str,
    entries: Vec<Entry>,
    pending: Option<(usize, Vec<OsString>)>,
}

pub(super) fn parse(
    name: &str,
    args: Vec<OsString>,
) -> Result<(Opts, Option<Option<Shell>>), Stop> {
    let mut parser = Parser {
        name,
        entries: Vec::new(),
        pending: None,
    };
    parser.walk(args)?;
    parser.resolve()?;
    parser.validate()?;
    parser.finish()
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

fn long_index(name: &str) -> Option<usize> {
    SPECS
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

fn direct(key: Key) -> Vec<Key> {
    let keys =
        |ids: &[&str]| -> Vec<Key> { ids.iter().map(|id| Key::Arg(cli::find(id))).collect() };
    match key {
        Key::Group => keys(&EXECS_CONFLICTS),
        Key::Arg(i) => {
            let spec = &SPECS[i];
            let mut list = keys(spec.conflicts);
            if EXECS.contains(&spec.id) {
                list.extend(keys(&EXECS_CONFLICTS));
                list.extend(
                    EXECS
                        .iter()
                        .filter(|id| **id != spec.id)
                        .map(|id| Key::Arg(cli::find(id))),
                );
            }
            list.extend(keys(spec.overrides));
            list
        }
    }
}

fn gather(potential: &[(Key, Vec<Key>)], key: Key) -> Vec<Key> {
    let own = potential
        .iter()
        .find(|(other, _)| *other == key)
        .map_or_else(|| direct(key), |(_, list)| list.clone());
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

fn unroll(i: usize) -> Vec<usize> {
    let mut seen = Vec::new();
    let mut stack = vec![i];
    let mut out = Vec::new();
    while let Some(arg) = stack.pop() {
        if seen.contains(&arg) {
            continue;
        }
        seen.push(arg);
        for id in SPECS[arg].requires {
            let required = cli::find(id);
            if !SPECS[required].requires.is_empty() {
                stack.push(required);
            }
            out.push(required);
        }
    }
    out
}

fn members() -> Vec<usize> {
    EXECS.iter().map(|id| cli::find(id)).collect()
}

pub(super) fn usage_line(name: &str, used: &[Key], required: &[usize], paint: Paint) -> String {
    let mut all = Vec::new();
    for &r in required {
        all.extend(unroll(r).into_iter().map(Key::Arg));
        all.push(Key::Arg(r));
    }
    all.extend_from_slice(used);
    let group = all.contains(&Key::Group);
    let skipped = if group { members() } else { Vec::new() };
    let mut opts: Vec<String> = Vec::new();
    let mut slots: Vec<Option<String>> = vec![None; 3];
    for key in &all {
        let Key::Arg(i) = *key else {
            continue;
        };
        if skipped.contains(&i) {
            continue;
        }
        let text = help::stylized(&SPECS[i], true, paint);
        if SPECS[i].is_positional() {
            slots[SPECS[i].index] = Some(text);
        } else if !opts.contains(&text) {
            opts.push(text);
        }
    }
    for (i, spec) in SPECS.iter().enumerate() {
        if spec.is_positional()
            && !spec.has(HIDE)
            && !skipped.contains(&i)
            && slots[spec.index].is_none()
        {
            slots[spec.index] = Some(help::stylized(spec, false, paint));
        }
    }
    let mut out = format!("{}{name}{} ", paint.literal, paint.reset);
    if used.is_empty() {
        out.push_str("[OPTIONS] ");
    }
    for text in opts {
        out.push_str(&text);
        out.push(' ');
    }
    if group {
        let names: Vec<String> = skipped.iter().map(|&i| help::display(&SPECS[i])).collect();
        let _ = write!(out, "<{}> ", names.join("|"));
    }
    for text in slots.into_iter().flatten() {
        out.push_str(&text);
        out.push(' ');
    }
    out.truncate(out.trim_end().len());
    out
}

impl Parser<'_> {
    fn walk(&mut self, args: Vec<OsString>) -> Result<(), Stop> {
        let mut state = State::Done;
        let mut position = 1;
        let mut trailing = false;
        for arg in args {
            if !trailing {
                let bytes = arg.as_encoded_bytes();
                let hyphen = matches!(state, State::Opt(i) | State::Pos(i) if SPECS[i].has(HYPHEN));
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
            }
            let i = cli::find(if position == 1 { "pattern" } else { "path" });
            self.resolve()?;
            self.pending = Some((i, vec![arg]));
            if SPECS[i].action == Action::Append {
                state = State::Pos(i);
            } else {
                position += 1;
                state = State::Done;
            }
        }
        Ok(())
    }

    fn value(&mut self, i: usize, arg: OsString) -> State {
        if SPECS[i]
            .terminator
            .is_some_and(|end| arg.as_encoded_bytes() == end.as_bytes())
        {
            return State::Done;
        }
        let pending = self.pending.get_or_insert_with(|| (i, Vec::new()));
        pending.1.push(arg);
        if pending.1.len() < SPECS[i].max {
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
        let Some(i) = std::str::from_utf8(name).ok().and_then(long_index) else {
            let _ = self.resolve();
            return Err(self.unknown_long(&String::from_utf8_lossy(name)));
        };
        if SPECS[i].takes_value() {
            self.opt_value(i, attached, attached.is_some(), true)
        } else if let Some(value) = attached {
            let mut used: Vec<Key> = self
                .entries
                .iter()
                .map(|entry| entry.key)
                .filter(|key| match key {
                    Key::Arg(j) => !SPECS[*j].has(HIDE),
                    Key::Group => true,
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
                help::display(&SPECS[i]),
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
            let Some(i) = SPECS.iter().position(|spec| spec.short == Some(c)) else {
                let _ = self.resolve();
                return Err(self.unknown(&format!("-{c}"), None, &[]));
            };
            if !SPECS[i].takes_value() {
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
            return Err(self.unknown(&arg, None, &[]));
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
        if SPECS[i].has(REQUIRE_EQUALS) && !eq {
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
        let spec = &SPECS[i];
        if spec.min > 0 && raw.is_empty() {
            return Err(self.invalid_value(String::new(), i));
        }
        let raw = match spec.missing {
            Some(missing) if raw.is_empty() => vec![OsString::from(missing)],
            _ => raw,
        };
        match spec.action {
            Action::Help => return Err(Stop::Help(long)),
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
                self.remove(Key::Arg(i));
                self.start(i);
                self.push(i, Value::Flag);
                return Ok(Step::Done);
            }
            Action::Set => {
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
        let kind = SPECS[i].kind;
        if let Kind::Path = kind {
            return if raw.is_empty() {
                Err(self.invalid_value(String::new(), i))
            } else {
                Ok(Value::Path(PathBuf::from(raw)))
            };
        }
        if let Kind::Choice(choices) = kind {
            let text = raw
                .into_string()
                .map_err(|raw| self.invalid_value(raw.to_string_lossy().into_owned(), i))?;
            return choices
                .iter()
                .position(|choice| choice.name == text || choice.aliases.contains(&text.as_str()))
                .map(Value::Choice)
                .ok_or_else(|| self.invalid_value(text, i));
        }
        let text = raw.into_string().map_err(|_| self.invalid_utf8())?;
        let number = |e: ParseIntError| e.to_string();
        let parsed = match kind {
            Kind::Num => text.parse().map(Value::Num).map_err(number),
            Kind::Threads => text.parse().map(Value::Threads).map_err(number),
            Kind::Millis => text
                .parse()
                .map(|ms| Value::Millis(Duration::from_millis(ms)))
                .map_err(number),
            Kind::Size => SizeFilter::from_string(&text).map(Value::Size),
            #[cfg(unix)]
            Kind::Owner => OwnerFilter::from_string(&text).map(Value::Owner),
            _ => return Ok(Value::Text(text)),
        };
        parsed.map_err(|e| {
            let paint = paint();
            let mut message = start_error(paint);
            let _ = write!(
                message,
                "invalid value '{}{text}{}' for '{}{}{}': {e}",
                paint.invalid,
                paint.reset,
                paint.literal,
                help::display(&SPECS[i]),
                paint.reset
            );
            finish_error(paint, message, None)
        })
    }

    fn has(&self, key: Key) -> bool {
        self.entries.iter().any(|entry| entry.key == key)
    }

    fn remove(&mut self, key: Key) {
        self.entries.retain(|entry| entry.key != key);
    }

    fn start(&mut self, i: usize) {
        let spec = &SPECS[i];
        for id in spec.overrides {
            self.remove(Key::Arg(cli::find(id)));
        }
        for (j, other) in SPECS.iter().enumerate() {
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
        if EXECS.contains(&spec.id) && !self.has(Key::Group) {
            self.entries.push(Entry {
                key: Key::Group,
                groups: Vec::new(),
            });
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
            usage_line(self.name, used, required, paint)
        )
    }

    fn explicit(&self) -> Vec<usize> {
        self.entries
            .iter()
            .filter_map(|entry| match entry.key {
                Key::Arg(i) => Some(i),
                Key::Group => None,
            })
            .collect()
    }

    fn shown(&self) -> Vec<Key> {
        self.explicit()
            .into_iter()
            .filter(|&i| !SPECS[i].has(HIDE))
            .map(Key::Arg)
            .collect()
    }

    fn invalid_value(&self, bad: String, i: usize) -> Stop {
        let paint = paint();
        let display = help::display(&SPECS[i]);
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
        let names: Vec<&str> = SPECS[i]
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
        if let Some(similar) = did_you_mean(&bad, names.into_iter()) {
            let _ = write!(
                text,
                "\n\n  {}tip:{} a similar value exists: '{}{similar}{}'",
                paint.valid, paint.reset, paint.valid, paint.reset
            );
        }
        finish_error(paint, text, None)
    }

    fn invalid_utf8(&self) -> Stop {
        let paint = paint();
        let mut text = start_error(paint);
        text.push_str("invalid UTF-8 was detected in one or more arguments");
        finish_error(paint, text, Some(&self.usage(&[], &[], paint)))
    }

    fn unknown(&self, arg: &str, similar: Option<&str>, used: &[Key]) -> Stop {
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
        } else {
            let _ = write!(
                text,
                "\n\n  {}tip:{} to pass '{}{arg}{}' as a value, use '{}-- {arg}{}'",
                paint.valid, paint.reset, paint.invalid, paint.reset, paint.valid, paint.reset
            );
        }
        finish_error(paint, text, Some(&self.usage(used, &[], paint)))
    }

    fn unknown_long(&mut self, name: &str) -> Stop {
        let candidates = SPECS
            .iter()
            .flat_map(|spec| spec.long.into_iter().chain(spec.aliases.iter().copied()));
        let similar = did_you_mean(name, candidates);
        if let Some(i) = similar.and_then(long_index) {
            self.start(i);
        }
        let similar = similar.map(|long| format!("--{long}"));
        self.unknown(&format!("--{name}"), similar.as_deref(), &self.shown())
    }

    fn conflict(&self, i: usize, others: &[usize], used: &[Key]) -> Stop {
        let paint = paint();
        let display = help::display(&SPECS[i]);
        let others: Vec<String> = others.iter().map(|&j| help::display(&SPECS[j])).collect();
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
        let potential: Vec<(Key, Vec<Key>)> = self
            .entries
            .iter()
            .map(|entry| (entry.key, direct(entry.key)))
            .collect();
        let args = self.explicit();
        if args.len() > 1
            && let Some(&i) = args.iter().find(|&&i| SPECS[i].has(cli::EXCLUSIVE))
        {
            return Err(self.conflict(i, &[], &[]));
        }
        for &i in &args {
            let found = gather(&potential, Key::Arg(i));
            if found.is_empty() {
                continue;
            }
            let mut conflicting: Vec<usize> = Vec::new();
            for key in found {
                let unrolled = match key {
                    Key::Arg(j) => vec![j],
                    Key::Group => members(),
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
                .filter(|&j| !SPECS[j].has(HIDE) && !conflicting.contains(&j))
                .collect();
            let mut used: Vec<Key> = kept
                .iter()
                .flat_map(|&j| SPECS[j].requires.iter().map(|id| cli::find(id)))
                .filter(|j| !kept.contains(j) && !conflicting.contains(j))
                .map(Key::Arg)
                .collect();
            used.extend(kept.into_iter().map(Key::Arg));
            return Err(self.conflict(i, &conflicting, &used));
        }
        let mut required: Vec<usize> = Vec::new();
        for &i in &args {
            for r in unroll(i) {
                if !required.contains(&r) {
                    required.push(r);
                }
            }
        }
        let exclusive = args.iter().any(|&i| SPECS[i].has(EXCLUSIVE));
        let missing: Vec<usize> = required
            .iter()
            .copied()
            .filter(|&r| !self.has(Key::Arg(r)))
            .filter(|&r| {
                !exclusive
                    && gather(&potential, Key::Arg(r)).is_empty()
                    && !(EXECS.contains(&SPECS[r].id) && !gather(&potential, Key::Group).is_empty())
            })
            .collect();
        if missing.is_empty() {
            return Ok(());
        }
        let mut opts: Vec<String> = Vec::new();
        let mut slots: Vec<Option<String>> = vec![None; 3];
        let wanted = required
            .iter()
            .flat_map(|&r| unroll(r).into_iter().chain([r]))
            .chain(missing.iter().copied());
        for r in wanted {
            if self.has(Key::Arg(r)) {
                continue;
            }
            let text = help::display_required(&SPECS[r]);
            if SPECS[r].is_positional() {
                slots[SPECS[r].index] = Some(text);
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

    fn take(&mut self, id: &str) -> Option<Vec<Value>> {
        let key = Key::Arg(cli::find(id));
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

    fn one(&mut self, id: &str) -> Option<Value> {
        self.take(id)?.into_iter().next()
    }

    fn texts(&mut self, id: &str) -> Vec<String> {
        self.take(id)
            .unwrap_or_default()
            .into_iter()
            .filter_map(Value::text)
            .collect()
    }

    fn paths(&mut self, id: &str) -> Vec<PathBuf> {
        self.take(id)
            .unwrap_or_default()
            .into_iter()
            .filter_map(Value::path)
            .collect()
    }

    fn occurrences(&mut self, id: &str) -> Option<Vec<Vec<String>>> {
        let key = Key::Arg(cli::find(id));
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

    fn finish(mut self) -> Result<(Opts, Option<Option<Shell>>), Stop> {
        let flags = FLAG_IDS
            .iter()
            .enumerate()
            .filter(|(_, id)| self.has(Key::Arg(cli::find(id))))
            .fold(0, |acc, (bit, _)| acc | 1 << bit);
        let shell = self.take("gen_completions").map(|values| {
            values
                .into_iter()
                .next()
                .and_then(Value::choice)
                .map(|c| SHELL_VALUES[c])
        });
        let command = match self.occurrences("exec") {
            Some(commands) => Some(CommandSet::new(commands)),
            None => self.occurrences("exec_batch").map(CommandSet::new_batch),
        }
        .transpose()
        .map_err(|message| {
            let paint = paint();
            let mut text = start_error(paint);
            text.push_str(&message);
            finish_error(paint, text, Some(&self.usage(&[], &[], paint)))
        })?;
        let opts = Opts {
            exprs: self
                .take("exprs")
                .map(|values| values.into_iter().filter_map(Value::text).collect()),
            max_depth: self.one("max_depth").and_then(Value::num),
            min_depth: self.one("min_depth").and_then(Value::num),
            exact_depth: self.one("exact_depth").and_then(Value::num),
            exclude: self.texts("exclude"),
            filetype: self.take("filetype").map(|values| {
                values
                    .into_iter()
                    .filter_map(Value::choice)
                    .map(|c| FILE_TYPE_VALUES[c])
                    .collect()
            }),
            extensions: self
                .take("extensions")
                .map(|values| values.into_iter().filter_map(Value::text).collect()),
            size: self
                .take("size")
                .unwrap_or_default()
                .into_iter()
                .filter_map(Value::size)
                .collect(),
            changed_within: self.one("changed_within").and_then(Value::text),
            changed_before: self.one("changed_before").and_then(Value::text),
            #[cfg(unix)]
            owner: self.one("owner").and_then(Value::owner),
            format: self.one("format").and_then(Value::text),
            exec: Exec { command },
            batch_size: self.one("batch_size").and_then(Value::num).unwrap_or(0),
            ignore_file: self.paths("ignore_file"),
            color: self
                .one("color")
                .and_then(Value::choice)
                .map_or(ColorWhen::Auto, |c| COLOR_VALUES[c]),
            hyperlink: self
                .one("hyperlink")
                .and_then(Value::choice)
                .map_or(HyperlinkWhen::Never, |c| HYPERLINK_VALUES[c]),
            ignore_contain: self.texts("ignore_contain"),
            threads: self.one("threads").and_then(Value::threads),
            max_buffer_time: self.one("max_buffer_time").and_then(Value::millis),
            max_results: self.one("max_results").and_then(Value::num),
            base_directory: self.one("base_directory").and_then(Value::path),
            pattern: self
                .one("pattern")
                .and_then(Value::text)
                .unwrap_or_default(),
            path_separator: self.one("path_separator").and_then(Value::text),
            path: self.paths("path"),
            search_path: self.paths("search_path"),
            strip_cwd_prefix: self
                .one("strip_cwd_prefix")
                .and_then(Value::choice)
                .map(|c| STRIP_CWD_VALUES[c]),
            rg_alias_hidden_ignore: self
                .one("rg_alias_hidden_ignore")
                .and_then(|value| value.count())
                .unwrap_or(0),
            flags: Flags(flags),
        };
        Ok((opts, shell))
    }
}
