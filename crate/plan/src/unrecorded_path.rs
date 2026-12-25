use std::ffi::OsString;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use tree::Git;
use workspace::Workspace;

const CARGO_FOLDER: &str = ".cargo";
const CARGO_HOME: &str = "CARGO_HOME";
const CARGO_STATE_LIST: [&[u8]; 2] = [b".global-cache", b".package-cache"];
const HOME: &str = "HOME";
const INSIDE_LIST: [&str; 2] = [".git", "target/check"];

#[derive(Clone, Debug, Default)]
pub(crate) struct UnrecordedPath {
	cargo_home_list: Vec<PathBuf>,
	folder_list: Vec<PathBuf>,
}

impl UnrecordedPath {
	pub(crate) fn at(&self, place: &Path, run_folder_list: &[PathBuf]) -> Self {
		Self {
			cargo_home_list: self.cargo_home_list.clone(),
			folder_list: INSIDE_LIST
				.iter()
				.map(|name| place.join(name))
				.chain(self.folder_list.iter().cloned())
				.chain(run_folder_list.iter().cloned())
				.collect(),
		}
	}

	pub(crate) fn covers(&self, path: &Path) -> bool {
		self.folder_list
			.iter()
			.any(|folder| path.starts_with(folder))
			|| self.is_cargo_state(path)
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

	pub(crate) fn new(workspace: &Workspace, variable_list: &[(OsString, OsString)]) -> Self {
		let folder_of = |wanted: &str| {
			variable_list
				.iter()
				.find(|(name, _)| name == wanted)
				.map(|(_, value)| PathBuf::from(value))
		};
		let git_folder_list = workspace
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
			folder_list: git_folder_list
				.chain([workspace.repository.temporary()])
				.collect(),
		}
	}
}
