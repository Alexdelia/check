use std::fmt::{self, Display, Formatter};
use std::path::PathBuf;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Unseen {
	AsyncRing,
	Daemon(PathBuf),
	Network(String),
	NotFollowed(String),
	Repository(PathBuf),
}

impl Display for Unseen {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		match self {
			Self::AsyncRing => f.write_str("it used io_uring, which hides what it reads"),
			Self::Daemon(path) => write!(f, "a service answered at {path}", path = path.display()),
			Self::Network(address) => write!(f, "it used the network, {address}"),
			Self::NotFollowed(cause) => write!(f, "it cannot be followed, {cause}"),
			Self::Repository(folder) => {
				write!(
					f,
					"it read the git state in {folder}",
					folder = folder.display()
				)
			}
		}
	}
}
