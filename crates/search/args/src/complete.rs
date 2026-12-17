use std::env;
use std::fmt::Write as _;
use std::path::Path;

use crate::help::display;
use crate::spec::{Action, Choice, Command, Kind, Spec, choice};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shell {
    Bash,
    Elvish,
    Fish,
    Powershell,
    Zsh,
}

pub const SHELLS: &[Choice] = &[
    choice("bash", &[]),
    choice("elvish", &[]),
    choice("fish", &[]),
    choice("powershell", &[]),
    choice("zsh", &[]),
];

pub const SHELL_VALUES: [Shell; 5] = [
    Shell::Bash,
    Shell::Elvish,
    Shell::Fish,
    Shell::Powershell,
    Shell::Zsh,
];

impl Shell {
    #[must_use]
    pub fn from_env() -> Option<Shell> {
        let Some(path) = env::var_os("SHELL") else {
            return cfg!(windows).then_some(Shell::Powershell);
        };
        match Path::new(&path).file_stem()?.to_str()? {
            "bash" => Some(Shell::Bash),
            "zsh" => Some(Shell::Zsh),
            "fish" => Some(Shell::Fish),
            "elvish" => Some(Shell::Elvish),
            "powershell" | "powershell_ise" => Some(Shell::Powershell),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hint {
    Unknown,
    AnyPath,
}

struct Doc<'a> {
    cmd: &'static Command,
    name: &'a str,
}

impl Doc<'_> {
    fn help(&self, spec: &Spec) -> Option<String> {
        spec.help.map(|text| self.cmd.rename(text, self.name))
    }
}

#[must_use]
pub fn generate(cmd: &'static Command, shell: Shell, name: &str, bin_name: &str) -> String {
    let doc = Doc { cmd, name };
    match shell {
        Shell::Bash => bash(cmd, bin_name),
        Shell::Elvish => elvish(&doc, bin_name),
        Shell::Fish => fish(&doc, bin_name),
        Shell::Powershell => powershell(&doc, bin_name),
        Shell::Zsh => zsh(&doc, bin_name),
    }
}

fn opts(cmd: &'static Command) -> impl Iterator<Item = &'static Spec> {
    cmd.specs
        .iter()
        .filter(|spec| spec.takes_value() && !spec.is_positional())
}

fn flags(cmd: &'static Command) -> impl Iterator<Item = &'static Spec> {
    cmd.specs
        .iter()
        .filter(|spec| !spec.takes_value() && !spec.is_positional())
}

fn positionals(cmd: &'static Command) -> impl Iterator<Item = &'static Spec> {
    cmd.specs.iter().filter(|spec| spec.is_positional())
}

fn named(cmd: &'static Command) -> impl Iterator<Item = &'static Spec> {
    opts(cmd).chain(flags(cmd))
}

fn possible_values(spec: &Spec) -> Option<&'static [Choice]> {
    let choices = spec.choices();
    (!choices.is_empty()).then_some(choices)
}

fn hint(spec: &Spec) -> Hint {
    if spec.takes_value() && matches!(spec.kind, Kind::Path) {
        Hint::AnyPath
    } else {
        Hint::Unknown
    }
}

fn names(choices: &[Choice], sep: &str) -> String {
    choices
        .iter()
        .map(|choice| choice.name)
        .collect::<Vec<_>>()
        .join(sep)
}

fn bash(cmd: &'static Command, name: &str) -> String {
    format!(
        "_{name}() {{
    local i cur prev opts cmd
    COMPREPLY=()
    if [[ \"${{BASH_VERSINFO[0]}}\" -ge 4 ]]; then
        cur=\"$2\"
    else
        cur=\"${{COMP_WORDS[COMP_CWORD]}}\"
    fi
    prev=\"$3\"
    cmd=\"\"
    opts=\"\"

    for i in \"${{COMP_WORDS[@]:0:COMP_CWORD}}\"
    do
        case \"${{cmd}},${{i}}\" in
            \",$1\")
                cmd=\"{cmd}\"
                ;;
            *)
                ;;
        esac
    done

    case \"${{cmd}}\" in
        {cmd})
            opts=\"{opts}\"
            if [[ ${{cur}} == -* || ${{COMP_CWORD}} -eq 1 ]] ; then
                COMPREPLY=( $(compgen -W \"${{opts}}\" -- \"${{cur}}\") )
                return 0
            fi
            case \"${{prev}}\" in{details}
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W \"${{opts}}\" -- \"${{cur}}\") )
            return 0
            ;;
    esac
}}

if [[ \"${{BASH_VERSINFO[0]}}\" -eq 4 && \"${{BASH_VERSINFO[1]}}\" -ge 4 || \"${{BASH_VERSINFO[0]}}\" -gt 4 ]]; then
    complete -F _{name} -o nosort -o bashdefault -o default {name}
else
    complete -F _{name} -o bashdefault -o default {name}
fi
",
        cmd = name.replace('-', "__"),
        opts = bash_options(cmd),
        details = bash_details(cmd),
    )
}

fn bash_options(cmd: &'static Command) -> String {
    let mut opts = String::new();
    for short in cmd
        .specs
        .iter()
        .filter(|spec| !spec.is_positional())
        .filter_map(|spec| spec.short)
    {
        let _ = write!(opts, "-{short} ");
    }
    for long in cmd
        .specs
        .iter()
        .filter(|spec| !spec.is_positional())
        .filter_map(|spec| spec.long)
    {
        let _ = write!(opts, "--{long} ");
    }
    for pos in positionals(cmd) {
        match possible_values(pos) {
            Some(values) => {
                for value in values {
                    let _ = write!(opts, "{} ", value.name);
                }
            }
            None => {
                let _ = write!(opts, "{} ", display(pos));
            }
        }
    }
    opts.pop();
    opts
}

fn bash_details(cmd: &'static Command) -> String {
    let mut out = vec![String::new()];
    for o in opts(cmd) {
        let vals = bash_vals(o);
        let entry = |label: String| {
            [
                format!("{label})"),
                format!("COMPREPLY=({vals})"),
                "return 0".to_owned(),
                ";;".to_owned(),
            ]
            .join("\n                    ")
        };
        if let Some(long) = o.long {
            out.push(entry(format!("--{long}")));
        }
        if let Some(short) = o.short {
            out.push(entry(format!("-{short}")));
        }
    }
    out.join("\n                ")
}

fn bash_vals(o: &Spec) -> String {
    if let Some(values) = possible_values(o) {
        format!("$(compgen -W \"{}\" -- \"${{cur}}\")", names(values, " "))
    } else {
        String::from("$(compgen -f \"${cur}\")")
    }
}

fn elvish(doc: &Doc, name: &str) -> String {
    let tooltip = |spec: &Spec, data: String| match doc.help(spec) {
        Some(h) => h.replace('\n', " ").replace('\'', "''"),
        None => data,
    };
    let mut completions = String::new();
    for arg in named(doc.cmd) {
        if let Some(short) = arg.short {
            let tip = tooltip(arg, short.to_string());
            let _ = write!(completions, "\n            cand -{short} '{tip}'");
        }
        if let Some(long) = arg.long {
            let tip = tooltip(arg, long.to_owned());
            let _ = write!(completions, "\n            cand --{long} '{tip}'");
        }
    }
    format!(
        r"
use builtin;
use str;

set edit:completion:arg-completer[{name}] = {{|@words|
    fn spaces {{|n|
        builtin:repeat $n ' ' | str:join ''
    }}
    fn cand {{|text desc|
        edit:complex-candidate $text &display=$text' '(spaces (- 14 (wcswidth $text)))$desc
    }}
    var command = '{name}'
    for word $words[1..-1] {{
        if (str:has-prefix $word '-') {{
            break
        }}
        set command = $command';'$word
    }}
    var completions = [
        &'{name}'= {{{completions}
        }}
    ]
    $completions[$command]
}}
"
    )
}

fn powershell(doc: &Doc, name: &str) -> String {
    let tooltip = |spec: &Spec, data: String| {
        let text = doc.help(spec).unwrap_or_default();
        if text.is_empty() {
            data
        } else {
            text.replace('\n', " ")
                .replace('\'', "''")
                .replace('\u{2019}', "'\u{2019}")
        }
    };
    let preamble = "\n            [CompletionResult]::new(";
    let mut completions = String::new();
    for arg in named(doc.cmd) {
        if let Some(s) = arg.short {
            let tip = tooltip(arg, s.to_string());
            let pad = if s.is_uppercase() { " " } else { "" };
            let _ = write!(
                completions,
                "{preamble}'-{s}', '-{s}{pad}', [CompletionResultType]::ParameterName, '{tip}')"
            );
        }
        if let Some(l) = arg.long {
            let tip = tooltip(arg, l.to_owned());
            let _ = write!(
                completions,
                "{preamble}'--{l}', '--{l}', [CompletionResultType]::ParameterName, '{tip}')"
            );
        }
    }
    format!(
        r#"
using namespace System.Management.Automation
using namespace System.Management.Automation.Language

Register-ArgumentCompleter -Native -CommandName '{name}' -ScriptBlock {{
    param($wordToComplete, $commandAst, $cursorPosition)

    $commandElements = $commandAst.CommandElements
    $command = @(
        '{name}'
        for ($i = 1; $i -lt $commandElements.Count; $i++) {{
            $element = $commandElements[$i]
            if ($element -isnot [StringConstantExpressionAst] -or
                $element.StringConstantType -ne [StringConstantType]::BareWord -or
                $element.Value.StartsWith('-') -or
                $element.Value -eq $wordToComplete) {{
                break
        }}
        $element.Value
    }}) -join ';'

    $completions = @(switch ($command) {{
        '{name}' {{{completions}
            break
        }}
    }})

    $completions.Where{{ $_.CompletionText -like "$wordToComplete*" }} |
        Sort-Object -Property ListItemText
}}
"#
    )
}

fn fish_escape(text: &str, comma: bool) -> String {
    let text = text.replace('\\', "\\\\").replace('\'', "\\'");
    if comma {
        text.replace(',', "\\,")
    } else {
        text
    }
}

fn fish_help(help: &str) -> String {
    fish_escape(&help.replace('\n', " "), false)
}

fn fish(doc: &Doc, name: &str) -> String {
    let mut out = String::new();
    for arg in named(doc.cmd) {
        let _ = write!(out, "complete -c {name}");
        if let Some(short) = arg.short {
            let _ = write!(out, " -s {short}");
        }
        if let Some(long) = arg.long {
            let _ = write!(out, " -l {}", fish_escape(long, false));
        }
        if let Some(help) = doc.help(arg) {
            let _ = write!(out, " -d '{}'", fish_help(&help));
        }
        out.push_str(&fish_values(arg));
        out.push('\n');
    }
    out
}

fn fish_values(arg: &Spec) -> String {
    if !arg.takes_value() {
        return String::new();
    }
    if let Some(values) = possible_values(arg) {
        return format!(
            " -r -f -a \"{}\"",
            values
                .iter()
                .map(|v| format!(
                    "{}\\t'{}'",
                    fish_escape(v.name, true),
                    fish_help(v.help.unwrap_or_default())
                ))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
    match hint(arg) {
        Hint::Unknown => " -r",
        Hint::AnyPath => " -r -F",
    }
    .to_owned()
}

fn zsh(doc: &Doc, name: &str) -> String {
    let mut segments = vec![String::from("_arguments \"${_arguments_options[@]}\" : \\")];
    segments.extend(
        [zsh_opts(doc), zsh_flags(doc), zsh_positionals(doc)]
            .into_iter()
            .filter(|s| !s.is_empty()),
    );
    segments.push(String::from("&& ret=0"));
    format!(
        "#compdef {name}

autoload -U is-at-least

_{name}() {{
    typeset -A opt_args
    typeset -a _arguments_options
    local ret=1

    if is-at-least 5.2; then
        _arguments_options=(-s -S -C)
    else
        _arguments_options=(-s -C)
    fi

    local context curcontext=\"$curcontext\" state line
    {args}
}}

(( $+functions[_{under}_commands] )) ||
_{under}_commands() {{
    local commands; commands=()
    _describe -t commands '{name} commands' commands \"$@\"
}}

if [ \"$funcstack[1]\" = \"_{name}\" ]; then
    _{name} \"$@\"
else
    compdef _{name} {name}
fi
",
        args = segments.join("\n"),
        under = name.replace(' ', "__"),
    )
}

fn zsh_escape_help(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('\'', "'\\''")
        .replace('[', "\\[")
        .replace(']', "\\]")
        .replace(':', "\\:")
        .replace('$', "\\$")
        .replace('`', "\\`")
        .replace('\n', " ")
}

fn zsh_escape_value(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('\'', "'\\''")
        .replace('[', "\\[")
        .replace(']', "\\]")
        .replace(':', "\\:")
        .replace('$', "\\$")
        .replace('`', "\\`")
        .replace('(', "\\(")
        .replace(')', "\\)")
        .replace(' ', "\\ ")
}

fn zsh_values(arg: &Spec) -> String {
    if let Some(values) = possible_values(arg) {
        if values.iter().any(|v| v.help.is_some()) {
            return format!(
                "(({}))",
                values
                    .iter()
                    .map(|v| format!(
                        r#"{}\:"{}""#,
                        zsh_escape_value(v.name),
                        zsh_escape_help(v.help.unwrap_or_default())
                    ))
                    .collect::<Vec<_>>()
                    .join("\n")
            );
        }
        return format!("({})", names(values, " "));
    }
    match hint(arg) {
        Hint::Unknown => "_default",
        Hint::AnyPath => "_files",
    }
    .to_owned()
}

fn zsh_conflicts(cmd: &Command, arg: &Spec) -> String {
    if arg.conflicts.is_empty() {
        return String::new();
    }
    let names: Vec<String> = arg
        .conflicts
        .iter()
        .map(|id| &cmd.specs[cmd.find(id)])
        .flat_map(|c| {
            c.short
                .map(|s| format!("-{s}"))
                .into_iter()
                .chain(c.long.map(|l| format!("--{l}")))
        })
        .collect();
    format!("({})", names.join(" "))
}

fn zsh_multiple(arg: &Spec) -> &'static str {
    if matches!(arg.action, Action::Count | Action::Append) {
        "*"
    } else {
        ""
    }
}

fn zsh_opts(doc: &Doc) -> String {
    let mut ret = vec![];
    for o in opts(doc.cmd) {
        let help = zsh_escape_help(&doc.help(o).unwrap_or_default());
        let conflicts = zsh_conflicts(doc.cmd, o);
        let multiple = zsh_multiple(o);
        let vc = format!(":{}:{}", o.value, zsh_values(o));
        let vc = match o.min {
            0 => format!(":{vc}"),
            min => vc.repeat(min),
        };
        if let Some(short) = o.short {
            ret.push(format!("'{conflicts}{multiple}-{short}+[{help}]{vc}' \\"));
        }
        if let Some(long) = o.long {
            ret.push(format!("'{conflicts}{multiple}--{long}=[{help}]{vc}' \\"));
        }
    }
    ret.join("\n")
}

fn zsh_flags(doc: &Doc) -> String {
    let mut ret = vec![];
    for f in flags(doc.cmd) {
        let help = zsh_escape_help(&doc.help(f).unwrap_or_default());
        let conflicts = zsh_conflicts(doc.cmd, f);
        let multiple = zsh_multiple(f);
        if let Some(short) = f.short {
            ret.push(format!("'{conflicts}{multiple}-{short}[{help}]' \\"));
        }
        if let Some(long) = f.long {
            ret.push(format!("'{conflicts}{multiple}--{long}[{help}]' \\"));
        }
    }
    ret.join("\n")
}

fn zsh_positionals(doc: &Doc) -> String {
    let mut ret = vec![];
    for arg in positionals(doc.cmd) {
        let help = doc
            .help(arg)
            .map_or_else(String::new, |h| format!(" -- {h}"))
            .replace('[', "\\[")
            .replace(']', "\\]")
            .replace('\'', "'\\''")
            .replace(':', "\\:");
        ret.push(format!("':{}{help}:{}' \\", arg.id, zsh_values(arg)));
    }
    ret.join("\n")
}
