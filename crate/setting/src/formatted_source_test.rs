use std::path::PathBuf;

use crate::test_support::formatted_sample::{package, sample};

#[test]
fn every_target_of_a_package_is_a_start() {
	let manifest = package("edition = \"2021\"\n");
	insta::assert_snapshot!(sample(&[
		("Cargo.toml", &manifest),
		("benches/speed.rs", ""),
		("build.rs", "mod part;"),
		("part.rs", ""),
		("examples/.hidden.rs", ""),
		("examples/show.rs", ""),
		("examples/wide/main.rs", "mod inner;"),
		("examples/wide/inner.rs", ""),
		("examples/wide/other.rs", ""),
		("script/lone.rs", ""),
		("src/bin/two.rs", ""),
		("src/lib.rs", "mod used; include!(\"included.rs\");"),
		("src/included.rs", ""),
		("src/main.rs", ""),
		("src/unused.rs", ""),
		("src/used.rs", ""),
		("tests/case/bad.rs", ""),
		("tests/run.rs", "mod common;"),
		("tests/common/mod.rs", ""),
	]).shown(), @"
	benches/speed.rs 2021
	build.rs 2021
	examples/show.rs 2021
	examples/wide/inner.rs 2021
	examples/wide/main.rs 2021
	part.rs 2021
	src/bin/two.rs 2021
	src/lib.rs 2021
	src/main.rs 2021
	src/used.rs 2021
	tests/common/mod.rs 2021
	tests/run.rs 2021
	");
}

#[test]
fn manifest_chooses_its_targets() {
	let manifest = package(
		"edition = \"2021\"\nautotests = false\nautobins = false\nbuild = \"dx/build.rs\"\n[lib]\npath = \"lib/a.rs\"\n[[test]]\nname = \"given\"\n[[bin]]\nname = \"tool\"\npath = \"tool/x.rs\"\n[[example]]\nname = \"old\"\nedition = \"2018\"\n",
	);
	insta::assert_snapshot!(sample(&[
		("Cargo.toml", &manifest),
		("build.rs", ""),
		("dx/build.rs", ""),
		("examples/new.rs", ""),
		("examples/old.rs", ""),
		("lib/a.rs", ""),
		("src/lib.rs", ""),
		("src/main.rs", ""),
		("tests/given/main.rs", ""),
		("tests/other.rs", ""),
		("tool/x.rs", ""),
	]).shown(), @"
	dx/build.rs 2021
	examples/new.rs 2021
	examples/old.rs 2018
	lib/a.rs 2021
	tests/given/main.rs 2021
	tool/x.rs 2021
	");
}

#[test]
fn package_that_cannot_be_read_keeps_every_file() {
	let tree = sample(&[
		("Cargo.toml", "[workspace]\nmembers = [\"a\", \"b\"]\n"),
		("a/Cargo.toml", "[package\n"),
		("a/any/where.rs", ""),
		("a/src/lib.rs", ""),
		("a/inner/Cargo.toml", &package("")),
		("a/inner/src/lib.rs", ""),
		("b/Cargo.toml", &package("")),
		("b/src/lib.rs", ""),
		("b/src/unused.rs", ""),
	]);
	assert_eq!(
		tree.found().unwrap(),
		["a/any/where.rs -", "a/src/lib.rs -", "b/src/lib.rs 2015"]
	);
}

#[test]
fn project_without_a_target_names_nothing() {
	assert_eq!(sample(&[("a.rs", "")]).found(), None);
	assert_eq!(
		sample(&[("Cargo.toml", "[workspace]\n"), ("a.rs", "")]).found(),
		None
	);
}

#[test]
fn file_of_2_editions_has_the_newest() {
	let mut tree = sample(&[
		("Cargo.toml", "[workspace]\nmembers = [\"a\", \"b\"]\n"),
		("a/Cargo.toml", &package("edition = \"2024\"\n")),
		("a/src/lib.rs", "#[path = \"../../s.rs\"] mod s;"),
		("b/Cargo.toml", &package("edition = \"2018\"\n")),
		("b/src/lib.rs", "#[path = \"../../s.rs\"] mod s;"),
		("s.rs", ""),
	]);
	assert!(tree.found().unwrap().contains(&"s.rs 2024".to_owned()));
	tree.link = Some((PathBuf::from("c"), PathBuf::from("b")));
	assert_eq!(tree.found().unwrap().len(), 3);
}

#[test]
fn linked_module_is_formatted_at_its_real_place() {
	let mut tree = sample(&[
		("Cargo.toml", "[workspace]\nmembers = [\"a\"]\n"),
		("a/Cargo.toml", &package("")),
		("a/src/lib.rs", "mod shared;"),
		("b/shared.rs", ""),
	]);
	tree.link = Some((
		PathBuf::from("a/src/shared.rs"),
		PathBuf::from("a/src/../../b/shared.rs"),
	));
	assert_eq!(
		tree.found().unwrap(),
		["a/src/lib.rs 2015", "b/shared.rs 2015"]
	);
}

#[test]
fn file_git_ignores_is_not_judged_but_leads_on() {
	let mut tree = sample(&[
		("Cargo.toml", &package("")),
		("src/lib.rs", "mod gen;"),
		("src/tracked.rs", ""),
	]);
	tree.unlisted_map = [(
		PathBuf::from("src/gen/mod.rs"),
		"#[path = \"../tracked.rs\"] mod tracked;".to_owned(),
	)]
	.into();
	assert_eq!(
		tree.found().unwrap(),
		["src/lib.rs 2015", "src/tracked.rs 2015"]
	);
}

#[test]
fn linked_target_has_the_modules_of_the_real_file() {
	let mut tree = sample(&[
		("Cargo.toml", &package("")),
		("shared/x.rs", "mod y;"),
		("shared/y.rs", ""),
		("tests/y.rs", ""),
	]);
	tree.link = Some((
		PathBuf::from("tests/x.rs"),
		PathBuf::from("tests/../shared/x.rs"),
	));
	assert_eq!(
		tree.found().unwrap(),
		["shared/x.rs 2015", "shared/y.rs 2015", "tests/y.rs 2015"]
	);
}
