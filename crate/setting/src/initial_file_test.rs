use std::path::Path;

use crate::initial_file::initial_file_with;
use crate::test_support::sample_load::project;
use crate::test_support::sample_preset::SAMPLE_PRESET_LIST;
use crate::{LeftOut, Preset, initial_file};

const SHELL_FLAKE: &str = "{ outputs = _: { devShells.x.default = 1; }; }";

fn initial(path_list: &[&str], installed: &[&str], flake: Option<&str>) -> String {
	let found_list: Vec<&Path> = path_list.iter().map(Path::new).collect();
	initial_file_with(
		&found_list,
		&|path| (path == Path::new("flake.nix")).then(|| flake.map(str::to_owned))?,
		&|program| installed.contains(&program),
		SAMPLE_PRESET_LIST,
	)
	.text
}

#[test]
fn proposes_what_the_files_and_programs_allow() {
	let text = initial(
		&["Cargo.toml", "a.nix", "bin/a.sh"],
		&["cargo", "shell-lint"],
		Some(SHELL_FLAKE),
	);
	assert_eq!(
		text,
		"preset = [\"shell-lint\"]\n\n[shell]\nnix = true\n\n[check.limit]\n\n[check.suite]\n"
	);
	let project = project(&text);
	assert_eq!(project.check_list.len(), 3);
	assert!(project.shell.nix);
}

#[test]
fn proposes_nothing_without_a_reason() {
	assert_eq!(initial(&["a.txt"], &["cargo"], None), "preset = []\n");
	assert_eq!(initial(&[], &[], None), "preset = []\n");
	assert!(project("preset = []\n").check_list.is_empty());
}

#[test]
fn flake_without_dev_shell_needs_none() {
	for flake in ["{ outputs = 1; }", "# devShells\n{ }"] {
		assert_eq!(initial(&[], &[], Some(flake)), "preset = []\n");
	}
}

#[test]
fn long_list_takes_a_line_per_preset() {
	let name_list = [
		"a-rather-long-name-1",
		"a-rather-long-name-2",
		"a-rather-long-name-3",
		"a-rather-long-name-4",
	];
	let preset_list = name_list.map(|name| Preset {
		detect: &["**"],
		name,
		..SAMPLE_PRESET_LIST[0]
	});
	let text = initial_file_with(&[Path::new("a")], &|_| None, &|_| true, &preset_list).text;
	assert_eq!(
		text,
		"preset = [\n\t\"a-rather-long-name-1\",\n\t\"a-rather-long-name-2\",\n\t\"a-rather-long-name-3\",\n\t\"a-rather-long-name-4\",\n]\n"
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
	let text = initial_file(&path_list.map(Path::new), &read, &|_| true).text;
	let project = crate::load(Path::new("check.toml"), &|path| {
		Ok(if path == Path::new("check.toml") {
			Some(text.clone())
		} else {
			read(path)
		})
	})
	.unwrap();
	assert!(project.shell.nix);
	assert!(!project.check_list.is_empty(), "{text}");
}

#[test]
fn preset_whose_program_is_absent_is_told_apart() {
	let found = initial_file_with(
		&["a.nix", "a.sh"].map(Path::new),
		&|_| None,
		&|program| program == "tidy",
		SAMPLE_PRESET_LIST,
	);
	assert_eq!(found.text, "preset = [\"tidy\"]\n\n[check.limit]\n");
	assert_eq!(
		found.left_out_list,
		[LeftOut {
			preset: "shell-lint".to_owned(),
			program: "shell-lint".to_owned()
		}]
	);
}

#[test]
fn configuration_the_tool_does_not_find_alone_is_given() {
	let text = |path_list: &[&str]| {
		let found_list: Vec<&Path> = path_list.iter().map(Path::new).collect();
		initial_file(&found_list, &|_| Some(String::new()), &|program| {
			["cargo-deny", "cargo-nextest", "yamlfmt", "yamllint"].contains(&program)
		})
		.text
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
