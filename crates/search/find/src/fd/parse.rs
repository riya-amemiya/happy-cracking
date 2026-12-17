use std::ffi::OsString;
use std::num::NonZeroUsize;
use std::time::Duration;

use hc_args::complete::{SHELL_VALUES, Shell};
use hc_args::{Stop, Value};

use super::cli::{
    COLOR_VALUES, COMMAND, ColorWhen, Exec, FILE_TYPE_VALUES, FLAG_IDS, Flags, HYPERLINK_VALUES,
    HyperlinkWhen, Opts, STRIP_CWD_VALUES,
};
use super::exec::CommandSet;
#[cfg(unix)]
use super::filter::OwnerFilter;
use super::filter::SizeFilter;

pub(super) enum Completions {
    Off,
    Detect,
    For(Shell),
}

pub(super) fn parse(name: &str, args: Vec<OsString>) -> Result<(Opts, Completions), Stop> {
    let mut matches = hc_args::parse(&COMMAND, name, args)?;
    let flags = FLAG_IDS
        .iter()
        .enumerate()
        .filter(|(_, id)| matches.has(id))
        .fold(0, |acc, (bit, _)| acc | 1 << bit);
    let shell = match matches.take("gen_completions") {
        None => Completions::Off,
        Some(values) => values
            .into_iter()
            .next()
            .and_then(Value::choice)
            .map_or(Completions::Detect, |c| Completions::For(SHELL_VALUES[c])),
    };
    let command = match matches.occurrences("exec") {
        Some(commands) => Some(CommandSet::new(commands)),
        None => matches.occurrences("exec_batch").map(CommandSet::new_batch),
    }
    .transpose()
    .map_err(|message| matches.error(&message))?;
    let opts = Opts {
        exprs: matches
            .take("exprs")
            .map(|values| values.into_iter().filter_map(Value::text).collect()),
        max_depth: matches.parsed("max_depth"),
        min_depth: matches.parsed("min_depth"),
        exact_depth: matches.parsed("exact_depth"),
        exclude: matches.texts("exclude"),
        filetype: matches.take("filetype").map(|values| {
            values
                .into_iter()
                .filter_map(Value::choice)
                .map(|c| FILE_TYPE_VALUES[c])
                .collect()
        }),
        extensions: matches
            .take("extensions")
            .map(|values| values.into_iter().filter_map(Value::text).collect()),
        size: matches
            .texts("size")
            .iter()
            .filter_map(|text| SizeFilter::from_string(text).ok())
            .collect(),
        changed_within: matches.one("changed_within").and_then(Value::text),
        changed_before: matches.one("changed_before").and_then(Value::text),
        #[cfg(unix)]
        owner: matches
            .one("owner")
            .and_then(Value::text)
            .and_then(|text| OwnerFilter::from_string(&text).ok()),
        format: matches.one("format").and_then(Value::text),
        exec: Exec { command },
        batch_size: matches.parsed("batch_size").unwrap_or(0),
        ignore_file: matches.paths("ignore_file"),
        color: matches
            .one("color")
            .and_then(Value::choice)
            .map_or(ColorWhen::Auto, |c| COLOR_VALUES[c]),
        hyperlink: matches
            .one("hyperlink")
            .and_then(Value::choice)
            .map_or(HyperlinkWhen::Never, |c| HYPERLINK_VALUES[c]),
        ignore_contain: matches.texts("ignore_contain"),
        threads: matches.parsed::<NonZeroUsize>("threads"),
        max_buffer_time: matches.parsed("max_buffer_time").map(Duration::from_millis),
        max_results: matches.parsed("max_results"),
        base_directory: matches.one("base_directory").and_then(Value::path),
        pattern: matches
            .one("pattern")
            .and_then(Value::text)
            .unwrap_or_default(),
        path_separator: matches.one("path_separator").and_then(Value::text),
        path: matches.paths("path"),
        search_path: matches.paths("search_path"),
        strip_cwd_prefix: matches
            .one("strip_cwd_prefix")
            .and_then(Value::choice)
            .map(|c| STRIP_CWD_VALUES[c]),
        rg_alias_hidden_ignore: matches
            .one("rg_alias_hidden_ignore")
            .and_then(|value| value.count())
            .unwrap_or(0),
        flags: Flags(flags),
    };
    Ok((opts, shell))
}
