use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::test_support::{Repository, file};

fn staged_list(repository: &Repository) -> Vec<PathBuf> {
	repository
		.git()
		.index_tree(None)
		.unwrap()
		.iter()
		.map(|located| located.0.to_path_buf())
		.collect()
}

#[test]
fn only_the_literal_paths_are_staged() {
	let repository = Repository::new();
	for name in ["*", "a", "-n", ":(top)b", "b", "with\nnewline", "?"] {
		repository.write(name, "1");
	}
	let raw = Path::new(OsStr::from_bytes(b"raw\xff"));
	fs::write(repository.root().join(raw), "1").unwrap();
	let path_list: [PathBuf; 5] = [
		"*".into(),
		"-n".into(),
		":(top)b".into(),
		raw.to_path_buf(),
		"with\nnewline".into(),
	];
	repository.git().stage(None, &path_list).unwrap();
	assert_eq!(staged_list(&repository), path_list);
}

#[test]
fn modification_and_deletion_are_staged() {
	let repository = Repository::new();
	repository.write("changed", "1");
	repository.write("deleted", "1");
	repository.write("other", "1");
	repository.commit("one");
	repository.write("changed", "2");
	repository.write("other", "2");
	fs::remove_file(repository.path("deleted")).unwrap();
	let git = repository.git();
	git.stage(None, &["changed".into(), "deleted".into()])
		.unwrap();
	let tree = git.index_tree(None).unwrap();
	assert_eq!(tree.get(Path::new("changed")), Some(&file("2")));
	assert_eq!(tree.get(Path::new("deleted")), None);
	assert_eq!(tree.get(Path::new("other")), Some(&file("1")));
}

#[test]
fn empty_list_stages_nothing_and_unknown_path_is_an_error() {
	let repository = Repository::new();
	repository.write("file", "1");
	let git = repository.git();
	git.stage(None, &[]).unwrap();
	assert_eq!(staged_list(&repository), Vec::<PathBuf>::new());
	let error = git.stage(None, &["gone".into()]).unwrap_err().to_string();
	assert!(error.contains("'gone' did not match any files"), "{error}");
}
