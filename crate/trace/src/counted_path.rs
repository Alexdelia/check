use std::fs::{self, Metadata};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use crate::execute_bit::execute_bit_set_of_git;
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
		let Some(metadata) = fs::metadata(absolute).ok().filter(Metadata::is_file) else {
			return Ok(Self::environment(NameKind::Path, absolute.to_path_buf()));
		};
		let judged = root.path(&path);
		let is_the_judged_one = fs::metadata(&judged)
			.ok()
			.filter(|own| {
				own.is_file() && execute_bit_set_of_git(own) == execute_bit_set_of_git(&metadata)
			})
			.map(|own| (place.content)(&judged, &own))
			.transpose()?
			.is_some_and(|own| {
				(place.content)(absolute, &metadata).is_ok_and(|content| content == own)
			});
		if is_the_judged_one {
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
			Role::Environment(path) | Role::OwnWriteLeft(path) | Role::OwnWriteNever(path) => {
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
