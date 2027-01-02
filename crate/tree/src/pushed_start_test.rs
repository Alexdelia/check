use std::ffi::OsStr;

use crate::pushed_start;
use crate::test_support::Repository;

const UNKNOWN: &str = "1111111111111111111111111111111111111111";

#[test]
fn what_is_pushed_starts_where_the_remote_ends() {
	let repository = Repository::new();
	let mut commit = |name: &str| {
		repository.write("a", name);
		repository.commit_id(name).to_string()
	};
	let [first, second, third] = ["one", "two", "three"].map(&mut commit);
	let git = repository.git();
	let start = |local: &str, known: Option<&str>| {
		pushed_start(&git, OsStr::new("origin"), local, known).unwrap()
	};
	assert_eq!(start(&third, None), None);
	assert_eq!(start(&third, Some(&first)), Some(first.clone()));
	repository.run(&["update-ref", "refs/remotes/other/main", &second]);
	assert_eq!(start(&third, Some(UNKNOWN)), None);
	repository.run(&["update-ref", "refs/remotes/origin/main", &first]);
	assert_eq!(start(&third, None), Some(first.clone()));
	assert_eq!(start(&third, Some(UNKNOWN)), Some(first.clone()));
	assert_eq!(start(&first, None), Some(first));
	repository.run(&["tag", "--annotate", "--message", "v", "v1", &third]);
	let tag = repository.answer(&["rev-parse", "v1"]);
	repository.run(&["update-ref", "refs/remotes/origin/main", &second]);
	assert_eq!(start(tag.trim(), None), Some(second));
}
