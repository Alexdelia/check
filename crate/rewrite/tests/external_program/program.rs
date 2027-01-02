use std::env;
use std::path::PathBuf;

pub(crate) fn assert_on_path(name: &str) {
	assert!(program_on_path(name).is_some(), "{name} is not on PATH");
}

pub(crate) fn program_on_path(name: &str) -> Option<PathBuf> {
	env::split_paths(&env::var_os("PATH")?)
		.map(|folder| folder.join(name))
		.find(|place| place.is_file())
}
