//! Console messages with a level: errors, warnings, plain lines and echoed console input.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Warning,
    Error,
    /// A line typed into the dev console, echoed.
    Input,
}

/// One console line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Msg {
    pub level: Level,
    pub text: String,
}

impl Msg {
    pub fn new(level: Level, text: impl Into<String>) -> Msg {
        Msg { level, text: text.into() }
    }

    pub fn info(text: impl Into<String>) -> Msg {
        Msg::new(Level::Info, text)
    }

    pub fn warning(text: impl Into<String>) -> Msg {
        Msg::new(Level::Warning, text)
    }

    pub fn error(text: impl Into<String>) -> Msg {
        Msg::new(Level::Error, text)
    }

    pub fn is_error(&self) -> bool {
        self.level == Level::Error
    }
}

/// A plain line.
impl From<String> for Msg {
    fn from(text: String) -> Msg {
        Msg::info(text)
    }
}

impl From<&str> for Msg {
    fn from(text: &str) -> Msg {
        Msg::info(text)
    }
}

/// As shown in the console and on stderr: "error: …", "warning: …", "> …" or the bare text.
impl fmt::Display for Msg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.level {
            Level::Info => f.write_str(&self.text),
            Level::Warning => write!(f, "warning: {}", self.text),
            Level::Error => write!(f, "error: {}", self.text),
            Level::Input => write!(f, "> {}", self.text),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_with_level_prefix() {
        assert_eq!(Msg::error("boom").to_string(), "error: boom");
        assert_eq!(Msg::warning("hm").to_string(), "warning: hm");
        assert_eq!(Msg::from("plain").to_string(), "plain");
        assert_eq!(Msg::new(Level::Input, "1 + 2").to_string(), "> 1 + 2");
    }
}
