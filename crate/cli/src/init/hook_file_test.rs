use crate::test_support::sample_repository::SampleRepository;
use crate::test_support::translated_hook::{SOURCE, translated};

#[test]
fn file_type_has_every_name_its_files_go_by() {
	for (tag, wanted_list) in [
		("c++", ["*.cxx", "*.hh"]),
		("dockerfile", ["Dockerfile.*", "*.dockerfile"]),
		("shell", ["*.zsh", ".bashrc"]),
		("yaml", ["*.yml", ".clang-format"]),
	] {
		let text = translated(
			&format!("  - id: lint\n    language: system\n    entry: lint\n    types: [{tag}]\n"),
			&[("a", "x\n")],
			&["lint"],
		)
		.text;
		for wanted in wanted_list {
			assert!(text.contains(&format!("\"{wanted}\"")), "{wanted}: {text}");
		}
	}
}

#[test]
fn script_without_extension_that_is_not_judged_is_named() {
	let file_list = [
		("bin/run", "#!/usr/bin/env bash\n"),
		("bin/tool", "#!/usr/bin/env python3\n"),
		("bin/note", "text\n"),
		("other/run", "#!/bin/sh\n"),
		("a.sh", "true\n"),
	];
	let note = "scripts without extension are not judged, add them to its `file`: bin/run";
	let found = translated(
		"  - id: lint\n    language: system\n    entry: lint\n    types: [shell]\n    exclude: ^other/\n",
		&file_list,
		&["lint"],
	);
	assert_eq!(found.note_list, [format!("lint: {note}")]);
	let narrow = translated(
		"  - id: shellcheck\n    types: [shell]\n    files: ^bin/\n",
		&file_list,
		&["shellcheck"],
	);
	assert_eq!(narrow.note_list, [""; 0]);
	assert!(narrow.text.contains("{ regex = '^bin/' }]\n"), "{narrow:?}");
	let preset = translated(
		"  - id: shellcheck\n    types: [shell]\n",
		&file_list,
		&["shellcheck"],
	);
	assert_eq!(preset.note_list, [""; 0]);
	assert!(preset.text.contains("\"shellcheck\""), "{preset:?}");
}

#[test]
fn hook_of_a_known_tool_is_written_with_its_files() {
	let source = "\
repos:
- repo: https://example.invalid/python
  hooks:
  - id: black
  - id: mypy
  - id: isort
    args: [--profile=black]
  - id: codespell
  - id: pyupgrade
    args: [--py310-plus]
  - id: flake8
    types: [file]
  - id: prettier
";
	let sample = SampleRepository::new(&[(SOURCE, source), ("a.py", "a = 1\n")], &[]);
	let (draft, _) = sample.drafted();
	assert_eq!(draft.left_out_list, []);
	let text = draft.text();
	for wanted in [
		"\"*.wsgi\", \".pdbrc\", \"wscript\", \"wscript.*\"]\nformat = [\"black\"]\n",
		"command = [\"mypy\", \"--ignore-missing-imports\", \"--scripts-are-modules\"]\n",
		"format = [\"isort\", \"--profile=black\"]\n",
		"command = [\"codespell\"]\nfile = [\"**\"]\n",
		"format = [\"pyupgrade\", \"--exit-zero-even-if-changed\", \"--py310-plus\"]\n",
		"command = [\"flake8\"]\nfile = [\"**\"]\n",
		"format = [\"prettier\", \"--write\", \"--ignore-unknown\"]\n",
	] {
		assert!(text.contains(wanted), "{wanted}: {text}");
	}
}

#[test]
fn type_that_is_every_file_leaves_the_other_list_as_it_is() {
	for hook_text in [
		"  - id: flake8\n    types_or: [file]\n",
		"  - id: own\n    language: system\n    entry: flake8\n    types: [python]\n    types_or: [cobol, text]\n",
	] {
		let found = translated(hook_text, &[("a.py", "")], &["flake8"]);
		assert_eq!(found.left_out_list, [""; 0]);
		assert!(found.text.contains("\"*.py\""), "{found:?}");
	}
}

#[test]
fn entry_whose_language_is_elsewhere_is_no_program() {
	let source = "\
repos:
- repo: https://example.invalid/words
  hooks:
  - id: forbid
    entry: TODO|FIXME
  - id: ruff
    entry: ruff check --fix
  - id: named
    entry: lint
    language: system
";
	let sample = SampleRepository::new(&[(SOURCE, source), ("a.py", "a = 1\n")], &[]);
	let (draft, _) = sample.drafted();
	let text = draft.text();
	assert!(!text.contains("[check.forbid]"), "{text}");
	assert!(
		text.contains("\n# forbid: what its `entry` is stands only in"),
		"{text}"
	);
	assert!(text.contains("\"ruff\""), "{text}");
	assert!(
		text.contains("[check.named]\ncommand = [\"lint\"]\n"),
		"{text}"
	);
}

#[test]
fn hook_without_a_type_gives_a_preset_every_file_its_pattern_finds() {
	for (hook_text, wanted) in [
		(
			"  - id: own\n    language: system\n    entry: shellcheck\n    files: \\.inc$\n",
			"[check.shellcheck]\nfile = [\"**\", { regex = '\\.inc$' }]\n",
		),
		(
			"  - id: own\n    language: system\n    entry: typos\n    files: ^doc/\n",
			"[check.typos]\nfile = [{ regex = '^doc/' }]\n",
		),
	] {
		let found = translated(
			hook_text,
			&[("a.inc", "a=1\n"), ("doc/a", "a\n")],
			&["shellcheck", "typos"],
		);
		assert!(found.text.contains(wanted), "{wanted}: {found:?}");
	}
}
