use std::fs;
use std::path::{Path, PathBuf};

use crate::absent_shell::is_program;

const PROGRAM: &str = "check";
const WRAPPED_PROGRAM: &str = ".check-wrapped";

pub(crate) fn pinned_program(running: &Path, path_list: &[PathBuf]) -> Option<PathBuf> {
	let found = path_list
		.iter()
		.filter(|folder| folder.is_absolute())
		.map(|folder| folder.join(PROGRAM))
		.find(|path| is_program(path))?;
	let real = fs::canonicalize(&found).ok()?;
	(!is_running(&real, running)).then_some(found)
}

fn is_running(real: &Path, running: &Path) -> bool {
	let running_real = fs::canonicalize(running).unwrap_or_else(|_| running.to_path_buf());
	let wrapped = fs::canonicalize(real.with_file_name(WRAPPED_PROGRAM)).ok();
	real == running_real || wrapped.as_ref() == Some(&running_real)
}
