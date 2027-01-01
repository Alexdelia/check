use crate::test_support::sample_repository::SampleRepository;
use crate::test_support::translated_hook::{SOURCE, Translated, translated, translated_from};

const LINT: &str = "  - id: lint\n    language: system\n    entry: lint\n";

fn with_line(line: &str) -> Translated {
	translated(&format!("{LINT}{line}"), &[("a.txt", "x\n")], &["lint"])
}

#[test]
fn hook_that_is_given_no_file_is_off_here_too() {
	for (line, key) in [
		("    files: ^$\n", "files: ^$"),
		("    files: $^\n", "files: $^"),
		("    exclude: ''\n", "exclude: ''"),
		("    files: ^$\n    pass_filenames: false\n", "files: ^$"),
	] {
		let found = with_line(line);
		assert!(!found.text.contains("[check.lint]"), "{line}: {found:?}");
		assert_eq!(
			found.left_out_list,
			[format!(
				"lint: pre-commit never runs it, `{key}` gives it no file"
			)]
		);
	}
	for top in ["files: ^$\n", "exclude: ''\n"] {
		let source = format!("{top}repos:\n- repo: local\n  hooks:\n{LINT}");
		let sample = SampleRepository::new(&[(SOURCE, &source), ("a.txt", "")], &["lint"]);
		let text = sample.drafted().0.text();
		assert!(!text.contains("[check.lint]"), "{top}: {text}");
		assert!(!text.contains("\nexclude"), "{top}: {text}");
	}
}

#[test]
fn hook_that_always_runs_without_a_file_runs_once() {
	let found = with_line("    files: ^$\n    always_run: true\n");
	assert!(
		found
			.text
			.contains("\n[check.lint]\ncommand = [\"lint\"]\n"),
		"{found:?}"
	);
	assert!(!found.text.contains("\nfile = "), "{found:?}");
}

#[test]
fn pattern_that_takes_nothing_away_is_not_written() {
	let found = with_line("    files: ''\n    exclude: ^$\n");
	assert!(found.text.contains("\nfile = [\"**\"]\n"), "{found:?}");
	assert!(!found.text.contains("exclude"), "{found:?}");
}

#[test]
fn hook_that_is_passed_no_name_judges_all_its_tool_finds() {
	for (origin, hook_text, program) in [
		(
			"local",
			"  - id: own\n    language: system\n    entry: ruff check .\n    types: [cobol]\n",
			"ruff",
		),
		(
			"local",
			"  - id: own\n    language: system\n    entry: shfmt -d .\n",
			"shfmt",
		),
		(
			"https://github.com/gitleaks/gitleaks",
			"  - id: gitleaks\n",
			"gitleaks",
		),
	] {
		let own = if origin == "local" {
			"    pass_filenames: false\n"
		} else {
			""
		};
		let found = translated_from(
			origin,
			&format!("{hook_text}{own}    files: ^src/\n    exclude: ^src/gen/\n"),
			&[("a.py", ""), ("a.sh", "")],
			&[program],
		);
		assert_eq!(found.left_out_list, [""; 0], "{program}");
		assert!(found.text.contains(program), "{found:?}");
		for key in ["regex", "file = ", "exclude = "] {
			assert!(!found.text.contains(key), "{key}: {found:?}");
		}
	}
}

#[test]
fn exclude_of_the_whole_file_narrows_no_hook_that_is_passed_no_name() {
	let drafted = |entry: &str| {
		let source = format!(
			"exclude: ^old/
repos:
- repo: local
  hooks:
  - {{id: whole, language: system, entry: {entry}, pass_filenames: false}}
  - {{id: lint, language: system, entry: lint, exclude: ^gen/}}
  - {{id: typos, exclude: ^old/}}
"
		);
		let sample = SampleRepository::new(
			&[(SOURCE, source.as_str()), ("old/a.py", ""), ("a.py", "")],
			&["lint", "ruff", "typos"],
		);
		sample.drafted().0.text()
	};
	let alone = drafted("ruff check .");
	assert!(alone.starts_with("preset = [\"ruff\"]\n\n"), "{alone}");
	for wanted in [
		"\nexclude = [{ regex = '^old/' }, { regex = '^gen/' }]\n",
		"[check.typos]\nexclude = [{ regex = '^old/' }]\n",
	] {
		assert!(alone.contains(wanted), "{wanted}: {alone}");
	}
	let shared = drafted("lint .");
	assert!(
		shared.starts_with("preset = [\"typos\"]\nexclude = [{ regex = '^old/' }]\n"),
		"{shared}"
	);
	assert_eq!(shared.matches("^old/").count(), 1, "{shared}");
}

#[test]
fn pattern_is_read_once_for_all_files() {
	let name_list: Vec<String> = (0_i32..300_i32)
		.map(|number| format!("bin/run-{number}"))
		.collect();
	let file_list: Vec<(&str, &str)> = name_list
		.iter()
		.map(|name| (name.as_str(), "#!/bin/sh\n"))
		.collect();
	let word_list: Vec<String> = (0_i32..600_i32)
		.map(|number| format!("old-{number}/.*"))
		.collect();
	let found = translated(
		&format!(
			"{LINT}    types: [shell]\n    exclude: ^({words})$\n",
			words = word_list.join("|")
		),
		&file_list,
		&["lint"],
	);
	assert_eq!(found.note_list.len(), 1, "{found:?}");
}
