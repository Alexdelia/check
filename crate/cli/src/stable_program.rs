use std::fs;
use std::path::{Path, PathBuf};

use workspace::is_in_store;

const PROGRAM: &str = "check";

pub(crate) fn stable_program(
	running: &Path,
	search_path: &[PathBuf],
	known: Option<PathBuf>,
) -> PathBuf {
	let real = fs::canonicalize(running).ok();
	let is_running = |candidate: &PathBuf| fs::canonicalize(candidate).ok() == real;
	search_path
		.iter()
		.filter(|folder| folder.is_absolute() && !is_in_store(folder))
		.map(|folder| folder.join(PROGRAM))
		.find(|candidate| real.is_some() && is_running(candidate))
		.or_else(|| known.filter(|program| is_in_store(running) && !is_in_store(program)))
		.unwrap_or_else(|| running.to_path_buf())
}
