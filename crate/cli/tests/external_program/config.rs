use std::path::PathBuf;

use crate::project::Project;

#[test]
fn a_written_configuration_file_is_named() {
	let project = Project::bare(&[]);
	let ended = project.check(&["config", "init"]);
	assert_eq!(ended.code, Some(0_i32), "{ended:?}");
	let path = PathBuf::from(ended.output.trim_end());
	assert!(path.starts_with(project.outside("home")), "{ended:?}");
	assert!(path.is_file(), "{ended:?}");
}
