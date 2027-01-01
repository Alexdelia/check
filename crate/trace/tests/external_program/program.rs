use std::env;
use std::path::PathBuf;

pub(crate) fn example(name: &str) -> PathBuf {
	let test = env::current_exe().unwrap();
	test.ancestors()
		.map(|folder| folder.join("examples").join(name))
		.find(|program| program.is_file())
		.unwrap_or_else(|| panic!("build the examples of this package too"))
}

pub(crate) fn launcher() -> PathBuf {
	example("launcher")
}

pub(crate) fn program_on_path(name: &str) -> PathBuf {
	env::split_paths(&env::var_os("PATH").unwrap())
		.map(|folder| folder.join(name))
		.find(|program| program.is_file())
		.unwrap_or_else(|| panic!("{name} is not on PATH"))
}
