use std::path::PathBuf;

use crate::Kind;
use crate::preset::test_support::Request;

const PACKAGE: &str = "[package]\nname = \"x\"\n";

fn assert_outside(request: &Request, expected: &[&str]) {
	let wanted: Vec<PathBuf> = expected.iter().map(PathBuf::from).collect();
	let listed = request.clone().listed();
	for name in [
		"advisory", "clippy", "deny", "doctest", "outdated", "rustdoc",
	] {
		assert_eq!(listed.command(name).outside_list, wanted, "{name}");
	}
	let Ok(Kind::Test(rule)) = listed.build("test") else {
		panic!("test is no test rule");
	};
	assert_eq!(rule.outside_list, wanted);
}

fn depends(path: &str) -> String {
	format!("{PACKAGE}[dependencies]\nb = {{ path = \"{path}\" }}\n")
}

#[test]
fn package_inside_brings_nothing() {
	let request = Request::default()
		.file("Cargo.toml", "[workspace]\nmembers = [\"a\", \"b\"]\n")
		.file("a/Cargo.toml", &depends("../b"))
		.file("b/Cargo.toml", PACKAGE);
	assert_outside(&request, &[]);
}

#[test]
fn package_outside_brings_those_it_depends_on() {
	let request = Request::default()
		.file("Cargo.toml", &depends("../ws/b"))
		.unlisted("../ws/b/Cargo.toml", &depends("../c"))
		.unlisted("../ws/c/Cargo.toml", &depends("../../d"))
		.unlisted("../d/Cargo.toml", &depends("../ws/b"));
	assert_outside(&request, &["../d", "../ws/b", "../ws/c"]);
}

#[test]
fn workspace_of_an_outside_package_counts_without_its_other_members() {
	let workspace = concat!(
		"[workspace]\nmembers = [\"group/b\", \"other\"]\n",
		"[workspace.dependencies]\nc = { path = \"c\" }\n",
	);
	let request = Request::default()
		.file("Cargo.toml", &depends("../ws/group/b"))
		.unlisted("../ws/Cargo.toml", workspace)
		.unlisted("../ws/group/b/Cargo.toml", PACKAGE);
	assert_outside(
		&request,
		&[
			"../ws/Cargo.toml",
			"../ws/c",
			"../ws/group/Cargo.toml",
			"../ws/group/b",
		],
	);
}

#[test]
fn workspace_named_or_found_above_the_repository_counts() {
	let named = Request::default()
		.file(
			"Cargo.toml",
			"[package]\nname = \"x\"\nworkspace = \"../ws\"\n",
		)
		.unlisted("../ws/Cargo.toml", "[workspace]\n");
	assert_outside(&named, &["../ws/Cargo.toml"]);
	let found = Request::default()
		.file("Cargo.toml", PACKAGE)
		.unlisted("../../Cargo.toml", "[workspace]\n");
	assert_outside(&found, &["../../Cargo.toml", "../Cargo.toml"]);
	let left_out = Request::default()
		.file("Cargo.toml", PACKAGE)
		.unlisted("../Cargo.toml", "[workspace]\nexclude = [\"x\"]\n");
	assert_outside(&left_out, &["../Cargo.toml"]);
}

#[test]
fn source_and_member_outside_count() {
	let request = Request::default()
		.file(
			"Cargo.toml",
			"[workspace]\nmembers = [\"../group/*\"]\n[package]\nname = \"x\"\n[lib]\npath = \"../shared/lib.rs\"\n",
		);
	assert_outside(&request, &["../group", "../shared/lib.rs"]);
}

#[test]
fn package_behind_a_link_or_a_submodule_is_followed() {
	let request = Request::default()
		.file("Cargo.toml", &depends("sub/b"))
		.unlisted("sub/b/Cargo.toml", &depends("../../../c"));
	assert_outside(&request, &["../c"]);
}
