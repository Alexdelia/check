use serde::{Deserialize, Serialize};

#[derive(
	Clone, Copy, Debug, Default, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
	#[default]
	Error,
	Info,
	Warning,
}

impl Severity {
	pub(crate) fn from_long_word(word: &str) -> Option<Self> {
		match word.to_ascii_lowercase().as_str() {
			"critical" | "deny" | "err" | "error" | "fatal" | "fatal error" | "high" => {
				Some(Self::Error)
			}
			"convention" | "help" | "hint" | "info" | "information" | "low" | "none" | "note"
			| "notice" | "refactor" | "style" => Some(Self::Info),
			"medium" | "warn" | "warning" => Some(Self::Warning),
			_ => None,
		}
	}

	pub(crate) fn from_word(word: &str) -> Option<Self> {
		match word {
			"E" | "F" | "e" | "f" => Some(Self::Error),
			"C" | "I" | "N" | "R" | "c" | "i" | "n" | "r" => Some(Self::Info),
			"W" | "w" => Some(Self::Warning),
			_ => Self::from_long_word(word),
		}
	}
}
