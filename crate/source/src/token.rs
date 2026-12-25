#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Token {
	Documentation(String),
	Literal(String),
	Sign(char),
	Word(String),
}

impl Token {
	pub(crate) const fn is_sign(&self, wanted: char) -> bool {
		matches!(self, Self::Sign(found) if *found == wanted)
	}

	pub(crate) fn is_word(&self, wanted: &str) -> bool {
		self.word() == Some(wanted)
	}

	pub(crate) fn literal(&self) -> Option<&str> {
		match self {
			Self::Literal(text) => Some(text),
			Self::Documentation(_) | Self::Sign(_) | Self::Word(_) => None,
		}
	}

	pub(crate) fn word(&self) -> Option<&str> {
		match self {
			Self::Word(text) => Some(text),
			Self::Documentation(_) | Self::Literal(_) | Self::Sign(_) => None,
		}
	}
}
