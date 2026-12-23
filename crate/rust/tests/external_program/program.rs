use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use capture::{Call, Capture as _, Captured, System};

const KEPT_LIST: [&str; 2] = ["DX_DIR", "PATH"];
const KEPT_PREFIX: &str = "NIX_";

pub(crate) fn environment(home: &Path) -> Vec<(OsString, OsString)> {
	env::vars_os()
		.filter(|(name, _)| {
			let text = name.to_string_lossy();
			KEPT_LIST.contains(&text.as_ref()) || text.starts_with(KEPT_PREFIX)
		})
		.chain([
			("CARGO_HOME".into(), home.join("cargo").into()),
			("GIT_CONFIG_GLOBAL".into(), "/dev/null".into()),
			("GIT_CONFIG_NOSYSTEM".into(), "1".into()),
			("HOME".into(), home.into()),
			("TMPDIR".into(), home.into()),
		])
		.collect()
}

pub(crate) fn program_on_path(name: &str) -> PathBuf {
	env::split_paths(&env::var_os("PATH").unwrap())
		.map(|directory| directory.join(name))
		.find(|path| path.is_file())
		.unwrap()
}

pub(crate) fn run(
	name: &str,
	argument_list: &[&str],
	directory: &Path,
	env_list: &[(OsString, OsString)],
) -> Captured {
	let call = env_list.iter().cloned().fold(
		Call::new(program_on_path(name), directory)
			.argument_list(argument_list)
			.env_clear(),
		|known, (variable, value)| known.env(variable, value),
	);
	let output = System.run(&call).unwrap();
	assert!(
		output.passed(),
		"{name} {argument_list:?}\n{text}",
		text = output.error_text()
	);
	output
}

pub(crate) fn target_runner() -> PathBuf {
	env::current_exe()
		.unwrap()
		.ancestors()
		.map(|folder| folder.join("examples/target_runner"))
		.find(|path| path.is_file())
		.unwrap()
}
