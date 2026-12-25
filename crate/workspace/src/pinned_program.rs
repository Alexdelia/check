use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

const EXECUTE_BIT_SET: u32 = 0o111;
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

fn is_program(path: &Path) -> bool {
	fs::metadata(path).is_ok_and(|metadata| {
		metadata.is_file() && metadata.permissions().mode() & EXECUTE_BIT_SET != 0
	})
}

fn is_running(real: &Path, running: &Path) -> bool {
	let running_real = fs::canonicalize(running).unwrap_or_else(|_| running.to_path_buf());
	let wrapped = fs::canonicalize(real.with_file_name(WRAPPED_PROGRAM)).ok();
	real == running_real || wrapped.as_ref() == Some(&running_real)
}
