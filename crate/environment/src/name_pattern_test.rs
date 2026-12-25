use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;

use crate::name_pattern::matches;

#[test]
fn star_stands_for_any_text() {
	for (pattern, name) in [
		("DATABASE_*", "DATABASE_URL"),
		("DATABASE_*", "DATABASE_"),
		("*", "A"),
		("*_URL", "DATABASE_URL"),
		("A*C", "AC"),
		("A*B*C", "AxBxC"),
		("A*B*B", "ABB"),
	] {
		assert!(matches(pattern, OsStr::new(name)), "{pattern} {name}");
	}
	for (pattern, name) in [
		("DATABASE", "DATABASE_URL"),
		("DATABASE_*", "MY_DATABASE_URL"),
		("A*B*B", "AB"),
		("AB*BC", "ABC"),
	] {
		assert!(!matches(pattern, OsStr::new(name)), "{pattern} {name}");
	}
	assert!(matches("A*", OsStr::from_bytes(b"A\xff")));
}
