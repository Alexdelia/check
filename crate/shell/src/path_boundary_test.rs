use crate::path_boundary::{ends_path, starts_path};

#[test]
fn absolute_path_starts_after_a_separator_or_an_option() {
	for before in [
		"",
		"a=",
		"/x:",
		"-I",
		"-isystem ",
		"-Wl,-rpath,",
		"@",
		"tool @",
		"git+file://",
		"/",
	] {
		assert!(starts_path(before.as_bytes()), "{before}");
	}
}

#[test]
fn path_inside_of_a_longer_path_does_not_start() {
	for before in [
		"/mnt",
		"/mnt/",
		"/mnt//",
		"a:/mnt",
		"$ORIGIN/..",
		"src",
		"a=src",
		"..",
		"my-src",
	] {
		assert!(!starts_path(before.as_bytes()), "{before}");
	}
}

#[test]
fn path_ends_where_its_last_name_ends() {
	for after in ["", "/x", ":/x", " ", "\"", "?dir=a"] {
		assert!(ends_path(after.as_bytes()), "{after}");
	}
	for after in ["sitory", "-2", ".git", "_x", "\u{e9}"] {
		assert!(!ends_path(after.as_bytes()), "{after}");
	}
}
