use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{self, Write as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::git_folder::{GitFolder, is_git, is_relative_git};
use crate::key_file::KeyFile;
use crate::known_path::KnownPath;
use crate::place::{Place, PlaceFolder};
use crate::recent_use::note_use;
use crate::store_path::{is_present, store_path_list};
use crate::template::Template;
use crate::{ShellEnv, ShellRequest};

const FORMAT: u32 = 4;
const PRIVATE_FILE_MODE: u32 = 0o600;

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct StoredEnv {
	attribute: Option<String>,
	format: u32,
	from_git: bool,
	merges_git_folders: bool,
	path_list: Vec<Template>,
	store_list: BTreeSet<String>,
	variable_list: Vec<StoredVariable>,
}

#[derive(Debug, Deserialize, Serialize)]
struct StoredVariable {
	name: Template,
	value: Template,
}

impl StoredEnv {
	pub(crate) fn env(&self, request: &ShellRequest<'_>) -> ShellEnv {
		let folder = PlaceFolder::of(request);
		let at = |place| folder.at(place);
		ShellEnv {
			path_list: self
				.path_list
				.iter()
				.map(|entry| PathBuf::from(entry.filled(&at)))
				.collect(),
			variable_map: self
				.variable_list
				.iter()
				.map(|variable| (variable.name.filled(&at), variable.value.filled(&at)))
				.collect(),
			..ShellEnv::default()
		}
		.with_config_apart()
	}

	pub(crate) fn of(
		env: &ShellEnv,
		request: &ShellRequest<'_>,
		git: &GitFolder,
		known_list: &[KnownPath],
		store: &Path,
	) -> Self {
		Self {
			attribute: request.origin.attribute().map(str::to_owned),
			format: FORMAT,
			from_git: is_git(request.root),
			merges_git_folders: !git.is_linked()
				&& value_list(env).any(|value| {
					is_relative_git(value) || Template::of(value, known_list).holds(Place::Git)
				}),
			path_list: lasting_entry_list(&env.path_list, known_list),
			store_list: value_list(env)
				.flat_map(|value| store_path_list(value, store))
				.filter(|path| is_present(path))
				.collect(),
			variable_list: env
				.variable_map
				.iter()
				.map(|(name, value)| StoredVariable {
					name: Template::of(name, &[]),
					value: Template::of(value, known_list),
				})
				.collect(),
		}
	}

	pub(crate) fn read(request: &ShellRequest<'_>, now: SystemTime) -> Option<Self> {
		let path = KeyFile::of(request).environment();
		if !is_built_after(&path, request.built_after) {
			return None;
		}
		let stored = serde_json::from_slice::<Self>(&fs::read(&path).ok()?)
			.ok()
			.filter(|stored| stored.serves(request))?;
		note_use(&path, now);
		Some(stored)
	}

	fn serves(&self, request: &ShellRequest<'_>) -> bool {
		self.format == FORMAT
			&& self.attribute.as_deref() == request.origin.attribute()
			&& (self.from_git || !is_git(request.root))
			&& !(self.merges_git_folders && GitFolder::of(request.root).is_linked())
			&& self.store_list.iter().all(|path| is_present(path))
	}

	pub(crate) fn write(&self, request: &ShellRequest<'_>) -> io::Result<()> {
		let file = KeyFile::of(request);
		let draft = file.draft();
		File::options()
			.create(true)
			.mode(PRIVATE_FILE_MODE)
			.truncate(true)
			.write(true)
			.open(&draft)?
			.write_all(&serde_json::to_vec(self)?)?;
		fs::rename(draft, file.environment())
	}
}

fn is_built_after(path: &Path, limit: Option<SystemTime>) -> bool {
	limit.is_none_or(|wanted| {
		fs::metadata(path)
			.and_then(|metadata| metadata.created().or_else(|_| metadata.modified()))
			.is_ok_and(|built| built >= wanted)
	})
}

fn lasting_entry_list(entry_list: &[PathBuf], known_list: &[KnownPath]) -> Vec<Template> {
	entry_list
		.iter()
		.map(|entry| Template::of(entry.as_os_str(), known_list))
		.filter(|entry| !entry.holds(Place::Temporary))
		.collect()
}

fn value_list(env: &ShellEnv) -> impl Iterator<Item = &OsStr> {
	env.path_list
		.iter()
		.map(|entry| entry.as_os_str())
		.chain(env.variable_map.values().map(OsString::as_os_str))
}
