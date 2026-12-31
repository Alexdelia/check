use std::fs;
use std::os::unix::ffi::OsStrExt as _;

use rustix::fs::Mode;
use tempfile::TempDir;

use crate::watch::look_deed::has_privilege;
use crate::watch::sight::sight;
use crate::watch::thing::Thing;

#[test]
fn only_a_program_that_runs_as_somebody_else_has_a_privilege() {
	let folder = TempDir::new().unwrap();
	let program = folder.path().canonicalize().unwrap().join("program");
	fs::write(&program, "").unwrap();
	let found = sight(program.as_os_str().as_bytes(), true, 0).unwrap();
	let own = found.thing().unwrap().clone();
	let with = |mode: Mode, owner: u32, group: u32| Thing {
		group,
		mode: own.mode | mode,
		owner,
		..own.clone()
	};
	let (user, group) = (own.owner, own.group);
	assert!(!has_privilege(&own));
	assert!(!has_privilege(&with(Mode::SUID, user, group)));
	assert!(!has_privilege(&with(Mode::SGID, user, group + 1)));
	assert!(!has_privilege(&with(Mode::empty(), user + 1, group + 1)));
	assert!(has_privilege(&with(Mode::SUID, user + 1, group)));
	assert!(has_privilege(&with(
		Mode::SGID | Mode::XGRP,
		user,
		group + 1
	)));
}
