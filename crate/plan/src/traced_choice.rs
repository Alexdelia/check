use std::fs;
use std::path::{Component, Path};

use trace::{Access, Trace};

use crate::remembered_choice::{CONFIG_LIST, PYTEST_LIST, chosen_in_config};

const PYTEST_PACKAGE: &str = "_pytest";

pub(crate) fn traced_choice(trace: &Trace) -> Option<String> {
	let read_iter = || {
		trace
			.access_map
			.iter()
			.filter(|(_, access)| **access == Access::Read)
			.map(|(path, _)| path.as_path())
	};
	read_iter()
		.filter(|path| is_named(path, &CONFIG_LIST))
		.find_map(|path| chosen_in_config(&fs::read_to_string(path).ok()?))
		.filter(|_| read_iter().any(is_of_pytest))
}

fn is_named(path: &Path, name_list: &[&str]) -> bool {
	path.file_name()
		.is_some_and(|file| name_list.iter().any(|name| file == *name))
}

fn is_of_pytest(path: &Path) -> bool {
	is_named(path, &PYTEST_LIST)
		|| path
			.components()
			.any(|component| component == Component::Normal(PYTEST_PACKAGE.as_ref()))
}
