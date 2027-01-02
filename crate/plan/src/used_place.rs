use std::collections::BTreeSet;
use std::env;
use std::ffi::OsString;
use std::iter;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use setting::LeftOut;
use trace::{Access, ProjectRoot, Role, StampTable, is_cache_state, is_repository_place};
use tree::{EntryKind, Git, Tree};
use workspace::{OWN_TARGET_FOLDER, Workspace};

use crate::check_survey::CheckSurvey;
use crate::entry_text::entry_text;
use crate::named_path::named_path_set;
use crate::program_path::ProgramPath;
use crate::repository_name::is_repository_name;
use crate::tool_state::ToolState;

const CARGO_FOLDER: &str = ".cargo";
const CARGO_HOME: &str = "CARGO_HOME";
const CARGO_STATE_LIST: [&[u8]; 2] = [b".global-cache", b".package-cache"];
const HIDDEN: &[u8] = b".";
const HOME: &str = "HOME";
const PATH: &str = "PATH";
const REPOSITORY: &str = ".git";

#[derive(Clone, Debug, Default)]
pub(crate) struct UsedPlace {
	cargo_home_list: Vec<PathBuf>,
	fixed_list: Vec<PathBuf>,
	folder_list: Vec<PathBuf>,
	home: Option<PathBuf>,
	left_out: LeftOut,
	named_set: BTreeSet<PathBuf>,
	program_path: ProgramPath,
	repository_list: Vec<PathBuf>,
	stamp_table: Arc<StampTable>,
	tool_state: ToolState,
	worktree: PathBuf,
}

impl UsedPlace {
	pub(crate) fn at(&self, place: &Path, run_folder_list: &[PathBuf]) -> Self {
		Self {
			cargo_home_list: self.cargo_home_list.clone(),
			fixed_list: self.fixed_list.clone(),
			folder_list: iter::once(place.join(OWN_TARGET_FOLDER))
				.chain(self.folder_list.iter().cloned())
				.chain(run_folder_list.iter().cloned())
				.collect(),
			home: self.home.clone(),
			left_out: self.left_out.clone(),
			named_set: self.named_set.clone(),
			program_path: self.program_path.moved(&self.worktree, place),
			repository_list: iter::once(place.join(REPOSITORY))
				.chain(self.repository_list.iter().cloned())
				.collect(),
			stamp_table: Arc::clone(&self.stamp_table),
			tool_state: self.tool_state.looked_at_again(),
			worktree: place.to_path_buf(),
		}
	}

	pub(crate) fn covers(&self, path: &Path) -> bool {
		let is_in =
			|folder_list: &[PathBuf]| folder_list.iter().any(|folder| path.starts_with(folder));
		is_in(&self.folder_list) || self.is_cargo_state(path)
	}

	pub(crate) fn home(&self) -> &Path {
		self.home.as_deref().unwrap_or_else(|| Path::new(""))
	}

	fn is_cargo_state(&self, path: &Path) -> bool {
		path.file_name().is_some_and(|name| {
			CARGO_STATE_LIST
				.iter()
				.any(|start| name.as_bytes().starts_with(start))
		}) && self.is_in_cargo_home(path)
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

	pub(crate) fn is_in_cargo_home(&self, path: &Path) -> bool {
		self.cargo_home_list
			.iter()
			.any(|folder| path.parent() == Some(folder))
	}

	fn is_left_out(&self, path: &Path, access: Access) -> bool {
		let is_named = access != Access::List && self.named_set.contains(path);
		if path.is_relative() {
			return self.left_out.takes_from_project(path, is_named);
		}
		self.home
			.as_ref()
			.and_then(|home| path.strip_prefix(home).ok())
			.is_some_and(|below| self.left_out.takes_from_home(below, is_named))
	}

	fn is_repository_state(&self, path: &Path, access: Access, root: &ProjectRoot) -> bool {
		let is_in_the_place = |found: &Path| root.name(found).is_relative();
		let is_listed = access == Access::List;
		self.repository_list.iter().any(|folder| {
			path.strip_prefix(folder).is_ok_and(is_repository_name)
				&& (is_listed || path != folder)
				&& (is_in_the_place(folder) || !is_in_the_place(path))
		}) && (is_listed || !is_repository_place(path))
	}

	pub(crate) fn leaving_out(self, survey: &CheckSurvey<'_>) -> Self {
		if !survey.check.recorded {
			return self;
		}
		Self {
			left_out: survey.check.left_out.clone(),
			named_set: named_path_set(survey, &self.program_path),
			..self
		}
	}

	pub(crate) fn names(&self, path: &Path) -> bool {
		self.named_set.contains(path)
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
		let home = folder_of(HOME);
		Self {
			cargo_home_list: [
				folder_of(CARGO_HOME),
				home.as_ref().map(|folder| folder.join(CARGO_FOLDER)),
			]
			.into_iter()
			.flatten()
			.collect(),
			fixed_list: fixed_list(&workspace.root, variable_list),
			folder_list: vec![workspace.repository.temporary()],
			left_out: LeftOut::default(),
			named_set: BTreeSet::new(),
			program_path: ProgramPath::new(
				folder_of(PATH).map_or_default(|list| env::split_paths(&list).collect()),
			),
			repository_list: repository_list.collect(),
			stamp_table,
			tool_state: ToolState::new(&folder_of, home.as_deref()),
			worktree: workspace.root.clone(),
			home,
		}
	}

	pub(crate) const fn program_path(&self) -> &ProgramPath {
		&self.program_path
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
		let path = root.name(absolute);
		if self.is_left_out(&path, access) {
			return Role::Never;
		}
		if self.is_repository_state(absolute, access, root) {
			return Role::Repository;
		}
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
		if is_known_folder(&path) {
			return Role::Tree { id: None, path };
		}
		if self.tool_state.is_known_by_name(&path) || is_cache_state(absolute) {
			return Role::Never;
		}
		if self.tool_state.is_environment_of_a_runner(absolute) {
			return Role::OwnWriteLeft(path);
		}
		if self.tool_state.is_known_by_writing(&path, tree) {
			return Role::OwnWriteNever(path);
		}
		if let Some(name) = self.program_path.name(absolute, access) {
			return Role::Program(name);
		}
		if is_free_name {
			Role::Tree { id: None, path }
		} else {
			Role::Environment(path)
		}
	}

	pub(crate) fn stamp_table(&self) -> &StampTable {
		&self.stamp_table
	}

	pub(crate) const fn tool_state(&self) -> &ToolState {
		&self.tool_state
	}
}

fn fixed_list(root: &Path, variable_list: &[(OsString, OsString)]) -> Vec<PathBuf> {
	variable_list
		.iter()
		.flat_map(|(_, value)| env::split_paths(value))
		.filter(|folder| folder.is_absolute() && !root.starts_with(folder))
		.collect()
}
