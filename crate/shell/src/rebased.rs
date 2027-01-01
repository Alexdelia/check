use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::ShellEnv;
use crate::known_path::KnownPath;
use crate::place::Place;
use crate::shell_env::{CONFIG_VARIABLE, config_path};
use crate::spelling::tidy_path;
use crate::template::Template;

impl ShellEnv {
	#[must_use]
	pub fn own_folder_list(&self) -> &[PathBuf] {
		self.tool_folder_list.as_ref().unwrap_or(&self.path_list)
	}

	#[must_use]
	pub fn rebased(&self, from: &Path, to: &Path) -> Self {
		let folder = tidy_path(from);
		if folder.parent().is_none() {
			return self.clone();
		}
		let known_list = [KnownPath::new(Place::Root, folder)];
		let target = tidy_path(to);
		let moved = |value: &OsStr| Template::of(value, &known_list).filled(&|_| target.as_path());
		let moved_list = |list: &[PathBuf]| {
			list.iter()
				.map(|entry| PathBuf::from(moved(entry.as_os_str())))
				.collect()
		};
		Self {
			config: self.config.clone(),
			path_list: moved_list(&self.path_list),
			variable_map: self
				.variable_map
				.iter()
				.map(|(name, value)| (name.clone(), moved(value)))
				.collect(),
			said: self.said.clone(),
			tool_folder_list: self.tool_folder_list.as_deref().map(moved_list),
		}
	}

	pub(crate) fn with_config_apart(mut self) -> Self {
		self.config = config_path(&self.variable_map);
		drop(self.variable_map.remove(OsStr::new(CONFIG_VARIABLE)));
		self
	}
}
