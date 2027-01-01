use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use shell::ShellEnv;

use crate::Place;
use crate::moved_value::MovedValue;
use crate::shell_base::ShellBase;
use crate::snapshot_rule::SnapshotRule;
use crate::template::{TEMPORARY_PLACEHOLDER, filled};
use crate::variable_name::{HOME, SEARCH_PATH, TEMPORARY_LIST};

const FOLDER_SEPARATOR: &str = ":";
const PRIVATE_HOME: &str = "{home}";
const PRIVATE_LINK: &str = "{link}";
const PYTHON_HOME: &str = "PYTHONHOME";

#[derive(Clone, Default, Eq, PartialEq)]
pub(crate) struct VariableLayer {
	pub base_map: BTreeMap<OsString, OsString>,
	pub caller_folder_list: Vec<PathBuf>,
	pub found_folder_list: Vec<PathBuf>,
	pub found_map: BTreeMap<OsString, OsString>,
	pub keyed_map: BTreeMap<OsString, OsString>,
	pub root: PathBuf,
	pub shell: Arc<ShellBase>,
	pub snapshot: SnapshotRule,
	pub template_map: BTreeMap<String, String>,
	pub user_map: BTreeMap<OsString, OsString>,
}

impl VariableLayer {
	fn folder_list(&self, root: &Path) -> Vec<PathBuf> {
		if root == self.root {
			return self.shell.env.path_list.clone();
		}
		let shell = ShellEnv {
			path_list: self.shell.env.path_list.clone(),
			..ShellEnv::default()
		};
		shell.rebased(&self.root, root).path_list
	}

	fn given_map(&self, place: &Place<'_>) -> BTreeMap<OsString, OsString> {
		let moved = |given_map| MovedValue::new(given_map, &self.root, place.root).into_map();
		let mut variable_map = moved(&self.shell.env.variable_map);
		let user_map = self
			.snapshot
			.placed_user_map(&self.user_map, moved(&self.user_map));
		for (name, value) in user_map.iter().chain(&self.base_map) {
			let _: &mut OsString = variable_map
				.entry(name.clone())
				.or_insert_with(|| value.clone());
		}
		let _: &mut OsString = variable_map
			.entry(HOME.into())
			.or_insert_with(|| place.home.into());
		variable_map.extend(moved(&self.keyed_map));
		if !self.found_map.is_empty() {
			drop(variable_map.remove(OsStr::new(PYTHON_HOME)));
			variable_map.extend(self.found_map.clone());
		}
		if place.root != self.root {
			self.snapshot.apply(&mut variable_map, place);
		}
		variable_map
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

	fn search_path(&self, place: &Place<'_>, is_linked: bool) -> OsString {
		let is_apart = place.root != self.root && self.snapshot.launcher.is_apart();
		let mut folder_list = if is_apart {
			Vec::new()
		} else {
			self.found_folder_list.clone()
		};
		folder_list.extend(self.folder_list(place.root));
		folder_list.extend(self.caller_folder_list.iter().cloned());
		if is_linked || folder_list.is_empty() {
			folder_list.push(place.link.to_path_buf());
		}
		joined(&folder_list)
	}

	pub(crate) fn variable_map(
		&self,
		place: &Place<'_>,
		is_linked: bool,
	) -> BTreeMap<OsString, OsString> {
		let mut variable_map = self.given_map(place);
		variable_map.extend(
			self.template_map
				.iter()
				.map(|(name, text)| (OsString::from(name), filled(text, place))),
		);
		variable_map.extend(
			TEMPORARY_LIST.map(|name| (OsString::from(name), place.temporary.as_os_str().into())),
		);
		drop(variable_map.insert(SEARCH_PATH.into(), self.search_path(place, is_linked)));
		variable_map
	}
}

fn joined(folder_list: &[PathBuf]) -> OsString {
	let mut known_set = BTreeSet::new();
	folder_list
		.iter()
		.map(|folder| folder.as_os_str())
		.filter(|folder| known_set.insert(*folder))
		.collect::<Vec<_>>()
		.join(FOLDER_SEPARATOR.as_ref())
}
