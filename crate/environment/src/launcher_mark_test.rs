use std::fs;

use tempfile::TempDir;

use crate::launcher_mark::{locked_launcher_list, marked_launcher_list};

#[test]
fn project_file_and_lock_file_name_the_launcher() {
	let folder = TempDir::new().unwrap();
	let write = |name: &str, text: &str| fs::write(folder.path().join(name), text).unwrap();
	write("pyproject.toml", "[tool.ruff]\n# [tool.poetry]\n");
	assert_eq!(marked_launcher_list(folder.path()).count(), 0);
	write("pyproject.toml", "[tool.poetry.dependencies]\n");
	assert_eq!(
		marked_launcher_list(folder.path()).collect::<Vec<_>>(),
		["poetry"]
	);
	assert_eq!(locked_launcher_list(folder.path()).count(), 0);
	write("Pipfile.lock", "");
	assert_eq!(
		locked_launcher_list(folder.path()).collect::<Vec<_>>(),
		["pipenv"]
	);
}
