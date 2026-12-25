use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use crate::uri::{decoded, file_path};

#[test]
fn percent_escape_is_decoded() {
	assert_eq!(decoded("a%20b%25.py"), "a b%.py");
	assert_eq!(decoded("100%"), "100%");
	assert_eq!(decoded("%zz%+1%4"), "%zz%+1%4");
}

#[test]
fn text_that_cannot_be_a_uri_is_a_path() {
	assert_eq!(decoded("a b%20c"), "a b%20c");
}

#[test]
fn file_uri_is_an_absolute_path() {
	assert_eq!(
		file_path("file:///repo/a.py").unwrap(),
		Path::new("/repo/a.py")
	);
	assert_eq!(
		file_path("file://localhost/repo/caf%E9").unwrap(),
		Path::new(OsStr::from_bytes(b"/repo/caf\xe9"))
	);
	assert_eq!(
		file_path("file:/repo/a.py").unwrap(),
		Path::new("/repo/a.py")
	);
	assert_eq!(file_path("a.py"), None);
	assert_eq!(file_path("file:a.py"), None);
}
