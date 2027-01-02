use std::path::Path;

use crate::init::Note;
use crate::test_support::sample_repository::SampleRepository;
use crate::test_support::translated_hook::SOURCE;

const LOCAL_SHELLCHECK: &str = "{id: own, language: system, entry: shellcheck, types: [shell]";
const PROGRAM_LIST: &[&str] = &["actionlint", "ruff", "shellcheck", "yamllint"];

struct Judged {
	note_list: Vec<String>,
	path_list: Vec<&'static str>,
	text: String,
}

fn judged(origin: &str, hook: &str, path_list: &[&'static str]) -> Judged {
	let source = format!("repos:\n- repo: {origin}\n  hooks:\n  - {hook}\n");
	let mut file_list = vec![(SOURCE, source.as_str())];
	file_list.extend(path_list.iter().map(|&path| (path, "")));
	let sample = SampleRepository::new(&file_list, PROGRAM_LIST);
	let (draft, _) = sample.drafted();
	let text = draft.text();
	let project = sample.view.loaded(&text).unwrap();
	Judged {
		note_list: draft.note_list.iter().map(Note::line).collect(),
		path_list: path_list
			.iter()
			.copied()
			.filter(|path| {
				project
					.check_list
					.iter()
					.any(|check| check.file.selects(Path::new(path)))
			})
			.collect(),
		text,
	}
}

#[test]
fn preset_judges_every_file_its_hook_was_given() {
	for (hook, path_list) in [
		(
			"{id: shellcheck, files: '^test/.*\\.bats$'}",
			["test/a.bats", "a.txt"],
		),
		("{id: shellcheck}", ["test/a.bats", "a.txt"]),
		("{id: shellcheck, files: ^test/}", ["test/a.sh", "a.sh"]),
		(
			"{id: shellcheck, files: '^.*\\.(sh|bash|ksh)$', types: []}",
			["bin/a.ksh", "a.txt"],
		),
		("{id: yamllint, files: ^conf/}", ["conf/a.eyaml", "a.yaml"]),
		("{id: ruff, files: ^src/}", ["src/a.wsgi", "a.py"]),
		("{id: ruff, types: []}", ["a.pyi", "a.txt"]),
	] {
		let found = judged("https://example.invalid/hook", hook, &path_list);
		assert_eq!(found.path_list, path_list[..1], "{hook}: {}", found.text);
		assert_eq!(found.note_list, [""; 0], "{hook}");
	}
}

#[test]
fn local_hook_without_a_type_judges_every_file() {
	let path_list = ["a.py", "b.txt", "old/a.py"];
	for hook in [
		"{id: own, language: system, entry: ruff check, exclude: ^old/}",
		"{id: ruff, language: system, entry: ruff check, exclude: ^old/}",
	] {
		let found = judged("local", hook, &path_list);
		assert_eq!(found.path_list, path_list[..2], "{}", found.text);
		assert!(found.text.contains("file = [\"**\"]"), "{}", found.text);
	}
}

#[test]
fn local_hook_keeps_the_names_of_its_type_beside_its_pattern() {
	let found = judged(
		"local",
		&format!("{LOCAL_SHELLCHECK}, files: ^test/}}"),
		&["test/a.sh", "a.sh"],
	);
	assert_eq!(found.path_list, ["test/a.sh"]);
	assert!(found.text.contains("\"*.bats\""), "{}", found.text);
}

#[test]
fn names_of_the_preset_stay_when_they_hold_all_the_hook_is_given() {
	let path_list = ["a.sh", "a.yaml", ".github/workflows/a.yml", "a.py"];
	for name in ["shellcheck", "yamllint", "actionlint", "ruff"] {
		let found = judged(
			"https://example.invalid/hook",
			&format!("{{id: {name}}}"),
			&path_list,
		);
		assert!(
			found.text.contains(&format!("\"{name}\"")),
			"{}",
			found.text
		);
		assert!(!found.text.contains("file = "), "{}", found.text);
	}
}

#[test]
fn type_the_source_of_a_hook_excludes_is_not_judged() {
	let path_list = ["a.bats", "a.csh", "a.zsh"];
	for (origin, id, wanted) in [
		(
			"shellcheck-py/shellcheck-py",
			"shellcheck, exclude_types: []",
			path_list.to_vec(),
		),
		(
			"shellcheck-py/shellcheck-py",
			"shellcheck",
			vec!["a.bats", "a.csh"],
		),
		(
			"koalaman/shellcheck-precommit",
			"shellcheck",
			path_list.to_vec(),
		),
		(
			"scop/pre-commit-shfmt.git",
			"shfmt",
			vec!["a.bats", "a.zsh"],
		),
	] {
		let found = judged(
			&format!("https://github.com/{origin}"),
			&format!("{{id: {id}}}"),
			&path_list,
		);
		assert_eq!(found.path_list, wanted, "{origin}: {}", found.text);
	}
}

#[test]
fn file_a_policy_cannot_judge_is_told() {
	let path_list = [
		"a.piskel", "b.piskel", "c.piskel", "d.piskel", "e.piskel", "f.piskel", "g.piskel",
		"a.json",
	];
	for (hook, file) in [
		("{id: check-json}", ""),
		(
			"{id: check-json, files: '\\.(json|piskel)$'}",
			"file = [{ regex = '\\.(json|piskel)$' }]",
		),
	] {
		let found = judged("https://example.invalid/hook", hook, &path_list);
		assert_eq!(found.path_list, ["a.json"]);
		assert!(found.text.contains(file), "{}", found.text);
		assert_eq!(
			found.note_list,
			[
				"check-json: pre-commit gives it files that its preset cannot judge: a.piskel, b.piskel, c.piskel, d.piskel, e.piskel and 2 more"
			]
		);
	}
}
