use std::path::Path;

use crate::initial_file;
use crate::initial_file::initial_file_with;
use crate::preset_sign::sign;
use crate::test_support::sample_load::project;
use crate::test_support::sample_preset::{SAMPLE_CATALOG, SAMPLE_SIGN_LIST};

const SHELL_FLAKE: &str = "{ outputs = _: { devShells.x.default = 1; }; }";

fn initial(path_list: &[&str], flake: Option<&str>) -> String {
	let found_list: Vec<&Path> = path_list.iter().map(Path::new).collect();
	initial_file_with(
		&found_list,
		&|path| (path == Path::new("flake.nix")).then(|| flake.map(str::to_owned))?,
		SAMPLE_CATALOG,
		SAMPLE_SIGN_LIST,
	)
}

#[test]
fn proposes_what_the_files_ask_for() {
	let text = initial(&["Cargo.toml", "a.nix", "bin/a.sh"], Some(SHELL_FLAKE));
	assert_eq!(
		text,
		"preset = [\"shell-lint\", \"tidy\"]\n\n[shell]\nnix = true\n\n[check.limit]\n\n[check.suite]\n"
	);
	let project = project(&text);
	assert_eq!(project.check_list.len(), 4);
	assert!(project.shell.uses_nix());
}

#[test]
fn proposes_nothing_without_a_reason() {
	assert_eq!(initial(&["a.txt"], None), "preset = []\n");
	assert_eq!(initial(&[], None), "preset = []\n");
	assert!(project("preset = []\n").check_list.is_empty());
}

#[test]
fn flake_without_dev_shell_needs_none() {
	for flake in ["{ outputs = 1; }", "# devShells\n{ }"] {
		assert_eq!(initial(&[], Some(flake)), "preset = []\n");
	}
}

#[test]
fn long_list_takes_a_line_per_preset() {
	let name_list = [
		"newline",
		"tidy",
		"shell-lint",
		"web-short",
		"web",
		"reader",
		"unit-test",
	];
	let sign_list = name_list.map(|name| sign(name, &["**"]));
	let text = initial_file_with(&[Path::new("a")], &|_| None, SAMPLE_CATALOG, &sign_list);
	assert_eq!(
		text,
		"preset = [\n\t\"newline\",\n\t\"tidy\",\n\t\"shell-lint\",\n\t\"web-short\",\n\t\"web\",\n\t\"reader\",\n\t\"unit-test\",\n]\n"
	);
}

#[test]
fn catalog_proposes_a_file_that_loads() {
	let path_list = [
		"Cargo.toml",
		"a.nix",
		"a.sh",
		"a.py",
		"a.toml",
		"a.json",
		"a.yaml",
		"a.lua",
		"flake.nix",
		"Dockerfile",
		".github/workflows/a.yml",
	];
	let read = |path: &Path| match path.to_str() {
		Some("Cargo.toml") => Some("[workspace.package]\nedition = \"2024\"\n".to_owned()),
		Some("flake.nix") => Some(SHELL_FLAKE.to_owned()),
		_ => None,
	};
	let text = initial_file(&path_list.map(Path::new), &read);
	let project = crate::load(Path::new("check.toml"), &|path| {
		Ok(if path == Path::new("check.toml") {
			Some(text.clone())
		} else {
			read(path)
		})
	})
	.unwrap();
	assert!(project.shell.uses_nix());
	assert!(!project.check_list.is_empty(), "{text}");
}

#[test]
fn configuration_the_tool_does_not_find_alone_is_given() {
	let text = |path_list: &[&str]| {
		let found_list: Vec<&Path> = path_list.iter().map(Path::new).collect();
		initial_file(&found_list, &|_| Some(String::new()))
	};
	let given = text(&[
		"dx/rust/deny.toml",
		"dx/rust/nextest.toml",
		"dx/yamlfmt.yaml",
		"dx/yaml/yamllint.yaml",
	]);
	for line in [
		"[check.deny]\nconfig = \"dx/rust/deny.toml\"\n",
		"[check.advisory]\nconfig = \"dx/rust/deny.toml\"\n",
		"[check.yamlfmt]\nconfig = \"dx/yamlfmt.yaml\"\n",
		"[check.yamllint]\nconfig = \"dx/yaml/yamllint.yaml\"\n",
	] {
		assert!(given.contains(line), "{given}");
	}
	let alone = text(&["deny.toml", "dx/deny.toml", ".yamllint"]);
	assert!(!alone.contains("config ="), "{alone}");
	assert!(alone.contains("\"deny\""), "{alone}");
	let nextest = text(&["Cargo.toml", "dx/nextest.toml"]);
	assert!(
		nextest.contains("[check.test]\nconfig = \"dx/nextest.toml\"\n"),
		"{nextest}"
	);
}
