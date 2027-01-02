use std::path::Path;

use crate::repository_name::is_repository_name;

#[test]
fn only_what_git_keeps_in_its_folder_is_its_state() {
	for name in [
		"",
		"HEAD",
		"MERGE_HEAD",
		"config",
		"index",
		"index.lock",
		"packed-refs",
		"rebase-merge/done",
		"refs/heads/main",
	] {
		assert!(is_repository_name(Path::new(name)), "{name}");
	}
	for name in ["conda-meta/history", "pyproject.toml", "pyvenv.cfg"] {
		assert!(!is_repository_name(Path::new(name)), "{name}");
	}
}
