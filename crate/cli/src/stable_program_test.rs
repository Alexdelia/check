use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::stable_program::stable_program;

#[test]
fn entry_of_the_path_that_leads_to_the_running_program_is_taken() {
	let folder = TempDir::new().unwrap();
	let path = |name: &str| folder.path().join(name);
	for name in ["first", "profile", "version"] {
		fs::create_dir_all(path(name)).unwrap();
	}
	fs::write(path("version/check"), "").unwrap();
	fs::write(path("first/check"), "another").unwrap();
	symlink(path("version/check"), path("profile/check")).unwrap();
	let running = path("version/check");

	assert_eq!(
		stable_program(&running, &[path("first"), path("profile")], None),
		path("profile/check")
	);
	assert_eq!(stable_program(&running, &[path("first")], None), running);
}

#[test]
fn known_program_outside_of_the_store_stays_for_one_inside_of_it() {
	let running = Path::new("/nix/store/gone/bin/check");
	let known = PathBuf::from("/home/me/.nix-profile/bin/check");
	let in_store = PathBuf::from("/nix/store/older/bin/check");

	assert_eq!(stable_program(running, &[], Some(known.clone())), known);
	assert_eq!(stable_program(running, &[], Some(in_store)), running);
	assert_eq!(
		stable_program(Path::new("/usr/bin/check"), &[], Some(known)),
		Path::new("/usr/bin/check")
	);
}
