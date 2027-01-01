use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};

use crate::found_environment::PYTHON_MARK;
use crate::program_search::ProgramSearch;
use crate::python_package::name_list;
use crate::variable_name::HOME;
use crate::{EnvironmentKind, FoundEnvironment};

const LIBRARY: &str = "lib";
const LIBRARY_LIST: [&str; 4] = [LIBRARY, "lib64", "local/lib", "local/lib64"];
const PROGRAM_LIST: [&str; 2] = ["python3", "python"];
const SHARING_NAME: &str = "include-system-site-packages";
const SHIM_FOLDER: &str = "shims";
const VERSION_FOLDER_LIST: [&str; 2] = ["installs/python", "versions"];
const USER_BASE_VARIABLE: &str = "PYTHONUSERBASE";
const USER_FOLDER: &str = ".local";
const YES: &str = "true";

#[derive(Clone, Copy)]
pub(crate) struct PythonLibrary<'library> {
	pub found_list: &'library [FoundEnvironment],
	pub search: ProgramSearch<'library>,
	pub store_folder: &'library Path,
	pub user_library: Option<&'library Path>,
}

impl PythonLibrary<'_> {
	pub(crate) fn hidden_shim(&self) -> Option<PathBuf> {
		self.program_list().into_iter().find(|program| {
			shim_root(program).is_some_and(|root| {
				!VERSION_FOLDER_LIST
					.iter()
					.any(|folder| root.join(folder).is_dir())
			})
		})
	}

	pub(crate) fn imported_list(&self) -> Vec<PathBuf> {
		if self.python().is_some_and(is_closed) {
			return Vec::new();
		}
		let library_list = self
			.program_list()
			.into_iter()
			.flat_map(|program| self.system_list(&program))
			.chain(self.user_library.map(Path::to_path_buf));
		real_list(library_list)
	}

	fn program_list(&self) -> Vec<PathBuf> {
		let Some(found) = self.python() else {
			return self.searched_list();
		};
		if found.kind == EnvironmentKind::Conda {
			Vec::new()
		} else {
			vec![found.program_folder.join("python")]
		}
	}

	fn python(&self) -> Option<&FoundEnvironment> {
		self.found_list.iter().find(|found| found.holds_package())
	}

	fn searched_list(&self) -> Vec<PathBuf> {
		let mut program_list = PROGRAM_LIST
			.iter()
			.map(|name| self.search.find_list(name))
			.find(|program_list| !program_list.is_empty())
			.unwrap_or_default();
		let shim_count = program_list
			.iter()
			.take_while(|program| shim_root(program).is_some())
			.count();
		program_list.truncate(shim_count.saturating_add(1));
		program_list
	}

	fn system_list(&self, program: &Path) -> Vec<PathBuf> {
		if let Some(root) = shim_root(program) {
			return VERSION_FOLDER_LIST
				.iter()
				.map(|folder| root.join(folder))
				.flat_map(|folder| {
					name_list(&folder)
						.into_iter()
						.map(move |version| folder.join(version).join(LIBRARY))
				})
				.collect();
		}
		fs::canonicalize(program)
			.ok()
			.filter(|real| !real.starts_with(self.store_folder))
			.and_then(|real| Some(real.parent()?.parent()?.to_path_buf()))
			.map_or_default(|root| LIBRARY_LIST.map(|name| root.join(name)).to_vec())
	}
}

fn is_closed(found: &FoundEnvironment) -> bool {
	found.kind == EnvironmentKind::Python && !shares_the_system(found)
}

pub(crate) fn real_list(library_list: impl Iterator<Item = PathBuf>) -> Vec<PathBuf> {
	let mut real_list: Vec<PathBuf> = library_list
		.map(|library| fs::canonicalize(&library).unwrap_or(library))
		.collect();
	real_list.sort_unstable();
	real_list.dedup();
	real_list
}

fn shares_the_system(found: &FoundEnvironment) -> bool {
	fs::read_to_string(found.root.join(PYTHON_MARK)).is_ok_and(|text| {
		text.lines()
			.filter_map(|line| line.split_once('='))
			.any(|(name, value)| {
				name.trim().eq_ignore_ascii_case(SHARING_NAME)
					&& value.trim().eq_ignore_ascii_case(YES)
			})
	})
}

pub(crate) fn shim_root(program: &Path) -> Option<PathBuf> {
	let folder = [Some(program.to_path_buf()), fs::canonicalize(program).ok()]
		.into_iter()
		.flatten()
		.filter_map(|path| path.parent().map(Path::to_path_buf))
		.find(|folder| folder.ends_with(SHIM_FOLDER))?;
	folder.parent().map(Path::to_path_buf)
}

pub(crate) fn user_library(variable_map: &BTreeMap<OsString, OsString>) -> Option<PathBuf> {
	let folder = |name: &str| {
		variable_map
			.get(OsStr::new(name))
			.map(PathBuf::from)
			.filter(|folder| folder.is_absolute())
	};
	folder(USER_BASE_VARIABLE)
		.or_else(|| Some(folder(HOME)?.join(USER_FOLDER)))
		.map(|base| base.join(LIBRARY))
}
