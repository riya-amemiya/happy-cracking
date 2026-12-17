use std::any::Any;
use std::borrow::Cow;
use std::error::Error as StdError;
use std::fmt;
use std::io;
use std::iter;
use std::num::{ParseFloatError, ParseIntError};
use std::str::Utf8Error;
use std::string::FromUtf8Error;

#[cfg(test)]
mod tests;

pub type Result<T, E = Error> = std::result::Result<T, E>;

pub struct Error(Box<Inner>);

struct Inner {
    context: Option<Cow<'static, str>>,
    outer: Vec<Cow<'static, str>>,
    source: Source,
}

enum Source {
    Message(Message),
    Io(io::Error),
    Int(ParseIntError),
    Float(ParseFloatError),
    Utf8(Utf8Error),
    Text(FromUtf8Error),
    Other(Box<dyn StdError + Send + Sync + 'static>),
}

struct Message(Cow<'static, str>);

impl fmt::Debug for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Display for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl StdError for Message {}

impl Source {
    fn cause(&self) -> &(dyn StdError + 'static) {
        match self {
            Self::Message(message) => message,
            Self::Io(error) => error,
            Self::Int(error) => error,
            Self::Float(error) => error,
            Self::Utf8(error) => error,
            Self::Text(error) => error,
            Self::Other(error) => error.as_ref(),
        }
    }
}

fn known<E: 'static, T: 'static>(slot: &mut Option<E>) -> Option<T> {
    (slot as &mut dyn Any)
        .downcast_mut::<Option<T>>()
        .and_then(Option::take)
}

impl Error {
    #[inline]
    #[must_use]
    pub fn msg(arguments: fmt::Arguments<'_>) -> Self {
        arguments
            .as_str()
            .map_or_else(|| Self::formatted(arguments), Self::said)
    }

    #[must_use]
    pub fn root_cause(&self) -> &(dyn StdError + 'static) {
        let first = self.0.source.cause();
        iter::successors(Some(first), |&cause| cause.source())
            .last()
            .unwrap_or(first)
    }

    #[must_use]
    pub fn downcast_ref<T: StdError + 'static>(&self) -> Option<&T> {
        self.0.source.cause().downcast_ref::<T>()
    }

    #[must_use]
    pub fn context<C: Into<Cow<'static, str>>>(self, context: C) -> Self {
        self.wrap(context.into())
    }

    #[inline]
    fn new(source: Source, context: Option<Cow<'static, str>>) -> Self {
        Self(Box::new(Inner {
            context,
            outer: Vec::new(),
            source,
        }))
    }

    #[cold]
    fn said<C: Into<Cow<'static, str>>>(text: C) -> Self {
        Self::new(Source::Message(Message(text.into())), None)
    }

    #[cold]
    fn formatted(arguments: fmt::Arguments<'_>) -> Self {
        Self::said(fmt::format(arguments))
    }

    #[cold]
    fn wrap(mut self, context: Cow<'static, str>) -> Self {
        if self.0.context.is_none() {
            self.0.context = Some(context);
        } else {
            self.0.outer.push(context);
        }
        self
    }

    fn chain(&self) -> Vec<String> {
        self.0
            .outer
            .iter()
            .rev()
            .chain(&self.0.context)
            .map(ToString::to_string)
            .chain(
                iter::successors(Some(self.0.source.cause()), |&cause| cause.source())
                    .map(ToString::to_string),
            )
            .collect()
    }
}

impl Source {
    #[inline]
    fn of<E: StdError + Send + Sync + 'static>(error: E) -> Self {
        let mut slot = Some(error);
        if let Some(error) = known::<E, io::Error>(&mut slot) {
            return Self::Io(error);
        }
        if let Some(error) = known::<E, ParseIntError>(&mut slot) {
            return Self::Int(error);
        }
        if let Some(error) = known::<E, ParseFloatError>(&mut slot) {
            return Self::Float(error);
        }
        if let Some(error) = known::<E, Utf8Error>(&mut slot) {
            return Self::Utf8(error);
        }
        if let Some(error) = known::<E, FromUtf8Error>(&mut slot) {
            return Self::Text(error);
        }
        match slot {
            Some(error) => Self::Other(Box::new(error)),
            None => Self::Message(Message(Cow::Borrowed(""))),
        }
    }
}

impl<E: StdError + Send + Sync + 'static> From<E> for Error {
    #[cold]
    fn from(error: E) -> Self {
        Self::new(Source::of(error), None)
    }
}

mod sealed {
    use std::borrow::Cow;

    use super::Error;

    pub trait Wrap {
        fn over<C: Into<Cow<'static, str>>>(self, context: C) -> Error;
    }
}

impl<E: StdError + Send + Sync + 'static> sealed::Wrap for E {
    #[cold]
    fn over<C: Into<Cow<'static, str>>>(self, context: C) -> Error {
        Error::new(Source::of(self), Some(context.into()))
    }
}

impl sealed::Wrap for Error {
    #[cold]
    fn over<C: Into<Cow<'static, str>>>(self, context: C) -> Error {
        self.wrap(context.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if f.alternate() {
            f.write_str(&self.chain().join(": "))
        } else if let Some(context) = self.0.outer.last().or(self.0.context.as_ref()) {
            f.write_str(context)
        } else {
            write!(f, "{}", self.0.source.cause())
        }
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let chain = self.chain();
        let Some((head, causes)) = chain.split_first() else {
            return Ok(());
        };
        f.write_str(head)?;
        if causes.is_empty() {
            return Ok(());
        }
        f.write_str("\n\nCaused by:")?;
        let numbered = causes.len() > 1;
        causes.iter().enumerate().try_for_each(|(index, cause)| {
            let (first, rest) = if numbered {
                (format!("{index:>5}: "), "\n       ")
            } else {
                ("    ".to_owned(), "\n    ")
            };
            write!(f, "\n{first}{}", cause.replace('\n', rest))
        })
    }
}

pub trait Context<T> {
    fn context<C: Into<Cow<'static, str>>>(self, context: C) -> Result<T>;

    fn with_context<C: Into<Cow<'static, str>>, F: FnOnce() -> C>(self, context: F) -> Result<T>;
}

impl<T, E: sealed::Wrap> Context<T> for std::result::Result<T, E> {
    fn context<C: Into<Cow<'static, str>>>(self, context: C) -> Result<T> {
        match self {
            Ok(value) => Ok(value),
            Err(error) => Err(error.over(context)),
        }
    }

    fn with_context<C: Into<Cow<'static, str>>, F: FnOnce() -> C>(self, context: F) -> Result<T> {
        match self {
            Ok(value) => Ok(value),
            Err(error) => Err(error.over(context())),
        }
    }
}

impl<T> Context<T> for Option<T> {
    fn context<C: Into<Cow<'static, str>>>(self, context: C) -> Result<T> {
        match self {
            Some(value) => Ok(value),
            None => Err(Error::said(context)),
        }
    }

    fn with_context<C: Into<Cow<'static, str>>, F: FnOnce() -> C>(self, context: F) -> Result<T> {
        match self {
            Some(value) => Ok(value),
            None => Err(Error::said(context())),
        }
    }
}

#[macro_export]
macro_rules! err {
    ($($arg:tt)*) => {
        $crate::Error::msg(::std::format_args!($($arg)*))
    };
}

#[macro_export]
macro_rules! bail {
    ($($arg:tt)*) => {
        return ::std::result::Result::Err($crate::err!($($arg)*))
    };
}
