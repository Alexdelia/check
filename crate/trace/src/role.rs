use std::ffi::OsString;
use std::path::PathBuf;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Role {
	Environment(PathBuf),
	Foreign(PathBuf),
	Never,
	OwnWriteNever(PathBuf),
	Program(OsString),
	Repository,
	Target(PathBuf),
	Tree { id: Option<String>, path: PathBuf },
}
