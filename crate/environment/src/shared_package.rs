use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::editable_source::EditableSource;
use crate::installer::Installation;
use crate::python_package::package_map;

const LOCK_LIST: [(&str, &str); 5] = [
	("uv.lock", "uv sync --reinstall"),
	("poetry.lock", "poetry install"),
	("pdm.lock", "pdm install"),
	("Pipfile.lock", "pipenv install"),
	("Pipfile", "pipenv install"),
];
const INSTALL: &str = "pip install -e .";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PackageChange {
	pub help: String,
	pub message: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportedSource {
	pub label: String,
	pub source: PathBuf,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PackageState {
	package_map: BTreeMap<PathBuf, String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SharedLibrary {
	pub is_environment: bool,
	pub is_imported: bool,
	pub label: String,
	pub library: PathBuf,
	pub root: PathBuf,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SharedPackage {
	imports_the_project: bool,
	installation: Installation,
	library_list: Vec<SharedLibrary>,
	worktree: PathBuf,
}

impl SharedPackage {
	#[must_use]
	pub fn change(&self, before: &PackageState) -> Option<PackageChange> {
		let after = self.state();
		let changed = before
			.package_map
			.iter()
			.chain(&after.package_map)
			.find(|(path, _)| before.package_map.get(*path) != after.package_map.get(*path))
			.map(|(path, _)| path)?;
		let shared = self
			.library_list
			.iter()
			.find(|shared| changed.starts_with(&shared.library))?;
		let inside = changed.strip_prefix(&shared.root).unwrap_or(changed);
		Some(PackageChange {
			help: self.help(shared),
			message: format!(
				"changed {label} from the copy of the commit: {inside}",
				inside = inside.display(),
				label = shared.label
			),
		})
	}

	#[must_use]
	pub fn copied(&self, snapshot: &Path) -> Option<PackageChange> {
		let copy = fs::canonicalize(snapshot).ok()?;
		let shared = self.library_list.iter().find(|shared| {
			let source = EditableSource {
				environment: &shared.root,
				worktree: &copy,
			};
			!source.find_list(&shared.library).is_empty()
		})?;
		Some(PackageChange {
			help: self.help(shared),
			message: format!(
				"{label} imports the copy of the commit, not the worktree",
				label = shared.label
			),
		})
	}

	fn help(&self, shared: &SharedLibrary) -> String {
		format!("in the worktree: {command}", command = self.repair(shared))
	}

	#[must_use]
	pub fn imported_list(&self) -> Vec<ImportedSource> {
		if !self.imports_the_project {
			return Vec::new();
		}
		self.library_list
			.iter()
			.filter(|shared| shared.is_imported)
			.flat_map(|shared| {
				EditableSource {
					environment: &shared.root,
					worktree: &self.worktree,
				}
				.find_list(&shared.library)
				.into_iter()
				.map(|source| ImportedSource {
					label: shared.label.clone(),
					source,
				})
			})
			.collect()
	}

	#[must_use]
	pub fn installation(&self) -> Option<String> {
		if self.installation == Installation::Never {
			return None;
		}
		let place = self
			.library_list
			.iter()
			.find(|shared| shared.is_environment)
			.map(|shared| {
				let owner = if shared.root.starts_with(&self.worktree) {
					" of the worktree"
				} else {
					""
				};
				format!("into {label}{owner}", label = shared.label)
			})
			.or_else(|| {
				(self.installation == Installation::Anywhere && !self.library_list.is_empty())
					.then(|| "outside of an environment".to_owned())
			})?;
		Some(format!(
			"not judged: it installs the copy of the commit {place}"
		))
	}

	pub(crate) const fn new(
		worktree: PathBuf,
		library_list: Vec<SharedLibrary>,
		imports_the_project: bool,
		installation: Installation,
	) -> Self {
		Self {
			imports_the_project,
			installation,
			library_list,
			worktree,
		}
	}

	fn repair(&self, shared: &SharedLibrary) -> &'static str {
		if shared.root == shared.library {
			return INSTALL;
		}
		let folder_list = [shared.root.parent(), Some(self.worktree.as_path())];
		LOCK_LIST
			.iter()
			.find(|(lock, _)| {
				folder_list
					.into_iter()
					.flatten()
					.any(|folder: &Path| folder.join(lock).is_file())
			})
			.map_or(INSTALL, |(_, command)| *command)
	}

	#[must_use]
	pub fn state(&self) -> PackageState {
		PackageState {
			package_map: self
				.library_list
				.iter()
				.flat_map(|shared| package_map(&shared.library))
				.collect(),
		}
	}
}
