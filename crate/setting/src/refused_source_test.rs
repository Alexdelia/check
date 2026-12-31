use std::path::PathBuf;

use crate::test_support::formatted_sample::{package, sample};

#[test]
fn module_without_a_file_keeps_every_file_of_its_package() {
	let mut tree = sample(&[
		("Cargo.toml", "[workspace]\nmembers = [\"a\", \"b\"]\n"),
		("a/Cargo.toml", &package("")),
		("a/src/lib.rs", "mod gen;"),
		("a/src/tracked.rs", ""),
		("b/Cargo.toml", &package("")),
		("b/src/lib.rs", ""),
		("b/src/unused.rs", ""),
	]);
	assert_eq!(
		tree.found().unwrap(),
		[
			"a/src/lib.rs 2015",
			"a/src/tracked.rs 2015",
			"b/src/lib.rs 2015"
		]
	);
	tree.unlisted_map = [(PathBuf::from("a/src/gen.rs"), String::new())].into();
	assert_eq!(
		tree.found().unwrap(),
		["a/src/lib.rs 2015", "b/src/lib.rs 2015"]
	);
}

#[test]
fn module_without_a_file_in_no_package_keeps_every_file_of_none() {
	let tree = sample(&[
		("a/Cargo.toml", &package("")),
		("a/src/lib.rs", "#[path = \"../../shared/s.rs\"] mod s;"),
		("a/src/unused.rs", ""),
		("shared/s.rs", "mod gen;"),
		("shared/tracked.rs", ""),
	]);
	assert_eq!(
		tree.found().unwrap(),
		[
			"a/src/lib.rs 2015",
			"shared/s.rs 2015",
			"shared/tracked.rs 2015"
		]
	);
}

#[test]
fn folder_of_a_root_that_holds_only_ignored_files_counts() {
	let mut tree = sample(&[
		("Cargo.toml", &package("")),
		("src/main.rs", "mod gen;"),
		("src/gen.rs", ""),
		("src/t.rs", ""),
	]);
	tree.unlisted_map = [(
		PathBuf::from("src/main/gen.rs"),
		"#[path = \"../t.rs\"] mod t;".to_owned(),
	)]
	.into();
	assert_eq!(tree.found().unwrap(), ["src/main.rs 2015", "src/t.rs 2015"]);
}
