use std::env;
use std::path::PathBuf;

pub(crate) fn program_on_path(name: &str) -> Option<PathBuf> {
	env::split_paths(&env::var_os("PATH")?)
		.map(|folder| folder.join(name))
		.find(|program| program.is_file())
}
