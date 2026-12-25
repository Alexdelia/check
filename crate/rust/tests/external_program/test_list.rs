use std::fs;

use crate::plain::judged_like_plain;
use crate::sandbox::Sandbox;

const NONE: [&str; 0] = [];

#[test]
fn new_test_file_runs_and_its_removal_takes_it_out() {
	let sandbox = Sandbox::without_coverage();
	assert!(judged_like_plain(&sandbox).report().passed);
	sandbox.write(
		"part/tests/new.rs",
		"#[test]\nfn new() {\n\tassert_eq!(part::half(4), 3);\n}\n",
	);
	let added = judged_like_plain(&sandbox);
	assert_eq!(added.report().test_failed, 1);
	assert!(added.run_list().contains(&"part::new"));
	fs::remove_file(sandbox.root().join("part/tests/new.rs")).unwrap();
	let removed = judged_like_plain(&sandbox);
	assert!(removed.report().passed);
	assert_eq!(removed.run_list(), NONE);
	assert_eq!(removed.report().binary_total, 3);
}

#[test]
fn renamed_package_is_judged_under_its_new_name() {
	let sandbox = Sandbox::without_coverage();
	assert!(judged_like_plain(&sandbox).report().passed);
	fs::rename(sandbox.root().join("part"), sandbox.root().join("piece")).unwrap();
	sandbox.replace("Cargo.toml", "\"part\"", "\"piece\"");
	sandbox.replace("Cargo.lock", "\"part\"", "\"piece\"");
	sandbox.replace("piece/Cargo.toml", "\"part\"", "\"piece\"");
	sandbox.replace(
		"tool/Cargo.toml",
		"part = { path = \"../part\" }",
		"piece = { path = \"../piece\" }",
	);
	sandbox.replace("tool/src/main.rs", "part::", "piece::");
	sandbox.replace("piece/src/part_test.rs", "half(8), 4", "half(8), 5");
	let renamed = judged_like_plain(&sandbox);
	assert_eq!(renamed.report().test_failed, 1);
	assert!(renamed.run_list().contains(&"piece"));
	sandbox.replace("piece/src/part_test.rs", "half(8), 5", "half(8), 4");
	assert!(judged_like_plain(&sandbox).report().passed);
}

#[test]
fn documentation_test_is_not_part_of_the_verdict() {
	let sandbox = Sandbox::without_coverage();
	assert!(judged_like_plain(&sandbox).report().passed);
	sandbox.replace(
		"part/src/lib.rs",
		"pub fn double",
		"/// ```\n/// assert_eq!(part::double(1), 7);\n/// ```\npub fn double",
	);
	assert!(judged_like_plain(&sandbox).report().passed);
}

#[test]
fn folder_with_a_space_changes_nothing() {
	let mut sandbox = Sandbox::placed("my project");
	sandbox.target = "my target";
	assert!(judged_like_plain(&sandbox).report().passed);
	assert_eq!(judged_like_plain(&sandbox).label_list, ["build"]);
	sandbox.replace("part/src/lib.rs", "number * 2", "number * 3");
	assert_eq!(judged_like_plain(&sandbox).report().test_failed, 2);
	sandbox.replace("part/src/lib.rs", "number * 3", "number * 2");
	assert!(judged_like_plain(&sandbox).report().passed);
}
