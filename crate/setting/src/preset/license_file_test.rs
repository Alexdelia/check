use std::path::PathBuf;

use crate::PresetReach;
use crate::preset::test_support::Request;

fn followed(request: &Request) -> Vec<PathBuf> {
	let mut found = request.command("deny").config_path_list;
	found.sort();
	assert_eq!(
		request.command("advisory").config_path_list.len(),
		found.len()
	);
	found
}

#[test]
fn license_file_of_a_manifest_is_an_input() {
	let request = Request::default()
		.file(
			"Cargo.toml",
			"[workspace.package]\nlicense-file = \"dx/shared.txt\"\n[package]\nlicense-file = \"terms.txt\"\n",
		)
		.file("terms.txt", "")
		.file("dx/shared.txt", "")
		.file("crate/a/Cargo.toml", "[package]\nlicense-file = \"../../free.txt\"\n")
		.file("free.txt", "")
		.file("crate/b/Cargo.toml", "[package]\nlicense-file = \"absent.txt\"\n")
		.file("crate/c/Cargo.toml", "[package]\nlicense-file.workspace = true\n")
		.listed();
	assert_eq!(
		followed(&request),
		["dx/shared.txt", "free.txt", "terms.txt"].map(PathBuf::from)
	);
}

#[test]
fn license_file_named_by_the_configuration_is_an_input() {
	let request = Request::default()
		.config("dx/deny.toml")
		.file(
			"dx/deny.toml",
			"[[licenses.clarify]]\ncrate = \"a\"\nlicense-files = [{ path = \"terms.txt\", hash = 1 }]\n",
		)
		.file("crate/a/Cargo.toml", "[package]\n")
		.file("crate/a/terms.txt", "")
		.listed();
	assert_eq!(
		followed(&request),
		["crate/a/terms.txt", "dx/deny.toml"].map(PathBuf::from)
	);
	assert_eq!(request.reach("deny"), PresetReach::default());
}

#[test]
fn configuration_that_judges_each_file_or_is_broken_reads_every_file() {
	for text in ["[bans.build]\ninclude-workspace = true\n", "a = = 1"] {
		let request = Request::default().file("deny.toml", text);
		assert_eq!(request.reach("deny"), PresetReach::every_file(), "{text}");
	}
	let off = Request::default().file("deny.toml", "[bans.build]\ninclude-workspace = false\n");
	assert_eq!(off.reach("deny"), PresetReach::default());
}
