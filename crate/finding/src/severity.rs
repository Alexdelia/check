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
	pub(crate) fn from_word(word: &str) -> Option<Self> {
		match word.to_ascii_lowercase().as_str() {
			"critical" | "deny" | "e" | "err" | "error" | "fatal" | "fatal error" | "high" => {
				Some(Self::Error)
			}
			"help" | "hint" | "i" | "info" | "information" | "low" | "n" | "none" | "note"
			| "notice" | "style" => Some(Self::Info),
			"medium" | "w" | "warn" | "warning" => Some(Self::Warning),
			_ => None,
		}
	}
}
