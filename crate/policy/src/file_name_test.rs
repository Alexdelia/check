use std::path::Path;

use crate::file_name::{file_name, has_suffix};

#[test]
fn file_name_is_the_last_component() {
	assert_eq!(file_name(Path::new("a/b.rs")), b"b.rs");
	assert_eq!(file_name(Path::new("")), b"");
	assert_eq!(file_name(Path::new("..")), b"");
}

#[test]
fn has_suffix_reads_the_whole_path_as_the_shell_glob_does() {
	assert!(has_suffix(Path::new("a/b.rs"), ".rs"));
	assert!(has_suffix(Path::new("a/.rs"), ".rs"));
	assert!(!has_suffix(Path::new("a/b.RS"), ".rs"));
	assert!(!has_suffix(Path::new("a/b.rs.txt"), ".rs"));
}
