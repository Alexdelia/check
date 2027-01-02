use std::fmt::{self, Debug, Formatter};
use std::path::{Path, PathBuf};

use crate::folder_label::folder_label;
use crate::launcher::JOINING_LIST;
use crate::launcher_mark::locked_launcher_list;
use crate::python_package::name_list;
use crate::{Caller, FoundEnvironment};

const USUAL_NAME: &str = ".venv";
const UV_LOCK: &str = "uv.lock";
pub(crate) const UV_VARIABLE: &str = "UV_PROJECT_ENVIRONMENT";

#[derive(Clone, Copy)]
pub struct EnvironmentSearch<'search> {
	pub caller: &'search Caller,
	pub directory: &'search Path,
	pub has_shell: bool,
	pub is_tracked: &'search (dyn Fn(&Path) -> bool + Sync),
	pub joins_the_active: bool,
	pub root: &'search Path,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EnvironmentSurvey {
	pub beside_list: Vec<FoundEnvironment>,
	pub found_list: Vec<FoundEnvironment>,
	pub guessed: Option<PathBuf>,
	pub left_out: Option<(PathBuf, PathBuf)>,
	pub rival_list: Vec<PathBuf>,
}

enum OwnEnvironment {
	Found(FoundEnvironment),
	Guessed(FoundEnvironment),
	None,
	Rival(Vec<PathBuf>),
}

impl EnvironmentSearch<'_> {
	fn active(&self) -> Option<FoundEnvironment> {
		FoundEnvironment::active(self.caller)
			.filter(|found| !(self.has_shell && found.is_conda_base()))
	}

	fn beside_list(&self, used_list: &[FoundEnvironment]) -> Vec<FoundEnvironment> {
		self.folder_list()
			.flat_map(|folder| self.untracked_list(folder))
			.filter(|found| !used_list.iter().any(|used| used.is_same_folder(found)))
			.collect()
	}

	fn beside_lock(&self, folder: &Path) -> Option<FoundEnvironment> {
		let value = self
			.caller
			.variable(UV_VARIABLE)
			.filter(|value| !value.is_empty())?;
		let mut found = folder
			.join(UV_LOCK)
			.is_file()
			.then(|| folder.join(value))
			.and_then(FoundEnvironment::python)?;
		drop(
			found
				.variable_map
				.insert(UV_VARIABLE.into(), value.to_owned()),
		);
		Some(found)
	}

	fn folder_list(&self) -> impl Iterator<Item = &Path> {
		self.directory
			.ancestors()
			.take_while(|folder| folder.starts_with(self.root))
	}

	fn is_untracked(&self, folder: &Path) -> bool {
		folder
			.join("pyvenv.cfg")
			.strip_prefix(self.root)
			.is_ok_and(|mark| !(self.is_tracked)(mark))
	}

	fn keeps_its_own(&self, folder: &Path) -> bool {
		self.joins_the_active
			|| locked_launcher_list(folder).any(|name| JOINING_LIST.contains(&name))
	}

	fn left_out(&self, found: &FoundEnvironment) -> Option<(PathBuf, PathBuf)> {
		let active = self.active()?;
		let folder = |known: &FoundEnvironment| {
			let parent = known.root.parent()?;
			parent.canonicalize().ok()
		};
		(!active.is_same_folder(found) && folder(&active) == folder(found))
			.then(|| (active.root, found.root.clone()))
	}

	fn other_named(&self, folder: &Path) -> OwnEnvironment {
		if self.keeps_its_own(folder) {
			return OwnEnvironment::None;
		}
		let mut found_list = self.untracked_list(folder);
		let active = self.active();
		let is_active = |found: &FoundEnvironment| {
			active
				.as_ref()
				.is_some_and(|known| known.is_same_folder(found))
		};
		if let Some(position) = found_list.iter().position(is_active) {
			return OwnEnvironment::Found(found_list.swap_remove(position));
		}
		if found_list.len() < 2 {
			return found_list
				.pop()
				.map_or(OwnEnvironment::None, OwnEnvironment::Guessed);
		}
		OwnEnvironment::Rival(found_list.into_iter().map(|found| found.root).collect())
	}

	fn own(&self) -> OwnEnvironment {
		self.folder_list()
			.map(|folder| {
				self.beside_lock(folder)
					.or_else(|| FoundEnvironment::python(folder.join(USUAL_NAME)))
					.map_or_else(|| self.other_named(folder), OwnEnvironment::Found)
			})
			.find(|own| !matches!(own, OwnEnvironment::None))
			.unwrap_or(OwnEnvironment::None)
	}

	fn python(&self) -> EnvironmentSurvey {
		match self.own() {
			OwnEnvironment::Found(found) => EnvironmentSurvey {
				left_out: self.left_out(&found),
				found_list: vec![found],
				..EnvironmentSurvey::default()
			},
			OwnEnvironment::Guessed(found) => EnvironmentSurvey {
				guessed: Some(found.root.clone()),
				left_out: self.left_out(&found),
				found_list: vec![found],
				..EnvironmentSurvey::default()
			},
			OwnEnvironment::None => EnvironmentSurvey {
				found_list: self.active().into_iter().collect(),
				..EnvironmentSurvey::default()
			},
			OwnEnvironment::Rival(rival_list) => {
				let active = self.active();
				EnvironmentSurvey {
					rival_list: if active.is_some() {
						Vec::new()
					} else {
						rival_list
					},
					found_list: active.into_iter().collect(),
					..EnvironmentSurvey::default()
				}
			}
		}
	}

	#[must_use]
	pub fn survey(&self) -> EnvironmentSurvey {
		let mut survey = self.python();
		survey.beside_list = self.beside_list(&survey.found_list);
		let flutter = self.folder_list().find_map(FoundEnvironment::flutter);
		survey.found_list.splice(..0, flutter).for_each(drop);
		survey
	}

	fn untracked_list(&self, folder: &Path) -> Vec<FoundEnvironment> {
		name_list(folder)
			.into_iter()
			.filter_map(|name| FoundEnvironment::python(folder.join(name)))
			.filter(|found| self.is_untracked(&found.root))
			.collect()
	}
}

impl EnvironmentSurvey {
	pub(crate) fn has_joined(&self) -> bool {
		self.found_list
			.iter()
			.any(|found| found.holds_package() && !found.is_conda_base())
	}

	pub(crate) fn holds_package(&self) -> bool {
		self.found_list.iter().any(FoundEnvironment::holds_package)
	}

	pub(crate) fn is_placed_in(&self, project: &Path) -> bool {
		self.package_root_list()
			.iter()
			.any(|root| root.starts_with(project))
	}

	#[must_use]
	pub fn left_out_text(&self, root: &Path) -> Option<String> {
		self.left_out.as_ref().map(|(active, used)| {
			format!(
				"{active} is active, {used} is used",
				active = folder_label(active, root),
				used = folder_label(used, root)
			)
		})
	}

	pub(crate) fn package_root_list(&self) -> Vec<PathBuf> {
		self.found_list
			.iter()
			.chain(&self.beside_list)
			.filter(|found| found.holds_package())
			.map(|found| found.root.clone())
			.collect()
	}

	#[must_use]
	pub fn rival_text(&self, root: &Path) -> Option<String> {
		let name_list: Vec<String> = self
			.rival_list
			.iter()
			.map(|rival| folder_label(rival, root))
			.collect();
		(!name_list.is_empty()).then(|| {
			format!(
				"{count} environments: {names}",
				count = name_list.len(),
				names = name_list.join(", ")
			)
		})
	}

	pub(crate) fn warning_list(&self, root: &Path) -> Vec<String> {
		self.rival_text(root)
			.map(|text| format!("{text}, none is used: activate one, or name it {USUAL_NAME}"))
			.into_iter()
			.chain(self.left_out_text(root))
			.collect()
	}
}

impl Debug for EnvironmentSearch<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("EnvironmentSearch")
			.field("directory", &self.directory)
			.field("root", &self.root)
			.finish_non_exhaustive()
	}
}
