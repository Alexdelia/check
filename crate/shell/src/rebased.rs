use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::ShellEnv;
use crate::known_path::KnownPath;
use crate::place::Place;
use crate::spelling::tidy_path;
use crate::template::Template;

impl ShellEnv {
	#[must_use]
	pub fn rebased(&self, from: &Path, to: &Path) -> Self {
		let folder = tidy_path(from);
		if folder.parent().is_none() {
			return self.clone();
		}
		let known_list = [KnownPath::new(Place::Root, folder)];
		let target = tidy_path(to);
		let moved = |value: &OsStr| Template::of(value, &known_list).filled(&|_| target.as_path());
		Self {
			path_list: self
				.path_list
				.iter()
				.map(|entry| PathBuf::from(moved(entry.as_os_str())))
				.collect(),
			variable_map: self
				.variable_map
				.iter()
				.map(|(name, value)| (name.clone(), moved(value)))
				.collect(),
		}
	}
}
