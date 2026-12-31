use std::ffi::OsString;
use std::io::{Error, ErrorKind};

use proc::LaunchStep as _;
use tempfile::TempDir;

use crate::watch_step::WatchStep;

#[test]
fn command_goes_on_when_nobody_waits_for_it() {
	let folder = TempDir::new().unwrap();
	let nobody_there = [OsString::from(folder.path()), OsString::from("7")];
	for word_list in [[].as_slice(), &nobody_there, &[OsString::from("a")]] {
		let mut step = WatchStep::default();
		assert!(step.before_command(word_list).is_ok(), "{word_list:?}");
		step.command_not_started(&Error::from(ErrorKind::NotFound));
	}
}
