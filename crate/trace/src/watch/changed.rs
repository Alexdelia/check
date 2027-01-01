use std::path::PathBuf;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Changed {
	AnyPrivilege,
	AsyncRing(PathBuf),
	Listener,
	Privilege(PathBuf),
	Signal,
	Strict,
	Tracer,
}
