use std::path::{Path, PathBuf};

use crate::Subject;

#[test]
fn only_a_project_has_no_path() {
	let place = Path::new("crate/a");
	assert_eq!(Subject::Directory(PathBuf::from(place)).path(), Some(place));
	assert_eq!(Subject::File(PathBuf::from(place)).path(), Some(place));
	assert_eq!(Subject::Project.path(), None);
}
