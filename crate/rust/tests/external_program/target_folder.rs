use std::fs;

use crate::plain::judged_like_plain;
use crate::sandbox::Sandbox;

#[test]
fn force_builds_the_members_and_runs_all() {
	let mut sandbox = Sandbox::without_coverage();
	assert!(judged_like_plain(&sandbox).report().passed);
	sandbox.force = true;
	let forced = judged_like_plain(&sandbox);
	assert_eq!(forced.label_list, ["clean", "build", "metadata", "test"]);
	assert_eq!(forced.report().binary_run, 3);
	assert!(forced.report().text.starts_with("built (2): part, tool\n"));
}

#[test]
fn build_folder_shared_by_the_config_of_two_worktrees_is_not_used() {
	let mut sandbox = Sandbox::without_coverage();
	let shared = sandbox.path("shared");
	sandbox.write(
		".cargo/config.toml",
		&format!("[build]\nbuild-dir = {shared:?}\n"),
	);
	assert!(judged_like_plain(&sandbox).report().passed);
	fs::remove_dir_all(&shared).unwrap();
	sandbox.copy_project("other");
	sandbox.place = "other";
	sandbox.target = "other-target";
	sandbox.replace("part/src/lib.rs", "number * 2", "number * 3");
	assert_eq!(sandbox.run().report().test_failed, 2);
	assert!(!shared.exists());
}

#[test]
fn library_and_program_of_one_name_are_told_apart() {
	let sandbox = Sandbox::without_coverage();
	let test = "\n#[test]\nfn one() {\n\tassert_eq!(1, 1);\n}\n";
	sandbox.write("tool/src/lib.rs", test);
	sandbox.replace("tool/src/main.rs", "fn main", &format!("{test}\nfn main"));
	assert!(judged_like_plain(&sandbox).report().passed);
	for name in ["tool/src/lib.rs", "tool/src/main.rs"] {
		sandbox.replace(name, "1, 1", "1, 2");
		for _ in 0_i32..2_i32 {
			assert_eq!(
				judged_like_plain(&sandbox).report().test_failed,
				1,
				"{name}"
			);
		}
		sandbox.replace(name, "1, 2", "1, 1");
		assert!(judged_like_plain(&sandbox).report().passed);
	}
}

#[test]
fn second_file_of_a_module_fails_the_build() {
	let sandbox = Sandbox::without_coverage();
	assert!(judged_like_plain(&sandbox).report().passed);
	sandbox.write("part/src/part_test/mod.rs", "");
	assert!(!judged_like_plain(&sandbox).report().passed);
}
