use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use crate::foreign_input::{is_the_judged_one, regular_metadata};
use crate::project_root::ProjectRoot;
use crate::used_name::{NameKind, UsedName};
use crate::{Access, Place, Role};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct CountedPath {
	pub is_tree: bool,
	pub name: UsedName,
}

impl CountedPath {
	pub(crate) const fn environment(kind: NameKind, path: PathBuf) -> Self {
		Self {
			is_tree: false,
			name: UsedName::new(kind, path),
		}
	}

	fn foreign(
		absolute: &Path,
		path: PathBuf,
		place: &Place<'_>,
		root: &ProjectRoot,
	) -> io::Result<Self> {
		let Some(metadata) = regular_metadata(absolute) else {
			return Ok(Self::environment(NameKind::Path, absolute.to_path_buf()));
		};
		if is_the_judged_one(absolute, &metadata, &path, place, root)? {
			Ok(Self::tree(path))
		} else {
			Err(foreign_content(&path))
		}
	}

	pub(crate) fn of(
		absolute: &Path,
		access: Access,
		place: &Place<'_>,
		root: &ProjectRoot,
	) -> io::Result<Option<Self>> {
		Ok(Some(match (place.role)(absolute, access) {
			Role::Environment(path) | Role::OwnWriteNever(path) => {
				Self::environment(NameKind::Path, path)
			}
			Role::Foreign(_) if access == Access::Absent => {
				Self::environment(NameKind::Path, absolute.to_path_buf())
			}
			Role::Foreign(path) => Self::foreign(absolute, path, place, root)?,
			Role::Never => return Ok(None),
			Role::Program(name) => Self::environment(NameKind::Program, name.into()),
			Role::Repository => Self::environment(NameKind::Path, root.name(absolute)),
			Role::Target(path) => Self::environment(NameKind::Target, path),
			Role::Tree { id: _id, path } => Self::tree(path),
		}))
	}

	const fn tree(path: PathBuf) -> Self {
		Self {
			is_tree: true,
			name: UsedName::of_path(path),
		}
	}
}

fn foreign_content(path: &Path) -> io::Error {
	io::Error::new(
		ErrorKind::InvalidData,
		format!(
			"used {path} of the worktree, not of the commit",
			path = path.display()
		),
	)
}
