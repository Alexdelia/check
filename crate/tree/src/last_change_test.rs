use std::path::Path;

use crate::test_support::Repository;

const PATH: &str = "dx/check.toml";

#[test]
fn removal_is_the_last_change() {
	let repository = Repository::new();
	repository.write(PATH, "a");
	repository.commit("add");
	repository.run(&["rm", "--quiet", PATH]);
	let removal = repository.commit_index_id("remove");
	repository.write("b", "b");
	repository.commit("later");

	let found = repository
		.git()
		.last_change("HEAD", Path::new(PATH))
		.unwrap();

	assert_eq!(found, Some(removal));
}

#[test]
fn merge_that_drops_the_file_is_its_last_change() {
	let repository = Repository::new();
	repository.write("a", "a");
	repository.commit("start");
	repository.run(&["switch", "--quiet", "--create", "side"]);
	repository.write(PATH, "a");
	repository.commit("add");
	repository.run(&["switch", "--quiet", "main"]);
	repository.write("b", "b");
	repository.commit("other");
	let git = repository.git();
	assert_eq!(git.last_change("HEAD", Path::new(PATH)).unwrap(), None);

	repository.run(&[
		"merge",
		"--quiet",
		"--strategy=ours",
		"--message=merge",
		"side",
	]);

	assert_eq!(
		git.last_change("HEAD", Path::new(PATH)).unwrap(),
		Some(repository.head())
	);
}
