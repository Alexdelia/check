use std::ffi::OsString;
use std::fmt::{self, Display, Formatter};
use std::path::PathBuf;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Refused {
	Port(String),
	Socket(PathBuf),
}

impl Refused {
	#[must_use]
	pub fn address(&self) -> OsString {
		match self {
			Self::Port(address) => address.into(),
			Self::Socket(path) => path.into(),
		}
	}
}

impl Display for Refused {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		match self {
			Self::Port(address) => write!(f, "nobody answered it at {address}"),
			Self::Socket(path) => {
				write!(f, "nobody answered it at {path}", path = path.display())
			}
		}
	}
}
