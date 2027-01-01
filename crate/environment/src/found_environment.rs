use std::collections::BTreeMap;
use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};

use crate::Caller;
use crate::environment_text::FLUTTER_MARK_LIST;
use crate::variable_name::is_barred;

const CONDA_BASE_MARK: &str = "condabin";
pub(crate) const CONDA_MARK: &str = "conda-meta";
pub(crate) const CONDA_NAME_VARIABLE: &str = "CONDA_DEFAULT_ENV";
pub(crate) const CONDA_VARIABLE: &str = "CONDA_PREFIX";
const FLUTTER_FOLDER: &str = ".fvm/flutter_sdk";
const FLUTTER_PROGRAM: &str = "bin/flutter";
const PLACE_LIST: [&str; 4] = ["HOME", "OLDPWD", "PWD", "_"];
const PROGRAM_FOLDER: &str = "bin";
pub(crate) const PYTHON_MARK: &str = "pyvenv.cfg";
pub(crate) const PYTHON_VARIABLE: &str = "VIRTUAL_ENV";
pub const ACTIVE_ENVIRONMENT_LIST: [&str; 2] = [PYTHON_VARIABLE, CONDA_VARIABLE];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EnvironmentKind {
	Conda,
	Flutter,
	Python,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FoundEnvironment {
	pub kind: EnvironmentKind,
	pub program_folder: PathBuf,
	pub root: PathBuf,
	pub variable_map: BTreeMap<OsString, OsString>,
}

impl FoundEnvironment {
	pub(crate) fn active(caller: &Caller) -> Option<Self> {
		let folder = |name: &str| {
			caller
				.variable(name)
				.map(PathBuf::from)
				.filter(|folder| folder.is_absolute())
		};
		folder(PYTHON_VARIABLE)
			.and_then(Self::python)
			.or_else(|| Self::conda(folder(CONDA_VARIABLE)?, caller))
	}

	fn conda(root: PathBuf, caller: &Caller) -> Option<Self> {
		root.join(CONDA_MARK).is_dir().then(|| Self {
			kind: EnvironmentKind::Conda,
			program_folder: root.join(PROGRAM_FOLDER),
			variable_map: caller
				.variable_map
				.iter()
				.filter(|(name, value)| {
					*name == CONDA_NAME_VARIABLE || (!is_place(name) && leads_into(value, &root))
				})
				.map(|(name, value)| (name.clone(), value.clone()))
				.collect(),
			root,
		})
	}

	pub(crate) fn flutter(folder: &Path) -> Option<Self> {
		let root = folder.join(FLUTTER_FOLDER);
		let program_folder = root.join(PROGRAM_FOLDER);
		program_folder.is_dir().then_some(Self {
			kind: EnvironmentKind::Flutter,
			program_folder,
			root,
			variable_map: BTreeMap::new(),
		})
	}

	pub(crate) fn flutter_around(program: &Path) -> Option<Self> {
		let real = fs::canonicalize(program).ok()?;
		let program_folder = real.parent()?.to_path_buf();
		let root = program_folder.parent()?.to_path_buf();
		let is_sdk = root.join(FLUTTER_PROGRAM).is_file()
			&& FLUTTER_MARK_LIST
				.iter()
				.any(|mark| root.join(mark).is_file());
		is_sdk.then_some(Self {
			kind: EnvironmentKind::Flutter,
			program_folder,
			root,
			variable_map: BTreeMap::new(),
		})
	}

	pub(crate) fn holds_package(&self) -> bool {
		self.kind != EnvironmentKind::Flutter
	}

	pub(crate) fn is_conda_base(&self) -> bool {
		self.kind == EnvironmentKind::Conda && self.root.join(CONDA_BASE_MARK).is_dir()
	}

	pub(crate) fn is_same_folder(&self, other: &Self) -> bool {
		self.root == other.root
			|| fs::canonicalize(&self.root)
				.ok()
				.zip(fs::canonicalize(&other.root).ok())
				.is_some_and(|(one, two)| one == two)
	}

	pub(crate) fn python(root: PathBuf) -> Option<Self> {
		let program_folder = root.join(PROGRAM_FOLDER);
		(root.join(PYTHON_MARK).is_file() && program_folder.is_dir()).then(|| Self {
			kind: EnvironmentKind::Python,
			program_folder,
			variable_map: BTreeMap::from([(PYTHON_VARIABLE.into(), root.clone().into_os_string())]),
			root,
		})
	}
}

fn is_place(name: &OsStr) -> bool {
	is_barred(name) || PLACE_LIST.iter().any(|known| name == *known)
}

fn leads_into(value: &OsStr, root: &Path) -> bool {
	let folder_list: Vec<PathBuf> = env::split_paths(value)
		.filter(|folder| !folder.as_os_str().is_empty())
		.collect();
	folder_list.iter().all(|folder| folder.is_absolute())
		&& folder_list.iter().any(|folder| folder.starts_with(root))
}
