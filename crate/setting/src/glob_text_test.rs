use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use crate::FileRule;
use crate::glob_text::literal_glob;

#[test]
fn literal_glob_matches_only_its_own_path() {
	for name in ["a.md", "a*", "a?b", "[a]", "{a,b}", "!a", "a\\b", "dir/a b"] {
		let glob = literal_glob(Path::new(name)).unwrap();
		let rule = FileRule::new(&[glob], &[]).unwrap();

		assert!(rule.selects(Path::new(name)), "{name}");
		assert!(!rule.selects(Path::new("ab")), "{name}");
		assert!(!rule.selects(&Path::new("sub").join(name)), "{name}");
	}
}

#[test]
fn literal_glob_of_a_folder_holds_its_files() {
	let rule = FileRule::new(&[literal_glob(Path::new("doc")).unwrap()], &[]).unwrap();
	assert!(rule.selects(Path::new("doc/deep/a.md")));
	assert!(!rule.selects(Path::new("doctor/a.md")));
}

#[test]
fn literal_glob_needs_text() {
	assert_eq!(literal_glob(Path::new(OsStr::from_bytes(b"\xff"))), None);
}
