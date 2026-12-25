use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(from = "LiteralForm", into = "LiteralForm")]
pub(crate) struct Literal(Vec<u8>);

#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum LiteralForm {
	Byte(Vec<u8>),
	Text(String),
}

impl AsRef<[u8]> for Literal {
	fn as_ref(&self) -> &[u8] {
		&self.0
	}
}

impl From<&[u8]> for Literal {
	fn from(byte_list: &[u8]) -> Self {
		Self(byte_list.to_vec())
	}
}

impl From<Literal> for LiteralForm {
	fn from(literal: Literal) -> Self {
		String::from_utf8(literal.0).map_or_else(|error| Self::Byte(error.into_bytes()), Self::Text)
	}
}

impl From<LiteralForm> for Literal {
	fn from(form: LiteralForm) -> Self {
		match form {
			LiteralForm::Byte(byte_list) => Self(byte_list),
			LiteralForm::Text(text) => Self(text.into_bytes()),
		}
	}
}
