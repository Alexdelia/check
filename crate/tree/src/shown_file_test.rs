use std::path::Path;

use crate::test_support::Repository;

#[test]
fn only_what_git_would_show_counts() {
	let repository = Repository::new();
	repository.write(".gitignore", "cache/\n");
	repository.write("cache/x", "x");
	repository.write("own/.gitignore", "*\n");
	repository.write("own/x", "x");
	repository.write("tracked/x", "x");
	repository.commit("first");
	repository.write("new [1]/x", "x");
	let git = repository.git();

	for (path, is_shown) in [
		("cache", false),
		("cache/x", false),
		("own", false),
		("gone", false),
		("tracked", true),
		("tracked/x", true),
		("new [1]", true),
		("new [1]/x", true),
	] {
		assert_eq!(
			git.has_shown_file(Path::new(path)).unwrap(),
			is_shown,
			"{path}"
		);
	}
}
