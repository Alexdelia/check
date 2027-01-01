use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::shell_source::command_file_set;
use crate::test_support::{PlainFolder, disk_view};

fn read(file_list: &[(&str, &str)]) -> Vec<String> {
	let place = PlainFolder::new(file_list);
	let listing = place.listing();
	let root = place.root();
	let view = disk_view(&root, &listing);
	let word_list = ["./dx/enter", "--"].map(str::to_owned);
	let file_set: BTreeSet<PathBuf> = command_file_set(&view, &word_list).unwrap();
	file_set
		.iter()
		.map(|path: &PathBuf| path.as_path())
		.map(|path: &Path| path.display().to_string())
		.collect()
}

#[test]
fn file_a_definition_sources_is_one_however_its_path_is_written() {
	for text in [
		"source_env dev/env.sh",
		". ./dev/env.sh",
		"source \"$PWD/dev/env.sh\"",
		"source ${ROOT}/dev/env.sh; echo",
		"source \"$(git rev-parse --show-toplevel)/dev/env.sh\"",
	] {
		assert_eq!(
			read(&[(".envrc", text), ("dev/env.sh", ""), ("env.sh", "")]),
			[".envrc", "dev/env.sh"],
			"{text}"
		);
	}
	assert_eq!(
		read(&[("sub/.envrc", ". env.sh"), ("sub/env.sh", "")]),
		["sub/.envrc", "sub/env.sh"]
	);
	assert_eq!(
		read(&[(".envrc", ". \"a dev/my env.sh\""), ("a dev/my env.sh", "")]),
		[".envrc", "a dev/my env.sh"]
	);
}

#[test]
fn script_behind_a_script_counts_and_what_another_file_mentions_does_not() {
	assert_eq!(
		read(&[
			("dx/enter", ". dx/first.sh"),
			("dx/first.sh", ". dx/second.sh\ncat data.txt"),
			("dx/second.sh", ". dx/first.sh"),
			("data.txt", "src/main.rs"),
			("src/main.rs", ""),
		]),
		["data.txt", "dx/enter", "dx/first.sh", "dx/second.sh"]
	);
	assert_eq!(
		read(&[
			(".envrc", "# https://example.org/README.md docs/README.md"),
			("README.md", ""),
		]),
		[".envrc"]
	);
}

#[test]
fn task_of_a_tool_file_and_a_document_of_a_manifest_define_nothing() {
	assert_eq!(
		read(&[
			(
				"mise.toml",
				"[env]\n_.source = \"./dev/env.sh\"\n_.file = \"a.json\"\n[tasks.x]\nrun = \"cc main.c\"\n",
			),
			("dev/env.sh", ""),
			("a.json", ""),
			("main.c", ""),
		]),
		["a.json", "dev/env.sh", "mise.toml"]
	);
	assert_eq!(
		read(&[
			(
				"pyproject.toml",
				"[project]\nreadme = \"README.md\"\n[tool.pixi.activation]\nscripts = [\"dev/env.sh\"]\n",
			),
			("README.md", ""),
			("dev/env.sh", ""),
		]),
		["dev/env.sh", "pyproject.toml"]
	);
}

#[test]
fn file_of_a_flake_behind_the_command_is_one() {
	assert_eq!(
		read(&[
			(".envrc", "use flake"),
			("flake.nix", "./dx/tool.txt"),
			("dx/tool.txt", ""),
			("dx/other.txt", ""),
		]),
		[".envrc", "dx/tool.txt", "flake.nix"]
	);
}

#[test]
fn file_a_requirement_file_includes_is_one() {
	assert_eq!(
		read(&[
			(
				"requirements.txt",
				"-r dev/base.in\nblack==24.1 # README.md"
			),
			("dev/base.in", "black"),
			("dev/other.in", ""),
		]),
		["dev/base.in", "requirements.txt"]
	);
}
