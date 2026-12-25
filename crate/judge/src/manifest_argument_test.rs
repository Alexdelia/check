use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;
use std::path::{Path, PathBuf};

use crate::manifest_argument::argument_list;

fn arguments(text: &str) -> Vec<String> {
	text.split(' ').map(str::to_owned).collect()
}

#[test]
fn folder_of_the_check_chooses_the_workspace() {
	let given = arguments("--workspace");
	assert_eq!(argument_list(&given, Path::new("")).unwrap(), given);
	assert_eq!(
		argument_list(&given, Path::new("tool")).unwrap(),
		arguments("--manifest-path tool/Cargo.toml --workspace")
	);
	let own = arguments("--manifest-path=other/Cargo.toml");
	assert_eq!(argument_list(&own, Path::new("tool")).unwrap(), own);
}

#[test]
fn folder_that_is_not_utf_8_is_broken() {
	let folder = PathBuf::from(OsString::from_vec(b"a\xff".to_vec()));
	let breakage = argument_list(&[], &folder).unwrap_err();
	assert_eq!(
		breakage.message,
		"cannot test in a\u{fffd}: its name is not UTF-8"
	);
}
