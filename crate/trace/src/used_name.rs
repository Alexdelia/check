use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum NameKind {
	Address,
	Path,
	Program,
	Target,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct UsedName {
	pub kind: NameKind,
	pub path: PathBuf,
}

impl UsedName {
	pub(crate) const fn new(kind: NameKind, path: PathBuf) -> Self {
		Self { kind, path }
	}

	pub(crate) const fn of_path(path: PathBuf) -> Self {
		Self::new(NameKind::Path, path)
	}
}
