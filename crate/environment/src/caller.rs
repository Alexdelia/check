use std::collections::BTreeMap;
use std::env;
use std::ffi::{OsStr, OsString};
use std::fmt::{self, Debug, Formatter};
use std::path::{Path, PathBuf};

const ADDED_BY_WRAPPER: &str = "CHECK_WRAPPER_PATH";
const GIT_PROGRAM_FOLDER: &str = "libexec/git-core";
const GIT_PROGRAM_VARIABLE: &str = "GIT_EXEC_PATH";
const SEARCH_PATH: &str = "PATH";

#[derive(Clone, Default, Eq, PartialEq)]
pub struct Caller {
	pub directory: PathBuf,
	pub variable_map: BTreeMap<OsString, OsString>,
}

impl Caller {
	fn folder_list(&self, name: &str) -> Vec<PathBuf> {
		self.variable(name)
			.map(|value| env::split_paths(value).collect())
			.unwrap_or_default()
	}

	#[must_use]
	pub fn search_path(&self) -> Vec<PathBuf> {
		let git_folder = self.variable(GIT_PROGRAM_VARIABLE).map(Path::new);
		let mut folder_list = self.folder_list(SEARCH_PATH);
		for added in self.folder_list(ADDED_BY_WRAPPER) {
			if let Some(position) = folder_list.iter().rposition(|folder| *folder == added) {
				drop(folder_list.remove(position));
			}
		}
		folder_list.retain(|folder| {
			folder.is_absolute()
				&& !folder.ends_with(GIT_PROGRAM_FOLDER)
				&& Some(folder.as_path()) != git_folder
		});
		folder_list
	}

	#[must_use]
	pub fn variable(&self, name: &str) -> Option<&OsStr> {
		self.variable_map
			.get(OsStr::new(name))
			.map(OsString::as_os_str)
	}
}

impl Debug for Caller {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("Caller")
			.field("directory", &self.directory)
			.field("variable_list", &self.variable_map.keys())
			.finish_non_exhaustive()
	}
}
