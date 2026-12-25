use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use source::VariableRead;

use crate::TestRequest;

const CONFIG_FOLDER: &str = ".cargo";
const CONFIG_LIST: [&str; 2] = ["config", "config.toml"];
const HOME: &str = "HOME";
const HOME_CONFIG: &str = "CARGO_HOME";
const SEARCH_PATH: &str = "PATH";
const TABLE: &str = "env";
const WORKING_FOLDER_LIST: [&str; 2] = ["OLDPWD", "PWD"];

#[derive(Debug)]
pub(crate) struct ForeignVariable {
	config_text: String,
	rooted_set: BTreeSet<String>,
}

impl ForeignVariable {
	pub(crate) fn is_read(&self, read: &VariableRead<'_>) -> bool {
		(read.has_unknown && (!self.rooted_set.is_empty() || self.config_text.contains(TABLE)))
			|| read.name_list.iter().any(|name| {
				WORKING_FOLDER_LIST.contains(name)
					|| self.rooted_set.contains(*name)
					|| self.config_text.contains(name)
			})
	}

	pub(crate) fn of(request: &TestRequest<'_>, root_list: &[&Path]) -> Self {
		let home = request
			.variable(HOME_CONFIG)
			.map(PathBuf::from)
			.or_else(|| Some(Path::new(request.variable(HOME)?).join(CONFIG_FOLDER)));
		let config_text = root_list
			.iter()
			.flat_map(|root| root.ancestors())
			.map(|folder| folder.join(CONFIG_FOLDER))
			.chain(home)
			.collect::<BTreeSet<_>>()
			.iter()
			.flat_map(|folder| CONFIG_LIST.map(|name| folder.join(name)))
			.filter_map(|path| fs::read_to_string(path).ok())
			.collect();
		let rooted_set = request
			.env_list
			.iter()
			.filter(|(name, value)| name != SEARCH_PATH && is_rooted(value, root_list))
			.map(|(name, _)| name.to_string_lossy().into_owned())
			.collect();
		Self {
			config_text,
			rooted_set,
		}
	}
}

fn is_rooted(value: &OsStr, root_list: &[&Path]) -> bool {
	root_list
		.iter()
		.any(|root| Path::new(value).starts_with(root))
}
