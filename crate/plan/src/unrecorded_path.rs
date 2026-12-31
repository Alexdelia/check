use std::env;
use std::ffi::OsString;
use std::fs;
use std::iter;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use trace::{Access, ProjectRoot, Role, StampTable, is_repository_place};
use tree::{EntryKind, Git, Tree};
use workspace::Workspace;

use crate::entry_text::entry_text;

const CARGO_FOLDER: &str = ".cargo";
const CARGO_HOME: &str = "CARGO_HOME";
const CARGO_STATE_LIST: [&[u8]; 2] = [b".global-cache", b".package-cache"];
const HIDDEN: &[u8] = b".";
const HOME: &str = "HOME";
const OWN_FOLDER: &str = "target/check";
const REPOSITORY: &str = ".git";

#[derive(Clone, Debug, Default)]
pub(crate) struct UnrecordedPath {
	cargo_home_list: Vec<PathBuf>,
	fixed_list: Vec<PathBuf>,
	folder_list: Vec<PathBuf>,
	home: Option<PathBuf>,
	repository_list: Vec<PathBuf>,
	stamp_table: Arc<StampTable>,
}

impl UnrecordedPath {
	pub(crate) fn at(&self, place: &Path, run_folder_list: &[PathBuf]) -> Self {
		Self {
			cargo_home_list: self.cargo_home_list.clone(),
			fixed_list: self.fixed_list.clone(),
			folder_list: iter::once(place.join(OWN_FOLDER))
				.chain(self.folder_list.iter().cloned())
				.chain(run_folder_list.iter().cloned())
				.collect(),
			home: self.home.clone(),
			repository_list: iter::once(place.join(REPOSITORY))
				.chain(self.repository_list.iter().cloned())
				.flat_map(|folder| [fs::canonicalize(&folder).ok(), Some(folder)])
				.flatten()
				.collect(),
			stamp_table: Arc::clone(&self.stamp_table),
		}
	}

	pub(crate) fn covers(&self, path: &Path) -> bool {
		let is_in =
			|folder_list: &[PathBuf]| folder_list.iter().any(|folder| path.starts_with(folder));
		is_in(&self.folder_list) || self.is_cargo_state(path)
	}

	fn is_cargo_state(&self, path: &Path) -> bool {
		path.file_name().is_some_and(|name| {
			CARGO_STATE_LIST
				.iter()
				.any(|start| name.as_bytes().starts_with(start))
		}) && self
			.cargo_home_list
			.iter()
			.any(|folder| path.parent() == Some(folder))
	}

	pub(crate) fn is_fixed(&self, path: &Path) -> bool {
		let is_hidden_in_home = self
			.home
			.as_ref()
			.and_then(|home| path.strip_prefix(home).ok()?.components().next())
			.is_some_and(|name| name.as_os_str().as_bytes().starts_with(HIDDEN));
		is_hidden_in_home
			|| self
				.fixed_list
				.iter()
				.any(|folder| path.starts_with(folder))
	}

	fn is_repository_state(&self, path: &Path, access: Access, root: &ProjectRoot) -> bool {
		let is_in_the_place = |found: &Path| root.name(found).is_relative();
		let is_listed = access == Access::List;
		self.repository_list.iter().any(|folder| {
			path.starts_with(folder)
				&& (is_listed || path != folder)
				&& (is_in_the_place(folder) || !is_in_the_place(path))
		}) && (is_listed || !is_repository_place(path))
	}

	pub(crate) fn new(
		workspace: &Workspace,
		variable_list: &[(OsString, OsString)],
		stamp_table: Arc<StampTable>,
	) -> Self {
		let folder_of = |wanted: &str| {
			variable_list
				.iter()
				.find(|(name, _)| name == wanted)
				.map(|(_, value)| PathBuf::from(value))
		};
		let repository_list = workspace
			.git
			.iter()
			.flat_map(|git: &Git<'static>| [git.git_dir(), git.common_dir()])
			.map(Path::to_path_buf);
		Self {
			cargo_home_list: [
				folder_of(CARGO_HOME),
				folder_of(HOME).map(|home| home.join(CARGO_FOLDER)),
			]
			.into_iter()
			.flatten()
			.collect(),
			fixed_list: fixed_list(&workspace.root, variable_list),
			folder_list: vec![workspace.repository.temporary()],
			home: folder_of(HOME),
			repository_list: repository_list.collect(),
			stamp_table,
		}
	}

	pub(crate) fn role(
		&self,
		absolute: &Path,
		access: Access,
		root: &ProjectRoot,
		tree: &Tree,
	) -> Role {
		if self.covers(absolute) {
			return Role::Never;
		}
		if self.is_repository_state(absolute, access, root) {
			return Role::Repository;
		}
		let path = root.name(absolute);
		if let Some(entry) = tree.get(&path) {
			let is_file = matches!(entry.kind, EntryKind::Executable | EntryKind::File);
			let id = is_file.then(|| entry_text(entry));
			return Role::Tree { id, path };
		}
		let is_known_folder =
			|folder: &Path| folder.as_os_str().is_empty() || tree.has_folder(folder);
		let is_free_name = access == Access::Absent
			&& path.is_relative()
			&& path.parent().is_some_and(is_known_folder);
		if is_free_name || is_known_folder(&path) {
			Role::Tree { id: None, path }
		} else {
			Role::Environment(path)
		}
	}

	pub(crate) fn stamp_table(&self) -> &StampTable {
		&self.stamp_table
	}
}

fn fixed_list(root: &Path, variable_list: &[(OsString, OsString)]) -> Vec<PathBuf> {
	variable_list
		.iter()
		.flat_map(|(_, value)| env::split_paths(value))
		.filter(|folder| folder.is_absolute() && !root.starts_with(folder))
		.collect()
}
