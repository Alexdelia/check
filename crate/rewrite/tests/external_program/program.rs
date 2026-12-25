use std::env;

pub(crate) fn assert_on_path(name: &str) {
	let found =
		env::split_paths(&env::var_os("PATH").unwrap()).any(|folder| folder.join(name).is_file());
	assert!(found, "{name} is not on PATH");
}
