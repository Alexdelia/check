use std::ffi::OsString;
use std::path::PathBuf;

use crate::used_name::{NameKind, UsedName};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ChangedName {
	Address(OsString),
	Path(PathBuf),
	Program(OsString),
	Repository,
}

impl From<UsedName> for ChangedName {
	fn from(name: UsedName) -> Self {
		match name.kind {
			NameKind::Address => Self::Address(name.path.into_os_string()),
			NameKind::Path | NameKind::Target => Self::Path(name.path),
			NameKind::Program => Self::Program(name.path.into_os_string()),
		}
	}
}
