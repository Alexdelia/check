use std::collections::BTreeMap;
use std::env;
use std::ffi::{OsStr, OsString};
use std::fmt::{self, Debug, Formatter};
use std::path::{Path, PathBuf};

use crate::terminal_variable::completed_map;

const ADDED_BY_WRAPPER: &str = "CHECK_WRAPPER_PATH";
const GIT_PROGRAM_FOLDER: &str = "libexec/git-core";
const GIT_PROGRAM_VARIABLE: &str = "GIT_EXEC_PATH";
const SEARCH_PATH: &str = "PATH";

#[derive(Clone, Default, Eq, PartialEq)]
pub struct Caller {
	pub account_home: Option<PathBuf>,
	pub directory: PathBuf,
	pub terminal_folder_list: Vec<PathBuf>,
	pub variable_map: BTreeMap<OsString, OsString>,
}

impl Caller {
	#[must_use]
	pub fn completed(
		&self,
		terminal_folder_list: Vec<PathBuf>,
		terminal_map: &BTreeMap<OsString, OsString>,
	) -> Self {
		Self {
			terminal_folder_list,
			variable_map: completed_map(self, terminal_map),
			..self.clone()
		}
	}

	fn folder_list(&self, name: &str) -> Vec<PathBuf> {
		self.variable(name)
			.map_or_default(|value| env::split_paths(value).collect())
	}

	#[must_use]
	pub fn known_folder_list(&self) -> Vec<PathBuf> {
		[self.search_path(), self.terminal_folder_list.clone()].concat()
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
	pub fn searched(&self, name: &str) -> Option<OsString> {
		let value = self.variable(name);
		if name != SEARCH_PATH || self.terminal_folder_list.is_empty() {
			return value.map(OsStr::to_owned);
		}
		let folder_list = value.into_iter().chain(
			self.terminal_folder_list
				.iter()
				.map(|folder| folder.as_os_str()),
		);
		Some(folder_list.collect::<Vec<_>>().join(OsStr::new(":")))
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
