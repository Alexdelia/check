use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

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
			("LC_ALL".into(), "C.UTF-8".into()),
			("TMPDIR".into(), home.into()),
		])
		.collect()
}

pub(crate) fn target_runner() -> PathBuf {
	env::current_exe()
		.unwrap()
		.ancestors()
		.map(|folder| folder.join("examples/judge_target_runner"))
		.find(|path| path.is_file())
		.unwrap()
}
