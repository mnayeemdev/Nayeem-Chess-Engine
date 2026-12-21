// Nayeem Chess Engine, Rust port. Derived from Stockfish.
// Copyright (C) 2004-2026 The Stockfish developers (see AUTHORS file)
// Copyright (C) 2026 Mohamed Nayeem
// Licensed under the GNU General Public License, version 3 or later. See Copying.txt.

//! The options that the user can change with "setoption".

use std::fmt;

enum Kind {
    Check { default: bool, value: bool },
    Spin { default: i64, min: i64, max: i64, value: i64 },
    Text { default: String, value: String },
    Button,
}

struct Entry {
    name: &'static str,
    kind: Kind,
}

/// A list in the order in which the options are shown. Names are compared
/// without regard to case.
#[derive(Default)]
pub struct Options {
    entries: Vec<Entry>,
}

/// The result of setting an option.
#[derive(Debug, PartialEq, Eq)]
pub enum Change {
    /// The option with this name was set, possibly to the same value.
    Set(&'static str),
    /// The value is not allowed.
    Ignored,
    Unknown,
}

impl Options {
    pub fn check(&mut self, name: &'static str, default: bool) {
        self.entries.push(Entry { name, kind: Kind::Check { default, value: default } });
    }
    pub fn spin(&mut self, name: &'static str, default: i64, min: i64, max: i64) {
        self.entries.push(Entry { name, kind: Kind::Spin { default, min, max, value: default } });
    }
    pub fn text(&mut self, name: &'static str, default: &str) {
        let kind = Kind::Text { default: default.into(), value: default.into() };
        self.entries.push(Entry { name, kind });
    }
    pub fn button(&mut self, name: &'static str) {
        self.entries.push(Entry { name, kind: Kind::Button });
    }

    /// Sets an option to a value given as text. Values that are not allowed are
    /// ignored, like the UCI protocol demands.
    pub fn set(&mut self, name: &str, text: &str) -> Change {
        let Some(entry) = self.entries.iter_mut().find(|e| e.name.eq_ignore_ascii_case(name))
        else {
            return Change::Unknown;
        };
        match &mut entry.kind {
            Kind::Check { value, .. } => match text {
                "true" => *value = true,
                "false" => *value = false,
                _ => return Change::Ignored,
            },
            Kind::Spin { min, max, value, .. } => match text.parse() {
                Ok(n) if (*min..=*max).contains(&n) => *value = n,
                _ => return Change::Ignored,
            },
            Kind::Text { value, .. } => {
                *value = if text == "<empty>" { String::new() } else { text.into() };
            }
            Kind::Button => {}
        }
        Change::Set(entry.name)
    }

    fn get(&self, name: &str) -> &Kind {
        match self.entries.iter().find(|e| e.name == name) {
            Some(entry) => &entry.kind,
            None => panic!("no option {name}"),
        }
    }
    pub fn is_set(&self, name: &str) -> bool {
        matches!(self.get(name), Kind::Check { value: true, .. })
    }
    pub fn number(&self, name: &str) -> i64 {
        match self.get(name) {
            Kind::Spin { value, .. } => *value,
            _ => panic!("{name} is not a number"),
        }
    }
    pub fn string(&self, name: &str) -> &str {
        match self.get(name) {
            Kind::Text { value, .. } => value,
            _ => panic!("{name} is not a text"),
        }
    }
}

impl fmt::Display for Options {
    /// The reply to the command "uci".
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for Entry { name, kind } in &self.entries {
            write!(f, "\noption name {name} type ")?;
            match kind {
                Kind::Check { default, .. } => write!(f, "check default {default}")?,
                Kind::Spin { default, min, max, .. } => {
                    write!(f, "spin default {default} min {min} max {max}")?;
                }
                Kind::Text { default, .. } => {
                    let shown = if default.is_empty() { "<empty>" } else { default };
                    write!(f, "string default {shown}")?;
                }
                Kind::Button => write!(f, "button")?,
            }
        }
        Ok(())
    }
}
