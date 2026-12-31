use std::path::PathBuf;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Unseen {
	AsyncRing,
	Daemon(PathBuf),
	Network(String),
	NotFollowed(String),
	Repository(PathBuf),
}
