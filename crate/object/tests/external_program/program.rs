use std::env;
use std::path::PathBuf;

pub(crate) fn program_on_path(name: &str) -> PathBuf {
	env::split_paths(&env::var_os("PATH").unwrap())
		.map(|folder| folder.join(name))
		.find(|program| program.is_file())
		.unwrap_or_else(|| panic!("{name} is not on PATH"))
}
