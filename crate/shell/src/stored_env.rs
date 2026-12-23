use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{self, Write as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::git_folder::{GitFolder, is_git, is_relative_git};
use crate::key_file::KeyFile;
use crate::known_path::KnownPath;
use crate::place::{Place, PlaceFolder};
use crate::store_path::{is_present, store_path_list};
use crate::template::Template;
use crate::{ShellEnv, ShellRequest};

const FORMAT: u32 = 2;
const PRIVATE_FILE_MODE: u32 = 0o600;

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct StoredEnv {
	attribute: Option<String>,
	data_path_list: Vec<Template>,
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
		let filled_list = |template_list: &[Template]| {
			template_list
				.iter()
				.map(|entry| PathBuf::from(entry.filled(&folder)))
				.collect()
		};
		ShellEnv {
			data_path_list: filled_list(&self.data_path_list),
			path_list: filled_list(&self.path_list),
			variable_map: self
				.variable_list
				.iter()
				.map(|variable| {
					(
						variable.name.filled(&folder),
						variable.value.filled(&folder),
					)
				})
				.collect(),
		}
	}

	pub(crate) fn of(
		env: &ShellEnv,
		request: &ShellRequest<'_>,
		git: &GitFolder,
		known_list: &[KnownPath],
		store: &Path,
	) -> Self {
		Self {
			attribute: request.attribute.map(str::to_owned),
			data_path_list: lasting_entry_list(&env.data_path_list, known_list),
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

	pub(crate) fn read(request: &ShellRequest<'_>) -> Option<Self> {
		let byte_list = fs::read(KeyFile::of(request).environment()).ok()?;
		serde_json::from_slice::<Self>(&byte_list)
			.ok()
			.filter(|stored| stored.serves(request))
	}

	fn serves(&self, request: &ShellRequest<'_>) -> bool {
		self.format == FORMAT
			&& self.attribute.as_deref() == request.attribute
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

fn lasting_entry_list(entry_list: &[PathBuf], known_list: &[KnownPath]) -> Vec<Template> {
	entry_list
		.iter()
		.map(|entry| Template::of(entry.as_os_str(), known_list))
		.filter(|entry| !entry.holds(Place::Temporary))
		.collect()
}

fn value_list(env: &ShellEnv) -> impl Iterator<Item = &OsStr> {
	env.data_path_list
		.iter()
		.chain(&env.path_list)
		.map(|entry| entry.as_os_str())
		.chain(env.variable_map.values().map(OsString::as_os_str))
}
