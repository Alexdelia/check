use crate::test_support::translated_hook::translated_entry;

const CONFIG: &str = "\
excludes = [\"*.lock\", \"vendor/*\"]

[formatter.shfmt]
command = \"shfmt\"
includes = [\"*.sh\", \"script/*\"]
options = [\"-w\"]

[formatter.spell]
command = \"typos\"
excludes = [\"*.sh\"]
includes = [\"*.md\"]
options = [\"--write-changes\"]

[global]
excludes = [\"doc/gen.md\"]
";
const FILE_LIST: [(&str, &str); 3] = [
	("a.md", "x\n"),
	("a.sh", "true\n"),
	("treefmt.toml", CONFIG),
];
const PROGRAM: &[&str] = &["shfmt", "treefmt", "typos"];

#[test]
fn every_formatter_becomes_a_check_with_its_files() {
	let found = translated_entry("treefmt --fail-on-change", &FILE_LIST, PROGRAM);
	assert!(
		found.text.contains(
			"[check.shfmt]\nexclude = [\"vendor/**\", \"/doc/gen.md\"]\nfile = [\"*.sh\", \"script/**\"]\n"
		),
		"{found:?}"
	);
	assert!(
		found.text.contains(
			"[check.typos]\nexclude = [\"vendor/**\", \"/doc/gen.md\"]\nfile = [\"*.md\"]\n"
		),
		"{found:?}"
	);
	assert_eq!(found.note_list, Vec::<String>::new());
}

#[test]
fn a_config_is_named_by_a_flag() {
	let moved = [
		("a.md", "x\n"),
		("a.sh", "true\n"),
		("dx/format.toml", CONFIG),
	];
	for entry in [
		"treefmt --config-file dx/format.toml",
		"treefmt --config-file=dx/format.toml",
	] {
		let found = translated_entry(entry, &moved, PROGRAM);
		assert!(found.text.contains("[check.shfmt]"), "{entry}: {found:?}");
	}
}

#[test]
fn what_cannot_be_read_leaves_the_hook_out() {
	let broken = |config| [("a.md", "x\n"), ("treefmt.toml", config)];
	for (config, cause) in [
		("[formatter", "its config: "),
		("[formatter.a]\ncommand = 1\n", "a: "),
		(
			"[formatter.a]\ncommand = \"shfmt\"\nincludes = [\"a*/b\"]\n",
			"its pattern a*/b is not understood",
		),
	] {
		let found = translated_entry("treefmt", &broken(config), PROGRAM);
		assert!(
			found
				.note_list
				.iter()
				.any(|note| note.starts_with("hook: left out, ") && note.contains(cause)),
			"{config}: {found:?}"
		);
	}
	let missing = translated_entry("treefmt", &[("a.md", "x\n")], PROGRAM);
	assert_eq!(
		missing.note_list,
		["hook: left out, its list of formatters is not found"]
	);
}
