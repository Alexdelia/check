use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use setting::ROOT_PLACEHOLDER;
use shell::ShellEnv;

use crate::Place;
use crate::template::{TEMPORARY_PLACEHOLDER, filled};
use crate::variable_name::{HOME, SEARCH_PATH, TEMPORARY_LIST};

const FOLDER_SEPARATOR: &str = ":";
const PRIVATE_HOME: &str = "{home}";
const PRIVATE_LINK: &str = "{link}";

#[derive(Clone, Default, Eq, PartialEq)]
pub(crate) struct Recipe {
	pub base_map: BTreeMap<OsString, OsString>,
	pub caller_folder_list: Vec<PathBuf>,
	pub root: PathBuf,
	pub rooted: ShellEnv,
	pub template_map: BTreeMap<String, String>,
}

impl Recipe {
	pub(crate) fn keyed(&self) -> ShellEnv {
		self.rooted.rebased(&self.root, Path::new(ROOT_PLACEHOLDER))
	}

	pub(crate) fn planned_map(&self) -> BTreeMap<OsString, OsString> {
		let place = Place {
			home: Path::new(PRIVATE_HOME),
			link: Path::new(PRIVATE_LINK),
			root: &self.root,
			temporary: Path::new(TEMPORARY_PLACEHOLDER),
		};
		self.variable_map(&place, false)
	}

	fn rooted_at(&self, root: &Path) -> ShellEnv {
		if root == self.root {
			self.rooted.clone()
		} else {
			self.rooted.rebased(&self.root, root)
		}
	}

	pub(crate) fn variable_map(
		&self,
		place: &Place<'_>,
		is_linked: bool,
	) -> BTreeMap<OsString, OsString> {
		let rooted = self.rooted_at(place.root);
		let search_path = joined(
			rooted
				.path_list
				.iter()
				.chain(&self.caller_folder_list)
				.map(PathBuf::as_path)
				.chain(is_linked.then_some(place.link)),
		);
		let mut variable_map =
			BTreeMap::from([(OsString::from(HOME), place.home.as_os_str().to_owned())]);
		variable_map.extend(self.base_map.clone());
		variable_map.extend(rooted.variable_map);
		variable_map.extend(
			self.template_map
				.iter()
				.map(|(name, text)| (OsString::from(name), filled(text, place))),
		);
		variable_map.extend(
			TEMPORARY_LIST.map(|name| (OsString::from(name), place.temporary.as_os_str().into())),
		);
		drop(variable_map.insert(SEARCH_PATH.into(), search_path));
		variable_map
	}
}

fn joined<'folder>(folder_list: impl Iterator<Item = &'folder Path>) -> OsString {
	let mut text = OsString::new();
	for folder in folder_list {
		if !text.is_empty() {
			text.push(FOLDER_SEPARATOR);
		}
		text.push(folder);
	}
	text
}
