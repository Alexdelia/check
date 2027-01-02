use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;

use crate::project::Project;

#[test]
fn a_mode_git_was_told_to_ignore_is_the_one_of_the_index() {
	let project = Project::new("preset = [\"executable\"]\n");
	for name in ["plain", "tool"] {
		project.write(name, "a\n");
	}
	project.git(&["add", "."]);
	project.git(&["update-index", "--chmod=+x", "tool"]);
	project.git(&["config", "core.fileMode", "false"]);
	for name in ["plain", "new"] {
		project.write(name, "a\n");
		let path = project.root().join(name);
		fs::set_permissions(path, Permissions::from_mode(0o755)).unwrap();
	}
	let told = || {
		let shown = project.shown(&["run", "full", "--stage", "commit"]);
		["plain:", "new:", "tool:"].map(|name| shown.contains(&format!("error: {name}")))
	};
	assert_eq!(told(), [false, false, true]);
	project.git(&["config", "core.fileMode", "true"]);
	assert_eq!(told(), [true, true, false]);
}
