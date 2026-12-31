use std::error::Error;
use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Undecided {
	NoStart,
	Rewired(String),
	TooLarge,
	UnknownFile(String),
	UnknownFunction(String),
}

impl Error for Undecided {}

impl fmt::Display for Undecided {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			Self::NoStart => f.write_str("the program has no `main`"),
			Self::Rewired(argument) => {
				write!(f, "the linker argument `{argument}` can exchange functions")
			}
			Self::TooLarge => f.write_str("the program is too large"),
			Self::UnknownFile(path) => {
				write!(f, "the linked file `{path}` was not read")
			}
			Self::UnknownFunction(name) => {
				write!(f, "no linked file defines `{name}`")
			}
		}
	}
}
