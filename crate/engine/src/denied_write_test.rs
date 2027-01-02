use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;

use crate::denied_write::denied_text;

#[test]
fn place_that_was_to_be_changed_is_named_from_the_root() {
	let folder = TempDir::new().unwrap();
	let top = folder.path().canonicalize().unwrap();
	let root = top.join("root");
	let environment_list: Vec<PathBuf> = vec![root.join(".venv"), top.join("outside")];
	for environment in &environment_list {
		fs::create_dir_all(environment).unwrap();
	}
	let text = |path: PathBuf| denied_text(&root, &environment_list, &path).0;
	assert_eq!(
		text(root.join(".venv/lib/x.pth")),
		"tried to change .venv of the worktree: lib/x.pth"
	);
	assert_eq!(
		text(root.join(".venv")),
		"tried to change .venv of the worktree"
	);
	assert_eq!(text(root.join("a")), "tried to change a of the worktree");
	assert_eq!(
		text(top.join("outside/a")),
		format!("tried to change {top}/outside: a", top = top.display())
	);
}
