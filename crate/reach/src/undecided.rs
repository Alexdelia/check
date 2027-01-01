use std::error::Error;
use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Undecided {
	Ambiguous(String),
	NoNameTable,
	NoStart,
	OtherProgram,
	Rewired(String),
	StartCode(String),
	TooLarge,
	UnknownFile(String),
	UnknownFunction(String),
}

impl Error for Undecided {}

impl fmt::Display for Undecided {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			Self::Ambiguous(name) => {
				write!(f, "the program does not tell which `{name}` it holds")
			}
			Self::NoNameTable => f.write_str("the program holds no names of functions"),
			Self::NoStart => f.write_str("the program has no `main`"),
			Self::OtherProgram => f.write_str("the program is not the one of this link"),
			Self::Rewired(argument) => {
				write!(f, "the linker argument `{argument}` can exchange functions")
			}
			Self::StartCode(section) => {
				write!(f, "a linked file adds code to the section `{section}`")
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
