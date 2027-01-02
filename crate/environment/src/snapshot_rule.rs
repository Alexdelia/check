use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::Path;

use crate::Place;
use crate::environment_survey::UV_VARIABLE;
use crate::found_environment::{CONDA_NAME_VARIABLE, CONDA_VARIABLE, PYTHON_VARIABLE};
use crate::launcher::Launcher;
use crate::tool_folder::is_tool_folder_name;
use crate::variable_name::HOME;

const ACTIVE_LIST: [&str; 3] = [CONDA_NAME_VARIABLE, CONDA_VARIABLE, PYTHON_VARIABLE];
const NO_SYNC: &str = "UV_NO_SYNC";
const OWN_FOLDER_LIST: [(&str, &str); 2] = [
	("pipenv", "WORKON_HOME"),
	("poetry", "POETRY_VIRTUALENVS_PATH"),
];

#[derive(Clone, Default, Eq, PartialEq)]
pub(crate) struct SnapshotRule {
	pub has_environment: bool,
	pub is_placed: bool,
	pub launcher: Launcher,
	pub searches_freely: bool,
}

impl SnapshotRule {
	pub(crate) fn apply(&self, variable_map: &mut BTreeMap<OsString, OsString>, place: &Place<'_>) {
		if self.launcher.starts("uv") || self.launcher.starts("uvx") {
			for name in ACTIVE_LIST {
				drop(variable_map.remove(OsStr::new(name)));
			}
		}
		let is_shared = variable_map
			.get(OsStr::new(UV_VARIABLE))
			.map(Path::new)
			.is_some_and(|folder| folder.is_absolute() && !folder.starts_with(place.root));
		if is_shared {
			drop(variable_map.remove(OsStr::new(UV_VARIABLE)));
		}
		if self.is_placed {
			drop(variable_map.insert(NO_SYNC.into(), "1".into()));
		}
		if !self.has_environment {
			let own_list = OWN_FOLDER_LIST
				.iter()
				.filter(|(launcher, _)| self.searches_freely || self.launcher.starts(launcher))
				.map(|(_, name)| (OsString::from(name), place.temporary.as_os_str().to_owned()));
			variable_map.extend(own_list);
		}
	}

	pub(crate) fn placed_user_map(
		&self,
		user_map: &BTreeMap<OsString, OsString>,
		moved_map: BTreeMap<OsString, OsString>,
	) -> BTreeMap<OsString, OsString> {
		let mut placed_map = moved_map;
		for (name, real) in user_map {
			if let Some(value) = placed_map.get_mut(name)
				&& self.stays(name, Path::new(value))
			{
				value.clone_from(real);
			}
		}
		placed_map
	}

	fn stays(&self, name: &OsStr, moved: &Path) -> bool {
		let is_setting = self.launcher.reads(name) && !is_tool_folder_name(name);
		name == HOME || (!is_setting && !moved.exists())
	}
}
