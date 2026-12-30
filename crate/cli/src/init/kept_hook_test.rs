use std::fs;

use super::init_command::drafted;
use crate::test_support::sample_repository::SampleRepository;
use crate::test_support::translated_hook::{SOURCE, Translated, translated};

const PYTHON: &[(&str, &str)] = &[("a.py", "a = 1\n"), ("a.sh", "true\n")];

fn assert_left_out(found: &Translated, id: &str, cause: &str) {
	let start = format!("{id}: ");
	assert!(
		found
			.left_out_list
			.iter()
			.any(|line| line.starts_with(&start) && line.contains(cause)),
		"{id}: {found:?}"
	);
	assert!(found.text.contains(&format!("\n# {id}: ")), "{found:?}");
}

#[test]
fn chosen_hook_without_its_program_is_written() {
	let found = translated(
		"  - id: ruff\n  - id: ruff-format\n  - id: shellcheck\n    args: [--severity=error]\n  - id: gitleaks\n",
		PYTHON,
		&[],
	);
	assert_eq!(
		found.missing_list,
		["ruff", "ruff-format", "shellcheck", "gitleaks"]
	);
	for name in ["\"ruff\"", "\"ruff-format\"", "\"gitleaks\"", "shellcheck"] {
		assert!(found.text.contains(name), "{name}: {found:?}");
	}
	assert_eq!(found.left_out_list, [""; 0]);
	let same = translated("  - id: ruff\n", PYTHON, &["ruff"]);
	let elsewhere = translated("  - id: ruff\n", PYTHON, &[]);
	assert_eq!(
		same.text.contains("\"ruff\""),
		elsewhere.text.contains("\"ruff\"")
	);
}

#[test]
fn suggestion_is_named_and_not_written() {
	let sample = SampleRepository::new(
		&[
			(SOURCE, "repos:\n- repo: x\n  hooks:\n  - id: ruff\n"),
			("a.py", ""),
			("a.sh", ""),
		],
		&[],
	);
	let (draft, unfit_list) = drafted(&sample.view);
	let unfit_name_list: Vec<&str> = unfit_list
		.iter()
		.map(|missing| missing.name.as_str())
		.collect();
	assert!(unfit_name_list.contains(&"shellcheck"), "{unfit_list:?}");
	assert!(!unfit_name_list.contains(&"ruff"), "{unfit_list:?}");
	assert!(!draft.text().contains("shellcheck"), "{draft:?}");
	let with_program = SampleRepository::new(
		&[
			(SOURCE, "repos:\n- repo: x\n  hooks:\n  - id: black\n"),
			("a.py", ""),
		],
		&["black", "ruff"],
	);
	let (black, _) = drafted(&with_program.view);
	let name_list: Vec<&str> = black
		.check_list
		.iter()
		.map(|check| check.name.as_str())
		.collect();
	assert_eq!(name_list, ["black"]);
	for name in ["ruff", "ruff-format", "merge-conflict"] {
		assert!(
			black.suggested_list.iter().any(|known| known == name),
			"{name}: {black:?}"
		);
	}
}

#[test]
fn command_is_written_whether_its_program_is_here_or_not() {
	let hook_text = concat!(
		"  - id: gone\n    language: system\n    entry: gone --strict\n",
		"  - id: script\n    language: script\n    entry: ./dx/gone.sh\n",
		"  - id: mystery\n    language: python\n    entry: mystery\n",
	);
	let found = translated(hook_text, &[("a.txt", "x\n")], &[]);
	assert_eq!(found.missing_list, ["gone", "script", "mystery"]);
	for command in [
		"command = [\"gone\", \"--strict\"]",
		"command = [\"./dx/gone.sh\"]",
		"command = [\"mystery\"]",
	] {
		assert!(found.text.contains(command), "{command}: {found:?}");
	}
	let program_list = ["gone", "mystery"];
	let whole = [("a.txt", "x\n"), ("dx/gone.sh", "")];
	let with_program = translated(hook_text, &whole, &program_list);
	assert_eq!(with_program.missing_list, [""; 0]);
	assert_eq!(with_program.text, found.text);
}

#[test]
fn command_by_file_counts_every_file() {
	let found = translated(
		"  - id: lint\n    language: system\n    entry: lint --rule=dx/rule.txt\n    files: ^src/\n",
		&[(".lint.toml", ""), ("dx/rule.txt", ""), ("src/a.x", "x\n")],
		&["lint"],
	);
	assert!(
		found
			.text
			.contains("file = [\"src/**\"]\ninput = [\"**\"]\n"),
		"{found:?}"
	);
}

#[test]
fn hook_that_cannot_be_kept_is_named_in_the_file_too() {
	let found = translated(
		concat!(
			"  - id: unread\n    language: system\n    entry: lint\n    files: '\\d+'\n",
			"  - id: message\n    language: system\n    entry: lint\n    stages: [commit-msg]\n",
			"  - id: unknown\n",
			"  - id: image\n    language: docker_image\n    entry: some/image lint\n",
			"  - id: writer\n    language: system\n    entry: lint --fix\n    pass_filenames: false\n",
			"  - id: typed\n    language: system\n    entry: lint\n    types: [cobol]\n",
			"  - id: both\n    language: system\n    entry: lint\n    files: ^a\\.md$\n    types: [rust]\n",
			"  - id: late\n    language: system\n    entry: lint\n    stages: [post-commit]\n",
		),
		&[("a.txt", "x\n")],
		&["lint"],
	);
	for (id, cause) in [
		("unread", "is not understood"),
		("message", "the preset commit-message"),
		("unknown", "write a check with `command`"),
		("image", "write a check with `command`"),
		("writer", "it writes files"),
		("typed", "cobol"),
		("both", "do not fit in 1 list"),
		("late", "it runs at post-commit, check has no such stage"),
	] {
		assert_left_out(&found, id, cause);
	}
}

#[test]
fn part_of_the_file_that_is_not_understood_is_said() {
	let source = "\
repos:
- repo: local
  hooks:
  - id: kept
    language: system
    entry: lint
  - id: lost
    entry: !odd lint
  - {id: number, language: system, entry: lint, args: [1]}
  - {entry: lint}
default_stages: !odd x
";
	let sample = SampleRepository::new(&[(SOURCE, source)], &["lint"]);
	let (draft, _) = drafted(&sample.view);
	let text = draft.text();
	assert!(draft.is_unread, "{draft:?}");
	for wanted in [
		"[check.kept]\ncommand = [\"lint\"]",
		"\n# lost: not translated, line 8 is not understood: entry: !odd lint\n",
		"\n# number: not translated, invalid type",
		"\n# .pre-commit-config.yaml: not translated, line 10 holds no `id`\n",
		"\n# .pre-commit-config.yaml: not translated, line 11 is not understood",
	] {
		assert!(text.contains(wanted), "{wanted}: {text}");
	}
}

#[test]
fn what_a_hook_installs_beside_its_tool_is_named() {
	let source = "\
repos:
- repo: x
  hooks:
  - id: flake8
    additional_dependencies: [flake8-bugbear, flake8-print]
  - id: unknown
    additional_dependencies: [other]
";
	let sample = SampleRepository::new(&[(SOURCE, source), ("a.py", "")], &["flake8"]);
	let (draft, _) = drafted(&sample.view);
	let text = draft.text();
	assert!(
		text.contains(
			"\n# to install beside these, without it they judge less:\n# flake8: flake8-bugbear, flake8-print\n"
		),
		"{text}"
	);
	assert_eq!(draft.companion_list.len(), 1, "{draft:?}");
	assert!(sample.view.loaded(&text).is_ok(), "{text}");
}

#[test]
fn hook_file_that_holds_no_hook_that_can_be_read_is_told() {
	for (text, cause) in [
		("repo:\n- repo: local\n", "it holds no `repos`"),
		("", "it holds no `repos`"),
		("<<: word\n", "line 1 is not understood: <<: word"),
	] {
		let sample = SampleRepository::new(&[(SOURCE, text)], &[]);
		let (draft, _) = drafted(&sample.view);
		assert!(draft.is_unread, "{draft:?}");
		assert!(
			draft.text().contains(&format!(
				"\n# .pre-commit-config.yaml: not translated, {cause}\n"
			)),
			"{draft:?}"
		);
	}
	let sample = SampleRepository::new(&[(SOURCE, "")], &[]);
	fs::write(sample.view.root.join(SOURCE), b"repos: # caf\xe9\n").unwrap();
	let (draft, _) = drafted(&sample.view);
	assert!(draft.is_unread, "{draft:?}");
	assert!(
		draft.text().contains("it cannot be read as UTF-8"),
		"{draft:?}"
	);
}
