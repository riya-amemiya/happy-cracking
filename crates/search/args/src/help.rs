use std::env;
use std::fmt::Write as _;
use std::io::{IsTerminal, Write};

use crate::parse::{HELP, usage_line};
use crate::spec::{
    Action, Command, HIDE, HIDE_DEFAULT, HIDE_PV, HIDE_SHORT, REQUIRE_EQUALS, REQUIRED, Spec,
};

#[derive(Clone, Copy)]
pub struct Paint {
    pub error: &'static str,
    pub invalid: &'static str,
    pub valid: &'static str,
    pub literal: &'static str,
    pub header: &'static str,
    pub reset: &'static str,
}

impl Paint {
    const PLAIN: Paint = Paint {
        error: "",
        invalid: "",
        valid: "",
        literal: "",
        header: "",
        reset: "",
    };

    const ANSI: Paint = Paint {
        error: "\x1b[1m\x1b[31m",
        invalid: "\x1b[33m",
        valid: "\x1b[32m",
        literal: "\x1b[1m",
        header: "\x1b[1m\x1b[4m",
        reset: "\x1b[0m",
    };

    #[must_use]
    pub fn new(color: bool) -> Paint {
        if color { Paint::ANSI } else { Paint::PLAIN }
    }
}

fn display_width(text: &str) -> usize {
    let mut width = 0;
    let mut control = false;
    for ch in text.chars() {
        if ch.is_ascii_control() {
            control = true;
        } else if control && ch == 'm' {
            control = false;
            continue;
        }
        if !control {
            width += 1;
        }
    }
    width
}

fn words(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut in_ws = false;
    for (idx, ch) in line.char_indices() {
        let ws = ch == ' ';
        if in_ws && !ws {
            out.push(&line[start..idx]);
            start = idx;
        }
        in_ws = ws;
    }
    if start < line.len() {
        out.push(&line[start..]);
    }
    out
}

fn wrap(line: &str, hard_width: usize) -> String {
    wrap_words(words(line), hard_width)
}

fn wrap_words(mut words: Vec<&str>, hard_width: usize) -> String {
    let indentation = match words.first() {
        Some(w) if w.trim().is_empty() => *w,
        _ => "",
    };
    let mut first_word = true;
    let mut line_width = 0;
    let mut i = 0;
    while i < words.len() {
        let word = words[i];
        let trimmed = word.trim_end();
        let word_width = display_width(trimmed);
        let delta = word.len() - trimmed.len();
        if first_word && word_width > 0 {
            first_word = false;
        } else if hard_width < line_width + word_width {
            if i > 0 {
                words[i - 1] = words[i - 1].trim_end();
            }
            line_width = 0;
            words.insert(i, "\n");
            i += 1;
            words.insert(i, indentation);
            line_width += indentation.len();
            i += 1;
        }
        line_width += word_width + delta;
        i += 1;
    }
    words.concat()
}

fn column_to_byte(line: &str, column: usize) -> usize {
    let mut width = 0;
    let mut control = false;
    for (idx, ch) in line.char_indices() {
        if width == column && !control && !ch.is_ascii_control() {
            return idx;
        }
        if ch.is_ascii_control() {
            control = true;
        } else if control && ch == 'm' {
            control = false;
            continue;
        }
        if !control {
            width += 1;
        }
    }
    line.len()
}

fn strip(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut control = false;
    for ch in line.chars() {
        if ch.is_ascii_control() && ch != '\n' {
            control = true;
        } else if control {
            if ch == 'm' {
                control = false;
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn inline_help_column(plain: &str) -> Option<usize> {
    let lead = plain.chars().take_while(|&c| c == ' ').count();
    let gap = plain.get(lead..)?.find("  ")? + lead;
    let start = gap + plain[gap..].chars().take_while(|&c| c == ' ').count();
    (start < plain.len()).then_some(start)
}

fn continues(lines: &[&str], index: usize, col: usize) -> bool {
    let Some(next) = lines.get(index + 1).map(|l| strip(l)) else {
        return false;
    };
    let lead = next.chars().take_while(|&c| c == ' ').count();
    if next.is_empty() || lead < col {
        return false;
    }
    let after = lines.get(index + 2).map_or_else(String::new, |l| strip(l));
    !(next.trim().is_empty() && after.trim_start().starts_with("[default:"))
}

#[must_use]
pub fn layout(text: &str, width: usize) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out: Vec<String> = Vec::new();
    let mut in_args = false;
    let mut column: Option<usize> = None;
    for (index, &line) in lines.iter().enumerate() {
        let plain = strip(line);
        if !plain.starts_with(' ') && plain.ends_with(':') {
            in_args = plain == "Arguments:" || plain == "Options:";
            column = None;
            out.push(line.to_string());
            continue;
        }
        let col = if plain.trim().is_empty() {
            None
        } else if !plain.starts_with(' ') {
            (!plain.starts_with("Usage:")).then_some(0)
        } else if !in_args || plain.trim() == "Possible values:" {
            None
        } else if plain.starts_with("          - ") && !plain.starts_with("           ") {
            if display_width(line) > width && width > 12 {
                let split = column_to_byte(line, 12);
                let text = &line[split..];
                let colon = text.find(':').unwrap_or(text.len());
                let mut pieces = vec![&text[..colon]];
                pieces.extend(words(&text[colon..]));
                let wrapped = wrap_words(pieces, width - 12);
                out.push(format!(
                    "{}{}",
                    &line[..split],
                    wrapped.replace('\n', &format!("\n{}", " ".repeat(12)))
                ));
            } else {
                out.push(line.to_string());
            }
            continue;
        } else if (!plain.starts_with("   ") && plain.starts_with("  "))
            || plain.starts_with("      -")
        {
            let inline = inline_help_column(&plain);
            if inline.is_some() {
                column = inline;
            }
            inline
        } else {
            let lead = plain.chars().take_while(|&c| c == ' ').count();
            column.filter(|&c| lead >= c).or((lead >= 10).then_some(10))
        };
        match col {
            Some(c) if display_width(line) > width || continues(&lines, index, c) => {
                let split = column_to_byte(line, c);
                let wrapped = if continues(&lines, index, c) {
                    let mut text = wrap(&format!("{}\n", &line[split..]), width.saturating_sub(c));
                    text.pop();
                    text
                } else {
                    wrap(&line[split..], width.saturating_sub(c))
                };
                let indent = " ".repeat(c);
                out.push(format!(
                    "{}{}",
                    &line[..split],
                    wrapped.replace('\n', &format!("\n{indent}"))
                ));
            }
            _ => out.push(line.to_string()),
        }
    }
    out.join("\n")
}

pub fn use_color(stream: &impl IsTerminal) -> bool {
    let var = |k: &str| env::var_os(k);
    if var("NO_COLOR").is_some_and(|v| !v.is_empty()) {
        return false;
    }
    if var("CLICOLOR_FORCE").is_some_and(|v| !v.is_empty()) {
        return true;
    }
    let clicolor = var("CLICOLOR").map(|v| v != "0");
    if clicolor == Some(false) {
        return false;
    }
    let term = if cfg!(windows) {
        var("TERM").is_none_or(|t| t != "dumb")
    } else {
        var("TERM").is_some_and(|t| t != "dumb")
    };
    stream.is_terminal() && (term || clicolor == Some(true) || var("CI").is_some())
}

pub fn print(text: &str, width: usize) {
    let mut stdout = std::io::stdout().lock();
    let _ = stdout.write_all(layout(text, width).as_bytes());
    let _ = stdout.flush();
}

fn arg_value(spec: &Spec, required: bool) -> String {
    let required = required || spec.has(REQUIRED);
    let count = spec.min.max(1);
    let names: Vec<String> = (0..count)
        .map(|n| {
            let optional = if spec.is_positional() {
                !required || spec.min <= n
            } else {
                spec.min != 0 && spec.min <= n
            };
            if optional {
                format!("[{}]", spec.value)
            } else {
                format!("<{}>", spec.value)
            }
        })
        .collect();
    let mut out = names.join(" ");
    if count < spec.max || (spec.is_positional() && spec.action == Action::Append) {
        out.push_str("...");
    }
    out
}

fn suffix(spec: &Spec, required: bool, paint: Paint) -> String {
    let mut out = String::new();
    let mut closing = false;
    if spec.takes_value() && !spec.is_positional() {
        if spec.has(REQUIRE_EQUALS) {
            if spec.min == 0 {
                closing = true;
                out.push_str("[=");
            } else {
                let _ = write!(out, "{}={}", paint.literal, paint.reset);
            }
        } else if spec.min == 0 {
            closing = true;
            out.push_str(" [");
        } else {
            out.push(' ');
        }
    }
    if spec.takes_value() || spec.is_positional() {
        out.push_str(&arg_value(spec, required));
    } else if spec.action == Action::Count {
        out.push_str("...");
    }
    if closing {
        out.push(']');
    }
    out
}

#[must_use]
pub fn stylized(spec: &Spec, required: bool, paint: Paint) -> String {
    let mut out = match (spec.long, spec.short) {
        (Some(long), _) => format!("{}--{long}{}", paint.literal, paint.reset),
        (None, Some(short)) => format!("{}-{short}{}", paint.literal, paint.reset),
        (None, None) => String::new(),
    };
    out.push_str(&suffix(spec, required, paint));
    out
}

#[must_use]
pub fn display(spec: &Spec) -> String {
    stylized(spec, false, Paint::PLAIN)
}

#[must_use]
pub fn display_required(spec: &Spec) -> String {
    stylized(spec, true, Paint::PLAIN)
}

fn long_values(spec: &Spec, long: bool) -> bool {
    long && spec.choices().iter().any(|choice| choice.help.is_some())
}

fn spec_vals(spec: &Spec, long: bool) -> String {
    let mut vals = Vec::new();
    if spec.takes_value()
        && !spec.has(HIDE_DEFAULT)
        && let Some(default) = spec.default
    {
        vals.push(
            if default.is_empty() || default.contains(char::is_whitespace) {
                format!("[default: {default:?}]")
            } else {
                format!("[default: {default}]")
            },
        );
    }
    let choices = spec.choices();
    if !spec.has(HIDE_PV) && !long_values(spec, long) && !choices.is_empty() {
        let names: Vec<&str> = choices.iter().map(|choice| choice.name).collect();
        vals.push(format!("[possible values: {}]", names.join(", ")));
    }
    vals.join(if long { "\n" } else { " " })
}

fn about(cmd: &Command, spec: &Spec, name: &str, long: bool) -> String {
    let text = if long {
        spec.long_help.or(spec.help)
    } else {
        spec.help.or(spec.long_help)
    };
    text.map_or_else(String::new, |text| cmd.rename(text, name))
}

struct Rows<'a> {
    cmd: &'a Command,
    name: &'a str,
    long: bool,
    next_line: bool,
    longest: usize,
    paint: Paint,
}

impl Rows<'_> {
    fn row(&self, out: &mut String, spec: &Spec) {
        let paint = self.paint;
        out.push_str("  ");
        if let Some(short) = spec.short {
            let _ = write!(out, "{}-{short}{}", paint.literal, paint.reset);
        } else if spec.long.is_some() {
            out.push_str("    ");
        }
        if let Some(long) = spec.long {
            if spec.short.is_some() {
                out.push_str(", ");
            }
            let _ = write!(out, "{}--{long}{}", paint.literal, paint.reset);
        }
        out.push_str(&suffix(spec, false, paint));
        let own = display_width(&display(spec));
        let padding = if self.long || self.next_line {
            0
        } else if spec.is_positional() {
            self.longest + 2 - own
        } else {
            self.longest + if spec.long.is_some() { 2 } else { 6 } - (own + 4)
        };
        out.push_str(&" ".repeat(padding));
        if self.next_line {
            out.push('\n');
            out.push_str(&" ".repeat(10));
        }
        let spaces = if self.next_line { 10 } else { self.longest + 4 };
        let indent = format!("\n{}", " ".repeat(spaces));
        let raw = about(self.cmd, spec, self.name, self.long);
        let mut empty = raw.is_empty();
        let mut help = raw.replace("{n}", "\n");
        let vals = spec_vals(spec, self.long);
        if !vals.is_empty() && !self.long {
            if !empty {
                help.push(' ');
            }
            help.push_str(&vals);
            empty = help.is_empty();
        }
        out.push_str(&help.replace('\n', &indent));
        let mut listed = false;
        if !spec.has(HIDE_PV) && long_values(spec, self.long) {
            listed = true;
            let choices = spec.choices();
            let widest = choices
                .iter()
                .map(|choice| display_width(choice.name))
                .max()
                .unwrap_or(0);
            let trailing = format!("\n{}", " ".repeat(spaces + 2));
            if !empty {
                out.push('\n');
                out.push_str(&indent);
            }
            out.push_str("Possible values:");
            for choice in choices {
                let mut line = format!("{}{}{}", paint.literal, choice.name, paint.reset);
                if let Some(text) = choice.help {
                    let _ = write!(
                        line,
                        ": {}{text}",
                        " ".repeat(widest - display_width(choice.name))
                    );
                }
                out.push_str(&indent);
                out.push_str("- ");
                out.push_str(&line.replace('\n', &trailing));
            }
        }
        if !vals.is_empty() && self.long {
            let mut tail = String::new();
            if !empty || listed {
                tail.push_str("\n\n");
            }
            tail.push_str(&vals);
            out.push_str(&tail.replace('\n', &indent));
        }
    }
}

struct Section<'a> {
    cmd: &'a Command,
    name: &'a str,
    long: bool,
    term: usize,
    paint: Paint,
}

fn section(out: &mut String, specs: &[&Spec], view: &Section) {
    let Section {
        cmd,
        name,
        long,
        term,
        paint,
    } = *view;
    let longest = specs
        .iter()
        .map(|spec| display_width(&display(spec)) + if spec.long.is_some() { 4 } else { 0 })
        .fold(2, usize::max);
    let taken = longest + 4;
    let next_line = long
        || specs.iter().any(|spec| {
            let width = display_width(&about(cmd, spec, name, false))
                + display_width(&spec_vals(spec, false));
            term >= taken && (taken as f32 / term as f32) > 0.40 && width > term - taken
        });
    let rows = Rows {
        cmd,
        name,
        long,
        next_line,
        longest,
        paint,
    };
    for (i, spec) in specs.iter().enumerate() {
        if i != 0 {
            out.push('\n');
            if next_line && long {
                out.push('\n');
            }
        }
        rows.row(out, spec);
    }
}

fn commands(out: &mut String, cmd: &Command, paint: Paint) {
    let shown: Vec<&Command> = cmd
        .subcommands
        .iter()
        .copied()
        .filter(|sub| !sub.has(HIDE))
        .chain(cmd.help_command.then_some(&HELP))
        .collect();
    let mut headings: Vec<Option<&str>> = Vec::new();
    for sub in &shown {
        if !headings.contains(&sub.heading) {
            headings.push(sub.heading);
        }
    }
    for (n, heading) in headings.into_iter().enumerate() {
        if n != 0 {
            out.push_str("\n\n");
        }
        let listed: Vec<&Command> = shown
            .iter()
            .copied()
            .filter(|sub| sub.heading == heading)
            .collect();
        commands_under(out, heading.unwrap_or("Commands"), &listed, paint);
    }
}

fn commands_under(out: &mut String, heading: &str, listed: &[&Command], paint: Paint) {
    let widest = listed
        .iter()
        .map(|sub| display_width(sub.name))
        .max()
        .unwrap_or(0);
    let _ = writeln!(out, "{}{heading}:{}", paint.header, paint.reset);
    for (i, sub) in listed.iter().enumerate() {
        if i != 0 {
            out.push('\n');
        }
        let _ = write!(
            out,
            "  {}{}{}{}  {}",
            paint.literal,
            sub.name,
            paint.reset,
            " ".repeat(widest - display_width(sub.name)),
            sub.about
        );
    }
}

#[must_use]
pub fn render(cmd: &Command, name: &str, long: bool, width: usize, paint: Paint) -> String {
    let term = if width == 0 { usize::MAX } else { width };
    let shown: Vec<&Spec> = cmd
        .specs
        .iter()
        .filter(|spec| !spec.has(HIDE) && (long || !spec.has(HIDE_SHORT)))
        .collect();
    let positionals: Vec<&Spec> = shown
        .iter()
        .copied()
        .filter(|s| s.is_positional())
        .collect();
    let options: Vec<&Spec> = shown
        .iter()
        .copied()
        .filter(|s| !s.is_positional())
        .collect();
    let mut out = String::new();
    if !cmd.about.is_empty() {
        out.push_str(&cmd.rename(cmd.about, name));
        out.push_str("\n\n");
    }
    let _ = write!(
        out,
        "{}Usage:{} {}\n\n",
        paint.header,
        paint.reset,
        usage_line(cmd, name, &[], &[], paint)
    );
    let mut first = true;
    if cmd.subcommands.iter().any(|sub| !sub.has(HIDE)) {
        commands(&mut out, cmd, paint);
        first = false;
    }
    let view = Section {
        cmd,
        name,
        long,
        term,
        paint,
    };
    for (title, specs) in [("Arguments", positionals), ("Options", options)] {
        if specs.is_empty() {
            continue;
        }
        if !first {
            out.push_str("\n\n");
        }
        first = false;
        let _ = writeln!(out, "{}{title}:{}", paint.header, paint.reset);
        section(&mut out, &specs, &view);
    }
    let after = if long {
        cmd.after_long_help.or(cmd.after_help)
    } else {
        cmd.after_help
    };
    if let Some(text) = after {
        out.push_str("\n\n");
        out.push_str(&cmd.rename(text, name));
    }
    out.truncate(out.trim_end().len());
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_like_clap_textwrap() {
        assert_eq!(wrap("foo bar baz", 7), "foo bar\nbaz");
        assert_eq!(wrap("  ab cd ef", 6), "  ab\n  cd\n  ef");
        assert_eq!(wrap("  ab cd ef", 7), "  ab cd\n  ef");
        assert_eq!(wrap("abcdefgh ij", 4), "abcdefgh\nij");
        assert_eq!(words("foo   bar"), vec!["foo   ", "bar"]);
        assert_eq!(display_width("\x1b[1mab\x1b[0m"), 2);
        assert_eq!(column_to_byte("\x1b[1mab\x1b[0m cd", 3), 11);
        assert_eq!(strip("\x1b[1mab\x1b[0m"), "ab");
        assert_eq!(inline_help_column("  -a, --all  Help"), Some(13));
        assert_eq!(inline_help_column("  -a, --all"), None);
        assert_eq!(inline_help_column("      --long  Help"), Some(14));
        let text = "Options:\n  -t, --type <x>  one two three four five\n          six seven eight nine ten";
        assert_eq!(
            layout(text, 30),
            "Options:\n  -t, --type <x>  one two\n                  three four\n                  five\n          six seven eight nine\n          ten"
        );
    }
}
