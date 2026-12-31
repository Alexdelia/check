use std::path::PathBuf;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Refused {
	Port(String),
	Socket(PathBuf),
}
