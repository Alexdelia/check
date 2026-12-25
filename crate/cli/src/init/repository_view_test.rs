use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use crate::test_support::sample_repository::SampleRepository;

#[test]
fn only_the_builder_of_the_dev_shell_may_come_from_the_caller() {
	let sample = SampleRepository::new(&[], &["lint"]);
	let caller = sample.outside("caller");
	fs::create_dir_all(&caller).expect("no folder");
	for name in ["nix", "shfmt"] {
		let path = caller.join(name);
		fs::write(&path, "").expect("no program");
		fs::set_permissions(path, Permissions::from_mode(0o755)).expect("not executable");
	}
	assert_eq!(sample.view.found_program("nix"), Some(caller.join("nix")));
	assert_eq!(sample.view.found_program("shfmt"), None);
	assert!(sample.view.found_program("lint").is_some());
}

#[test]
fn every_program_a_preset_needs_is_looked_for() {
	let sample = SampleRepository::new(&[("a.py", "")], &["ty"]);
	let missing = |program| {
		sample
			.view
			.missing_program_list(Some(program), "[check.ty]\n")
	};
	assert_eq!(missing("ty"), ["python3"]);
	assert_eq!(missing("gone"), ["gone", "python3"]);
	let caller = sample.outside("caller");
	fs::create_dir_all(&caller).expect("no folder");
	let python = caller.join("python3");
	fs::write(&python, "").expect("no program");
	fs::set_permissions(python, Permissions::from_mode(0o755)).expect("not executable");
	assert_eq!(missing("ty"), Vec::<String>::new());
}

#[test]
fn a_program_that_cannot_run_is_not_found() {
	let sample = SampleRepository::new(&[], &["lint"]);
	let path = sample.outside("bin/lint");
	fs::set_permissions(path, Permissions::from_mode(0o644)).expect("not changed");
	assert_eq!(sample.view.found_program("lint"), None);
}

#[test]
fn a_file_that_is_no_text_is_not_read() {
	let sample = SampleRepository::new(&[("a.txt", "x")], &[]);
	fs::write(sample.view.root.join("b.bin"), b"\xff").expect("no file");
	assert_eq!(sample.view.text(Path::new("a.txt")), Some("x".to_owned()));
	assert_eq!(sample.view.text(Path::new("b.bin")), None);
	assert_eq!(sample.view.text(Path::new("gone")), None);
}
