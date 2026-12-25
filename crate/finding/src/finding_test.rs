use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use crate::Finding;

#[test]
fn place_shows_what_is_known() {
	let finding = Finding::error("x");
	assert_eq!(finding.place(), "");
	assert_eq!(finding.clone().line(3).place(), "");
	assert_eq!(finding.clone().at("src/a.rs").place(), "src/a.rs");
	assert_eq!(finding.clone().at("src/a.rs").column(5).place(), "src/a.rs");
	assert_eq!(
		finding.clone().at("src/a.rs").line(12).place(),
		"src/a.rs:12"
	);
	assert_eq!(
		finding.at("src/a.rs").line(12).column(5).place(),
		"src/a.rs:12:5"
	);
}

#[test]
fn place_is_lossy() {
	let path = Path::new(OsStr::from_bytes(b"caf\xe9.rs"));
	assert_eq!(
		Finding::warning("x").at(path).line(1).place(),
		"caf\u{fffd}.rs:1"
	);
}
