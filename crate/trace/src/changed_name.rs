use std::ffi::OsString;
use std::path::PathBuf;

use crate::Access;
use crate::used_name::{NameKind, UsedName};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ChangedName {
	Address(OsString),
	Listed(PathBuf),
	LookedAt(PathBuf),
	Path(PathBuf),
	Program(OsString),
	Repository,
}

impl ChangedName {
	pub(crate) fn new(name: UsedName, access: Option<Access>) -> Self {
		match name.kind {
			NameKind::Address => Self::Address(name.path.into_os_string()),
			NameKind::Path => match access {
				Some(Access::List) => Self::Listed(name.path),
				Some(Access::Stat) => Self::LookedAt(name.path),
				Some(Access::Absent | Access::Read) | None => Self::Path(name.path),
			},
			NameKind::Program => Self::Program(name.path.into_os_string()),
			NameKind::Target => Self::Path(name.path),
		}
	}
}
