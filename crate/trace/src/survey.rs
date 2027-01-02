use std::collections::BTreeSet;
use std::fs::{self, Metadata};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use tree::Stamp;

use crate::counted_path::CountedPath;
use crate::execute_bit::{execute_bit_set, execute_bit_set_of_git};
use crate::listing::{NameRole, listing};
use crate::never_input::is_in_store;
use crate::project_root::{ProjectRoot, below};
use crate::state::{Fingerprint, State};
use crate::stored_path::StoredPath;
use crate::used_name::{NameKind, UsedName};
use crate::way::{Way, WayTable};
use crate::{Access, Place, Role};

const REPOSITORY: &str = ".git";

#[derive(Debug)]
pub(crate) struct Survey<'place> {
	place: &'place Place<'place>,
	root: ProjectRoot,
	way_table: WayTable,
}

impl<'place> Survey<'place> {
	pub(crate) fn absolute(&self, name: &UsedName) -> Option<PathBuf> {
		match name.kind {
			NameKind::Address => None,
			NameKind::Path => Some(self.root.path(&name.path)),
			NameKind::Program => (self.place.program)(name.path.as_os_str()),
			NameKind::Target => self.place.target.map(|folder| below(folder, &name.path)),
		}
	}

	pub(crate) fn content(&self, absolute: &Path, metadata: &Metadata) -> io::Result<String> {
		(self.place.content)(absolute, metadata)
	}

	pub(crate) fn counted(
		&self,
		absolute: &Path,
		access: Access,
	) -> io::Result<Option<CountedPath>> {
		CountedPath::of(absolute, access, self.place, &self.root)
	}

	pub(crate) fn entry(&mut self, absolute: &Path) -> Way {
		self.way_table.entry(absolute)
	}

	pub(crate) fn fingerprint(
		&mut self,
		name: &UsedName,
		access: Access,
		own_set: &BTreeSet<PathBuf>,
	) -> io::Result<Fingerprint> {
		if name.kind == NameKind::Address {
			let is_refused = (self.place.refuses)(name.path.as_os_str());
			let state = if is_refused {
				State::Refused
			} else {
				State::Special
			};
			return Ok(Fingerprint::new(access, state));
		}
		let Some(absolute) = self.absolute(name) else {
			return Ok(Fingerprint::new(access, State::Absent));
		};
		let found = self.fingerprint_at(&absolute, access, own_set)?;
		if name.kind == NameKind::Program {
			let link = Some(self.root.name(&absolute));
			return Ok(Fingerprint { link, ..found });
		}
		Ok(found)
	}

	fn fingerprint_at(
		&mut self,
		absolute: &Path,
		access: Access,
		own_set: &BTreeSet<PathBuf>,
	) -> io::Result<Fingerprint> {
		let role = self.role(absolute, access);
		if role == Role::Repository {
			return (self.place.repository)(absolute)
				.map(|state| Fingerprint::new(access, State::Repository(state)));
		}
		let metadata = match fs::symlink_metadata(absolute) {
			Ok(metadata) => metadata,
			Err(error) => return Ok(Fingerprint::new(access, unreachable_state(&error))),
		};
		let is_link = metadata.is_symlink();
		if let Some(target) = self.store_target(absolute, is_link) {
			return Ok(Fingerprint::new(access, State::Store(StoredPath(target))));
		}
		let is_tree = matches!(
			&role,
			Role::Tree {
				id: _id,
				path: _path
			}
		);
		if !is_link {
			let judged = if let Role::Tree { id, path: _path } = role {
				id
			} else {
				None
			};
			return self
				.state(absolute, access, own_set, &metadata, is_tree, judged)
				.map(|state| Fingerprint::new(access, state));
		}
		let state = match fs::metadata(absolute) {
			Ok(followed) => self.state(
				absolute,
				access.through_link(),
				own_set,
				&followed,
				is_tree,
				None,
			)?,
			Err(error) => unreachable_state(&error),
		};
		Ok(Fingerprint {
			access,
			link: fs::read_link(absolute).ok(),
			state,
		})
	}

	pub(crate) fn link(&self, name: &UsedName) -> Fingerprint {
		let found = self.absolute(name).map(fs::read_link);
		let state = match &found {
			Some(Ok(_)) => State::Link,
			Some(Err(error)) if error.kind() == ErrorKind::InvalidInput => State::Special,
			Some(Err(error)) => unreachable_state(error),
			None => State::Absent,
		};
		Fingerprint {
			access: Access::Stat,
			link: found.and_then(Result::ok),
			state,
		}
	}

	fn listing_state(
		&mut self,
		absolute: &Path,
		own_set: &BTreeSet<PathBuf>,
		metadata: &Metadata,
	) -> io::Result<State> {
		let real_folder = self.real_folder(absolute);
		let role = |name: &Path| {
			let real = real_folder.join(name);
			let known = self.root.name(&real);
			if own_set.contains(&known) || known == Path::new(REPOSITORY) {
				NameRole::Never
			} else if real_folder == absolute {
				self.name_role(&[real])
			} else {
				self.name_role(&[absolute.join(name), real])
			}
		};
		listing(absolute, role).map_or_else(
			|error| refused_or(absolute, &error, metadata),
			|name_list| Ok(State::Listing(name_list)),
		)
	}

	fn name_role(&self, path_list: &[PathBuf]) -> NameRole {
		let role_list: Vec<Role> = path_list
			.iter()
			.map(|path| self.role(path, Access::List))
			.collect();
		if role_list
			.iter()
			.any(|role| matches!(role, Role::Never | Role::Repository))
		{
			NameRole::Never
		} else if role_list.iter().any(|role| {
			matches!(
				role,
				Role::Tree {
					id: _id,
					path: _path
				}
			)
		}) {
			NameRole::Known
		} else {
			NameRole::Other
		}
	}

	pub(crate) fn new(place: &'place Place<'place>) -> Self {
		Self {
			place,
			root: ProjectRoot::new(place.root),
			way_table: WayTable::default(),
		}
	}

	pub(crate) fn real_folder(&mut self, folder: &Path) -> PathBuf {
		self.way_table.through_folder(folder).end
	}

	pub(crate) fn role(&self, absolute: &Path, access: Access) -> Role {
		(self.place.role)(absolute, access)
	}

	pub(crate) const fn root(&self) -> &ProjectRoot {
		&self.root
	}

	fn state(
		&mut self,
		absolute: &Path,
		access: Access,
		own_set: &BTreeSet<PathBuf>,
		metadata: &Metadata,
		is_tree: bool,
		judged: Option<String>,
	) -> io::Result<State> {
		if metadata.is_dir() {
			return match access {
				Access::Absent | Access::List => self.listing_state(absolute, own_set, metadata),
				Access::Read => Ok(State::Folder),
				Access::Stat => fs::read_dir(absolute).map_or_else(
					|error| refused_or(absolute, &error, metadata),
					|_| Ok(State::Folder),
				),
			};
		}
		if !metadata.is_file() {
			return Ok(State::Special);
		}
		let execute = if is_tree {
			execute_bit_set_of_git(metadata)
		} else {
			execute_bit_set(metadata)
		};
		match judged.map_or_else(|| self.content(absolute, metadata), Ok) {
			Ok(id) if execute == 0 => Ok(State::Content(id)),
			Ok(id) => Ok(State::ProgramContent(execute, id)),
			Err(error) => refused_or(absolute, &error, metadata),
		}
	}

	fn store_target(&mut self, absolute: &Path, is_link: bool) -> Option<PathBuf> {
		let target = if is_link {
			fs::canonicalize(absolute).ok()
		} else {
			let is_outside = self.root.name(absolute).is_absolute();
			is_outside.then(|| self.entry(absolute).end)
		};
		target.filter(|path| is_in_store(path))
	}

	pub(crate) fn way(&mut self, absolute: &Path) -> Way {
		self.way_table.through(absolute)
	}
}

pub(crate) fn is_missing(error: &io::Error) -> bool {
	matches!(error.kind(), ErrorKind::NotADirectory | ErrorKind::NotFound)
}

pub(crate) fn named_error(path: &Path, error: &io::Error) -> io::Error {
	io::Error::new(
		error.kind(),
		format!("{path}: {error}", path = path.display()),
	)
}

fn refused_or(path: &Path, error: &io::Error, metadata: &Metadata) -> io::Result<State> {
	if is_missing(error) {
		Ok(State::Absent)
	} else if error.kind() == ErrorKind::PermissionDenied {
		Ok(if metadata.is_dir() {
			State::UnreadableFolder(execute_bit_set(metadata))
		} else {
			State::UnreadableFile(Stamp::of(metadata))
		})
	} else {
		Err(named_error(path, error))
	}
}

fn unreachable_state(error: &io::Error) -> State {
	if is_missing(error) {
		State::Absent
	} else {
		State::Unreadable
	}
}
