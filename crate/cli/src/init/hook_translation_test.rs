use crate::test_support::sample_repository::SampleRepository;
use crate::test_support::translated_hook::{SOURCE, translated};

fn text_of(hook_text: &str, file_list: &[(&str, &str)], program_list: &[&str]) -> String {
	translated(hook_text, file_list, program_list).text
}

#[test]
fn a_known_tool_becomes_its_preset() {
	let found = translated(
		"  - id: spell\n    language: system\n    entry: typos --config spell.toml\n",
		&[("a.txt", "x\n"), ("spell.toml", "[files]\n")],
		&["typos"],
	);
	assert!(
		found
			.text
			.contains("[check.typos]\nconfig = \"spell.toml\"\n"),
		"{found:?}"
	);
	assert_eq!(found.note_list, Vec::<String>::new());
}

#[test]
fn an_unknown_tool_becomes_a_command_check() {
	let text = text_of(
		"  - id: My Lint\n    language: system\n    entry: lint --strict\n    files: ^src/\n    stages: [pre-push]\n",
		&[("src/a.x", "x\n")],
		&["lint"],
	);
	assert!(
		text.contains(
			"[check.my-lint]\ncommand = [\"lint\", \"--strict\"]\nfile = [{ regex = '^src/' }]\ninput = [\"**\"]\nstage = \"push\"\n"
		),
		"{text}"
	);
}

#[test]
fn an_insensitive_search_is_not_a_formatter() {
	let text = text_of(
		"  - id: search\n    language: system\n    entry: grep -i -w needle\n",
		&[("a.txt", "x\n")],
		&["grep"],
	);
	assert!(
		text.contains("command = [\"grep\", \"-i\", \"-w\", \"needle\"]"),
		"{text}"
	);
}

#[test]
fn a_tool_that_writes_in_place_is_a_formatter() {
	let text = text_of(
		"  - id: swap\n    language: system\n    entry: sed -i s/a/b/\n",
		&[("a.txt", "x\n")],
		&["sed"],
	);
	assert!(
		text.contains("format = [\"sed\", \"-i\", \"s/a/b/\"]"),
		"{text}"
	);
}

#[test]
fn an_excluded_type_is_an_exclude() {
	let text = text_of(
		"  - id: lint\n    language: system\n    entry: lint\n    exclude_types: [markdown]\n    exclude: ^vendor/\n",
		&[("a.x", "x\n"), ("a.md", "x\n")],
		&["lint"],
	);
	assert!(
		text.contains("exclude = [\"*.markdown\", \"*.md\", { regex = '^vendor/' }]"),
		"{text}"
	);
}

#[test]
fn an_exclude_of_the_whole_file_is_at_the_top() {
	let source = "\
exclude: |
  (?x)^(
    vendor/.*|
    .*\\.min\\.js
  )$
repos:
- repo: local
  hooks:
  - id: lint
    language: system
    entry: lint
    exclude: ^vendor/
";
	let sample = SampleRepository::new(&[(SOURCE, source), ("a.x", "x\n")], &["lint"]);
	let (draft, _) = sample.drafted();
	let text = draft.text();
	assert!(
		text.starts_with(
			"preset = []\nexclude = [{ regex = '''\n(?x)^(\n  vendor/.*|\n  .*\\.min\\.js\n)$\n''' }]\n"
		),
		"{text}"
	);
	assert!(
		text.contains("\nexclude = [{ regex = '^vendor/' }]\nfile = [\"**\"]\n"),
		"{text}"
	);
}

#[test]
fn a_text_pattern_becomes_the_preset_pattern() {
	let text = text_of(
		"  - id: no-debug\n    language: pygrep\n    entry: dbg!\n    types: [rust]\n",
		&[("src/a.rs", "fn a() {}\n")],
		&[],
	);
	assert!(text.contains("[check.no-debug]"), "{text}");
	assert!(text.contains("pattern = \"dbg!\""), "{text}");
	assert!(text.contains("file = [\"*.rs\"]"), "{text}");
}

#[test]
fn the_same_tool_twice_keeps_both() {
	let text = text_of(
		concat!(
			"  - id: spell-src\n    language: system\n    entry: typos\n    files: ^src/\n",
			"  - id: spell-doc\n    language: system\n    entry: typos --hidden\n    files: ^doc/\n",
		),
		&[("src/a.txt", "x\n"), ("doc/a.txt", "x\n")],
		&["typos"],
	);
	assert!(text.contains("[check.typos]\n"), "{text}");
	assert!(text.contains("[check.spell-doc]\n"), "{text}");
	assert!(text.contains("preset = \"typos\""), "{text}");
}

#[test]
fn the_same_own_hook_twice_keeps_both() {
	let text = text_of(
		concat!(
			"  - id: lint\n    language: system\n    entry: lint a\n",
			"  - id: lint\n    language: system\n    entry: lint b\n",
		),
		&[("a.txt", "x\n")],
		&["lint"],
	);
	assert!(
		text.contains("[check.lint]\ncommand = [\"lint\", \"a\"]"),
		"{text}"
	);
	assert!(
		text.contains("[check.lint-2]\ncommand = [\"lint\", \"b\"]"),
		"{text}"
	);
	assert!(!text.contains("preset = \"lint\""), "{text}");
}

#[test]
fn a_hook_of_the_common_repositories_becomes_its_policy() {
	let found = translated(
		concat!(
			"  - id: check-added-large-files\n    args: [--maxkb=5]\n",
			"  - id: end-of-file-fixer\n    stages: [manual]\n",
			"  - id: trailing-whitespace\n    args: [--markdown-linebreak-ext=md]\n",
		),
		&[("a.txt", "x\n")],
		&[],
	);
	for wanted in [
		"[check.large-file]\nlimit = 5120\n",
		"[check.final-newline]\nstage = \"manual\"\n",
		"\"trailing-space\"",
	] {
		assert!(found.text.contains(wanted), "{wanted}: {found:?}");
	}
	assert_eq!(
		found.note_list,
		["trailing-whitespace: its arguments --markdown-linebreak-ext=md are not kept"]
	);
}

#[test]
fn a_folder_and_a_type_must_both_match() {
	let text = text_of(
		"  - id: lint\n    language: system\n    entry: lint\n    files: ^src/\n    types: [rust]\n",
		&[("src/a.rs", "x\n")],
		&["lint"],
	);
	assert!(
		text.contains("file = [\"*.rs\", { regex = '^src/' }]"),
		"{text}"
	);
}

#[test]
fn a_pattern_for_every_hook_is_a_second_entry_of_each() {
	let source = "\
files: ^src/
exclude: ^$
repos:
- repo: local
  hooks:
  - id: lint
    language: system
    entry: lint
    files: '\\.x$'
  - id: whole
    language: system
    entry: whole
    pass_filenames: false
- repo: x
  hooks:
  - id: shellcheck
";
	let sample = SampleRepository::new(
		&[(SOURCE, source), ("src/a.x", "x\n"), ("src/a.sh", "true\n")],
		&["lint", "shellcheck", "whole"],
	);
	let (draft, _) = sample.drafted();
	let text = draft.text();
	for wanted in [
		"command = [\"lint\"]\nfile = [{ regex = '^src/' }, { regex = '\\.x$' }]\ninput",
		"\n[check.shellcheck]\nfile = [\"*.PKGBUILD\", \"*.bash\", \"*.bats\",",
		"\"direnvrc.*\", { regex = '^src/' }]\n",
		"[check.whole]\ncommand = [\"whole\"]\n",
	] {
		assert!(text.contains(wanted), "{wanted}: {text}");
	}
	assert!(!text.contains("exclude"), "{text}");
	assert_eq!(text.matches("regex").count(), 3, "{text}");
}

#[test]
fn a_command_with_variables_or_a_script_of_the_repository_is_kept() {
	let text = text_of(
		concat!(
			"  - id: own\n    language: system\n    entry: ./script/a.sh\n    pass_filenames: false\n",
			"  - id: with\n    language: system\n    entry: env LEVEL=2 lint\n",
		),
		&[("script/a.sh", "true\n")],
		&["lint"],
	);
	assert!(
		text.contains("[check.own]\ncommand = [\"./script/a.sh\"]\n"),
		"{text}"
	);
	assert!(text.contains("LEVEL"), "{text}");
}
