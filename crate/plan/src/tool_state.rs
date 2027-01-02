use std::path::{Path, PathBuf};

use trace::is_tool_state;
use tree::Tree;

use crate::installed_folder::InstalledFolder;

const BUILD: &str = "build";
const BUILD_STATE_LIST: [&str; 3] = ["native_assets", "test_cache", "unit_test_assets"];
const DART_BUILD_LIST: [&str; 2] = ["build", "hooks_runner"];
const DART_STATE_LIST: [&str; 4] = ["dartdev", "flutter_build", "pub/bin", "test"];
const DART_TOOL: &str = ".dart_tool";
const ENVIRONMENT_FOLDER_LIST: [&str; 2] = [".nox", ".tox"];
const ENVIRONMENT_STATE_LIST: [&str; 3] = [".tox-info.json", "log", "tmp"];
const HOME_STATE_LIST: [&str; 3] = [".config/flutter/tool_state", ".dart-tool", ".dartServer"];
const NIX: &str = "nix";
const NIX_FETCH_MEMORY: &str = "fetcher-cache-";
const PROJECT_FILE: &str = "pubspec.yaml";
const USER_FOLDER_LIST: [(&str, &str); 2] = [
	("XDG_CACHE_HOME", ".cache"),
	("XDG_STATE_HOME", ".local/state"),
];

#[derive(Clone, Debug, Default)]
pub(crate) struct ToolState {
	home_state_list: Vec<PathBuf>,
	installed: InstalledFolder,
	user_folder_list: Vec<PathBuf>,
}

impl ToolState {
	pub(crate) fn is_environment_of_a_runner(&self, absolute: &Path) -> bool {
		ENVIRONMENT_FOLDER_LIST
			.iter()
			.flat_map(|name| folder_named(absolute, name))
			.any(|top| {
				let is_state = absolute.strip_prefix(top).is_ok_and(is_state_of_a_runner);
				!is_state && self.installed.is_around(absolute, top)
			})
	}

	pub(crate) fn is_fetch_memory_of_nix(&self, path: &Path) -> bool {
		self.user_folder_list
			.iter()
			.any(|folder| path.parent() == Some(folder.join(NIX).as_path()))
			&& path.file_name().is_some_and(|name| {
				name.as_encoded_bytes()
					.starts_with(NIX_FETCH_MEMORY.as_bytes())
			})
	}

	pub(crate) fn is_known_by_name(&self, path: &Path) -> bool {
		path.iter().any(is_tool_state)
			|| is_below_one_of(path, DART_TOOL, &DART_STATE_LIST)
			|| self
				.home_state_list
				.iter()
				.any(|folder| path.starts_with(folder))
	}

	pub(crate) fn is_known_by_writing(&self, path: &Path, tree: &Tree) -> bool {
		path.iter()
			.any(|name| ENVIRONMENT_FOLDER_LIST.iter().any(|known| name == *known))
			|| is_below_one_of(path, DART_TOOL, &DART_BUILD_LIST)
			|| is_build_state_of_dart(path, tree)
			|| self.user_folder_list.iter().any(|folder| {
				path.strip_prefix(folder).is_ok_and(|rest| {
					!rest.starts_with(NIX) && !self.installed.is_around(path, folder)
				})
			})
	}

	pub(crate) fn looked_at_again(&self) -> Self {
		Self {
			installed: InstalledFolder::default(),
			..self.clone()
		}
	}

	pub(crate) fn new(folder_of: &dyn Fn(&str) -> Option<PathBuf>, home: Option<&Path>) -> Self {
		Self {
			home_state_list: home
				.iter()
				.flat_map(|folder| HOME_STATE_LIST.iter().map(|name| folder.join(name)))
				.collect(),
			installed: InstalledFolder::default(),
			user_folder_list: USER_FOLDER_LIST
				.iter()
				.filter_map(|(variable, name)| {
					folder_of(variable)
						.filter(|folder| folder.is_absolute())
						.or_else(|| home.map(|folder| folder.join(name)))
				})
				.collect(),
		}
	}
}

fn is_state_of_a_runner(below: &Path) -> bool {
	below
		.iter()
		.nth(1)
		.is_some_and(|name| ENVIRONMENT_STATE_LIST.iter().any(|known| name == *known))
}

fn folder_named<'path>(path: &'path Path, name: &str) -> impl Iterator<Item = &'path Path> {
	path.ancestors()
		.filter(move |folder| folder.file_name().is_some_and(|found| found == name))
}

fn is_below_one_of(path: &Path, folder_name: &str, name_list: &[&str]) -> bool {
	folder_named(path, folder_name).any(|folder| {
		path.strip_prefix(folder)
			.is_ok_and(|rest| name_list.iter().any(|name| rest.starts_with(name)))
	})
}

fn is_build_state_of_dart(path: &Path, tree: &Tree) -> bool {
	path.is_relative()
		&& is_below_one_of(path, BUILD, &BUILD_STATE_LIST)
		&& folder_named(path, BUILD)
			.filter_map(Path::parent)
			.any(|project| tree.contains(&project.join(PROJECT_FILE)))
}
