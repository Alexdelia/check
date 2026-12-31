use std::path::{Path, PathBuf};

use setting::Check;

use crate::check_reach::CheckReach;
use crate::environment_part::LIBRARY;
use crate::folder_label::folder_label;
use crate::installer::Installation;
use crate::launcher::Launcher;
use crate::package_part::PackagePart;
use crate::program_need::ProgramNeed;
use crate::program_search::ProgramSearch;
use crate::python_library::{PythonLibrary, real_list};
use crate::shared_package::{SharedLibrary, SharedPackage};
use crate::{EnvironmentSurvey, FoundEnvironment};

const SDK_PROGRAM_LIST: [&str; 2] = ["flutter", "dart"];

#[derive(Clone, Copy)]
pub(crate) struct EnvironmentUse<'used> {
	pub check: &'used Check,
	pub launcher: &'used Launcher,
	pub need: &'used ProgramNeed,
	pub root: &'used Path,
	pub search: ProgramSearch<'used>,
	pub store_folder: &'used Path,
	pub survey: &'used EnvironmentSurvey,
	pub user_library: Option<&'used Path>,
}

impl EnvironmentUse<'_> {
	fn beside_list(&self) -> &[FoundEnvironment] {
		if self.reach().searches_freely() {
			&self.survey.beside_list
		} else {
			&[]
		}
	}

	pub(crate) fn hidden_shim(&self) -> Option<PathBuf> {
		self.reach()
			.lives_in_environment()
			.then(|| self.library().hidden_shim())
			.flatten()
	}

	const fn library(&self) -> PythonLibrary<'_> {
		PythonLibrary {
			found_list: self.survey.found_list.as_slice(),
			search: self.search,
			store_folder: self.store_folder,
			user_library: self.user_library,
		}
	}

	fn outside(&self, library: &Path, is_imported: bool) -> SharedLibrary {
		SharedLibrary {
			is_environment: false,
			is_imported,
			label: folder_label(library, self.root),
			library: library.to_path_buf(),
			root: library.to_path_buf(),
		}
	}

	pub(crate) fn package_part(&self) -> PackagePart {
		let (mut found_list, library_list) = if self.reach().lives_in_environment() {
			let found_list = [self.survey.found_list.as_slice(), self.beside_list()].concat();
			(found_list, self.library().imported_list())
		} else {
			(Vec::new(), Vec::new())
		};
		let sdk = self
			.searched_sdk()
			.filter(|sdk| !found_list.iter().any(|found| found.is_same_folder(sdk)));
		found_list.extend(sdk);
		PackagePart::new(self.root.to_path_buf(), found_list, library_list)
	}

	pub(crate) const fn reach(&self) -> CheckReach<'_> {
		CheckReach { check: self.check }
	}

	fn searched_sdk(&self) -> Option<FoundEnvironment> {
		if !self.reach().searches_freely() && !self.need.uses_flutter() {
			return None;
		}
		SDK_PROGRAM_LIST
			.iter()
			.filter_map(|name| self.search.find(name))
			.find_map(|program| FoundEnvironment::flutter_around(&program.path))
	}

	pub(crate) fn shared(&self) -> SharedPackage {
		if !self.reach().lives_in_environment() {
			return SharedPackage::default();
		}
		let imported_list = self.library().imported_list();
		let user_library = real_list(self.user_library.map(Path::to_path_buf).into_iter());
		let seen = |library: &PathBuf| imported_list.contains(library);
		let library_list = self
			.survey
			.found_list
			.iter()
			.filter(|found| found.holds_package())
			.filter(|found| !(self.launcher.joins_the_active() && found.is_conda_base()))
			.map(|found| self.shared_environment(found, true))
			.chain(
				self.beside_list()
					.iter()
					.map(|found| self.shared_environment(found, false)),
			)
			.chain(
				imported_list
					.iter()
					.map(|library| self.outside(library, true)),
			)
			.chain(
				user_library
					.iter()
					.filter(|library| !seen(library))
					.map(|library| self.outside(library, false)),
			)
			.collect();
		SharedPackage::new(
			self.root.to_path_buf(),
			library_list,
			self.reach().imports_the_project() && !self.launcher.is_apart(),
			Installation::of(self.check, self.launcher),
		)
	}

	fn shared_environment(&self, found: &FoundEnvironment, is_used: bool) -> SharedLibrary {
		SharedLibrary {
			is_environment: is_used,
			is_imported: is_used,
			label: folder_label(&found.root, self.root),
			library: found.root.join(LIBRARY),
			root: found.root.clone(),
		}
	}
}
