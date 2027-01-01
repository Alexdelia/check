use std::fmt::{self, Display, Formatter};
use std::path::PathBuf;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Refused {
	Port(String),
	Socket(PathBuf),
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
