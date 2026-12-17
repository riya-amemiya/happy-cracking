use std::borrow::Cow;
use std::ffi::{OsStr, OsString};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token<'a> {
    Short(char),
    Long(&'a str),
    Value(&'a OsStr),
}

#[derive(Clone, Copy)]
enum State<'a> {
    Cluster(&'a [u8]),
    Attached(&'a [u8]),
}

pub struct Reader<'a> {
    args: &'a [OsString],
    next: usize,
    state: State<'a>,
    trailing: bool,
}

#[cfg(unix)]
fn os(bytes: &[u8]) -> Cow<'_, OsStr> {
    use std::os::unix::ffi::OsStrExt;
    Cow::Borrowed(OsStr::from_bytes(bytes))
}

#[cfg(not(unix))]
fn os(bytes: &[u8]) -> Cow<'_, OsStr> {
    match String::from_utf8_lossy(bytes) {
        Cow::Borrowed(text) => Cow::Borrowed(OsStr::new(text)),
        Cow::Owned(text) => Cow::Owned(OsString::from(text)),
    }
}

impl<'a> Reader<'a> {
    #[must_use]
    pub const fn new(args: &'a [OsString]) -> Self {
        Self {
            args,
            next: 0,
            state: State::Cluster(&[]),
            trailing: false,
        }
    }

    #[must_use]
    pub fn word(&self) -> Option<&'a OsStr> {
        self.args
            .get(self.next.checked_sub(1)?)
            .map(OsString::as_os_str)
    }

    pub fn value(&mut self) -> Option<Cow<'a, OsStr>> {
        self.attached().or_else(|| self.take().map(Cow::Borrowed))
    }

    pub fn attached(&mut self) -> Option<Cow<'a, OsStr>> {
        match std::mem::replace(&mut self.state, State::Cluster(&[])) {
            State::Attached(value) => Some(os(value)),
            State::Cluster([]) => None,
            State::Cluster(rest) => Some(os(rest.strip_prefix(b"=").unwrap_or(rest))),
        }
    }

    pub fn rest(&mut self) -> &'a [OsString] {
        self.state = State::Cluster(&[]);
        self.args
            .get(std::mem::replace(&mut self.next, self.args.len())..)
            .unwrap_or_default()
    }

    fn take(&mut self) -> Option<&'a OsStr> {
        let arg = self.args.get(self.next)?;
        self.next += 1;
        Some(arg)
    }

    fn long(&mut self, arg: &'a OsStr, long: &'a [u8]) -> Result<Token<'a>, &'a OsStr> {
        let (name, attached) = match long.iter().position(|&byte| byte == b'=') {
            Some(at) => (&long[..at], Some(&long[at + 1..])),
            None => (long, None),
        };
        let name = str::from_utf8(name).map_err(|_| arg)?;
        if let Some(value) = attached {
            self.state = State::Attached(value);
        }
        Ok(Token::Long(name))
    }

    fn short(&mut self, cluster: &'a [u8]) -> Option<Result<Token<'a>, &'a OsStr>> {
        let Some(letter) = cluster
            .utf8_chunks()
            .next()
            .and_then(|chunk| chunk.valid().chars().next())
        else {
            return self.word().map(Err);
        };
        self.state = State::Cluster(&cluster[letter.len_utf8()..]);
        Some(Ok(Token::Short(letter)))
    }
}

impl<'a> Iterator for Reader<'a> {
    type Item = Result<Token<'a>, &'a OsStr>;

    fn next(&mut self) -> Option<Self::Item> {
        match std::mem::replace(&mut self.state, State::Cluster(&[])) {
            State::Attached(_) => return self.word().map(Err),
            State::Cluster([]) => {}
            State::Cluster(rest) => return self.short(rest),
        }
        let arg = self.take()?;
        if self.trailing {
            return Some(Ok(Token::Value(arg)));
        }
        match arg.as_encoded_bytes() {
            b"--" => {
                self.trailing = true;
                self.take().map(|arg| Ok(Token::Value(arg)))
            }
            [b'-', b'-', long @ ..] => Some(self.long(arg, long)),
            [b'-', cluster @ ..] if !cluster.is_empty() => self.short(cluster),
            _ => Some(Ok(Token::Value(arg))),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;
    use std::ffi::{OsStr, OsString};

    use super::{Reader, Token};

    fn words(words: &[&str]) -> Vec<OsString> {
        words.iter().map(OsString::from).collect()
    }

    fn value(text: &str) -> Option<Result<Token<'_>, &OsStr>> {
        Some(Ok(Token::Value(OsStr::new(text))))
    }

    fn text(text: &str) -> Option<Cow<'_, OsStr>> {
        Some(Cow::Borrowed(OsStr::new(text)))
    }

    #[test]
    fn no_arguments_yield_no_token() {
        assert_eq!(Reader::new(&[]).next(), None);
    }

    #[test]
    fn a_plain_word_is_a_value() {
        let args = words(&["flag.txt"]);
        let mut reader = Reader::new(&args);
        assert_eq!(reader.next(), value("flag.txt"));
        assert_eq!(reader.next(), None);
    }

    #[test]
    fn a_long_option_yields_its_name() {
        let args = words(&["--ignore-case"]);
        let mut reader = Reader::new(&args);
        assert_eq!(reader.next(), Some(Ok(Token::Long("ignore-case"))));
        assert_eq!(reader.next(), None);
    }

    #[test]
    fn a_short_cluster_yields_each_letter() {
        let args = words(&["-iF"]);
        let mut reader = Reader::new(&args);
        assert_eq!(reader.next(), Some(Ok(Token::Short('i'))));
        assert_eq!(reader.next(), Some(Ok(Token::Short('F'))));
        assert_eq!(reader.next(), None);
    }

    #[test]
    fn a_short_option_outside_ascii_is_one_token() {
        let args = words(&["-\u{e9}x"]);
        let mut reader = Reader::new(&args);
        assert_eq!(reader.next(), Some(Ok(Token::Short('\u{e9}'))));
        assert_eq!(reader.next(), Some(Ok(Token::Short('x'))));
    }

    #[test]
    fn a_single_dash_is_a_value() {
        let args = words(&["-"]);
        assert_eq!(Reader::new(&args).next(), value("-"));
    }

    #[test]
    fn the_words_after_a_double_dash_are_values() {
        let args = words(&["--", "-x", "--name", "--"]);
        let mut reader = Reader::new(&args);
        assert_eq!(reader.next(), value("-x"));
        assert_eq!(reader.next(), value("--name"));
        assert_eq!(reader.next(), value("--"));
        assert_eq!(reader.next(), None);
    }

    #[test]
    fn a_double_dash_at_the_end_yields_no_token() {
        let args = words(&["--"]);
        assert_eq!(Reader::new(&args).next(), None);
    }

    #[test]
    fn value_takes_the_text_after_the_equals_sign_of_a_long_option() {
        let args = words(&["--shift=3", "abc"]);
        let mut reader = Reader::new(&args);
        assert_eq!(reader.next(), Some(Ok(Token::Long("shift"))));
        assert_eq!(reader.value(), text("3"));
        assert_eq!(reader.next(), value("abc"));
    }

    #[test]
    fn value_takes_the_argument_after_a_long_option() {
        let args = words(&["--shift", "3", "abc"]);
        let mut reader = Reader::new(&args);
        assert_eq!(reader.next(), Some(Ok(Token::Long("shift"))));
        assert_eq!(reader.value(), text("3"));
        assert_eq!(reader.next(), value("abc"));
    }

    #[test]
    fn value_takes_the_rest_of_a_short_cluster() {
        let args = words(&["-is3", "abc"]);
        let mut reader = Reader::new(&args);
        assert_eq!(reader.next(), Some(Ok(Token::Short('i'))));
        assert_eq!(reader.next(), Some(Ok(Token::Short('s'))));
        assert_eq!(reader.value(), text("3"));
        assert_eq!(reader.next(), value("abc"));
    }

    #[test]
    fn value_drops_the_equals_sign_after_a_short_option() {
        let args = words(&["-s=3"]);
        let mut reader = Reader::new(&args);
        assert_eq!(reader.next(), Some(Ok(Token::Short('s'))));
        assert_eq!(reader.value(), text("3"));
        assert_eq!(reader.next(), None);
    }

    #[test]
    fn value_takes_the_argument_after_a_short_option() {
        let args = words(&["-s", "3"]);
        let mut reader = Reader::new(&args);
        assert_eq!(reader.next(), Some(Ok(Token::Short('s'))));
        assert_eq!(reader.value(), text("3"));
        assert_eq!(reader.next(), None);
    }

    #[test]
    fn value_takes_a_next_argument_that_starts_with_a_dash() {
        let args = words(&["--shift", "-3"]);
        let mut reader = Reader::new(&args);
        assert_eq!(reader.next(), Some(Ok(Token::Long("shift"))));
        assert_eq!(reader.value(), text("-3"));
        assert_eq!(reader.next(), None);
    }

    #[test]
    fn value_is_none_when_no_argument_is_left() {
        let args = words(&["--shift"]);
        let mut reader = Reader::new(&args);
        assert_eq!(reader.next(), Some(Ok(Token::Long("shift"))));
        assert_eq!(reader.value(), None);
    }

    #[test]
    fn attached_takes_the_text_after_the_equals_sign() {
        let args = words(&["--color=always"]);
        let mut reader = Reader::new(&args);
        assert_eq!(reader.next(), Some(Ok(Token::Long("color"))));
        assert_eq!(reader.attached(), text("always"));
        assert_eq!(reader.next(), None);
    }

    #[test]
    fn attached_is_empty_after_a_bare_equals_sign() {
        let args = words(&["--color="]);
        let mut reader = Reader::new(&args);
        assert_eq!(reader.next(), Some(Ok(Token::Long("color"))));
        assert_eq!(reader.attached(), text(""));
    }

    #[test]
    fn attached_takes_the_rest_of_a_short_cluster() {
        let args = words(&["-calways"]);
        let mut reader = Reader::new(&args);
        assert_eq!(reader.next(), Some(Ok(Token::Short('c'))));
        assert_eq!(reader.attached(), text("always"));
        assert_eq!(reader.next(), None);
    }

    #[test]
    fn attached_leaves_the_next_argument() {
        let args = words(&["--color", "always"]);
        let mut reader = Reader::new(&args);
        assert_eq!(reader.next(), Some(Ok(Token::Long("color"))));
        assert_eq!(reader.attached(), None);
        assert_eq!(reader.next(), value("always"));
    }

    #[test]
    fn a_value_that_nothing_took_from_a_long_option_is_an_error() {
        let args = words(&["--help=1"]);
        let mut reader = Reader::new(&args);
        assert_eq!(reader.next(), Some(Ok(Token::Long("help"))));
        assert_eq!(reader.next(), Some(Err(OsStr::new("--help=1"))));
    }

    #[test]
    fn the_tokens_go_on_after_an_error() {
        let args = words(&["--help=1", "abc"]);
        let mut reader = Reader::new(&args);
        assert_eq!(reader.nth(1), Some(Err(OsStr::new("--help=1"))));
        assert_eq!(reader.next(), value("abc"));
    }

    #[test]
    fn rest_returns_the_arguments_that_are_left() {
        let args = words(&["flag", "-x", "--", "end"]);
        let mut reader = Reader::new(&args);
        assert_eq!(reader.next(), value("flag"));
        assert_eq!(reader.rest(), words(&["-x", "--", "end"]));
    }

    #[test]
    fn rest_ends_the_tokens() {
        let args = words(&["flag", "-x"]);
        let mut reader = Reader::new(&args);
        assert_eq!(reader.rest(), words(&["flag", "-x"]));
        assert_eq!(reader.next(), None);
        assert!(reader.rest().is_empty());
    }

    #[test]
    fn rest_drops_what_is_left_of_a_short_cluster() {
        let args = words(&["-ix", "end"]);
        let mut reader = Reader::new(&args);
        assert_eq!(reader.next(), Some(Ok(Token::Short('i'))));
        assert_eq!(reader.rest(), words(&["end"]));
        assert_eq!(reader.next(), None);
    }

    #[test]
    fn word_is_the_argument_of_the_last_token() {
        let args = words(&["-ix", "--shift=3"]);
        let mut reader = Reader::new(&args);
        assert_eq!(reader.nth(1), Some(Ok(Token::Short('x'))));
        assert_eq!(reader.word(), Some(OsStr::new("-ix")));
        assert_eq!(reader.next(), Some(Ok(Token::Long("shift"))));
        assert_eq!(reader.word(), Some(OsStr::new("--shift=3")));
    }

    #[test]
    fn word_is_none_before_the_first_token() {
        let args = words(&["-i"]);
        assert_eq!(Reader::new(&args).word(), None);
    }

    #[cfg(unix)]
    fn bytes(bytes: &[u8]) -> Vec<OsString> {
        use std::os::unix::ffi::OsStringExt;
        vec![OsString::from_vec(bytes.to_vec())]
    }

    #[cfg(unix)]
    #[test]
    fn a_long_name_that_is_not_utf8_is_an_error() {
        let args = bytes(b"--na\xffme=3");
        let mut reader = Reader::new(&args);
        assert_eq!(reader.next(), Some(Err(args[0].as_os_str())));
        assert_eq!(reader.next(), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_short_option_that_is_not_utf8_is_an_error() {
        let args = bytes(b"-i\xffx");
        let mut reader = Reader::new(&args);
        assert_eq!(reader.next(), Some(Ok(Token::Short('i'))));
        assert_eq!(reader.next(), Some(Err(args[0].as_os_str())));
        assert_eq!(reader.next(), None);
    }

    #[cfg(unix)]
    #[test]
    fn value_keeps_bytes_that_are_not_utf8() {
        use std::os::unix::ffi::OsStrExt;
        let args = bytes(b"--name=\xff");
        let mut reader = Reader::new(&args);
        assert_eq!(reader.next(), Some(Ok(Token::Long("name"))));
        assert_eq!(
            reader.value(),
            Some(Cow::Borrowed(OsStr::from_bytes(b"\xff")))
        );
    }
}
