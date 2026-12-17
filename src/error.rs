// SPDX-License-Identifier: Apache-2.0
use std::fmt;

#[derive(Debug, Clone)]
pub enum Error {
    Input(String),
    Adapter {
        source: String,
        line: usize,
        message: String,
    },
    Pricing(String),
    Config(String),
    Lookup(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn input(m: impl Into<String>) -> Self {
        Error::Input(m.into())
    }
    pub fn adapter(source: &str, line: usize, m: impl Into<String>) -> Self {
        Error::Adapter {
            source: source.to_string(),
            line,
            message: m.into(),
        }
    }
    pub fn pricing(m: impl Into<String>) -> Self {
        Error::Pricing(m.into())
    }
    pub fn config(m: impl Into<String>) -> Self {
        Error::Config(m.into())
    }
    pub fn lookup(m: impl Into<String>) -> Self {
        Error::Lookup(m.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Input(m) | Error::Pricing(m) | Error::Config(m) | Error::Lookup(m) => write!(f, "{m}"),
            Error::Adapter { source, line, message } => write!(f, "{source}:{line}: {message}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Input(e.to_string())
    }
}
