use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use shell::ShellEnv;

use crate::Place;
use crate::moved_value::MovedValue;
use crate::shell_base::ShellBase;
use crate::template::{TEMPORARY_PLACEHOLDER, filled};
use crate::variable_name::{HOME, SEARCH_PATH, TEMPORARY_LIST};

const FOLDER_SEPARATOR: &str = ":";
const PRIVATE_HOME: &str = "{home}";
const PRIVATE_LINK: &str = "{link}";

#[derive(Clone, Default, Eq, PartialEq)]
pub(crate) struct VariableLayer {
	pub base_map: BTreeMap<OsString, OsString>,
	pub caller_folder_list: Vec<PathBuf>,
	pub keyed_map: BTreeMap<OsString, OsString>,
	pub root: PathBuf,
	pub shell: Arc<ShellBase>,
	pub template_map: BTreeMap<String, String>,
}

impl VariableLayer {
	fn folder_list(&self, root: &Path) -> Vec<PathBuf> {
		if root == self.root {
			return self.shell.env.path_list.clone();
		}
		let shell = ShellEnv {
			path_list: self.shell.env.path_list.clone(),
			variable_map: BTreeMap::new(),
		};
		shell.rebased(&self.root, root).path_list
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

	pub(crate) fn variable_map(
		&self,
		place: &Place<'_>,
		is_linked: bool,
	) -> BTreeMap<OsString, OsString> {
		let mut folder_list = self.folder_list(place.root);
		folder_list.extend(self.caller_folder_list.iter().cloned());
		if is_linked || folder_list.is_empty() {
			folder_list.push(place.link.to_path_buf());
		}
		let moved = |given_map| MovedValue::new(given_map, &self.root, place.root).into_map();
		let mut variable_map = moved(&self.shell.env.variable_map);
		for (name, value) in &self.base_map {
			let _: &mut OsString = variable_map
				.entry(name.clone())
				.or_insert_with(|| value.clone());
		}
		let _: &mut OsString = variable_map
			.entry(HOME.into())
			.or_insert_with(|| place.home.into());
		variable_map.extend(moved(&self.keyed_map));
		variable_map.extend(
			self.template_map
				.iter()
				.map(|(name, text)| (OsString::from(name), filled(text, place))),
		);
		variable_map.extend(
			TEMPORARY_LIST.map(|name| (OsString::from(name), place.temporary.as_os_str().into())),
		);
		drop(variable_map.insert(SEARCH_PATH.into(), joined(&folder_list)));
		variable_map
	}
}

fn joined(folder_list: &[PathBuf]) -> OsString {
	folder_list
		.iter()
		.map(|folder| folder.as_os_str())
		.collect::<Vec<_>>()
		.join(FOLDER_SEPARATOR.as_ref())
}
