use std::path::PathBuf;

use crate::test_support::formatted_sample::{package, sample};

#[test]
fn members_and_path_dependencies_are_reached() {
	let root = "[workspace]\nmembers = [\"crate/*\", \"deep/**\", \"named\"]\nexclude = [\"crate/out\", \"crate/used\"]\n[workspace.package]\nedition = \"2024\"\n[workspace.dependencies]\nshared = { path = \"shared\" }\nidle = { path = \"idle\" }\n";
	let member = package(
		"edition.workspace = true\n[dependencies]\nshared.workspace = true\nused = { path = \"../used\", version = \"1\" }\n[target.'cfg(unix)'.dev-dependencies]\nfar = { path = \"../../other/far\" }\n",
	);
	let plain = package("");
	let other =
		"[workspace]\nmembers = [\"far\", \"near\"]\n[workspace.package]\nedition = \"2018\"\n";
	let inherited = package("edition.workspace = true\n");
	insta::assert_snapshot!(sample(&[
		("Cargo.toml", root),
		("crate/a/Cargo.toml", &member),
		("crate/a/src/lib.rs", ""),
		("crate/out/Cargo.toml", &plain),
		("crate/out/src/lib.rs", ""),
		("crate/used/Cargo.toml", &package("edition = \"2021\"\n")),
		("crate/used/src/lib.rs", ""),
		("deep/x/y/Cargo.toml", &inherited),
		("deep/x/y/src/lib.rs", ""),
		("fuzz/Cargo.toml", &plain),
		("fuzz/src/main.rs", ""),
		("idle/Cargo.toml", &plain),
		("idle/src/lib.rs", ""),
		("named/Cargo.toml", &plain),
		("named/src/lib.rs", ""),
		("other/Cargo.toml", other),
		("other/far/Cargo.toml", &inherited),
		("other/far/src/lib.rs", ""),
		("other/near/Cargo.toml", &inherited),
		("other/near/src/lib.rs", ""),
		("shared/Cargo.toml", &inherited),
		("shared/src/lib.rs", ""),
	]).shown(), @"
	crate/a/src/lib.rs 2024
	crate/used/src/lib.rs 2021
	deep/x/y/src/lib.rs 2024
	named/src/lib.rs 2015
	other/far/src/lib.rs 2018
	other/near/src/lib.rs 2018
	shared/src/lib.rs 2024
	");
}

#[test]
fn directory_names_another_workspace() {
	let mut tree = sample(&[
		("Cargo.toml", &package("edition = \"2021\"\n")),
		("src/lib.rs", ""),
		(
			"fuzz/Cargo.toml",
			&format!(
				"[workspace]\n{package}",
				package = package("edition = \"2018\"\n")
			),
		),
		("fuzz/src/main.rs", ""),
	]);
	assert_eq!(tree.found().unwrap(), ["src/lib.rs 2021"]);
	tree.directory = PathBuf::from("fuzz");
	assert_eq!(tree.found().unwrap(), ["fuzz/src/main.rs 2018"]);
}

#[test]
fn every_first_manifest_is_a_root_when_the_top_has_none() {
	let tree = sample(&[
		("b/Cargo.toml", &package("edition = \"2021\"\n")),
		("b/src/lib.rs", ""),
		("b/inner/Cargo.toml", &package("")),
		("b/inner/src/lib.rs", ""),
		("a/x/Cargo.toml", &package("edition = \"2018\"\n")),
		("a/x/src/lib.rs", ""),
		("lone.rs", ""),
	]);
	assert_eq!(
		tree.found().unwrap(),
		["a/x/src/lib.rs 2018", "b/src/lib.rs 2021"]
	);
}

#[test]
fn linked_member_is_found_at_its_real_place() {
	let mut tree = sample(&[
		("Cargo.toml", "[workspace]\nmembers = [\"crate/*\"]\n"),
		("real/Cargo.toml", &package("")),
		("real/src/lib.rs", ""),
	]);
	assert_eq!(tree.found(), None);
	tree.link = Some((PathBuf::from("crate/x"), PathBuf::from("real")));
	assert_eq!(tree.found().unwrap(), ["real/src/lib.rs 2015"]);
}

#[test]
fn edition_may_stand_above_the_repository() {
	let mut tree = sample(&[
		("Cargo.toml", &package("edition.workspace = true\n")),
		("src/lib.rs", ""),
	]);
	assert_eq!(tree.found().unwrap(), ["src/lib.rs -"]);
	drop(tree.unlisted_map.insert(
		PathBuf::from("../../Cargo.toml"),
		"[workspace.package]\nedition = \"2021\"\n".to_owned(),
	));
	assert_eq!(tree.found().unwrap(), ["src/lib.rs 2021"]);
}
